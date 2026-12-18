import Foundation
import NymVPNLib
import ErrorReason
import TunnelStatus

extension GRPCManager {
    func updateTunnelStatus(with state: TunnelState) {
        tunnelStatus = TunnelStatus(state)
        if case let .error(details) = state {
            errorReason = ErrorReason(with: details)
        }
    }
}
