import Foundation
import NetworkExtension

public enum TunnelsManagerError: LocalizedError {
    case emptyName
    case alreadyExists
    case tunnelList(error: Error)
    case addTunnel(error: Error)
    case modifyTunnel(error: Error)
    case removeTunnel(error: Error)

    public var errorDescription: String? {
        switch self {
        case .addTunnel(let error) where isVPNPermissionDenied(error):
            String(
                localized: "error.vpnPermissionDenied",
                defaultValue: "VPN permission was not granted. Please allow the VPN configuration to connect.",
                bundle: .main
            )
        case .addTunnel(let error), .tunnelList(let error), .modifyTunnel(let error), .removeTunnel(let error):
            error.localizedDescription
        case .emptyName, .alreadyExists:
            String(
                localized: "error.unexpected",
                defaultValue: "An unexpected error occurred.",
                bundle: .main
            )
        }
    }
}


private func isVPNPermissionDenied(_ error: Error) -> Bool {
    guard let error = error as? NEVPNError else { return false }

    return error.code == .configurationReadWriteFailed
}
