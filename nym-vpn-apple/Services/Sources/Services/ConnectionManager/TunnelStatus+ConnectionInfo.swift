import Foundation
import NymVPNLib
import TunnelStatus

extension TunnelStatus {
    var connectionData: ConnectionInfoData? {
        switch self {
        case let .connecting(connState):
            return connState?.connectionData.map(ConnectionInfoData.init)

        case let .connected(connectionData):
            return connectionData.map(ConnectionInfoData.init)

        default:
            return nil
        }
    }

    var establishConnectionState: EstablishConnectionState? {
        switch self {
        case let .connecting(connState):
            return connState?.state
        default:
            return nil
        }
    }

    var connectedAt: Date? {
        switch self {
        case let .connected(connectionData):
            return connectionData?.connectedAtDate
        default:
            return nil
        }
    }
}
