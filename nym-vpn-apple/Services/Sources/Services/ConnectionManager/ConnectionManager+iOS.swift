#if os(iOS)
import Combine
import NetworkExtension
import os
import AppSettings
import ConfigurationManager
import ConnectionTypes
import NymLogger
import NymVPNLib
import PathManager
import TunnelMixnet
import Tunnels
import TunnelStatus

// MARK: - Setup -
extension ConnectionManager {
    static let configLogger = Logger(
        subsystem: Bundle.main.bundleIdentifier ?? "NymVPN",
        category: "ConnectionManager.config"
    )

    func setupTunnelManagerObservers() {
        tunnelManager.$isLoaded
            .receive(on: DispatchQueue.main)
            .sink { [weak self] isLoaded in
                MainActor.assumeIsolated {
                    self?.isTunnelManagerLoaded = isLoaded
                }
            }
            .store(in: &cancellables)

        tunnelManager.$tunnelStatus
            .receive(on: DispatchQueue.main)
            .sink { [weak self] status in
                MainActor.assumeIsolated {
                    self?.applyTunnelStatus(status)
                }
            }
            .store(in: &cancellables)

        // The tunnel reads the error-reporting opt-in from the persisted config whenever it starts,
        // including on-demand restarts, so rewrite the config when the setting changes.
        appSettings.$isErrorReportingOnPublisher
            .dropFirst()
            .removeDuplicates()
            .receive(on: DispatchQueue.main)
            .sink { [weak self] _ in
                MainActor.assumeIsolated {
                    // todo: handle errors
                    try? self?.persistConfigIfPresent()
                }
            }
            .store(in: &cancellables)
    }
}

// MARK: - Connection -
extension ConnectionManager {
    func generateConfig() throws -> MixnetConfig {
        let isErrorReportingEnabled = appSettings.currentEnv == "sandbox" ? true : appSettings.isErrorReportingOn
        let dataURL = try PathManager.dataFolderURL()
        let configURL = try PathManager.configFolderURL()
        guard let logsURL = LogFileManager.logsDirectory() else {
            throw PathManagerError.cannotCreateDB
        }
        let algorithmConfig = connectionConfig.gatewaySelectionAlgorithmConfig

        return MixnetConfig(
            entryGateway: entryGateway,
            exitRouter: exitRouter,
            configPath: configURL.path(),
            dataPath: dataURL.path(),
            logPath: logsURL.path(),
            customDns: appSettings.isCustomDnsEnabled ? appSettings.customDns : [],
            mixnetTuning: connectionConfig.mixnetTuningConfig,
            isErrorReportingEnabled: isErrorReportingEnabled,
            isStatisticsEnabled: appSettings.isStatisticsEnabled,
            bridgeMode: appSettings.bridgeMode,
            isStealthApiEnabled: appSettings.isStealthApiEnabled,
            transportPreference: appSettings.transportPreference,
            isLanBypassEnabled: appSettings.isLanBypassEnabled,
            isAdBlockingEnabled: appSettings.isAdBlockerEnabled,
            isTwoHopEnabled: connectionType == .wireguard,
            gatewaySelectionAlgorithmConfig: algorithmConfig,
            isServerFamilyRemindersEnabled: appSettings.serverFamilyRemindersEnabled
        )
    }

    @MainActor func connect(with config: MixnetConfig) async throws {
        credentialsManager.shutdownControllers()

        let options = TunnelConnectOptions(config: config, isAlwaysOnEnabled: true)
        tunnelManager.connect(options: options)
        appSettings.statisticsConnectionCount += 1
    }

    func disconnectActiveTunnel() async throws {
        guard shouldDisconnectActiveTunnel() else { return }
        tunnelManager.disconnect()
    }

    /// Applies settings the system reads only at tunnel start, such as `excludeLocalNetworks`.
    func restartActiveTunnel() async throws {
        guard shouldDisconnectActiveTunnel() else { return }
        try await disconnectActiveTunnel()
        try await connect(with: generateConfig())
    }

    func shouldDisconnectActiveTunnel() -> Bool {
        switch currentTunnelStatus {
        case .connected, .connecting, .offline(reconnect: true), .error:
            true
        case .disconnecting, .disconnected, .offline, .unknown:
            false
        }
    }

    func fetchConnectionConfig() async {}

    /// Rewrites the persisted tunnel config only if one exists; before the first connect there is nothing to update.
    /// On failure the previous value stays in place until the next successful save (every connect saves).
    func persistConfigIfPresent() throws {
        guard try MixnetConfigStorage.exists() else { return }
        do {
            try MixnetConfigStorage.save(generateConfig())
        } catch {
            Self.configLogger.error(
                "Failed to save tunnel config after error-reporting change: \(error.localizedDescription, privacy: .public)"
            )
        }
    }

    @MainActor
    func sendAfterPersistingConfig(_ request: (TunnelProviderRpc) async throws -> Void) async throws {
        do {
            try MixnetConfigStorage.save(generateConfig())
        } catch {
            Self.configLogger.error(
                "Failed to save tunnel config: \(error.localizedDescription, privacy: .public)"
            )
        }

        try await request(tunnelManager.rpc)
    }

    @MainActor
    public func runDiagnostic() async -> String? {
        guard let environment = ConfigurationManager.shared.networkEnv else { return nil }
        return try? await NymVPNLib.runDiagnostic(
            params: DiagnosticRunParams(
                gateway: nil,
                skipDns: false,
                skipHttp: false,
                skipHybridTransport: false
            ),
            environment: environment
        )
    }
}

extension ConnectionManager {
    /// connects disconnects VPN, depending on current VPN status
    @MainActor public func connectDisconnect() async throws {
        if MockMode.isEnabled {
            if currentTunnelStatus.isConnected || currentTunnelStatus.isConnecting {
                MockConnectionState.shared.disconnect()
            } else if !ConfigurationManager.shared.blocksConnectForAppUpdate {
                MockConnectionState.shared.connect()
            }
            return
        }
        if shouldDisconnectActiveTunnel() {
            try await disconnectActiveTunnel()
            if !GatewayIndependenceArcPolicy.isIndependenceConsentError(lastError) {
                lastError = nil
            }
        } else {
            if ConfigurationManager.shared.blocksConnectForAppUpdate {
                return
            }
            let config = try generateConfig()
            try await connect(with: config)
        }
    }
}

#endif
