import ConnectionTypes
import NymVPNLib
import TunnelStatus

extension ConnectionInfoData {
    init(_ data: ConnectionData) {
        self.init(
            entryGatewayId: data.entryGateway.id,
            exitGatewayId: data.exitGateway.id,
            tunnelType: data.tunnel.tunnelType,
            bridgeTransport: data.tunnel.bridgeTransportName
        )
    }

    init(_ data: EstablishConnectionData) {
        self.init(
            entryGatewayId: data.entryGateway.id,
            exitGatewayId: data.exitGateway.id,
            tunnelType: data.tunnel?.tunnelType,
            bridgeTransport: data.tunnel?.bridgeTransportName
        )
    }
}
