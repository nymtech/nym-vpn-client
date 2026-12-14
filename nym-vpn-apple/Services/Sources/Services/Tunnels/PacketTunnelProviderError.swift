import Foundation

public enum PacketTunnelProviderError: String, Error {
    case failedToInitLogging
    case invalidSavedConfiguration
    case backendStartFailure
    case noCredentialDataDir
    case startAccountController
}
