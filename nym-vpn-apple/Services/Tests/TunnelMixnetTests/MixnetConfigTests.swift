#if os(macOS)
import ConnectionTypes
import Foundation
import Testing
@testable import TunnelMixnet

@Suite struct MixnetConfigTests {
    private func json(bridge: [String: Any]) throws -> Data {
        let encoder = JSONEncoder()
        var object: [String: Any] = [
            "entryGateway": try JSONSerialization.jsonObject(with: encoder.encode(EntryGateway.random)),
            "exitRouter": try JSONSerialization.jsonObject(with: encoder.encode(ExitRouter.random)),
            "mixnetTuning": ["backgroundTraffic": 0, "continuousTraffic": 1, "disablePoissonRate": false],
            "isTwoHopEnabled": true,
            "isStealthApiEnabled": false,
            "isAdBlockingEnabled": false,
            "isErrorReportingEnabled": false,
            "isStatisticsEnabled": false,
            "isLanBypassEnabled": false,
            "name": "NymVPN"
        ]
        object.merge(bridge) { _, new in new }
        return try JSONSerialization.data(withJSONObject: object)
    }

    @Test(arguments: [(true, BridgeModeSetting.on), (false, BridgeModeSetting.off)])
    func legacyQuicFlagBecomesBridgeMode(legacyQuic: Bool, expected: BridgeModeSetting) throws {
        let config = try MixnetConfig.from(jsonData: json(bridge: ["isQuicEnabled": legacyQuic]))
        #expect(config.bridgeMode == expected)
    }

    @Test func bridgeModeWinsOverLegacyQuicFlag() throws {
        let config = try MixnetConfig.from(jsonData: json(bridge: ["bridgeMode": "auto", "isQuicEnabled": false]))
        #expect(config.bridgeMode == .auto)
    }

    @Test func missingBridgeSettingFailsToDecode() throws {
        let data = try json(bridge: [:])
        #expect(throws: DecodingError.self) {
            try MixnetConfig.from(jsonData: data)
        }
    }

    @Test func missingTransportPreferenceDefaultsToAuto() throws {
        let config = try MixnetConfig.from(jsonData: json(bridge: ["bridgeMode": "auto", "isQuicEnabled": false]))
        #expect(config.transportPreference == .auto)
    }
}
#endif
