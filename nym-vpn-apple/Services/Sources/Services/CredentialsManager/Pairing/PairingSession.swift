#if os(iOS)
import NymVPNLib

/// Holds the account controller used for pairing, which is shut down once the session is released.
@MainActor
final class PairingSession {
    private let controller: NymAccountController
    private let closeHandle: AsyncStream<Void>.Continuation

    init(controller: NymAccountController, closeHandle: AsyncStream<Void>.Continuation) {
        self.controller = controller
        self.closeHandle = closeHandle
    }

    deinit {
        closeHandle.finish()
    }

    func startPairing() async throws -> QrUrl {
        try await controller.startPairing()
    }

    func scannedKey(_ publicKey: String) async throws -> QrPairingConfirmation {
        try await controller.scannedKey(pubKey: publicKey)
    }

    func verifiedPin(sessionId: UInt32) async throws {
        try await controller.verifiedPairingPin(sessionId: sessionId)
    }

    func cancel() async throws {
        try await controller.cancelPairingProcess()
    }

    /// Waits until the account controller is shut down.
    func close() async {
        closeHandle.finish()
        await controller.shutdownAndWait()
    }
}
#elseif os(macOS)
import GRPCManager
import NymVPNLib

/// The daemon owns the session, so there's nothing to shut down.
@MainActor
final class PairingSession {
    func startPairing() async throws -> QrUrl {
        try await GRPCManager.shared.startPairing()
    }

    func verifiedPin(sessionId: UInt32) async throws {
        try await GRPCManager.shared.verifiedPairingPin(sessionId: sessionId)
    }

    func cancel() async throws {
        try await GRPCManager.shared.cancelPairingProcess()
    }

    func close() async {}
}
#endif
