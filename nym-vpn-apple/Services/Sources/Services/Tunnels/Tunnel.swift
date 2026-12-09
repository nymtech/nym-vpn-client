import Combine
import NetworkExtension
import SwiftUI
import Logging
import TunnelStatus

@MainActor public final class Tunnel {
    let tunnelProviderManager: NETunnelProviderManager

    private var logger: Logger
    private var vpnStatusObserver: AnyCancellable?

    public let status: CurrentValueSubject<NEVPNStatus, Never>

    public var onDemandEnabled: Bool {
        tunnelProviderManager.isOnDemandEnabled
    }

    public init(tunnelProviderManager: NETunnelProviderManager) {
        self.tunnelProviderManager = tunnelProviderManager
        self.status = .init(tunnelProviderManager.connection.status)
        self.logger = Logger(label: "Tunnel")

        observeVPNStatus()
    }

    public convenience init() {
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
        tunnelProviderManager.protocolConfiguration?.enforceRoutes = true
        tunnelProviderManager.protocolConfiguration?.excludeLocalNetworks = exclude
    }

    public func saveToPreferences() async throws {
        try await tunnelProviderManager.saveToPreferences()

        // Newly created tunnels must be reloaded to obtain the persistent reference to `NETunnelProviderManager`
        // and start receiving VPN status events. This is harmless for existing tunnels.
        try await tunnelProviderManager.loadFromPreferences()
    }

    func connect() async throws {
        logger.log(level: .info, "Connect tunnel")

        do {
            try tunnelProviderManager.connection.startVPNTunnel()
        } catch let error {
            logger.error("Failed to start tunnel: \(error)")

            throw error
        }
    }

    func disconnect() {
        logger.log(level: .info, "Disconnect tunnel")
        tunnelProviderManager.connection.stopVPNTunnel()
    }

    /// Send a message to the network extension.
    public func send(message: TunnelProviderMessage) async throws {
        do {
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

    /// Send raw message data to the network extension.
    public func sendProviderMessage(with messageData: Data) async throws -> Data? {
        try assertCanSendMessage()

        if let session = tunnelProviderManager.connection as? NETunnelProviderSession {
            return try await session.sendProviderMessageAsync(messageData)
        } else {
            logger.warning("TunnelProvider session is nil")
            throw SendTunnelProviderMessageError.noActiveTunnel
        }
    }

    // MARK: - Observation

    func observeVPNStatus() {
        vpnStatusObserver = NotificationCenter.default.publisher(for: .NEVPNStatusDidChange, object: tunnelProviderManager.connection)
            .receive(on: DispatchQueue.main)
            .sink { [weak self] note in
                if let session = note.object as? NETunnelProviderSession {
                    self?.status.send(session.status)
                }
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
