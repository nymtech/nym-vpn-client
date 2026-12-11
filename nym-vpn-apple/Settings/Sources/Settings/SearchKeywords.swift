import Theme

/// Hand-picked subpage settings that search reaches, per row that opens them (#7186).
/// Picked for the words people type when they look for a feature, not every label on the subpage:
/// a name that repeats the row's own title, or says nothing on its own, stays out.
/// A keyword counts only while its control is drawn on the subpage, so state-gated ones take that state.
enum SearchKeywords {
    /// "Includes %@": the hint a row found through a keyword shows in place of its subtitle.
    static let hintKey = "settings.search.includes"

    /// Always drawn on Anti-censorship.
    static let antiCensorshipKeys = ["censorship.quic.title"]
    /// Drawn on Anti-censorship only while bridge mode is not off (`CensorshipView`).
    static let bridgeTransportKeys = [
        "censorship.transport.tls",
        "censorship.transport.quic",
        "censorship.transport.ssh",
        "censorship.transport.title"
    ]
    static let mixnetTuningKeys = [
        "mixnetTuning.backgroundCoverTrafficState.title",
        "mixnetTuning.packetMixingProfile"
    ]
    /// Drawn on Geo-exclusion only while it is enabled (`GeoExclusionView`).
    static let geoExclusionEnabledKeys = [
        "geoExclusion.socks5Port",
        "geoExclusion.excludedRegions"
    ]
    static let proxyKeys = [
        "proxy.socks5.proxyTitle",
        "proxy.httpRpc.proxyTitle"
    ]
    static let privacyAndDataKeys = [
        "welcomeOptIns.monitoring.title",
        "settings.diagnosticTool"
    ]
    static let appearanceKeys = ["darkThemeTitle", "lightThemeTitle", "settings.language"]
    /// iOS only: the macOS Appearance subpage has no app icon.
    static let appIconKey = "settings.appIcon"

    /// Every catalog key search reads, on any platform.
    static var allKeys: [String] {
        bridgeTransportKeys + antiCensorshipKeys + mixnetTuningKeys + geoExclusionEnabledKeys + proxyKeys
            + privacyAndDataKeys + appearanceKeys + [appIconKey, hintKey]
    }

    static func antiCensorship(isBridgeModeOn: Bool) -> [String] {
        ((isBridgeModeOn ? bridgeTransportKeys : []) + antiCensorshipKeys).map(\.localizedString)
    }

    static var mixnetTuning: [String] {
        mixnetTuningKeys.map(\.localizedString)
    }

    static func geoExclusion(isEnabled: Bool) -> [String] {
        isEnabled ? geoExclusionEnabledKeys.map(\.localizedString) : []
    }

    static var proxy: [String] {
        proxyKeys.map(\.localizedString)
    }

    static var privacyAndData: [String] {
        privacyAndDataKeys.map(\.localizedString)
    }

    static var appearance: [String] {
        var keys = appearanceKeys
#if os(iOS)
        keys.append(appIconKey)
#endif
        return keys.map(\.localizedString)
    }
}
