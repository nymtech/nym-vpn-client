import NymVPNLib

extension CredentialsManager {
#if os(iOS)
    var accountControllerEvents: AsyncStream<TunnelEvent> {
        accountControllerEventListener.stream
    }

    /// The account controller stays open until the session is closed or released.
    func beginPairingSession() async throws -> PairingSession {
        let (closed, closeHandle) = AsyncStream<Void>.makeStream()

        return try await withCheckedThrowingContinuation { continuation in
            Task {
                do {
                    try await withController { controller in
                        let pairingSession = PairingSession(controller: controller, closeHandle: closeHandle)

                        continuation.resume(returning: pairingSession)

                        // Keeps the controller open until the session is closed or the task is cancelled.
                        for await _ in closed {
                            break
                        }
                    }
                } catch {
                    // Nothing throws once the session is returned.
                    continuation.resume(throwing: error)
                }
            }
        }
    }
#elseif os(macOS)
    func beginPairingSession() async throws -> PairingSession {
        PairingSession()
    }
#endif
}
