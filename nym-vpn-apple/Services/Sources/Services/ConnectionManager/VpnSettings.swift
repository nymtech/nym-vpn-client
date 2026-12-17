import Combine
import Foundation
import AppSettings
import ConnectionTypes
#if os(macOS)
import NymVPNLib
#endif

/// Tunnel settings shared by iOS and macOS.
/// iOS persists them in `UserDefaults`; macOS mirrors the daemon's `VpnServiceConfig`.
@MainActor public final class VpnSettings: ObservableObject {
    @Published public internal(set) var bridgeMode: BridgeModeSetting
    @Published public internal(set) var transportPreference: TransportPreferenceSetting
    @Published public internal(set) var isStealthApiEnabled: Bool
    @Published public internal(set) var isCustomDnsEnabled: Bool
    @Published public internal(set) var customDns: [String]
    @Published public internal(set) var isAdBlockerEnabled: Bool
    @Published public internal(set) var isLanBypassEnabled: Bool
    @Published public internal(set) var isIPv6TrafficEnabled: Bool
    @Published public internal(set) var isStatisticsEnabled: Bool
    @Published public internal(set) var isSentryEnabled: Bool

#if os(iOS)
    private var cancellables = Set<AnyCancellable>()

    // Same keys and encodings `AppSettings` used with `@AppStorage`, so stored values carry over.
    init() {
        let defaults = UserDefaults.standard
        bridgeMode = defaults.string(forKey: AppSettingKey.bridgeMode.rawValue)
            .flatMap(BridgeModeSetting.init(rawValue:))
            ?? (defaults.bool(forKey: AppSettingKey.quic.rawValue) ? .on : .off)
        transportPreference = defaults.string(forKey: AppSettingKey.transportPreference.rawValue)
            .flatMap(TransportPreferenceSetting.init(rawValue:))
            ?? .auto
        isStealthApiEnabled = defaults.bool(forKey: AppSettingKey.stealthApi.rawValue)
        isCustomDnsEnabled = defaults.bool(forKey: AppSettingKey.customDnsIsEnabled.rawValue)
        customDns = defaults.string(forKey: AppSettingKey.customDns.rawValue)
            .flatMap([String].init(rawValue:))
            ?? []
        isAdBlockerEnabled = defaults.bool(forKey: AppSettingKey.isAdBlockerEnabled.rawValue)
        isLanBypassEnabled = defaults.bool(forKey: AppSettingKey.lanBypass.rawValue)
        isIPv6TrafficEnabled = defaults.object(forKey: AppSettingKey.ipv6TrafficIsEnabled.rawValue) as? Bool ?? true
        isStatisticsEnabled = defaults.bool(forKey: AppSettingKey.statistics.rawValue)
        isSentryEnabled = defaults.bool(forKey: AppSettingKey.errorReporting.rawValue)

        persist($bridgeMode, to: .bridgeMode) { $0.rawValue }
        persist($transportPreference, to: .transportPreference) { $0.rawValue }
        persist($isStealthApiEnabled, to: .stealthApi) { $0 }
        persist($isCustomDnsEnabled, to: .customDnsIsEnabled) { $0 }
        persist($customDns, to: .customDns) { $0.rawValue }
        persist($isAdBlockerEnabled, to: .isAdBlockerEnabled) { $0 }
        persist($isLanBypassEnabled, to: .lanBypass) { $0 }
        persist($isIPv6TrafficEnabled, to: .ipv6TrafficIsEnabled) { $0 }
        persist($isStatisticsEnabled, to: .statistics) { $0 }
        persist($isSentryEnabled, to: .errorReporting) { $0 }
    }
#elseif os(macOS)
    init() {
        bridgeMode = .off
        transportPreference = .auto
        isStealthApiEnabled = false
        isCustomDnsEnabled = false
        customDns = []
        isAdBlockerEnabled = false
        isLanBypassEnabled = false
        isIPv6TrafficEnabled = true
        isStatisticsEnabled = false
        isSentryEnabled = false
    }
#endif
}


#if os(macOS)
extension VpnSettings {
    /// The daemon always wins; only fields that differ are assigned so subscribers aren't notified needlessly.
    func apply(_ config: VpnServiceConfig) {
        let bridgeMode = BridgeModeSetting(config.bridgeMode)
        if self.bridgeMode != bridgeMode {
            self.bridgeMode = bridgeMode
        }

        let transportPreference = TransportPreferenceSetting(config.transportPreference)
        if self.transportPreference != transportPreference {
            self.transportPreference = transportPreference
        }

        let isStealthApiEnabled = config.frontingMode == .always
        if self.isStealthApiEnabled != isStealthApiEnabled {
            self.isStealthApiEnabled = isStealthApiEnabled
        }

        let customDnsConfig = CustomDnsConfig(from: config.customDns)
        let customDns = customDnsConfig.dnsServers.map(\.address)
        if self.customDns != customDns {
            self.customDns = customDns
        }

        let isCustomDnsEnabled = customDnsConfig.isEnabled && !customDns.isEmpty
        if self.isCustomDnsEnabled != isCustomDnsEnabled {
            self.isCustomDnsEnabled = isCustomDnsEnabled
        }

        if isAdBlockerEnabled != config.enableAdBlocking {
            isAdBlockerEnabled = config.enableAdBlocking
        }

        if isLanBypassEnabled != config.allowLan {
            isLanBypassEnabled = config.allowLan
        }

        let isIPv6TrafficEnabled = !config.disableIpv6
        if self.isIPv6TrafficEnabled != isIPv6TrafficEnabled {
            self.isIPv6TrafficEnabled = isIPv6TrafficEnabled
        }

        if isStatisticsEnabled != config.networkStats.enabled {
            isStatisticsEnabled = config.networkStats.enabled
        }
    }
}
#endif

#if os(iOS)
private extension VpnSettings {
    func persist<Value>(
        _ publisher: Published<Value>.Publisher,
        to key: AppSettingKey,
        encode: @escaping (Value) -> Any
    ) {
        publisher
            .dropFirst()
            .sink { UserDefaults.standard.set(encode($0), forKey: key.rawValue) }
            .store(in: &cancellables)
    }
}
#endif
