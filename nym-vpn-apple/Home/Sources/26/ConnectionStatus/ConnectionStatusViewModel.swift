import Combine
import Foundation
import ConnectionManager
import ConnectionTypes
import ErrorReason
import NetworkMonitor
import NymVPNLib
import Theme
import TunnelStatus
import UIComponents
#if os(iOS)
import ErrorHandler
import UIKit
#endif

@Observable
@MainActor public final class ConnectionStatusViewModel {
    public let connectionManager: ConnectionManager
    private let networkMonitor: NetworkMonitor

    var hasFailure = false
    var isOnline = true
    var lastConnectingStep: EstablishConnectionState?
    var lastDisplayedStep: ArcProgressState.Step?
    var lastErrorMessage: String?
    var mode: ArcProgressMode = .fast
    var status: TunnelStatus = .unknown
    var connectedDate: Date?
    var connectingRoute: ApiRoute?
    var routeLanded = false
    var landedOnConnected = false
    var showsIndependenceWarning = false
    /// The exit gateway's public address.
    var exitIp: String?

    @ObservationIgnored private var lastErrorSignature: ErrorSignature?
    @ObservationIgnored private var didFireForCurrentError = false
    @ObservationIgnored private var lastRawRoute: ApiRoute?
    @ObservationIgnored private var resumeFromIndependenceConsent = false

    /// Invoked when the tunnel reports `.error`. Parent (AppFeatureViewModel)
    /// uses this to surface a snackbar.
    @ObservationIgnored public var onConnectionFailed: ((String?) -> Void)?
    /// Invoked when a fresh connect attempt begins after the tunnel was idle.
    /// Parent uses this to clear stale failure snackbars.
    @ObservationIgnored public var onConnectionStarted: (() -> Void)?

    @ObservationIgnored private var cancellables = Set<AnyCancellable>()
    @ObservationIgnored private var queueTask: Task<Void, Never>?
    @ObservationIgnored private var landedTask: Task<Void, Never>?
    @ObservationIgnored private var failoverShown = false

    public init(
        connectionManager: ConnectionManager,
        networkMonitor: NetworkMonitor = .shared
    ) {
        self.connectionManager = connectionManager
        self.networkMonitor = networkMonitor
        self.isOnline = networkMonitor.isNetworkReachable
        seedFromCurrentValues()
        observe()
    }

    deinit {
        queueTask?.cancel()
        landedTask?.cancel()
    }

    /// The single mapping from tunnel status, network, connecting step and errors to what the marker shows.
    var arcProgressState: ArcProgressState {
        // the network reading only applies with no session; a live tunnel keeps its own state
        if !isOnline && (status == .disconnected || status == .unknown) {
            return .offline
        }
        switch status {
        case .connected:
            return .connected
        case .offline(reconnect: false):
            return .offline
        case .offline(reconnect: true):
            // the kill switch is always on in the Apple apps, so a session waiting for the network holds traffic
            return .blocked
        case .error:
            if GatewayIndependenceArcPolicy.shouldUseAwaitingGatewayConsentArc(
                status: status,
                lastError: connectionManager.lastError
            ) {
                return .awaitingGatewayConsent(Self.resumedDisplayedStep(current: lastDisplayedStep))
            }
            if GatewayIndependenceArcPolicy.shouldUseFailedArc(
                status: status,
                lastError: connectionManager.lastError
            ) {
                return .failed
            }
            return .step(lastDisplayedStep ?? .choosingBestServers)
        case .connecting:
            return .step(lastDisplayedStep ?? .initializingNym)
        case .disconnecting(.reconnect):
            return .reconnecting(lastDisplayedStep ?? .initializingNym)
        case .disconnecting(.nothing), .disconnecting(.offline), .disconnecting(.error):
            return .canceling(lastDisplayedStep)
        case .disconnected, .unknown:
            return hasFailure ? .failed : .disconnected
        }
    }

    var connectingRouteKey: String? {
        if status.isConnected {
            return landedOnConnected ? "connectingRoute.landed" : nil
        }
        guard status.isConnecting else { return nil }
        if let connectingRoute {
            return connectingRoute.localizedStringKey
        }
        return routeLanded ? "connectingRoute.landed" : nil
    }

    private var isApiBoundStep: Bool {
        switch lastConnectingStep {
        case .connectingTunnel:
            return false
        case .registeringWithGateways:
            return mode == .anonymous
        default:
            return true
        }
    }

