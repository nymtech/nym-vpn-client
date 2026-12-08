import Combine
import NetworkExtension
import SwiftUI
import Logging
import TunnelStatus

@MainActor public final class Tunnel: NSObject, ObservableObject {
    let tunnelProviderManager: NETunnelProviderManager

    @Published public var status: TunnelStatus
    @Published public var retryAttempt: Int?
    @Published public var afterDisconnectAction: AfterDisconnectAction?
    @Published public var lastError: Error?
    @Published public var tunnelConnectingState: TunnelConnectingState?
    @Published public var connectionInfoData: ConnectionInfoData?
    @Published public var connectedAt: Date?

    private var logger: Logger
    private var pollingTask: Task<Void, Never>?
    private var vpnStatusObserver: AnyCancellable?

    let vpnStatusDidChange = PassthroughSubject<TunnelStatus, Never>()

    public var onDemandEnabled: Bool {
        tunnelProviderManager.isOnDemandEnabled
    }

    public init(tunnelProviderManager: NETunnelProviderManager) {
        self.tunnelProviderManager = tunnelProviderManager
        self.status = TunnelStatus(from: tunnelProviderManager.connection.status)
        self.logger = Logger(label: "Tunnel")
        super.init()

        if status != .disconnected {
            startPollingTunnelStatus()
        }
        observeVPNStatus()
    }

    public convenience override init() {
        // swiftlint:disable:next force_unwrapping
        let appId = Bundle.main.bundleIdentifier!
        let protocolConfig = NETunnelProviderProtocol()
        protocolConfig.providerBundleIdentifier = "\(appId).network-extension"
        protocolConfig.serverAddress = ""

        let tunnelProviderManager = NETunnelProviderManager()
        tunnelProviderManager.localizedDescription = "NymVPN"
        tunnelProviderManager.protocolConfiguration = protocolConfig

        self.init(tunnelProviderManager: tunnelProviderManager)
    }

    public func setEnabled(_ enabled: Bool) {
        tunnelProviderManager.isEnabled = enabled
    }

    public func setAlwaysOn(_ enable: Bool) {
        let alwaysOnRule = NEOnDemandRuleConnect()
        alwaysOnRule.interfaceTypeMatch = .any

        tunnelProviderManager.isOnDemandEnabled = enable
        tunnelProviderManager.onDemandRules = [alwaysOnRule]
    }

    public func setExcludeLocalNetworks(_ exclude: Bool) {
        tunnelProviderManager.protocolConfiguration?.excludeLocalNetworks = exclude
    }

    public func saveToPreferences() async throws {
        try await tunnelProviderManager.saveToPreferences()

        // Newly created tunnels need to be reloaded to obtain the persistent reference to `NETunnelProviderManager` and start receiving VPN status events.
        // This is harmless for existing tunnels.
        try await tunnelProviderManager.loadFromPreferences()
    }

    func connect(recursionCount: UInt = 0, lastError: Error? = nil) async throws {
        self.lastError = nil
        startPollingTunnelStatus()

        if recursionCount >= 8 {
            logger.log(level: .error, "Connecting failed after 8 attempts. Last error: \(String(describing: lastError))")
            if let lastError {
                throw lastError
            } else {
                return
            }
        }

        logger.log(level: .info, "Connecting tunnel")
        status = .connecting

        guard tunnelProviderManager.isEnabled else {
            logger.log(level: .info, "Connecting. Enabling tunnel.")
            tunnelProviderManager.isEnabled = true

            do {
                try await tunnelProviderManager.saveToPreferences()
            } catch {
                self.logger.log(level: .error, "Connecting. Error saving tunnel after re-enabling: \(error)")
                self.status = .disconnected
                throw error
            }

            logger.log(level: .info, "Connecting Tunnel saved after re-enabling, invoking connect")
            try? await connect(
                recursionCount: recursionCount + 1,
                lastError: NEVPNError(NEVPNError.configurationUnknown)
            )
            return
        }

        do {
            logger.log(level: .info, "Connecting starting tunnel...")
            try tunnelProviderManager.connection.startVPNTunnel()
            logger.log(level: .info, "Connecting starting tunnel success")
            status = TunnelStatus(from: tunnelProviderManager.connection.status)
        } catch let error {
            logger.log(level: .error, "Failed to start tunnel: \(error)")
            status = .disconnected

            if let systemError = error as? NEVPNError,
               systemError.code == .configurationInvalid || systemError.code == .configurationStale {
                logger.log(level: .info, "Connecting - reloading tunnel")
                do {
                    try await tunnelProviderManager.loadFromPreferences()
                } catch {
                    logger.log(level: .error, "Connecting. Error reloading tunnel: \(error)")
                    status = .disconnected
                }
                logger.log(level: .info, "Connecting - reconnecting")
                try await connect(recursionCount: recursionCount + 1, lastError: systemError)
            } else {
                throw error
            }
        }
    }

