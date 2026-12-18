import NymVPNLib

public extension MixnetTuningConfig {
    /// The core's defaults.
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
