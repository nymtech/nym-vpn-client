import Foundation
import Combine
import NymLogger
import SwiftUI
import ServiceManagement
import NymVPNLib
import Logging
import AppVersionProvider
import Constants
import ConnectionTypes
import TunnelStatus

let kRpcReconnectDelay = Duration.seconds(5)

public enum GRPCManagerError: Error {
    case clientUnavailable
}

@MainActor public final class GRPCManager: ObservableObject {
    private var cancellables = Set<AnyCancellable>()
    private var eventObserver: StreamObserver?

    public static let shared = GRPCManager()

    let logger = Logger(label: "GRPC Manager")
    var rpcClient: RpcClient?
    var authorizationTask: Task<Void, Error>?
    /// Incremented each time the daemon accepts an authorization.
    var authorizationGeneration = 0

    @Published public var isServing = false
    @Published public var tunnelStatus: TunnelStatus = .unknown
    @Published public var networkName: String?
    @Published public var daemonVersion = "unknown"
    /// Daemon config, fetched on connect and kept up to date by `ConfigChanged` events. `nil` while disconnected.
    @Published public private(set) var vpnServiceConfig: VpnServiceConfig?
    /// Daemon account state, fetched on connect and kept up to date by `AccountState` events. `nil` while disconnected.
    @Published public private(set) var accountState: AccountControllerState?
    /// Daemon Sentry state, fetched on connect and updated by `setSentryEnabled`. `nil` while disconnected.
    @Published public internal(set) var isSentryEnabled: Bool?

    var pairingSubscribers: [UUID: AsyncStream<PairingEvent>.Continuation] = [:]

    public var userAgent: UserAgent {
        UserAgent(
            application: AppVersionProvider.app,
            version: "\(AppVersionProvider.appVersion()) (\(daemonVersion))",
            platform: AppVersionProvider.platform,
            gitCommit: ""
        )
    }

    /// Throws while the daemon isn't connected.
    var client: RpcClient {
        get throws {
            guard let rpcClient else { throw GRPCManagerError.clientUnavailable }
            return rpcClient
        }
    }

    private init() {
        startConnectionLoop()
    }

    func startConnectionLoop() {
        Task { @MainActor in
            while !Task.isCancelled {
                do {
                    try await connectRpcAndHandleEvents()
                } catch {
                    let error = (error as? RpcError)?.displayChain() ?? error.localizedDescription
                    logger.error("RPC error: \(error)")
                }

                try? await Task.sleep(for: kRpcReconnectDelay)
            }
        }
    }
}

private extension GRPCManager {
    func connectRpcAndHandleEvents() async throws {
        let rpcClient = try await RpcClient()
        let newRpcObserver = RPCTunnelObserver()

        eventObserver = try await rpcClient.listenToEvents(observer: newRpcObserver)
        self.rpcClient = rpcClient

        do {
            try await onConnect(rpcClient: rpcClient)
        } catch {
            await onDisconnect()
            throw error
        }

        for await event in newRpcObserver.stream {
            didReceive(event: event)
        }

        await onDisconnect()
    }

    func didReceive(event: TunnelEvent) {
        switch event {
        case let .newState(tunnelState):
            tunnelStatus = TunnelStatus(tunnelState)
        case let .apiRoutesChanged(routes):
            if case var .connecting(state?) = tunnelStatus, let route = routes.shown {
                state.apiRoute = route
                tunnelStatus = .connecting(state)
            }
        case .mixnetState:
            break
        case let .configChanged(config):
            vpnServiceConfig = config
        case let .accountState(state):
            accountState = state
        case .diagnosticsSuggested:
            break
        case .conflictDetected:
            break
        case let .pairing(event):
            pairingSubscribers.values.forEach { $0.yield(event) }
        }
    }

    func onConnect(rpcClient: RpcClient) async throws {
        logger.info("RPC connected")

        let serviceInfo = try await rpcClient.getInfo()
        let tunnelState = try await rpcClient.getTunnelState()
        let config = try await rpcClient.getConfig()
        let accountState = try await rpcClient.getAccountState()
        let isSentryEnabled = try await rpcClient.isSentryEnabled()

        daemonVersion = serviceInfo.version
        networkName = serviceInfo.nymNetwork.networkName
        logger.info("🛜 \(serviceInfo.nymNetwork.networkName)")

        tunnelStatus = TunnelStatus(tunnelState)
        vpnServiceConfig = config
        self.accountState = accountState
        self.isSentryEnabled = isSentryEnabled

        isServing = true
    }

    func onDisconnect() async {
        logger.info("RPC disconnected")

        isServing = false
        tunnelStatus = .unknown
        vpnServiceConfig = nil
        accountState = nil
        isSentryEnabled = nil
        eventObserver = nil
        rpcClient = nil
    }
}
