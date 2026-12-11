import Theme

/// Hand-picked subpage settings that search reaches, per row that opens them (#7186).
/// Picked for the words people type when they look for a feature, not every label on the subpage:
/// a name that repeats the row's own title, or says nothing on its own, stays out.
enum SearchKeywords {
    static var antiCensorship: [String] {
        [
            "censorship.transport.tls",
            "censorship.transport.quic",
            "censorship.transport.ssh",
            "censorship.transport.title",
            "censorship.quic.title"
        ].map(\.localizedString)
    }

    static var mixnetTuning: [String] {
        [
            "mixnetTuning.backgroundCoverTrafficState.title",
            "mixnetTuning.packetMixingProfile"
        ].map(\.localizedString)
    }

    static var geoExclusion: [String] {
        [
            "geoExclusion.socks5Port",
            "geoExclusion.excludedRegions"
        ].map(\.localizedString)
    }

    static var proxy: [String] {
        [
            "proxy.socks5.proxyTitle",
            "proxy.httpRpc.proxyTitle"
        ].map(\.localizedString)
    }

    static var privacyAndData: [String] {
        [
            "welcomeOptIns.monitoring.title",
            "settings.diagnosticTool"
        ].map(\.localizedString)
    }

    static var appearance: [String] {
        var keys = ["darkThemeTitle", "lightThemeTitle", "settings.language"]
#if os(iOS)
        keys.append("settings.appIcon")
#endif
        return keys.map(\.localizedString)
    }
}