    func apply(route: ApiRoute?) {
        // the extension repeats the latest route on every status update; only a change is an event
        guard route != lastRawRoute else { return }
        lastRawRoute = route
        // only API-bound steps show a route: the final tunnel step never uses the API, and
        // dVPN registration talks to the gateway only (Mixnet registration waits on the nym-api)
        if status.isConnecting, route != nil, !isApiBoundStep {
            return
        }
        if status.isConnecting, let route, let shown = connectingRoute, route.rank < shown.rank {
            return
        }
        if status.isConnecting, route == .front || route == .relay {
            failoverShown = true
        }
        if route == nil, connectingRoute != nil, status.isConnecting {
            routeLanded = true
        }
        connectingRoute = route
    }

    /// The daemon clears the route after Connected when both land together, so a
    /// failover route seen while Connecting counts as landed on the Connected edge.
    func apply(status newStatus: TunnelStatus) {
        if status.isConnecting, newStatus.isConnected {
            landedOnConnected = failoverShown
            if landedOnConnected {
                landedTask = Task { [weak self] in
                    try? await Task.sleep(for: .seconds(3))
                    guard !Task.isCancelled else { return }
                    self?.landedOnConnected = false
                }
            }
        } else if !newStatus.isConnected {
            landedTask?.cancel()
            landedOnConnected = false
        }
        if !newStatus.isConnecting {
            failoverShown = false
        }
        applyStatus(newStatus)
        apply(route: newStatus.apiRoute)
    }

    public func setMode(_ mode: ArcProgressMode) {
        self.mode = mode
    }

    public var isConnectingLike: Bool { status.isConnectingLike }

    /// Shown only while connected.
    var connectedExitIp: String? {
        status.isConnected ? exitIp : nil
    }
}

private extension ConnectionStatusViewModel {
    func seedFromCurrentValues() {
        status = connectionManager.currentTunnelStatus
        lastConnectingStep = connectionManager.tunnelConnectingState
        connectedDate = connectionManager.connectedDate
        exitIp = connectionManager.connectionInfoData?.exitIp
        mode = resolvedArcMode(
            liveTunnelType: connectionManager.connectionInfoData?.tunnelType,
            connectionType: connectionManager.connectionType
        )
        apply(route: status.apiRoute)
        let error = connectionManager.lastError
        hasFailure = GatewayIndependenceArcPolicy.shouldRecordConnectionFailure(error)
        lastErrorMessage = error.map { Self.userFacingMessage(from: $0) }

        if status.isConnectingLike {
            lastDisplayedStep = arcStep(from: lastConnectingStep)
        } else if case .connected = status {
            lastDisplayedStep = .establishingConnection
        }
    }

    func observe() {
        connectionManager.$currentTunnelStatus
            .receive(on: DispatchQueue.main)
            .sink { [weak self] in self?.apply(status: $0) }
            .store(in: &cancellables)

        connectionManager.$tunnelConnectingState
            .receive(on: DispatchQueue.main)
            .sink { [weak self] in self?.apply(connectingStep: $0) }
            .store(in: &cancellables)

        connectionManager.$lastError
            .receive(on: DispatchQueue.main)
            .sink { [weak self] in self?.apply(error: $0) }
            .store(in: &cancellables)

        connectionManager.$connectedDate
            .receive(on: DispatchQueue.main)
            .sink { [weak self] in self?.connectedDate = $0 }
            .store(in: &cancellables)

        connectionManager.$connectionType
            .receive(on: DispatchQueue.main)
            .sink { [weak self] connectionType in
                guard let self else { return }
                self.mode = resolvedArcMode(
                    liveTunnelType: self.connectionManager.connectionInfoData?.tunnelType,
                    connectionType: connectionType
                )
            }
            .store(in: &cancellables)

        connectionManager.$connectionInfoData
            .receive(on: DispatchQueue.main)
            .sink { [weak self] info in
                guard let self else { return }
                self.exitIp = info?.exitIp
                self.mode = resolvedArcMode(
                    liveTunnelType: info?.tunnelType,
                    connectionType: self.connectionManager.connectionType
                )
            }
            .store(in: &cancellables)

        networkMonitor.$isNetworkReachable
            .removeDuplicates()
            .receive(on: DispatchQueue.main)
            .sink { [weak self] isNetworkReachable in
                self?.isOnline = isNetworkReachable
            }
            .store(in: &cancellables)
    }

