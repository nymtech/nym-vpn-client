#if os(iOS)
import Foundation
import Logging
import ErrorHandler
import NymVPNLib
import NymVpnApiClientStore
import Tunnels
import PathManager
import ConfigurationManager
import ConnectionTypes
import AppVersionProvider
@_exported import AccountPrefetchGates

extension CredentialsManager {
    public func shutdownAccountController() {
        accountControllerTask?.cancel()
    }

    public func shutdownAccountControllerAndWait() async {
        accountControllerTask?.cancel()
        await accountControllerTask?.value
    }

    var isTunnelActive: Bool {
        AccountTunnelPrefetchGate.isTunnelActive(status: TunnelManager.shared.tunnelStatus)
    }

    /// Runs `body` with a new account controller once the previous one is shut down.
    func withController<T: Sendable>(
        _ body: @escaping @MainActor (NymAccountController) async throws -> T
    ) async throws -> T {
        let previousTask = accountControllerTask
        let task = Task {
            await previousTask?.value
            try Task.checkCancellation()

            guard !isTunnelActive else {
                throw VPNErrorReason.accountStoreBusy
            }

            let env = try resolvedRegistrationEnvironment()
            let dataDir = try PathManager.dataFolderURL().path()
            let offlineMonitor = await NymOfflineMonitor()

            let controller = try await NymAccountController(
                dataDir: dataDir,
                userAgent: .appUserAgent,
                networkEnv: env,
                offlineMonitor: offlineMonitor,
                eventListener: accountControllerEventListener
            )
            let result: Result<T, Error>
            do {
                result = .success(try await body(controller))
            } catch {
                result = .failure(error)
            }
            await controller.shutdownAndWait()
            return try result.get()
        }
        accountControllerTask = Task {
            await withTaskCancellationHandler {
                _ = await task.result
            } onCancel: {
                previousTask?.cancel()
                task.cancel()
            }
        }

        return try await withTaskCancellationHandler {
            try await task.value
        } onCancel: {
            task.cancel()
        }
    }

    /// UniFFI can't cancel a Rust call, so this leaves it behind for the controller shutdown to end.
    private func stopWaitingOnCancel(_ call: @escaping @Sendable () async throws -> Void) async throws {
        let (finished, finish) = AsyncStream<Void>.makeStream()
        let task = Task {
            defer { finish.finish() }
            try await call()
        }
        for await _ in finished {}
        try Task.checkCancellation()
        try await task.value
    }

    func prepareRegisteredAccount(environment env: NymEnvironment) async throws {
        try await prepareRegisteredAccount(environment: env, onAccountPhaseChange: nil)
    }

    func prepareRegisteredAccount(
        environment _: NymEnvironment,
        onAccountPhaseChange: (@MainActor (OnboardingAccountPreparationPolicy.AccountStatePhase) -> Void)?
    ) async throws {
        do {
            try await AccountRegistrationSupport.withAccountStoreRetry(
                operation: "prepareRegisteredAccount",
                logger: logger
            ) {
                try await withController { controller in
                    try await self.waitForOnboardingAccountPrepared(
                        controller: controller,
                        timeout: 120,
                        onAccountPhaseChange: onAccountPhaseChange
                    )
                }
            }
            hasPreparedRegisteredAccountThisSession = true
        } catch let error as VpnError {
            throw AccountRegistrationSupport.mapToVPNErrorReason(error)
        }
    }

