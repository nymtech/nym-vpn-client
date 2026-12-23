import Foundation
import Logging
#if os(iOS)
import UIKit
import ErrorHandler
#elseif os(macOS)
import Combine
import GRPCManager
#endif
import NymVPNLib

@MainActor
public final class PairingManager: ObservableObject {
    public static let shared = PairingManager(credentialsManager: .shared)

    static let codeLifetime: Duration = .seconds(5 * 60)

    @Published public private(set) var state: PairingState = .idle

    private let credentialsManager: CredentialsManager
    private let logger = Logger(label: "PairingManager")
    private var session: PairingSession?
    private var queue: Task<Void, Never>?
    private var eventsTask: Task<Void, Never>?
#if os(iOS)
    private var backgroundObserver: NSObjectProtocol?
#elseif os(macOS)
    private var daemonObserver: AnyCancellable?
    private var daemonDisconnects = 0
#endif

    init(credentialsManager: CredentialsManager) {
        self.credentialsManager = credentialsManager
#if os(iOS)
        // The core doesn't replay pairing events, so they're collected for the app's lifetime.
        eventsTask = Task { [weak self, events = credentialsManager.accountControllerEvents] in
            for await event in events {
                guard case let .pairing(pairingEvent) = event else { continue }
                await self?.serialized { await $0.onEvent(pairingEvent) }
            }
        }
        // A suspended app can't hold the account store, so the session ends.
        backgroundObserver = NotificationCenter.default.addObserver(
            forName: UIApplication.didEnterBackgroundNotification,
            object: nil,
            queue: .main
        ) { [weak self] _ in
            Task { @MainActor in await self?.endActiveSession() }
        }
#elseif os(macOS)
        eventsTask = Task { [weak self, events = GRPCManager.shared.subscribeForPairingEvents()] in
            for await event in events {
                await self?.serialized { await $0.onEvent(event) }
            }
        }
        // Counts disconnects and ends the session a restarted daemon lost, not a newer one.
        daemonObserver = GRPCManager.shared.$isServing
            .removeDuplicates()
            .filter { !$0 }
            .sink { [weak self] _ in
                MainActor.assumeIsolated {
                    guard let self else { return }
                    self.daemonDisconnects += 1
                    guard let sessionId = self.state.activeSessionId else { return }
                    Task { await self.endActiveSession(sessionId) }
                }
            }
#endif
    }

    /// On iOS, callers verify device auth first; on macOS the daemon asks.
    public func startShowingCode() async {
        await serialized { manager in
            await manager.cancelActiveSession()
            manager.state = .startingCode
            do {
#if os(macOS)
                let disconnects = manager.daemonDisconnects
#endif
                let qr = try await manager.beginSession().startPairing()
#if os(macOS)
                // The daemon restarted meanwhile, so the code can't pair.
                guard disconnects == manager.daemonDisconnects else {
                    await manager.fail(with: .sessionEnded)
                    return
                }
#endif
                manager.state = .showingCode(
                    url: qr.url,
                    sessionId: qr.sessionId,
                    expiresAt: .now + Self.codeLifetime
                )
            } catch {
                await manager.fail(with: PairingError(error))
            }
        }
    }

    public func confirmCode() async {
        await serialized { manager in
            guard case let .confirmCode(_, sessionId) = manager.state, let session = manager.session else { return }
            manager.state = .sharingAccount
            do {
                try await session.verifiedPin(sessionId: sessionId)
                manager.logger.info("Account shared, session \(sessionId)")
                manager.state = .accountShared
                await manager.closeSession()
            } catch {
                await manager.fail(with: PairingError(error))
            }
        }
    }

#if os(iOS)
    /// Not cancellable, since the core keeps the session.
    public func onScannedKey(_ publicKey: String) async -> Result<Void, PairingError> {
        let result = await serialized { manager -> Result<UInt32, PairingError> in
            await manager.cancelActiveSession()
            do {
                let confirmation = try await manager.beginSession().scannedKey(publicKey)
                manager.state = .waitingForCode(sessionId: confirmation.sessionId)
                return .success(confirmation.sessionId)
            } catch {
                manager.state = .idle
                await manager.closeSession()
                return .failure(PairingError(error))
            }
        }
        switch result {
        case let .success(sessionId):
            guard Task.isCancelled else { return .success(()) }
            await serialized { manager in
                guard manager.state.activeSessionId == sessionId else { return }
                await manager.cancelActiveSession()
                manager.state = .idle
            }
            return .failure(.sessionEnded)
        case let .failure(error):
            return .failure(error)
        }
    }
#endif

