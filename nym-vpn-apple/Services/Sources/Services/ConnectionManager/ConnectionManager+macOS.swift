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
        grpcManager.$isServing.sink { [weak self] isConnectedToDaemon in
            guard isConnectedToDaemon else { return }

            Task { @MainActor [weak self] in
                await self?.fetchErrorReportingEnabled()
            }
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
    /// Sentry state isn't part of `VpnServiceConfig`, so it's fetched separately.
    @MainActor func fetchErrorReportingEnabled() async {
        // Every assignment restarts the app's Sentry SDK, so only assign a change.
        if let isErrorReportingOn = try? await grpcManager.isErrorReportingEnabled(),
           isErrorReportingOn != appSettings.isErrorReportingOn {
            appSettings.isErrorReportingOn = isErrorReportingOn
        }
    }

    @MainActor func applyDaemonConfig(_ config: VpnServiceConfig) {
        let daemonConfig = ConnectionConfig(from: config)
        let preservedCustomAppPaths = connectionConfig.splitTunnelConfig.customAppPaths
        connectionConfig = daemonConfig
        connectionConfig.splitTunnelConfig.customAppPaths = preservedCustomAppPaths
        connectionType = daemonConfig.enableTwoHop ? .wireguard : .mixnet5hop
        entryGateway = daemonConfig.entry
        exitRouter = daemonConfig.exit

        appSettings.isLanBypassEnabled = daemonConfig.allowLan
        appSettings.isIPv6TrafficEnabled = !daemonConfig.disableIpv6
        appSettings.isAdBlockerEnabled = daemonConfig.enableAdBlocking
        appSettings.bridgeMode = daemonConfig.bridgeMode
        appSettings.isStealthApiEnabled = daemonConfig.stealthMode
        appSettings.transportPreference = daemonConfig.transportPreference
        appSettings.customDns = daemonConfig.customDns.dnsServers.map(\.address)
        appSettings.isCustomDnsEnabled = daemonConfig.customDns.isEnabled && !daemonConfig.customDns.dnsServers.isEmpty
        appSettings.isStatisticsEnabled = config.networkStats.enabled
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
