import Theme

/// Subpage settings that search reaches through the row that opens them; only controls the subpage always shows.
/// The bridge transports (QUIC, TLS, SSH) are the exception: they name the feature, so they lead to the
/// page where bridges are turned on even while the transport picker is hidden.
enum SearchKeywords {
    static let hintKey = "settings.search.includes"

    static let antiCensorshipKeys = [
        "censorship.quic.title",
        "censorship.transport.quic",
        "censorship.transport.tls",
        "censorship.transport.ssh"
    ]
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
