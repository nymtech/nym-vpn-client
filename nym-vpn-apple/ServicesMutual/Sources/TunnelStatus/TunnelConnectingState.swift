import NymVPNLib

public enum TunnelConnectingState: Int, Codable {
    case resolvingApiAddresses
    case awaitingAccountReadiness
    case awaitingCredentialsAvailability
    case refreshingGateways
    case selectingGateways
    case registeringWithGateways
    case connectingTunnel
    case unrecognized

    public var localizedStringKey: String {
        "tunnelConnectingState.\(self)"
    }
}

public extension TunnelConnectingState {
    init(_ state: EstablishConnectionState) {
        switch state {
        case .resolvingApiAddresses:
            self = .resolvingApiAddresses
        case .awaitingAccountReadiness:
            self = .awaitingAccountReadiness
        case .awaitingCredentialsAvailability:
            self = .awaitingCredentialsAvailability
        case .refreshingGateways:
            self = .refreshingGateways
        case .selectingGateways:
            self = .selectingGateways
        case .registeringWithGateways:
            self = .registeringWithGateways
        case .connectingTunnel:
            self = .connectingTunnel
        }
    }
}