    func waitForOnboardingAccountPrepared(
        controller: NymAccountController,
        timeout: TimeInterval,
        onAccountPhaseChange: (@MainActor (OnboardingAccountPreparationPolicy.AccountStatePhase) -> Void)? = nil
    ) async throws {
        let pollInterval: Duration = .milliseconds(250)
        let deadline = ContinuousClock.now + .seconds(timeout)
        var consecutiveOfflineSeconds: TimeInterval = 0
        var lastReportedPhase: OnboardingAccountPreparationPolicy.AccountStatePhase?

        while ContinuousClock.now < deadline {
            try Task.checkCancellation()
            let state = await controller.getAccountState()
            let accountPhase = Self.accountPreparationPhase(from: state)
            if accountPhase != lastReportedPhase {
                lastReportedPhase = accountPhase
                onAccountPhaseChange?(accountPhase)
            }
            switch Self.accountPreparationWaitOutcome(for: state) {
            case .prepared:
                return
            case .continueWaiting:
                consecutiveOfflineSeconds = 0
                try await Task.sleep(for: pollInterval)
            case .fail(let details):
                if details == "offline" {
                    consecutiveOfflineSeconds += OnboardingAccountPreparationPolicy.waitPollIntervalSeconds
                    if OnboardingAccountPreparationPolicy.shouldFailOnOffline(
                        consecutiveOfflineSeconds: consecutiveOfflineSeconds
                    ) {
                        throw VpnError.AccountControllerError(details: details)
                    }
                    try await Task.sleep(for: pollInterval)
                } else {
                    throw VpnError.AccountControllerError(details: details)
                }
            }
        }
        throw VpnError.VpnApiTimeout
    }

    static func accountPreparationWaitOutcome(
        for state: AccountControllerState
    ) -> AccountPreparationWaitOutcome {
        OnboardingAccountPreparationPolicy.waitOutcome(
            for: accountPreparationPhase(from: state)
        )
    }

    static func accountPreparationPhase(
        from state: AccountControllerState
    ) -> OnboardingAccountPreparationPolicy.AccountStatePhase {
        switch state {
        case .offline:
            return .offline
        case .loggedOut:
            return .loggedOut
        case .syncing:
            return .syncing
        case .readyToConnect:
            return .readyToConnect
        case .decentralised:
            return .decentralised
        case .pendingSubscription:
            return .pendingSubscription
        case .error(let reason):
            return .error(accountPreparationErrorKind(from: reason))
        }
    }

    static func accountPreparationErrorKind(
        from reason: AccountControllerErrorStateReason
    ) -> OnboardingAccountPreparationPolicy.AccountStatePhase.ErrorKind {
        switch reason {
        case .inactiveSubscription:
            return .inactiveSubscription
        case let .accountStatusNotActive(status):
            return .accountStatusNotActive(status: status)
        case let .storage(context, details):
            return .storage(context: context, details: details)
        case let .apiFailure(context, details):
            return .apiFailure(context: context, details: details)
        case let .`internal`(context, details):
            return .internalError(context: context, details: details)
        case let .bandwidthExceeded(context):
            return .bandwidthExceeded(context: context)
        case .maxDeviceReached:
            return .maxDeviceReached
        case .deviceNotRegistered:
            return .deviceNotRegistered
        }
    }

    @discardableResult
    func prefetchZkNymsOnIOS(timeout: TimeInterval) async -> ZkNymPrefetchResult {
        guard isValidCredentialImported else { return .skipped }
        do {
            let result = try await AccountRegistrationSupport.withAccountStoreRetry(
                operation: "prefetchZkNyms",
                logger: logger
            ) {
                try await withController { controller in
                    try await self.stopWaitingOnCancel {
                        try await controller.waitForAccountReadyToConnect(timeout: timeout)
                        try await controller.waitForTicketbooks(timeout: timeout)
                    }
                    return ZkNymPrefetchResult.fetchedTickets
                }
            }
            logger.info("prefetchZkNyms (iOS) outcome=\(result)")
            return result
        } catch is CancellationError {
            logger.debug("prefetchZkNyms (iOS) cancelled")
            return .skipped
        } catch let error as VpnError where error == .VpnApiTimeout {
            logger.debug("prefetchZkNyms (iOS) timed out")
            return .failed
        } catch {
            if AccountRegistrationSupport.isAccountStoreBusyFailure(error) {
                logger.debug("prefetchZkNyms (iOS) skipped: account store busy")
                return .skippedStoreBusy
            }
            logger.error(
                "prefetchZkNyms (iOS) failed \(Self.sanitizedAccountSummaryErrorLog(error))"
            )
            return .failed
        }
    }

