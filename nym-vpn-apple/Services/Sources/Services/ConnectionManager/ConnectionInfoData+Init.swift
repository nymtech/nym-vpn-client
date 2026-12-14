import ConnectionTypes
import NymVPNLib
import TunnelStatus

extension ConnectionInfoData {
    init(_ data: ConnectionData) {
        self.init(
            entryGatewayId: data.entryGateway.id,
            exitGatewayId: data.exitGateway.id,
            tunnelType: data.tunnel.tunnelType,
            exitIp: data.tunnel.exitIp
        )
    }

    init(_ data: EstablishConnectionData) {
        self.init(
            entryGatewayId: data.entryGateway.id,
            exitGatewayId: data.exitGateway.id,
            tunnelType: data.tunnel?.tunnelType
        )
    }
}
