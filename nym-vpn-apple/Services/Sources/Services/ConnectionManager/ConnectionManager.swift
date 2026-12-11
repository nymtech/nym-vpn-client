import Combine
import Foundation
import NetworkExtension
import os
import AppSettings
import ConnectionTypes
import CredentialsManager
import ErrorReason
import NymVPNLib
import TunnelMixnet
import TunnelStatus
#if os(iOS)
import Tunnels
#elseif os(macOS)
import GRPCManager
#endif

@MainActor public final class ConnectionManager: ObservableObject {
    private static let logoutLogger = Logger(
        subsystem: Bundle.main.bundleIdentifier ?? "NymVPN",
        category: "ConnectionManager.logout"
    )

    private var timerCancellable: AnyCancellable?

    let appSettings: AppSettings
    let connectionStorage: ConnectionStorage
    let credentialsManager: CredentialsManager
#if os(iOS)
    let tunnelManager: TunnelManager
#elseif os(macOS)
    let grpcManager: GRPCManager
#endif

    var cancellables = Set<AnyCancellable>()

#if os(iOS)
    public static let shared = ConnectionManager(
        appSettings: .shared,
        connectionStorage: .shared,
        credentialsManager: .shared,
        tunnelsManager: .shared
    )
#elseif os(macOS)
    public static let shared = ConnectionManager(
        appSettings: .shared,
        connectionStorage: .shared,
        credentialsManager: .shared,
        grpcManager: .shared
    )
#endif

    @Published public var connectionConfig: ConnectionConfig
    @Published public var connectedDate: Date?
    @Published public var lastError: Error?
    @Published public var tunnelConnectingState: EstablishConnectionState?
    @Published public var connectionInfoData: ConnectionInfoData?

    @Published public var connectionType: ConnectionType
    public var entryGatewayType: NodeType { connectionType == .wireguard ? .vpn : .entry }
    public var exitGatewayType: NodeType { connectionType == .wireguard ? .vpn : .exit }

    /// Derived from the live entry/exit/hop-count combination; `nil` once the user picks a custom gateway.
    public var currentProfile: ConnectionProfile? {
        switch (entryGateway, exitRouter) {
        case (.random, .random):
            return .random
        case (.auto(true), .auto):
            return connectionConfig.enableTwoHop ? .safest : .mostPrivate
        case (.auto(false), .auto):
            return connectionConfig.enableTwoHop ? .fastest : nil
        default:
            return nil
        }
    }

#if os(iOS)
    @Published public var isTunnelManagerLoaded: Result<Void, Error>?
#endif
    @Published public var currentTunnelStatus: TunnelStatus = .disconnected
    @Published public var entryGateway: EntryGateway
    @Published public var exitRouter: ExitRouter

#if os(iOS)
    public init(
        appSettings: AppSettings,
        connectionStorage: ConnectionStorage,
        credentialsManager: CredentialsManager,
        tunnelsManager: TunnelManager
    ) {
        self.appSettings = appSettings
        self.connectionStorage = connectionStorage
        self.credentialsManager = credentialsManager
        self.tunnelManager = tunnelsManager
        self.entryGateway = connectionStorage.entryGateway
        self.exitRouter = connectionStorage.exitRouter
        self.connectionType = connectionStorage.connectionType
        self.connectionConfig = connectionStorage.connectionConfig
        setup()
        setupMockObserverIfNeeded()
    }
#endif

#if os(macOS)
    public init(
        appSettings: AppSettings,
        connectionStorage: ConnectionStorage,
        credentialsManager: CredentialsManager,
        grpcManager: GRPCManager
    ) {
        self.appSettings = appSettings
        self.connectionStorage = connectionStorage
        self.credentialsManager = credentialsManager
        self.grpcManager = grpcManager
        self.entryGateway = connectionStorage.entryGateway
        self.exitRouter = connectionStorage.exitRouter
        self.connectionType = connectionStorage.connectionType
        self.connectionConfig = connectionStorage.connectionConfig
        setup()
        setupMockObserverIfNeeded()
    }
#endif

    public var isMockModeEnabled: Bool { MockMode.isEnabled }

    /// Disconnects tunnel if connected.
    /// iOS removes tunnel profile when disconnect completes within the logout wait cap.
    public func disconnectBeforeLogout() async {
        let disconnectedInTime = await disconnectForLogout()
#if os(iOS)
        if LogoutTeardownPolicy.shouldResetVpnProfileAfterLogoutDisconnect(
            disconnectedInTime: disconnectedInTime
        ) {
            resetVpnProfile()
        } else {
            Self.logoutLogger.warning(
                "Logout disconnect wait timed out; skipping VPN profile reset"
            )
        }
#endif
        setEntryGateway(.auto(excludeUserCountry: true))
        setExitGateway(.auto)
    }

    /// Logout path: bounded wait when the user already started disconnecting elsewhere.
    @discardableResult
    func disconnectForLogout() async -> Bool {
        guard LogoutTeardownPolicy.needsDisconnectWait(for: currentTunnelStatus) else { return true }
#if os(iOS)
        try? await disconnectActiveTunnel()

        let disconnectedInTime = await waitForTunnelStatus(
            with: .disconnected,
            timeout: LogoutTeardownPolicy.disconnectWaitCapSeconds
        )
        if !disconnectedInTime {
            Self.logoutLogger.warning(
                "Logout disconnect wait timed out before tunnel reached disconnected"
            )
        }
        return disconnectedInTime
#elseif os(macOS)
        try? await grpcManager.disconnect()
        return await waitForTunnelStatus(
            with: .disconnected,
            timeout: LogoutTeardownPolicy.disconnectWaitCapSeconds
        )
#endif
    }