    enum AccountSummaryRefreshTrigger: Sendable {
        case general
        case subscriptionPayment
    }

    private enum AccountBarRefreshError: Error { case summaryNotUpdated }

    func refreshAccountSummaryFromVpnApi() async throws {
        let environment = try resolvedRegistrationEnvironment()
        let summary = try await Task {
            let dataDir = try PathManager.dataFolderURL().path()
            return try await NymVpnAccountStorage(dataDir: dataDir, environment: environment).getAccountSummary()
        }.value
        guard let summary else { throw VPNErrorReason.noAccountStored }
        let now = Int64(Date().timeIntervalSince1970)
        guard AccountSummaryRefreshPolicy.isFreshVpnApiSummary(
            lastSyncedUnixSeconds: summary.lastSyncedUtc,
            nowUnixSeconds: now
        ) else { throw AccountBarRefreshError.summaryNotUpdated }
        applyVpnAccountSummary(summary)
    }

    func refreshAccountSummaryOnIOS(
        untilActive: Bool,
        trigger: AccountSummaryRefreshTrigger = .general
    ) async throws {
        let operationName = trigger == .subscriptionPayment
            ? "handleSubscriptionPayment"
            : "refreshAccountSummary"
        try await AccountRegistrationSupport.withAccountStoreRetry(
            operation: operationName,
            logger: logger
        ) {
            try await withController { controller in
                switch trigger {
                case .subscriptionPayment:
                    try await controller.handleSubscriptionPayment()
                    try await Task.sleep(for: .seconds(2))
                case .general:
                    try await controller.updateAccountState()
                }

                for delay in AccountSummaryRefreshPolicy.pollDelays(untilActive: untilActive) {
                    if delay != .zero {
                        try await Task.sleep(for: delay)
                    }
                    guard let summary = try await controller.getAccountSummary() else {
                        continue
                    }
                    self.applyVpnAccountSummary(summary)
                    if untilActive {
                        if summary.isSubscriptionActive() {
                            return
                        }
                    } else {
                        return
                    }
                }
            }
        }

        if accountSummary == nil {
            setAccountSummaryLastFetchFailed(true)
            logger.debug("refreshAccountSummary (iOS): no summary after polling")
        }
    }

    func refreshAccountSummaryOnIOS(untilActive: Bool) async {
        do {
            try await refreshAccountSummaryOnIOS(
                untilActive: untilActive,
                trigger: .general
            )
        } catch {
            setAccountSummaryLastFetchFailed(true)
            logger.error(
                "refreshAccountSummary (iOS) failed \(Self.sanitizedAccountSummaryErrorLog(error))"
            )
        }
    }

    func applyVpnAccountSummary(_ summary: VpnAccountSummary) {
        setAccountSummaryLastFetchFailed(false)
        let innerSub = summary.subscription?.subscription
        accountSummary = AccountSummary(
            validUntilTimeInterval: innerSub?.validUntilUtc,
            trafficUsedGb: summary.trafficUsedGb,
            trafficLimitGb: summary.trafficLimitGb,
            trafficResetTimeInterval: summary.trafficResetTime,
            accountAddress: summary.accountAddr,
            cannonicalAccountAddress: summary.canonicalAccountAddr,
            accountAuthMethod: summary.authMethods.map { AccountAuthMethod(vpnAccountMethod: $0) },
            isLinked: summary.isLinked(),
            isActive: summary.isSubscriptionActive(),
            isAutoRenewEnabled: innerSub?.isRecurring ?? false,
            subscription: summary.subscription.map { Subscription(from: $0) },
            dataUnavailable: summary.fairUsageDataUnavailable
        )
    }
}
#endif
