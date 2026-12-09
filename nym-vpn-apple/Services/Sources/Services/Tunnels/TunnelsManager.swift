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
    case tunnelStatus(TunnelStatus2)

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
    /// Tunnel will reconnect automatically on disconnect when `reconnectOptions` are set
    case disconnecting(reconnectOptions: TunnelConnectOptions?)

    /// Tunnel is disconnected
    case disconnected
}

@MainActor public final class TunnelsManager: ObservableObject {
    public static let shared = TunnelsManager()

    @Published public var isLoaded: Result<Void, Error>?

    // todo: hide activeTunnel
    @Published public var activeTunnel: Tunnel?
    // todo: keep it somewhere else
    @Published public var lastError: Error?

    // todo: use TunnelStatus everywhere!
    @Published public var tunnelStatus: TunnelStatus2 = .unknown

    private var state = TunnelManagerState.disconnected

    private let eventSender: AsyncStream<TunnelManagerEvent>.Continuation
    private var statusTask: Task<Void, Error>?
    private var tunnelStateRefresh: Task<Void, Error>?
    private var cancellables = Set<AnyCancellable>()

    var logger = Logger(label: "TunnelsManager")

    init() {
        let (eventQueue, eventQueueSender) = AsyncStream.makeStream(of: TunnelManagerEvent.self)
        self.eventSender = eventQueueSender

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
            break

        case .disconnecting:
            state = .disconnecting(reconnectOptions: options)

        case .disconnected:
            do {
                let tunnel = try await setupTunnel(options: options)
                try await tunnel.connect()
            } catch {
                logger.error("Failed to connect tunnel: \(error)")
            }
        }
    }

    private func handleDisconnect() {
        switch state {
        case .connecting, .connected:
            activeTunnel?.disconnect()

        case .disconnecting:
            state = .disconnecting(reconnectOptions: nil)

        case .disconnected:
            break
        }

    }

    private func setupTunnel(options: TunnelConnectOptions) async throws -> Tunnel {
        try MixnetConfigStorage.save(options.config)

        let tunnel = try await loadAllTunnelManagers().first ?? Tunnel()
        tunnel.setEnabled(true)
        tunnel.setAlwaysOn(options.isAlwaysOnEnabled)
        tunnel.setExcludeLocalNetworks(options.config.isLanBypassEnabled)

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

    private func handleEvent(_ event: TunnelManagerEvent) async {
        switch event {
        case let .vpnStatus(status):
            await handleVpnStatusChange(status)

        case let .tunnelStatus(tunnelStatus):
            onTunnelStatusChange(status: tunnelStatus)

        case let .connectTunnel(options):
            await handleConnect(options: options)

        case .disconnectTunnel:
            handleDisconnect()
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
        guard let activeTunnel = self.activeTunnel else { return }

        do {
            let status: TunnelStatus2 = try await activeTunnel.sendWithResponse(message: .status)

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

    private func onTunnelStatusChange(status: TunnelStatus2) {
        tunnelStatus = status

        if case .connected = state {
            state = .connected
        }
    }

    private func handleVpnStatusChange(_ status: NEVPNStatus) async {
        switch status {
        case .invalid:
            // Drop active tunnel since it's no longer valid
            activeTunnel = nil

            tunnelStatus = .disconnected
            stopPollingStatus()

        case .disconnected:
            tunnelStatus = .disconnected
            stopPollingStatus()

            switch state {
            case .connecting, .connected:
                state = .disconnected

            case let .disconnecting(reconnectOptions):
                state = .disconnected
                if let reconnectOptions {
                    await handleConnect(options: reconnectOptions)
                }

            case .disconnected:
                break
            }

        case .connecting:
            // Set initial connecting state, then fetch the actual status from network extension
            tunnelStatus = .connecting(nil)

            // Network extension while running is our source of truth
            startPollingStatusIfNeeded()

        case .connected:
            // Network extension while running is our source of truth
            startPollingStatusIfNeeded()

        case .reasserting:
            // Poll immediately since reasserting is the only back channel
            // for network extension that delivers timely updates
            refreshTunnelState()

        case .disconnecting:
            // Polling past disconnecting state can be unreliable.
            stopPollingStatus()
            tunnelStatus = .disconnecting(.nothing)

        @unknown default:
            logger.warning("Unknown tunnel status: \(status)")
        }
    }

    private func startPollingStatusIfNeeded() {
        guard statusTask == nil else { return }

        stopPollingStatus()
        statusTask = Task { @MainActor [weak self]  in
            while !Task.isCancelled {
                self?.refreshTunnelState()
                try await Task.sleep(for: .seconds(3))
            }
        }
    }

    private func stopPollingStatus() {
        statusTask?.cancel()
        statusTask = nil
    }

    private func updateLastTunnelErrorIfNeeded(status: TunnelStatus) {
        guard status == .disconnecting else { return }

        if let error = activeTunnel?.lastError as? NSError {
            switch error.domain {
            case VPNErrorReason.domain:
                lastError = VPNErrorReason(nsError: error)
            case ErrorReason.domain:
                lastError = ErrorReason(nsError: error) ?? error
            default:
                lastError = error
            }
        } else {
            lastError = nil
        }
    }
}

#endif
