import Foundation
import NymVPNLib
import ConnectionTypes
import Constants
import ErrorReason
import TunnelStatus

extension GRPCManager {
    func updateApiRoute(_ route: ApiRoute) {
        apiRoute = route == .main ? nil : route
        guard tunnelStatus == .connecting, let info = connectionInfoData else { return }
        connectionInfoData = ConnectionInfoData(
            entryGatewayId: info.entryGatewayId,
            exitGatewayId: info.exitGatewayId,
            tunnelType: info.tunnelType,
            bridgeTransport: info.bridgeTransport,
            connectingRoute: apiRoute.map { ConnectingRoute($0) }
        )
    }

    func updateTunnelStatus(with state: TunnelState) {
        if case .connecting = state {} else { apiRoute = nil }

        switch state {
        case let .connected(details):
            connectedDate = Date(timeIntervalSince1970: Double(details.connectedAt))
            tunnelStatus = .connected
            connectionInfoData = ConnectionInfoData(
                entryGatewayId: details.entryGateway.id,
                exitGatewayId: details.exitGateway.id,
                tunnelType: ConnectionTunnelType(details.tunnel),
                bridgeTransport: details.tunnel.bridgeTransportName
            )
        case let .connecting(
            retryAttempt: retryAttempt,
            state: state,
            selectorFallbackState: _, // todo: must use this field
            tunnelType: tunnelType,
            connectionData: connectionData
        ):
            connectionRetryAttempt = Int(retryAttempt)
            tunnelStatus = .connecting
            tunnelConnectingState = TunnelConnectingState(with: state)
            connectionInfoData = ConnectionInfoData(
                entryGatewayId: connectionData?.entryGateway.id,
                exitGatewayId: connectionData?.exitGateway.id,
                tunnelType: ConnectionTunnelType(tunnelType),
                bridgeTransport: connectionData?.tunnel?.bridgeTransportName,
                connectingRoute: apiRoute.map { ConnectingRoute($0) }
            )
        case .disconnected:
            tunnelStatus = .disconnected
            connectionInfoData = nil
        case let .disconnecting(afterDisconnect):
            switch afterDisconnect {
            case .nothing, .error:
                tunnelStatus = .disconnecting
            case .reconnect:
                tunnelStatus = .connecting
            case .offline:
                tunnelStatus = .offline
            }
            connectionInfoData = nil
        case let .error(details):
            tunnelStatus = .error
            errorReason = ErrorReason(with: details)
        case let .offline(reconnect: reconnect):
            if reconnect {
                tunnelStatus = .offlineReconnect
            } else {
                tunnelStatus = .offline
            }
        }
    }
}

private extension ConnectionTunnelType {
    init(_ tunnelType: NymVPNLib.TunnelType) {
        switch tunnelType {
        case .mixnet:
            self = .mixnet
        case .wireguard:
            self = .wireguard
        }
    }

    init(_ data: NymVPNLib.TunnelConnectionData) {
        switch data {
        case .mixnet:
            self = .mixnet
        case .wireguard:
            self = .wireguard
        }
    }
}

private extension ConnectingRoute {
    init(_ kind: ApiRoute) {
        switch kind {
        case .main:
            self = .main
        case .front:
            self = .front
        case .relay:
            self = .relay
        }
    }
}

private extension TunnelConnectingState {
    init(with state: EstablishConnectionState) {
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