    func applyStatus(_ newStatus: TunnelStatus) {
        let wasConnecting = status.isConnectingLike
        let statusChanged = accessibilityAnnouncementKey(for: status) != accessibilityAnnouncementKey(for: newStatus)

        if !newStatus.isConnecting || !status.isConnecting {
            connectingRoute = nil
            lastRawRoute = nil
        }
        status = newStatus
        if !newStatus.isConnecting {
            routeLanded = false
        }

        if statusChanged {
            announceStatusChange(newStatus)
        }

        switch newStatus {
        case .connected:
            hasFailure = false
            lastDisplayedStep = .establishingConnection
            showsIndependenceWarning = false
            resumeFromIndependenceConsent = false
            lastErrorSignature = nil
            didFireForCurrentError = false
            cancelQueue()

        case .error:
            cancelQueue()
            if GatewayIndependenceArcPolicy.isIndependenceConsentError(connectionManager.lastError) {
                // Keep `lastDisplayedStep` (the reached ring) so the consent
                // arc holds it and the resume rolls forward — don't unload.
                resumeFromIndependenceConsent = true
            }
            fireConnectionFailedIfReady()

        case .disconnecting(.nothing), .disconnecting(.offline), .disconnecting(.error):
            hasFailure = false
            cancelQueue()

        case .disconnected, .offline(reconnect: false), .unknown:
            hasFailure = false
            lastErrorSignature = nil
            didFireForCurrentError = false
            lastDisplayedStep = nil
            lastConnectingStep = nil
            resumeFromIndependenceConsent = false
            showsIndependenceWarning = false
            cancelQueue()

        case .connecting, .offline(reconnect: true), .disconnecting(.reconnect):
            hasFailure = false
            if !wasConnecting {
                if resumeFromIndependenceConsent {
                    lastDisplayedStep = Self.resumedDisplayedStep(current: lastDisplayedStep)
                } else {
                    lastDisplayedStep = nil
                    showsIndependenceWarning = false
                }
                resumeFromIndependenceConsent = false
                onConnectionStarted?()
            }
            scheduleQueueIfNeeded()

        @unknown default:
            break
        }
    }

    func apply(connectingStep step: EstablishConnectionState?) {
        lastConnectingStep = step
        scheduleQueueIfNeeded()
    }

    func apply(error: Error?) {
        guard let error else {
            hasFailure = false
            lastErrorMessage = nil
            lastErrorSignature = nil
            didFireForCurrentError = false
            return
        }
        let signature = ErrorSignature(error: error)
        if signature == lastErrorSignature {
            return
        }
        lastErrorSignature = signature
        didFireForCurrentError = false
        hasFailure = GatewayIndependenceArcPolicy.shouldRecordConnectionFailure(error)
        lastErrorMessage = Self.userFacingMessage(from: error)
        if GatewayIndependenceArcPolicy.isIndependenceConsentError(error) {
            // Keep the reached ring so the consent arc holds it (no unload).
            resumeFromIndependenceConsent = true
        }
        fireConnectionFailedIfReady()
    }

    func fireConnectionFailedIfReady() {
        guard status.isError, !didFireForCurrentError, let lastErrorMessage else {
            return
        }
        didFireForCurrentError = true
        onConnectionFailed?(lastErrorMessage)
    }

    func scheduleQueueIfNeeded() {
        guard status.isConnectingLike else { return }
        let target = arcStep(from: lastConnectingStep)
        guard ordinal(of: lastDisplayedStep) < ordinal(of: target) else { return }
        guard queueTask == nil else { return }
        startQueueTick()
    }

    func startQueueTick() {
        let duration = mode.sweepDuration
        queueTask = Task { [weak self] in
            try? await Task.sleep(for: duration)
            guard !Task.isCancelled else { return }
            self?.advanceDisplayedStep()
        }
    }

    func advanceDisplayedStep() {
        queueTask = nil
        guard status.isConnectingLike else { return }
        let target = arcStep(from: lastConnectingStep)
        let nextOrdinal = ordinal(of: lastDisplayedStep) + 1
        let allCases = ArcProgressState.Step.allCases
        guard nextOrdinal < allCases.count, nextOrdinal <= ordinal(of: target)
        else {
            return
        }
        lastDisplayedStep = allCases[nextOrdinal]
        if ordinal(of: lastDisplayedStep) < ordinal(of: target) {
            startQueueTick()
        }
    }

    func cancelQueue() {
        queueTask?.cancel()
        queueTask = nil
    }

    func announceStatusChange(_ newStatus: TunnelStatus) {
#if os(iOS)
        guard UIAccessibility.isVoiceOverRunning,
              let key = accessibilityAnnouncementKey(for: newStatus) else { return }
        UIAccessibility.post(notification: .announcement, argument: key.localizedString)
#endif
    }

    func accessibilityAnnouncementKey(for status: TunnelStatus) -> String? {
        switch status {
        case .connected:
            return "accessibility.tunnelStatus.connected"
        case .connecting:
            return "accessibility.tunnelStatus.connecting"
        case .disconnecting(.reconnect):
            return "accessibility.tunnelStatus.reconnecting"
        case .disconnecting(.nothing), .disconnecting(.offline), .disconnecting(.error):
            return "accessibility.tunnelStatus.disconnecting"
        case .disconnected:
            return "accessibility.tunnelStatus.disconnected"
        case .offline:
            return "accessibility.tunnelStatus.offline"
        case .error:
            return "accessibility.tunnelStatus.error"
        case .unknown:
            return nil
        @unknown default:
            return nil
        }
    }
}

