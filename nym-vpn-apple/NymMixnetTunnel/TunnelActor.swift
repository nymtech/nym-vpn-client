import Logging
import NetworkExtension
import ErrorReason
import NymVPNLib
import NotificationMessages
import NymLogger
import Tunnels

actor TunnelActor {
    private let eventContinuation: AsyncStream<TunnelEvent>.Continuation

    private let logger = Logger(label: "TunnelActor")

    private weak var tunnelProvider: NEPacketTunnelProvider?

    private var vpnService: NymVpnService?
    private var commandSender: NymVpnServiceCommandSender?

    /// Flag used to determine if `reasserting` property of tunnel provider can be used.
    /// Note that we shouldn't reassert unless we returned from `startTunnel()`
    var canReassert = false

    @Published private(set) var tunnelState: TunnelState?

    private(set) var connectingAddress: ConnectingAddress?

    var statusSnapshot: (state: TunnelState, connectingAddress: ConnectingAddress?)? {
        tunnelState.map { ($0, connectingAddress) }
    }

    /// Suspends `startTunnel` while the gateway-independence pre-flight waits
    /// for the user to accept relaxed criteria (resumed by the
    /// `setGatewayIndependence(false)` app message).
    private var relaxConsentContinuation: CheckedContinuation<Void, Error>?

    init() {
        let (eventStream, eventContinuation) = AsyncStream<TunnelEvent>.makeStream()
        self.eventContinuation = eventContinuation

        Task.detached { [weak self, eventStream] in
            for await event in eventStream {
                switch event {
                case let .newState(tunnelState):
                    await self?.setCurrentState(tunnelState)
                case let .connectingAddress(address):
                    await self?.setConnectingAddress(address)
                default:
                    break
                }
            }
        }
    }

    deinit {
        eventContinuation.finish()
    }

    nonisolated func onEvent(_ event: TunnelEvent) {
        eventContinuation.yield(event)
    }

    func setTunnelProvider(_ tunnelProvider: NEPacketTunnelProvider?) {
        self.tunnelProvider = tunnelProvider
    }

    func setVpnService(_ vpnService: NymVpnService) {
        self.vpnService = vpnService
        commandSender = vpnService.getCommandSender()
    }

    /// Runs `body` with the current command sender. Returns `nil` if the VPN service isn't set up.
    func withCommandSender<T: Sendable>(
        _ body: @Sendable (NymVpnServiceCommandSender) async throws -> T
    ) async rethrows -> T? {
        if let commandSender {
            try await body(commandSender)
        } else {
            nil
        }
    }

    func shutdownVpnService() async {
        await vpnService?.shutdownAndWait()
        vpnService = nil
        commandSender = nil
    }

    private func setConnectingAddress(_ address: ConnectingAddress?) {
        connectingAddress = address
    }

    private func setCurrentState(_ state: TunnelState) async {
        if case .connecting = state {} else { connectingAddress = nil }

        switch state {
        case .connecting:
            if canReassert {
                tunnelProvider?.reasserting = true
            }
        case .connected:
            if canReassert {
                tunnelProvider?.reasserting = false
            }
            canReassert = true
        case let .error(errorStateReason):
            if canReassert, errorStateReason != .needsRelaxedIndependenceCriteria {
                tunnelProvider?.cancelTunnelWithError(PacketTunnelProviderError.errorState)
            }
            tunnelState = .error(errorStateReason)
            return
        case .disconnecting(.error):
            await NotificationMessages.scheduleDisconnectNotification()
        default:
            break
        }

        tunnelState = state
    }

    // MARK: - Gateway-independence pre-flight

    func reportNeedsRelaxedIndependence() {
        tunnelState = .error(.needsRelaxedIndependenceCriteria)
    }

    func awaitRelaxConsent() async throws {
        try await withCheckedThrowingContinuation { continuation in
            relaxConsentContinuation = continuation
        }
    }

    /// Resumes a pending `awaitRelaxConsent()`. Returns `true` if a pre-flight
    /// wait was released (suspend path), `false` when none was pending (error
    /// path: library already errored, so the caller must reconnect explicitly).
    @discardableResult
    func resumeRelaxConsent() -> Bool {
        guard let continuation = relaxConsentContinuation else { return false }
        continuation.resume()
        relaxConsentContinuation = nil
        return true
    }

    /// Aborts a pending `awaitRelaxConsent()` on tunnel teardown by throwing,
    /// so the suspended `startTunnel` unwinds instead of falling through to
    /// `connectTunnel`. No-op if nothing is waiting.
    func cancelRelaxConsent() {
        relaxConsentContinuation?.resume(throwing: CancellationError())
        relaxConsentContinuation = nil
    }

    /// The app reads the error from `tunnelState`, so leave the error state.
    func clearError() {
        if case .error = tunnelState {
            tunnelState = nil
        }
    }

    /// Wait until the tunnel state shifted into either connected, disconnected or error state.
    func waitUntilStarted() async throws {
        var stateStream = $tunnelState.values.makeAsyncIterator()

        while case let .some(newState) = await stateStream.next() {
            switch newState {
            case .connected, .disconnected:
                return
            case .error, .disconnecting, .none, .connecting:
                break
            case let .some(.offline(reconnect: reconnect)):
                if reconnect {
                    break
                } else {
                    throw ErrorReason(.offline).nsError
                }
            }
        }
    }
}
