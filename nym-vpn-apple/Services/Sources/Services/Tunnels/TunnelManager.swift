#if os(iOS)
import Combine
import TunnelMixnet
import NetworkExtension
import Logging
import Constants
import ErrorReason
import ErrorHandler
import TunnelStatus
import NymVPNLib

public struct TunnelConnectOptions {
    public var config: MixnetConfig
    public var isAlwaysOnEnabled: Bool

    public init(config: MixnetConfig, isAlwaysOnEnabled: Bool) {
        self.config = config
        self.isAlwaysOnEnabled = isAlwaysOnEnabled
    }
}

enum TunnelManagerEvent {
    /// NEVPNStatus update
    case vpnStatus(NEVPNStatus)

    /// Tunnel status update from network extension
    case tunnelStatus(TunnelStatus)

    /// Request to connect the tunnel
    case connectTunnel(TunnelConnectOptions)

    /// Request to disconnect the tunnel
    case disconnectTunnel
}

enum TunnelManagerState {
    /// Tunnel is connecting
    case connecting

    /// Tunnel is connected
    case connected

    /// Tunnel is disconnecting
    /// Tunnel will reconnect automatically on disconnect when `reconnectOptions` is set
    case disconnecting(reconnectOptions: TunnelConnectOptions?)

    /// Tunnel is disconnected
    case disconnected

    var isConnected: Bool {
        if case .connected = self {
            return true
        } else {
            return false
        }
    }
}

extension TunnelManagerState: CustomDebugStringConvertible {
    var debugDescription: String {
        switch self {
        case .connecting:
            return "connecting"
        case .connected:
            return "connected"
        case let .disconnecting(reconnectOptions):
            return "disconnecting(reconnect: \(reconnectOptions != nil))"
        case .disconnected:
            return "disconnected"
        }
    }
}

@MainActor public final class TunnelManager: ObservableObject {
    public static let shared = TunnelManager()

    @Published public var isLoaded: Result<Void, Error>?
    @Published public var tunnelStatus: TunnelStatus = .unknown

    /// Contains error received when starting the VPN tunnel from within the app.
    /// It's reset on successful start.
    @Published public var startError: Error?

    /// Contains error received when stopping the VPN tunnel from within the app.
    /// It's reset on successful start or stop.
    @Published public var stopError: Error?

    /// RPC to the network extension, always routed through the current `activeTunnel`.
    public var rpc: TunnelProviderRpc {
        TunnelProviderRpc(sender: self)
    }

    private var state = TunnelManagerState.disconnected {
        didSet {
            logger.info("State updated to \(state)")
        }
    }
    private var activeTunnel: Tunnel? {
        didSet {
            logger.info("Tunnel is updated")

            // Avoid re-subscription to prevent current tunnel state replay
            if activeTunnel !== oldValue {
                observeActiveTunnelStatus()
            }
        }
    }

    private let eventSender: AsyncStream<TunnelManagerEvent>.Continuation
    private var statusTask: Task<Void, Error>?
    private var tunnelStateRefresh: Task<Void, Error>?
    private var tunnelStatusSink: AnyCancellable?

    private static let coldStartPollingDelay: Duration = .seconds(3)
    private static let pollingInterval: Duration = .seconds(3)

    var logger = Logger(label: "TunnelsManager")

    init() {
        let (eventQueue, eventSender) = AsyncStream.makeStream(of: TunnelManagerEvent.self)
        self.eventSender = eventSender

        Task { [weak self] in
            await self?.loadTunnels()

            for await event in eventQueue {
                await self?.handleEvent(event)
            }
        }
    }

    deinit {
        eventSender.finish()
    }

    public func connect(options: TunnelConnectOptions) {
        eventSender.yield(.connectTunnel(options))
    }

    public func disconnect() {
        eventSender.yield(.disconnectTunnel)
    }

