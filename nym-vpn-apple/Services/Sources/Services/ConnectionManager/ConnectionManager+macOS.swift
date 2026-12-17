#if os(macOS)
import Foundation
import ConfigurationManager
import ConnectionTypes
import NotificationMessages
import NymVPNLib
import TunnelMixnet
import TunnelStatus

extension ConnectionManager {
    @MainActor func connect() async throws {
        // Reminders off means the user opted out of the warning: relax up front
        // so the daemon never surfaces `needsRelaxedIndependenceCriteria` (no modal).
        try? await grpcManager.setGatewayIndependence(appSettings.serverFamilyRemindersEnabled)
        try await startTunnel()
    }

    @MainActor func startTunnel() async throws {
        try await grpcManager.connect()
        appSettings.statisticsConnectionCount += 1
    }
}

extension ConnectionManager {
    @MainActor public func connectDisconnect() async throws {
        if MockMode.isEnabled {
            if currentTunnelStatus.isConnected || currentTunnelStatus.isConnecting {
                MockConnectionState.shared.disconnect()
            } else if !ConfigurationManager.shared.blocksConnectForAppUpdate {
                MockConnectionState.shared.connect()
            }
            return
        }
        switch grpcManager.tunnelStatus {
        case .connected, .connecting, .offline(reconnect: true), .error, .disconnecting(.reconnect):
            try await grpcManager.disconnect()
        case .disconnected, .disconnecting, .offline, .unknown:
            if ConfigurationManager.shared.blocksConnectForAppUpdate {
                return
            }
            try await connect()
        }
    }
}

// MARK: - Setup -

extension ConnectionManager {
    func setupGRPCManagerObservers() {
        grpcManager.$isSentryEnabled
            .compactMap { $0 }
            .sink { [weak self] isSentryEnabled in
                guard let self, vpnSettings.isSentryEnabled != isSentryEnabled else { return }
                vpnSettings.isSentryEnabled = isSentryEnabled
            }
            .store(in: &cancellables)

        grpcManager.$vpnServiceConfig.compactMap { $0 }.sink { [weak self] config in
            self?.applyDaemonConfig(config)
        }
        .store(in: &cancellables)

        grpcManager.$tunnelStatus.sink { [weak self] status in
            guard let self else { return }
            let previousStatus = currentTunnelStatus
            applyTunnelStatus(status)
            if currentTunnelStatus != previousStatus {
                scheduleNotificationIfNeeded()
            }
        }
        .store(in: &cancellables)
    }

}

private extension ConnectionManager {
    @MainActor func applyDaemonConfig(_ config: VpnServiceConfig) {
        let daemonConfig = ConnectionConfig(from: config)
        let preservedCustomAppPaths = connectionConfig.splitTunnelConfig.customAppPaths
        connectionConfig = daemonConfig
        connectionConfig.splitTunnelConfig.customAppPaths = preservedCustomAppPaths
        connectionType = daemonConfig.enableTwoHop ? .wireguard : .mixnet5hop
        entryGateway = daemonConfig.entry
        exitRouter = daemonConfig.exit
        vpnSettings.apply(config)
    }
}

// MARK: - Notification -
private extension ConnectionManager {
    func scheduleNotificationIfNeeded() {
        if case .disconnecting(.error) = currentTunnelStatus {
            Task {
                await NotificationMessages.scheduleDisconnectNotification()
            }
        }
    }
}
#endif
