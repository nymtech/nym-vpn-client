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
        "settings.diagnosticTool"
    ]
    static let appearanceKeys = ["darkThemeTitle", "lightThemeTitle", "settings.language"]
    /// iOS only: the macOS Appearance subpage has no app icon.
    static let appIconKey = "settings.appIcon"

    static var keysByRowTitleKey: [String: [String]] {
        var appearance = appearanceKeys
#if os(iOS)
        appearance.append(appIconKey)
#endif
        return [
            "settings.censorship.title": antiCensorshipKeys,
            "settings.mixnetTuning.title": mixnetTuningKeys,
            "settings.proxy.title": proxyKeys,
            "settings.privacyAndData": privacyAndDataKeys,
            "settings.appearance": appearance
        ]
    }

    /// Localized keywords by localized row title; titles that translate alike share keywords.
    static var byRowTitle: [String: [String]] {
        Dictionary(
            keysByRowTitleKey.map { titleKey, keys in
                (titleKey.localizedString, keys.map(\.localizedString))
            },
            uniquingKeysWith: +
        )
    }
}
