public struct ConnectionInfoData: Codable, Equatable {
    public let entryGatewayId: String?
    public let exitGatewayId: String?
    public let tunnelType: ConnectionTunnelType?
    public let bridgeTransport: String?
    public let connectingRoute: ConnectingRoute?

    public init(
        entryGatewayId: String?,
        exitGatewayId: String?,
        tunnelType: ConnectionTunnelType? = nil,
        bridgeTransport: String? = nil,
        connectingRoute: ConnectingRoute? = nil
    ) {
        self.entryGatewayId = entryGatewayId
        self.exitGatewayId = exitGatewayId
        self.tunnelType = tunnelType
        self.bridgeTransport = bridgeTransport
        self.connectingRoute = connectingRoute
    }
}

public enum ConnectionTunnelType: String, Codable, Sendable {
    case mixnet
    case wireguard
}

public enum ConnectingRoute: String, Codable, Sendable {
    case main
    case front
    case relay

    public var localizedStringKey: String? {
        self == .main ? nil : "connectingRoute.\(self)"
    }
}
