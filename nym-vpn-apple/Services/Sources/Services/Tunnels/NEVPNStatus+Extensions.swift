import NetworkExtension

extension NEVPNStatus: @retroactive CustomDebugStringConvertible {
    public var debugDescription: String {
        switch self {
        case .invalid:
            "invalid"
        case .disconnected:
            "disconnected"
        case .connecting:
            "connecting"
        case .connected:
            "connected"
        case .reasserting:
            "reasserting"
        case .disconnecting:
            "disconnecting"
        @unknown default:
            "unknown(\(rawValue))"
        }
    }
}
