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

    public init(messageData: Data) throws {
        let decoder = JSONDecoder()
        decoder.dateDecodingStrategy = .iso8601

        self = try decoder.decode(Self.self, from: messageData)
    }

    public func encode() throws -> Data {
        let encoder = JSONEncoder()
        encoder.dateEncodingStrategy = .iso8601

        return try encoder.encode(self)
    }
}