extension ConnectionStatusViewModel {
    /// Surfaces the localized human-readable message for any error coming from
    /// `connectionManager.lastError`. Handles both already-typed reasons and
    /// raw NSErrors (which race through `tunnel.$lastError` before
    /// TunnelsManager performs the typed conversion). Mirrors the domain
    /// dispatch in `TunnelsManager.updateLastTunnelErrorIfNeeded`.
    public static func userFacingMessage(from error: Error) -> String {
        if let reason = error as? ErrorReason {
            return reason.errorDescription ?? error.localizedDescription
        }
#if os(iOS)
        if let reason = error as? VPNErrorReason {
            return reason.errorDescription ?? error.localizedDescription
        }
#endif
        let nsError = error as NSError
        switch nsError.domain {
        case ErrorReason.domain:
            if let reason = ErrorReason(nsError: nsError) {
                return reason.errorDescription ?? error.localizedDescription
            }
#if os(iOS)
        case VPNErrorReason.domain:
            if let reason = VPNErrorReason(nsError: nsError) {
                return reason.errorDescription ?? error.localizedDescription
            }
#endif
        default:
            break
        }
        return error.localizedDescription
    }

    public static func isNeedsRelaxedIndependenceCriteria(_ error: Error?) -> Bool {
        GatewayIndependenceArcPolicy.isIndependenceConsentError(error)
    }

    /// Displayed step when a connect resumes after gateway-independence
    /// consent. Keeps whatever ring the connect had already reached so the arc
    /// only rolls forward (macOS reaches the middle ring before the error);
    /// falls back to the outer ring when nothing was reached yet (iOS
    /// pre-flight errors before any step).
    static func resumedDisplayedStep(
        current: ArcProgressState.Step?
    ) -> ArcProgressState.Step {
        current ?? .authenticatingAccount
    }
}

enum ConnectionErrorCopy {
    /// Snackbar body for connection failures: `<reason>` paragraph, then the
    /// killswitch hint, then the disconnect instruction on its own line. The
    /// reason is parsed via `ConnectionStatusViewModel.userFacingMessage`.
    static func message(reason: String?) -> String {
        let hint = "connectionError.killswitchHint".localizedString
        let instruction = "connectionError.disconnectInstruction".localizedString
        let tail = hint + "\n\n" + instruction
        guard let reason, !reason.isEmpty else { return tail }
        return reason + "\n\n" + tail
    }
}

private struct ErrorSignature: Equatable {
    let domain: String
    let code: Int

    init(error: Error) {
        let nsError = error as NSError
        self.domain = nsError.domain
        self.code = nsError.code
    }
}

private func ordinal(of step: ArcProgressState.Step?) -> Int {
    guard let step,
          let index = ArcProgressState.Step.allCases.firstIndex(of: step)
    else {
        return -1
    }
    return index
}

private extension ApiRoute {
    var rank: Int {
        switch self {
        case .direct:
            return 0
        case .front:
            return 1
        case .relay:
            return 2
        }
    }
}

private extension TunnelStatus {
    /// `true` for any status the arc treats as "in progress".
    var isConnectingLike: Bool {
        switch self {
        case .connecting, .offline(reconnect: true), .disconnecting(.reconnect):
            return true
        default:
            return false
        }
    }
}

private func resolvedArcMode(
    liveTunnelType: ConnectionTunnelType?,
    connectionType: ConnectionType
) -> ArcProgressMode {
    if let liveTunnelType {
        switch liveTunnelType {
        case .wireguard:
            return .fast
        case .mixnet:
            return .anonymous
        }
    }
    switch connectionType {
    case .wireguard:
        return .fast
    case .mixnet5hop:
        return .anonymous
    }
}

/// Maps daemon-reported `EstablishConnectionState` to the visual step shown by
/// `ArcProgressView`. Falls back to `.initializingNym` when the daemon hasn't
/// reported a step yet (cold connect).
private func arcStep(from step: EstablishConnectionState?) -> ArcProgressState.Step {
    switch step {
    case .resolvingApiAddresses:
        return .initializingNym
    case .awaitingAccountReadiness:
        return .authenticatingAccount
    case .awaitingCredentialsAvailability:
        return .downloadingZkNyms
    case .refreshingGateways:
        return .updatingServerList
    case .selectingGateways:
        return .choosingBestServers
    case .registeringWithGateways:
        return .registeringWithServers
    case .connectingTunnel:
        return .establishingConnection
    case .none:
        return .initializingNym
    }
}
