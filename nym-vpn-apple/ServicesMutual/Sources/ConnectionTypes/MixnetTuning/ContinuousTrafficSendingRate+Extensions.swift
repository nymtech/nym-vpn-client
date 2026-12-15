import NymVPNLib

extension ContinuousTrafficSendingRate {
    public init(fromValue value: UInt32?) {
        guard let value else {
            self = MixnetTrafficDefaults().defaultContinuousTraffic()
            return
        }
        switch value {
        case 30:
            self = .ms30
        case 20:
            self = MixnetTrafficDefaults().defaultContinuousTraffic()
        case 10:
            self = .ms10
        default:
            self = MixnetTrafficDefaults().defaultContinuousTraffic()
        }
    }

    public var uiThroughput: String {
        switch self {
        case .ms30:
            "0.7"
        case .ms20:
            "1"
        case .ms10:
            "2"
        }
    }
}
