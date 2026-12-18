import Theme

/// Subpage settings that search reaches through the row that opens them; only controls the subpage always shows.
enum SearchKeywords {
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
        "settings.diagnosticTool.run"
    ]
    static let appearanceKeys = ["darkThemeTitle", "lightThemeTitle", "settings.language"]
    /// iOS only: the macOS Appearance subpage has no app icon.
    static let appIconKey = "settings.appIcon"

    static var antiCensorship: [String] { localized(antiCensorshipKeys) }
    static var mixnetTuning: [String] { localized(mixnetTuningKeys) }
    static var proxy: [String] { localized(proxyKeys) }
    static var privacyAndData: [String] { localized(privacyAndDataKeys) }
    static var appearance: [String] {
#if os(iOS)
        localized(appearanceKeys + [appIconKey])
#else
        localized(appearanceKeys)
#endif
    }

    private static func localized(_ keys: [String]) -> [String] {
        keys.map(\.localizedString)
    }
}
