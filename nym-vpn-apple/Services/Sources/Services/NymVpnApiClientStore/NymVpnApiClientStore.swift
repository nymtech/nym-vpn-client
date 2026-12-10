#if os(iOS)
import AppVersionProvider
import NymVPNLib

/// One VPN API client per environment, so every caller learns which address answered.
public actor NymVpnApiClientStore {
    public static let shared = NymVpnApiClientStore()

    // The environment is kept so its identifier cannot be reused by another object.
    private var entries: [ObjectIdentifier: (environment: NymEnvironment, task: Task<NymVpnApiClient, Error>)] = [:]

    public func client(for environment: NymEnvironment, userAgent: UserAgent) async throws -> NymVpnApiClient {
        let key = ObjectIdentifier(environment)
        if let entry = entries[key] {
            return try await entry.task.value
        }
        let task = Task { try await NymVpnApiClient.fromEnvironment(environment: environment, userAgent: userAgent) }
        entries[key] = (environment, task)
        do {
            return try await task.value
        } catch {
            entries[key] = nil
            throw error
        }
    }
}

extension NymGatewayCache {
    public static func spawn(
        userAgent: UserAgent,
        environment: NymEnvironment,
        offlineMonitor: NymOfflineMonitor,
        dataDir: PathBuf
    ) async throws -> NymGatewayCache {
        try await spawn(
            userAgent: userAgent,
            environment: environment,
            vpnApiClient: NymVpnApiClientStore.shared.client(for: environment, userAgent: userAgent),
            offlineMonitor: offlineMonitor,
            dataDir: dataDir
        )
    }
}

extension NymVpnAccountStorage {
    public convenience init(dataDir: PathBuf, environment: NymEnvironment) async throws {
        self.init(
            dataDir: dataDir,
            environment: environment,
            vpnApiClient: try await NymVpnApiClientStore.shared.client(for: environment, userAgent: .appUserAgent)
        )
    }
}

extension NymAccountController {
    public convenience init(
        dataDir: PathBuf,
        userAgent: UserAgent,
        networkEnv: NymEnvironment,
        offlineMonitor: NymOfflineMonitor,
        eventListener: TunnelStatusListener
    ) async throws {
        try await self.init(
            dataDir: dataDir,
            networkEnv: networkEnv,
            vpnApiClient: NymVpnApiClientStore.shared.client(for: networkEnv, userAgent: userAgent),
            offlineMonitor: offlineMonitor,
            eventListener: eventListener
        )
    }
}
#endif
