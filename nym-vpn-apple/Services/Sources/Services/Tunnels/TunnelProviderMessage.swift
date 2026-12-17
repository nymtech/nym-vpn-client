import Foundation
import ConnectionTypes

public enum TunnelProviderMessage: Codable {
    case status
    case setProfile(ConnectionProfile)
    case setCustomDns([String])
    case setEnableCustomDns(Bool)
    case setEnableTwoHop(Bool)
    case setEnableAdBlocking(Bool)
    case setBridgeMode(BridgeModeSetting)
    case setEntryPoint(EntryGateway)
    case setExitPoint(ExitRouter)
    case setFrontingModeEnabled(Bool)
    case setTransportPreference(TransportPreferenceSetting)
    case setDisableIpv6(Bool)
    case setMixnetTrafficConfig(MixnetTuningConfig)
    case setGatewayIndependence(Bool)
    case setGatewayIndependenceNotifications(Bool)
    case setNetworkStatisticsEnabled(Bool)

    public init(messageData: Data) throws {
        self = try makeDecoder().decode(Self.self, from: messageData)
    }

    public func encode() throws -> Data {
        try makeEncoder().encode(self)
    }
}

/// Network extension reply to a message.
public enum TunnelProviderReply<Value: Codable>: Codable {
    case success(Value)
    case failure(String)

    public init(replyData: Data) throws {
        self = try makeDecoder().decode(Self.self, from: replyData)
    }

    public func encode() throws -> Data {
        try makeEncoder().encode(self)
    }
}

/// Reply value for messages that produce no result.
public struct EmptyTunnelProviderReply: Codable {
    public init() {}
}

private func makeDecoder() -> JSONDecoder {
    let decoder = JSONDecoder()
    decoder.dateDecodingStrategy = .iso8601
    return decoder
}

private func makeEncoder() -> JSONEncoder {
    let encoder = JSONEncoder()
    encoder.dateEncodingStrategy = .iso8601
    return encoder
}
