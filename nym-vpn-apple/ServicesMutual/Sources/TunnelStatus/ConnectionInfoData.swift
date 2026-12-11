public struct ConnectionInfoData: Codable, Equatable {
    public let entryGatewayId: String?
    public let exitGatewayId: String?
    public let tunnelType: ConnectionTunnelType?
    /// The exit gateway's public address.
    public let exitIp: String?

    public init(
        entryGatewayId: String?,
        exitGatewayId: String?,
        tunnelType: ConnectionTunnelType? = nil,
        exitIp: String? = nil
    ) {
        self.entryGatewayId = entryGatewayId
        self.exitGatewayId = exitGatewayId
        self.tunnelType = tunnelType
        self.exitIp = exitIp
    }
}

public enum ConnectionTunnelType: String, Codable, Sendable {
    case mixnet
    case wireguard
}
