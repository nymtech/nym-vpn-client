import NymVPNLib

public extension MixnetTuningConfig {
    /// The core's defaults; Restore default settings and the home Tuning pill compare against these.
    static var defaults: MixnetTuningConfig {
        let defaults = MixnetTrafficDefaults()
        return MixnetTuningConfig(
            backgroundTraffic: defaults.defaultBackgroundTraffic(),
            continuousTraffic: defaults.defaultContinuousTraffic(),
            dissablePoissonRate: defaults.defaultDisablePoissionRate(),
            averagePacketDelay: Int(defaults.defaultMixingDelay().defaultValue)
        )
    }

    var isDefault: Bool {
        self == .defaults
    }
}
