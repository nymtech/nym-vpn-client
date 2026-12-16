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
                await self?.fetchDaemonConfig()
            }
        }
        .store(in: &cancellables)

        grpcManager.configChanged.sink { [weak self] config in
            Task { @MainActor [weak self] in
                guard let self else { return }
                applyDaemonConfig(
                    ConnectionConfig(from: config),
                    transportPreferenceBeforeFetch: appSettings.transportPreference
                )
                appSettings.isStatisticsEnabled = config.networkStats.enabled
            }
        }
        .store(in: &cancellables)

        grpcManager.$tunnelStatus.sink { [weak self] status in
            Task { @MainActor [weak self] in
                guard let self else { return }
                let previousStatus = currentTunnelStatus
                applyTunnelStatus(status)
                if currentTunnelStatus != previousStatus {
                    scheduleNotificationIfNeeded()
                }
            }
        }
        .store(in: &cancellables)
    }

    @MainActor func fetchDaemonConfig() async {
        let transportPreferenceBeforeFetch = appSettings.transportPreference
        guard let daemonConfig = await grpcManager.config() else { return }
        applyDaemonConfig(daemonConfig, transportPreferenceBeforeFetch: transportPreferenceBeforeFetch)

        if let isStatisticsEnabled = try? await grpcManager.isNetworkStatisticsEnabled() {
            appSettings.isStatisticsEnabled = isStatisticsEnabled
        }
        // Every assignment restarts the app's Sentry SDK, so only assign a change.
        if let isErrorReportingOn = try? await grpcManager.isErrorReportingEnabled(),
           isErrorReportingOn != appSettings.isErrorReportingOn {
            appSettings.isErrorReportingOn = isErrorReportingOn
        }
    }
}

private extension ConnectionManager {
    @MainActor func applyDaemonConfig(
        _ daemonConfig: ConnectionConfig,
        transportPreferenceBeforeFetch: TransportPreferenceSetting
    ) {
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
        if appSettings.transportPreference == transportPreferenceBeforeFetch {
            appSettings.transportPreference = daemonConfig.transportPreference
        }
        appSettings.customDns = daemonConfig.customDns.dnsServers.map(\.address)
        appSettings.isCustomDnsEnabled = daemonConfig.customDns.isEnabled && !daemonConfig.customDns.dnsServers.isEmpty
    }
}

// MARK: - Notification -
private extension ConnectionManager {
    func scheduleNotificationIfNeeded() {
        guard currentTunnelStatus.isDisconnecting, !currentTunnelStatus.isReconnecting else { return }
        Task {
            await NotificationMessages.scheduleDisconnectNotification()
        }
    }
}
#endif
