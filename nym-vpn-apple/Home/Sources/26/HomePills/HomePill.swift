import ConnectionTypes
import Settings
import Theme

/// A setting that is off its default, shown on the home screen.
enum HomePill: Hashable {
    case bridge(mode: BridgeModeSetting, transport: TransportPreferenceSetting)
    case tuning
#if os(macOS)
    case splitTunnel(apps: Int)
    case excluded(regions: Int)
#endif
    case dns

    /// The settings behind the pills.
    struct Inputs {
        var isTwoHop = true
        var bridgeMode = BridgeModeSetting.off
        var transport = TransportPreferenceSetting.auto
        var mixnetTuning = MixnetTuningConfig.defaults
        var bypassedApps = 0
        var geoExclusion = GeoExclusionConfig()
        var isCustomDnsEnabled = false
    }

    /// The pills in display order. Bridge is dVPN only, Tuning Mixnet only.
    static func pills(for inputs: Inputs) -> [HomePill] {
        var pills: [HomePill] = []
        if inputs.isTwoHop {
            if inputs.bridgeMode != .off {
                pills.append(.bridge(mode: inputs.bridgeMode, transport: inputs.transport))
            }
        } else if !inputs.mixnetTuning.isDefault {
            pills.append(.tuning)
        }
#if os(macOS)
        if inputs.bypassedApps > 0 {
            pills.append(.splitTunnel(apps: inputs.bypassedApps))
        }
        if inputs.geoExclusion.isEnabled {
            pills.append(.excluded(regions: inputs.geoExclusion.excludedCountries.count))
        }
#endif
        if inputs.isCustomDnsEnabled {
            pills.append(.dns)
        }
        return pills
    }

    var label: String {
        switch self {
        case .bridge:
            "homePill.bridge".localizedString
        case .tuning:
            "homePill.tuning".localizedString
#if os(macOS)
        case .splitTunnel:
            "homePill.splitTunnel".localizedString
        case .excluded:
            "homePill.excluded".localizedString
#endif
        case .dns:
            "homePill.dns".localizedString
        }
    }

    var value: String {
        switch self {
        case let .bridge(mode, transport):
            Self.bridgeValue(mode: mode, transport: transport)
        case .tuning, .dns:
            "homePill.custom".localizedString
#if os(macOS)
        case let .splitTunnel(apps):
            "homePill.apps".localizedPlural(apps)
        case let .excluded(regions):
            "homePill.regions".localizedPlural(regions)
#endif
        }
    }

    /// The Settings page the pill opens, and the row highlighted on the way back.
    var destination: (link: SettingLink, highlight: SettingsHighlight) {
        switch self {
        case .bridge:
            (.censorship, .censorship)
        case .tuning:
            (.mixnetTuning, .mixnetTuning)
#if os(macOS)
        case .splitTunnel:
            (.splitTunnel, .splitTunnel)
        case .excluded:
            (.geoExclusion, .geoExclusion)
#endif
        case .dns:
            (.dns, .dns)
        }
    }

    /// A pinned transport shows only with bridges on; otherwise "Auto".
    private static func bridgeValue(mode: BridgeModeSetting, transport: TransportPreferenceSetting) -> String {
        guard mode == .on else {
            return "censorship.bridge.auto.label".localizedString
        }
        switch transport {
        case .auto:
            return "censorship.transport.auto".localizedString
        case .quic:
            return "censorship.transport.quic".localizedString
        case .tls:
            return "censorship.transport.tls".localizedString
        case .ssh:
            return "censorship.transport.ssh".localizedString
        }
    }
}