    public func removeAllTunnels() async {
        do {
            let tunnelProviderManagers = try await NETunnelProviderManager.loadAllFromPreferences()

            for tunnelProviderManager in tunnelProviderManagers {
                do {
                    try await tunnelProviderManager.removeFromPreferences()

                    logger.info("VPN profile removed successfully.")
                } catch {
                    logger.error("Failed to remove VPN profile: \(error.localizedDescription)")
                }
            }
        } catch {
            logger.error("Failed to reset VPN profile: \(error.localizedDescription)")
        }

        await loadTunnels()
    }

    private func handleConnect(options: TunnelConnectOptions) async {
        switch state {
        case .connecting, .connected:
            // Do nothing if already connecting or connected
            break

        case .disconnecting:
            state = .disconnecting(reconnectOptions: options)

            if case .disconnecting = tunnelStatus {
                tunnelStatus = .disconnecting(.reconnect)
            }

        case .disconnected:
            // Reset stop error on connect
            stopError = nil

            do {
                let tunnel = try await setupTunnel(options: options)
                try await tunnel.connect()
                startError = nil
                state = .connecting
            } catch {
                logger.error("Failed to connect tunnel: \(error)")
                startError = error
                tunnelStatus = .disconnected
            }
        }
    }

    private func handleDisconnect() async {
        // On-demand rules would restart the tunnel, so turn them off before stopping it.
        do {
            try await disableAlwaysOn()
            stopError = nil
        } catch {
            logger.error("Failed to disable always on: \(error)")
            stopError = error
            return
        }

        switch state {
        case .connecting, .connected:
            stopPollingStatus()
            state = .disconnecting(reconnectOptions: nil)
            activeTunnel?.disconnect()

        case .disconnecting:
            state = .disconnecting(reconnectOptions: nil)

            if case .disconnecting = tunnelStatus {
                tunnelStatus = .disconnecting(.nothing)
            }

        case .disconnected:
            break
        }
    }

    private func disableAlwaysOn() async throws {
        guard let activeTunnel else { return }

        if activeTunnel.onDemandEnabled {
            activeTunnel.setAlwaysOn(false)
            do {
                try await activeTunnel.saveToPreferences()
            } catch {
                activeTunnel.setAlwaysOn(true)
                throw error
            }
        }
    }

    private func setupTunnel(options: TunnelConnectOptions) async throws -> Tunnel {
        try MixnetConfigStorage.save(options.config)

        let tunnel = if let activeTunnel {
            activeTunnel
        } else {
            try await loadAllTunnelManagers().first ?? Tunnel()
        }
        tunnel.setEnabled(true)
        tunnel.setAlwaysOn(options.isAlwaysOnEnabled)

        do {
            try await tunnel.saveToPreferences()
            activeTunnel = tunnel
            return tunnel
        } catch {
            logger.log(level: .error, "Saving configuration failed: \(error)")
            do {
                try MixnetConfigStorage.delete()
            } catch {
                logger.error("Failed to delete config: \(error)")
            }
            throw TunnelsManagerError.addTunnel(error: error)
        }
    }

    private func loadTunnels() async {
        do {
            let loaded = try await loadAllTunnelManagers()
            activeTunnel = loaded.first

            // Set tunnel status to disconnected when VPN profile does not exist
            if activeTunnel == nil {
                tunnelStatus = .disconnected
            }

            isLoaded = .success(())
        } catch {
            logger.log(level: .error, "Failed loading tunnel managers with \(error)")
            isLoaded = .failure(error)
        }
    }

    private func loadAllTunnelManagers() async throws -> [Tunnel] {
        do {
            return try await NETunnelProviderManager.loadAllFromPreferences().map { Tunnel(tunnelProviderManager: $0) }
        } catch {
            throw TunnelsManagerError.tunnelList(error: error)
        }
    }

    private func observeActiveTunnelStatus() {
        tunnelStatusSink = activeTunnel?.status.sink { [eventSender] status in
            eventSender.yield(.vpnStatus(status))
        }
    }

    private func handleEvent(_ event: TunnelManagerEvent) async {
        switch event {
        case let .vpnStatus(status):
            await onVpnStatusChange(status)

        case let .tunnelStatus(tunnelStatus):
            onTunnelStatusChange(status: tunnelStatus)

        case let .connectTunnel(options):
            await handleConnect(options: options)

        case .disconnectTunnel:
            await handleDisconnect()
        }
    }

