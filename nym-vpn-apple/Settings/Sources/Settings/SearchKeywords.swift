import Theme

/// Hand-picked subpage settings that search reaches, per row that opens them (#7186).
/// Picked for the words people type when they look for a feature, not every label on the subpage:
/// a name that repeats the row's own title, or says nothing on its own, stays out.
/// Only controls the subpage always draws: one that shows only under a condition stays out.
enum SearchKeywords {
    /// "Includes %@": the hint a row found through a keyword shows in place of its subtitle.
    static let hintKey = "settings.search.includes"

    static let antiCensorshipKeys = ["censorship.quic.title"]
    static let mixnetTuningKeys = [
        "mixnetTuning.backgroundCoverTrafficState.title",
        "mixnetTuning.packetMixingProfile"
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
        antiCensorshipKeys + mixnetTuningKeys + proxyKeys + privacyAndDataKeys + appearanceKeys + [appIconKey, hintKey]
    }

    static var antiCensorship: [String] {
        antiCensorshipKeys.map(\.localizedString)
    }

    static var mixnetTuning: [String] {
        mixnetTuningKeys.map(\.localizedString)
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
