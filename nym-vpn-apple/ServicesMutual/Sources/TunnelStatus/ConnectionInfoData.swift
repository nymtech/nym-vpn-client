import NymVPNLib

public struct ConnectionInfoData: Codable, Equatable {
    public let entryGatewayId: String?
    public let exitGatewayId: String?
    public let tunnelType: TunnelType?
    /// The exit gateway's public address.
    public let exitIp: String?

    public init(
        entryGatewayId: String?,
        exitGatewayId: String?,
        tunnelType: TunnelType? = nil,
        exitIp: String? = nil
    ) {
        self.entryGatewayId = entryGatewayId
        self.exitGatewayId = exitGatewayId
        self.tunnelType = tunnelType
        self.exitIp = exitIp
    }
}

public extension TunnelConnectionData {
    var tunnelType: TunnelType {
        switch self {
        case .mixnet:
            return .mixnet
        case .wireguard:
            return .wireguard
        }
    }
}
