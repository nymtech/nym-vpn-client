import NymVPNLib

extension BackgroundCoverTrafficRate {
    public init(fromValue value: UInt32?) {
        guard let value else {
            self = MixnetTrafficDefaults().defaultBackgroundTraffic()
            return
        }
        switch value {
        case 200:
            self = MixnetTrafficDefaults().defaultBackgroundTraffic()
        case 40:
            self = .ms40
        case 20:
            self = .ms20
        case 10:
            self = .ms10
        default:
            self = MixnetTrafficDefaults().defaultBackgroundTraffic()
        }
    }
}