    private func refreshTunnelState() {
        // Cancel any pending task, it will be replaced with new one
        cancelRefreshTunnelState()

        // Create a task, avoid blocking the event loop
        tunnelStateRefresh = Task { @MainActor [weak self] in
            await self?.refreshTunnelStateInner()
        }
    }

    private func refreshTunnelStateInner() async {
        guard activeTunnel != nil else { return }

        do {
            let status = try await rpc.getTunnelState()

            if !Task.isCancelled {
                onTunnelStatusChange(status: status)
            }
        } catch {
            logger.error("Failed to request tunnel state: \(error)")
        }
    }

    private func cancelRefreshTunnelState() {
        tunnelStateRefresh?.cancel()
        tunnelStateRefresh = nil
    }

    private func onTunnelStatusChange(status: TunnelStatus) {
        tunnelStatus = status

        if case .connected = status, !state.isConnected {
            state = .connected
        }
    }

    private func onVpnStatusChange(_ status: NEVPNStatus) async {
        logger.info("VPN status changed: \(status)")

        switch status {
        case .invalid:
            // Drop active tunnel since it's no longer valid
            activeTunnel = nil

            state = .disconnected
            tunnelStatus = .disconnected
            stopPollingStatus()

        case .disconnected:
            stopPollingStatus()

            switch state {
            case let .disconnecting(.some(reconnectOptions)):
                state = .disconnected
                await handleConnect(options: reconnectOptions)

            case .connecting, .connected, .disconnecting:
                state = .disconnected
                tunnelStatus = .disconnected

            case .disconnected:
                tunnelStatus = .disconnected
            }

        case .connecting:
            if case .disconnected = state {
                // Poll request will pick the accurrate status shortly
                state = .connecting
            }

            // Set initial connecting state, then fetch the actual status from network extension
            tunnelStatus = .connecting(nil)
            startPollingStatusIfNeeded(isColdStart: true)

        case .connected:
            switch state {
            case .connecting, .connected, .disconnecting:
                // State should be reconciled automatically on poll
                break
            case .disconnected:
                // The tunnel was connected outside of the app
                // Poll request will pick the accurrate status shortly
                state = .connecting
            }
            startPollingStatusIfNeeded()

        case .reasserting:
            switch state {
            case .connected, .connecting:
                // Poll immediately since reasserting is the only back channel
                // for network extension that delivers timely updates
                refreshTunnelState()

            case .disconnecting:
                break

            case .disconnected:
                // Accurate status will be picked up from network extension
                state = .connecting

                // The tunnel was connected outside of the app
                startPollingStatusIfNeeded()
            }

        case .disconnecting:
            switch state {
            case .connecting, .connected, .disconnected:
                // Probably the tunnel was disconnected outside of the app
                state = .disconnecting(reconnectOptions: nil)
            case .disconnecting:
                break
            }

            // Polling past disconnecting state can be unreliable.
            stopPollingStatus()
            tunnelStatus = .disconnecting(.nothing)

        @unknown default:
            logger.warning("Unknown tunnel status: \(status)")
        }
    }

    private func startPollingStatusIfNeeded(isColdStart: Bool = false) {
        guard statusTask == nil else { return }

        stopPollingStatus()
        statusTask = Task { @MainActor [weak self]  in
            if isColdStart {
                // Network extension needs a moment to start handling messages on cold start
                try await Task.sleep(for: Self.coldStartPollingDelay)
            }

            while !Task.isCancelled {
                self?.refreshTunnelState()
                try await Task.sleep(for: Self.pollingInterval)
            }
        }
    }

    private func stopPollingStatus() {
        statusTask?.cancel()
        statusTask = nil
        cancelRefreshTunnelState()
    }
}

extension TunnelManager: TunnelProviderMessageSender {
    public func sendProviderMessage(with messageData: Data) async throws -> Data? {
        guard let activeTunnel else {
            throw SendTunnelProviderMessageError.noActiveTunnel
        }
        return try await activeTunnel.sendProviderMessage(with: messageData)
    }
}

#endif
