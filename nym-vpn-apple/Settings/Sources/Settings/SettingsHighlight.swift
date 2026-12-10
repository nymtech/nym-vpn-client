/// The Settings row to highlight when a home pill opened its page.
public enum SettingsHighlight: Hashable {
    case censorship
    case mixnetTuning
    case dns
#if os(macOS)
    case splitTunnel
    case geoExclusion
#endif
}