    /// Disconnect and wait for disconnected status
    public func disconnectAndWaitForDisconnected() async {
        guard currentTunnelStatus != .disconnected else { return }
#if os(iOS)
        try? await disconnectActiveTunnel()
        await waitForTunnelStatus(with: .disconnected)

#elseif os(macOS)
        try? await grpcManager.disconnect()
        await waitForTunnelStatus(with: .disconnected)
#endif
    }
}

// MARK: - Setup -
private extension ConnectionManager {
    func setup() {
#if os(iOS)
        setupTunnelManagerObservers()
#elseif os(macOS)
        setupGRPCManagerObservers()
#endif
        setupConnectionChangeObserver()
#if SANTA
        registerForEnvironmentChanges()
#endif
    }

    func setupMockObserverIfNeeded() {
        guard MockMode.isEnabled else { return }
        MockConnectionState.shared.$tunnelStatus
            .receive(on: DispatchQueue.main)
            .sink { [weak self] status in
                MainActor.assumeIsolated {
                    self?.currentTunnelStatus = status
                }
            }
            .store(in: &cancellables)
    }
}

// MARK: - Reset VPN profile -
#if os(iOS)
public extension ConnectionManager {
    func resetVpnProfile() {
        Task { @MainActor in
            await tunnelManager.removeAllTunnels()
        }
        // todo: handle errors
        try? MixnetConfigStorage.delete()
    }
}
#endif

// MARK: - Connection -

extension ConnectionManager {
    func applyTunnelStatus(_ status: TunnelStatus) {
        if case let .error(reason) = status {
            let errorReason = ErrorReason(with: reason)
            if (lastError as? ErrorReason) != errorReason {
                lastError = errorReason
            }
        }

        if currentTunnelStatus != status {
            currentTunnelStatus = status
        }

        let connectionData = status.connectionData
        if connectionInfoData != connectionData {
            connectionInfoData = connectionData
        }

        let establishConnectionState = status.establishConnectionState
        if tunnelConnectingState != establishConnectionState {
            tunnelConnectingState = establishConnectionState
        }

        let connectedAt = status.connectedAt
        if connectedDate != connectedAt {
            connectedDate = connectedAt
        }
    }

    @discardableResult
    func waitForTunnelStatus(with targetStatus: TunnelStatus, timeout: TimeInterval? = nil) async -> Bool {
        if currentTunnelStatus == targetStatus {
            return true
        }

        if let timeout {
            let pollInterval: Duration = .milliseconds(250)
            let deadline = ContinuousClock.now + .seconds(timeout)
            while ContinuousClock.now < deadline {
                if currentTunnelStatus == targetStatus {
                    return true
                }
                try? await Task.sleep(for: pollInterval)
            }
            return currentTunnelStatus == targetStatus
        }

        await waitForTunnelStatusChange(to: targetStatus)
        return currentTunnelStatus == targetStatus
    }

    private func waitForTunnelStatusChange(to targetStatus: TunnelStatus) async {
        if currentTunnelStatus == targetStatus {
            return
        }

        await withCheckedContinuation { continuation in
            var cancellable: AnyCancellable?

            cancellable = $currentTunnelStatus
                .sink { status in
                    guard cancellable != nil,
                          status == targetStatus
                    else {
                        return
                    }
                    continuation.resume()
                    cancellable?.cancel()
                    cancellable = nil
                }
        }
    }
}
// MARK: - Setup -

private extension ConnectionManager {
    func setupConnectionChangeObserver() {
        $connectionType.sink { [weak self] _ in
            self?.updateCountries()
        }
        .store(in: &cancellables)

        $connectionConfig.sink { [weak self] newConnectionConfig in
            self?.connectionStorage.connectionConfig = newConnectionConfig
        }
        .store(in: &cancellables)
    }

    func updateCountries() {
        Task { @MainActor in
            updateConnectionHops()
        }
    }

    func updateConnectionHops() {
        entryGateway = connectionStorage.entryGateway
        exitRouter = connectionStorage.exitRouter
    }
}

private extension TunnelStatus {
    var connectionData: ConnectionInfoData? {
        switch self {
        case let .connecting(connState):
            return connState?.connectionData.map { data in
                ConnectionInfoData(
                    entryGatewayId: data.entryGateway.id,
                    exitGatewayId: data.exitGateway.id,
                    tunnelType: data.tunnel?.tunnelType,
                    bridgeTransport: data.tunnel?.bridgeTransportName
                )
            }

        case let .connected(connectionData):
            return connectionData.map { data in
                ConnectionInfoData(
                    entryGatewayId: data.entryGateway.id,
                    exitGatewayId: data.exitGateway.id,
                    tunnelType: data.tunnel.tunnelType,
                    bridgeTransport: data.tunnel.bridgeTransportName
                )
            }

        default:
            return nil
        }
    }

    var establishConnectionState: EstablishConnectionState? {
        switch self {
        case let .connecting(connState):
            return connState?.state
        default:
            return nil
        }
    }

    var connectedAt: Date? {
        switch self {
        case let .connected(connectionData):
            return connectionData?.connectedAtDate
        default:
            return nil
        }
    }
}