    public func cancel() async {
        await serialized { manager in
            await manager.cancelActiveSession()
            manager.state = .idle
        }
    }
}

private extension PairingManager {
    /// One at a time, outside the caller's task.
    func serialized<T: Sendable>(_ operation: @escaping @MainActor (PairingManager) async -> T) async -> T {
        let previous = queue
        let task = Task { @MainActor [unowned self] in
            await previous?.value
            return await operation(self)
        }
        queue = Task { _ = await task.value }
        return await task.value
    }

    func beginSession() async throws -> PairingSession {
        let session = try await credentialsManager.beginPairingSession()
        self.session = session
        return session
    }

    func closeSession() async {
        await session?.close()
        session = nil
    }

    func cancelActiveSession() async {
        if state.activeSessionId != nil {
            state = .idle
            do {
                try await session?.cancel()
            } catch {
                logger.warning("Cancel failed: \(PairingError(error))")
            }
        }
        await closeSession()
    }

    func fail(with error: PairingError) async {
        state = .failed(error)
        await closeSession()
    }

    func endActiveSession(_ sessionId: UInt32? = nil) async {
        await serialized { manager in
            guard let active = manager.state.activeSessionId, sessionId == nil || sessionId == active else { return }
            await manager.cancelActiveSession()
            manager.state = .failed(.sessionEnded)
        }
    }

    func onEvent(_ event: PairingEvent) async {
        // Ignores ended sessions, including the event that follows our own cancel.
        guard state.activeSessionId == event.sessionId else { return }
        logger.info("Pairing event in \(state)")
        switch event.result {
        case let .pinCode(pin):
            switch state {
            case let .showingCode(_, sessionId, _):
                state = .confirmCode(pin: pin, sessionId: sessionId)
            case let .waitingForCode(sessionId):
                state = .waitingForApproval(pin: pin, sessionId: sessionId)
            default:
                return
            }
        case .storedMnemonic:
            // The PIN is skipped if the other device approves before this one polls.
            switch state {
            case .waitingForCode, .waitingForApproval:
                // Login processing registers this device.
                await closeSession()
                state = .signedIn
            default:
                return
            }
        case .timedOut:
            await closeSession()
            state = .expired
        case .cancelled:
            await fail(with: .sessionEnded)
        case .error:
            await fail(with: .unknown)
        }
    }
}

extension PairingError {
#if os(iOS)
    init(_ error: Error) {
        if let reason = error as? VPNErrorReason {
            if case .accountStoreBusy = reason {
                self = .vpnConnected
            } else {
                self = .unknown
            }
            return
        }
        guard let vpnError = error as? VpnError else {
            self = .unknown
            return
        }
        switch vpnError {
        case .InvalidPublicKey:
            self = .invalidCode
        case .ExistingAccount:
            self = .alreadySignedIn
        case .NoAccountStored:
            self = .notSignedIn
        case .PairingNotStarted, .PairingSessionIdMismatch, .NoPairingSharedSecret:
            self = .sessionEnded
        case .NetworkConnectionError:
            self = .offline
        case .VpnApi, .VpnApiTimeout, .UnexpectedVpnApiResponse:
            self = .server
        default:
            self = .unknown
        }
    }
#elseif os(macOS)
    init(_ error: Error) {
        switch (error as? RpcError)?.accountError() {
        case .NoAccountStored:
            self = .notSignedIn
        case .PairingNotStarted, .PairingSessionIdMismatch, .NoPairingSharedSecret:
            self = .sessionEnded
        case .Offline:
            self = .offline
        case .VpnApi, .UnexpectedVpnApiResponse:
            self = .server
        default:
            self = .unknown
        }
    }
#endif
}
