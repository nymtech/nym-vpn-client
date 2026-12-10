public struct ConnectionInfoData: Codable, Equatable {
    public let entryGatewayId: String?
    public let exitGatewayId: String?
    public let tunnelType: ConnectionTunnelType?
    public let bridgeTransport: String?
    /// The exit gateway's public address.
    public let exitIp: String?

    public init(
        entryGatewayId: String?,
        exitGatewayId: String?,
        tunnelType: ConnectionTunnelType? = nil,
        bridgeTransport: String? = nil,
        exitIp: String? = nil
    ) {
        self.entryGatewayId = entryGatewayId
        self.exitGatewayId = exitGatewayId
        self.tunnelType = tunnelType
        self.bridgeTransport = bridgeTransport
        self.exitIp = exitIp
    }
}

public enum ConnectionTunnelType: String, Codable, Sendable {
    case mixnet
    case wireguard
}
