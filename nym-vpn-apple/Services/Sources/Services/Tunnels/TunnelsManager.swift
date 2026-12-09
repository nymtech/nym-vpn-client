#if os(iOS)
import Combine
import TunnelMixnet
import NetworkExtension
import Logging
import Constants
import ErrorReason
import ErrorHandler
import TunnelStatus

@MainActor public final class TunnelsManager: ObservableObject {
    private var cancellables = Set<AnyCancellable>()

    public static let shared = TunnelsManager()

    @Published public var isLoaded: Result<Void, Error>?
    @Published public var activeTunnel: Tunnel?
    @Published public var lastError: Error?

    var logger = Logger(label: "TunnelsManager")

    init() {
        Task { [weak self] in
            guard let self else { return }
            self.observeTunnelStatuses()
            try? await self.loadTunnels()
        }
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

            try await loadTunnels()
        } catch {
            logger.error("Failed to reset VPN profile: \(error.localizedDescription)")
        }
    }

    public func setupTunnel(tunnelConfig: MixnetConfig, isAlwaysOnEnabled: Bool) async throws -> Tunnel {
        try MixnetConfigStorage.save(tunnelConfig)

        let tunnel = try await loadAllTunnelManagers().first ?? Tunnel()
        tunnel.setEnabled(true)
        tunnel.setAlwaysOn(isAlwaysOnEnabled)
        tunnel.setExcludeLocalNetworks(tunnelConfig.isLanBypassEnabled)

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

    // MARK: - Connection

    public func connect() async throws {
        guard let activeTunnel else { return }

#if targetEnvironment(simulator)
        activeTunnel.status = .connected
#else
        try await activeTunnel.connect()
#endif
    }

    public func disconnect() {
        guard let activeTunnel, activeTunnel.status != .disconnected && activeTunnel.status != .disconnecting else { return }

#if targetEnvironment(simulator)
        activeTunnel.status = .disconnected
#else
        activeTunnel.disconnect()
#endif
    }

    private func loadTunnels() async throws {
        do {
            let loaded = try await loadAllTunnelManagers()
            activeTunnel = loaded.first
            isLoaded = .success(())
        } catch {
            logger.log(level: .error, "Failed loading tunnel managers with \(error)")
            isLoaded = .failure(error)
            throw error
        }
    }

    private func loadAllTunnelManagers() async throws -> [Tunnel] {
        do {
            return try await NETunnelProviderManager.loadAllFromPreferences().map { Tunnel(tunnelProviderManager: $0) }
        } catch {
            throw TunnelsManagerError.tunnelList(error: error)
        }
    }

    // MARK: - Observation

    private func observeTunnelStatuses() {
        $activeTunnel
            .compactMap { $0?.vpnStatusDidChange }
            .flatMap { $0 }
            .sink { [weak self] status in
                self?.updateLastTunnelErrorIfNeeded(status: status)
            }
            .store(in: &cancellables)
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