    func disconnect() {
        logger.log(level: .info, "Disconnecting tunnel")
        stopPollingTunnelStatus()
        lastError = nil
        tunnelProviderManager.connection.stopVPNTunnel()
    }

    func updateStatus() {
        status = TunnelStatus(from: tunnelProviderManager.connection.status)
        if status == .disconnected {
            stopPollingTunnelStatus()
        }
        vpnStatusDidChange.send(self.status)
    }

    /// Send a message to the network extension.
    public func send(message: TunnelProviderMessage) async throws {
        do {
            try assertCanSendMessage()

            let data = try message.encode()
            _ = try await sendProviderMessage(with: data)
        } catch {
            logger.error("Failed to send tunnel message: \(error.localizedDescription)")
            throw error
        }
    }

    /// Send a message to the network extension decoding response.
    public func sendWithResponse<T: Decodable>(message: TunnelProviderMessage) async throws -> T {
        do {
            try assertCanSendMessage()

            if let res = try await sendProviderMessage(with: message.encode()) {
                let decoder = JSONDecoder()
                decoder.dateDecodingStrategy = .iso8601
                return try decoder.decode(T.self, from: res)
            } else {
                throw SendTunnelProviderMessageError.noData
            }
        } catch {
            logger.error("Failed to send tunnel message: \(error.localizedDescription)")
            throw error
        }
    }

    /// Asserts if IPC will be able to pass the message to the network extension.
    private func assertCanSendMessage() throws {
        let status = tunnelProviderManager.connection.status

        switch status {
        case .connecting, .connected, .reasserting:
            break

        case .invalid, .disconnected, .disconnecting:
            throw SendTunnelProviderMessageError.tunnelDown(status)

        @unknown default:
            break
        }
    }

    private func sendProviderMessage(with messageData: Data) async throws -> Data? {
        if let session = tunnelProviderManager.connection as? NETunnelProviderSession {
            return try await session.sendProviderMessageAsync(messageData)
        } else {
            logger.warning("TunnelProvider session is nil")
            throw SendTunnelProviderMessageError.noActiveTunnel
        }
    }

    // MARK: - Observation

    func observeVPNStatus() {
        vpnStatusObserver = NotificationCenter.default.publisher(for: .NEVPNStatusDidChange)
            .receive(on: DispatchQueue.main)
            .sink { [weak self] note in
                MainActor.assumeIsolated {
                    if let self, let session = note.object as? NETunnelProviderSession, session.manager == self.tunnelProviderManager {
                        self.updateStatus()
                    }
                }
            }
    }

    // MARK: - Polling

    func startPollingTunnelStatus() {
        pollingTask?.cancel()
        pollingTask = Task { [weak self] in
            while !Task.isCancelled {
                guard let self else { return }
                await pollTunnelStatus()
                try? await Task.sleep(for: .seconds(3))
            }
        }
    }

    func stopPollingTunnelStatus() {
        pollingTask?.cancel()
        pollingTask = nil
    }

    func pollTunnelStatus() async {
        do {
            let state: TunnelStateResponse = try await sendWithResponse(message: .status)
            guard !Task.isCancelled else { return }

            self.retryAttempt = state.retryAttempt
            self.afterDisconnectAction = state.afterDisconnectAction
            self.tunnelConnectingState = state.tunnelConnectingState
            self.connectionInfoData = state.connectionInfoData
            if self.connectedAt != state.connectedAt {
                self.connectedAt = state.connectedAt
            }

            let newStatus = TunnelStatus(state)
            if newStatus == .error, self.status != .error, case let .error(reason) = state {
                self.lastError = reason
            }
            if self.status != newStatus {
                self.status = newStatus
            }
        } catch {
            logger.error("Failed to poll status: \(error)")
        }
    }

    static func == (lhs: Tunnel, rhs: Tunnel) -> Bool {
        lhs.tunnelProviderManager.isEqual(rhs.tunnelProviderManager)
    }
}

enum SendTunnelProviderMessageError: LocalizedError {
    /// No data returned by network extension
    case noData

    /// System error
    case system(Error)

    /// No active tunnel is around
    case noActiveTunnel

    /// Tunnel is down or about to go down
    case tunnelDown(NEVPNStatus)

    var errorDescription: String? {
        switch self {
        case .noData:
            return "No data was returned"
        case let .system(err):
            return "System error: \(err)"
        case .noActiveTunnel:
            return "No active tunnel"
        case let .tunnelDown(status):
            return "Tunnel is down or about to go down: \(status)"
        }
    }
}
