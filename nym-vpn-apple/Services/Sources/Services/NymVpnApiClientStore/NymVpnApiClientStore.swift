#if os(iOS)
import AppVersionProvider
import NymVPNLib

public extension NymVpnApiClient {
    /// The client of the configured environment, so every caller learns which address answered.
    static var shared: NymVpnApiClient {
        get async throws {
            try await SharedClientStore.instance.client
        }
    }

    static func configureShared(environment: NymEnvironment, userAgent: UserAgent) async {
        await SharedClientStore.instance.configure(environment: environment, userAgent: userAgent)
    }
}

private actor SharedClientStore {
    static let instance = SharedClientStore()

    private var clientTask: Task<NymVpnApiClient, Error>?

    var client: NymVpnApiClient {
        get async throws {
            guard let clientTask else { throw NymVpnApiClientError.notConfigured }
            return try await clientTask.value
        }
    }

    func configure(environment: NymEnvironment, userAgent: UserAgent) {
        clientTask?.cancel()
        clientTask = Task {
            try await NymVpnApiClient.fromEnvironment(environment: environment, userAgent: userAgent)
        }
    }
}

enum NymVpnApiClientError: Error {
    case notConfigured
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
            vpnApiClient: NymVpnApiClient.shared,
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
            vpnApiClient: try await NymVpnApiClient.shared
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
            vpnApiClient: NymVpnApiClient.shared,
            offlineMonitor: offlineMonitor,
            eventListener: eventListener
        )
    }
}
#endif
