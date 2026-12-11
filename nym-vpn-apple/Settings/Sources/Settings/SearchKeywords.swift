import Theme

/// Hand-picked subpage settings that search reaches, per row that opens them (#7186).
/// Picked for the words people type when they look for a feature, not every label on the subpage:
/// a name that repeats the row's own title, or says nothing on its own, stays out.
/// Only controls the subpage always draws are listed; one shown only under a condition stays out.
/// One exception: Dark theme and Light theme sit one tap deeper, on the Display theme picker, by product choice.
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

    /// Title key of each row that opens a subpage, with the keyword keys of that subpage.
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

    /// Localized keywords by localized row title, read in the current language on every call.
    /// Two titles that translate alike share their keywords instead of trapping.
    static var byRowTitle: [String: [String]] {
        Dictionary(
            keysByRowTitleKey.map { titleKey, keys in
                (titleKey.localizedString, keys.map(\.localizedString))
            },
            uniquingKeysWith: +
        )
    }
}
