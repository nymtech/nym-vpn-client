#if os(iOS)
import Foundation
import ConnectionTypes
import TunnelStatus

/// Transport delivering raw messages to the network extension.
@MainActor public protocol TunnelProviderMessageSender {
    func sendProviderMessage(with messageData: Data) async throws -> Data?
}

extension Tunnel: TunnelProviderMessageSender {}

/// High level interface to the network extension, mirroring the daemon `RpcClient` used on macOS.
@MainActor public struct TunnelProviderRpc {
    private let sender: any TunnelProviderMessageSender

    public init(sender: any TunnelProviderMessageSender) {
        self.sender = sender
    }

    public func getTunnelState() async throws -> TunnelStatus {
        try await sendRequest(.status)
    }

    public func setProfile(_ profile: ConnectionProfile) async throws {
        try await sendRequest(.setProfile(profile))
    }

    public func setCustomDns(_ dnsServers: [String]) async throws {
        try await sendRequest(.setCustomDns(dnsServers))
    }

    public func setEnableCustomDns(_ enabled: Bool) async throws {
        try await sendRequest(.setEnableCustomDns(enabled))
    }

    public func setEnableTwoHop(_ enabled: Bool) async throws {
        try await sendRequest(.setEnableTwoHop(enabled))
    }

    public func setEnableAdBlocking(_ enabled: Bool) async throws {
        try await sendRequest(.setEnableAdBlocking(enabled))
    }

    public func setBridgeMode(_ bridgeMode: BridgeModeSetting) async throws {
        try await sendRequest(.setBridgeMode(bridgeMode))
    }

    public func setEntryPoint(_ entryPoint: EntryGateway) async throws {
        try await sendRequest(.setEntryPoint(entryPoint))
    }

    public func setExitPoint(_ exitPoint: ExitRouter) async throws {
        try await sendRequest(.setExitPoint(exitPoint))
    }

    public func setFrontingModeEnabled(_ enabled: Bool) async throws {
        try await sendRequest(.setFrontingModeEnabled(enabled))
    }

    public func setTransportPreference(_ preference: TransportPreferenceSetting) async throws {
        try await sendRequest(.setTransportPreference(preference))
    }

    public func setDisableIpv6(_ disabled: Bool) async throws {
        try await sendRequest(.setDisableIpv6(disabled))
    }

    public func setMixnetTrafficConfig(_ config: MixnetTuningConfig) async throws {
        try await sendRequest(.setMixnetTrafficConfig(config))
    }

    public func setEnableGatewayIndependence(_ enabled: Bool) async throws {
        try await sendRequest(.setGatewayIndependence(enabled))
    }

    public func setGatewayIndependenceNotifications(_ enabled: Bool) async throws {
        try await sendRequest(.setGatewayIndependenceNotifications(enabled))
    }

    public func setNetworkStatisticsEnabled(_ enabled: Bool) async throws {
        try await sendRequest(.setNetworkStatisticsEnabled(enabled))
    }

    private func sendRequest(_ message: TunnelProviderMessage) async throws {
        let _: EmptyTunnelProviderReply = try await sendRequest(message)
    }

    private func sendRequest<Value: Codable>(_ message: TunnelProviderMessage) async throws -> Value {
        guard let data = try await sender.sendProviderMessage(with: message.encode()) else {
            throw SendTunnelProviderMessageError.noData
        }
        switch try TunnelProviderReply<Value>(replyData: data) {
        case let .success(value):
            return value
        case let .failure(message):
            throw TunnelProviderRpcError.commandFailed(message)
        }
    }
}

public enum TunnelProviderRpcError: LocalizedError {
    case commandFailed(String)

    public var errorDescription: String? {
        switch self {
        case let .commandFailed(message):
            "Tunnel command failed: \(message)"
        }
    }
}
#endif
