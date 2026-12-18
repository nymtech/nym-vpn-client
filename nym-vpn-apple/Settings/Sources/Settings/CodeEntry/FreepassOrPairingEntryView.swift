#if os(iOS)
import SwiftUI
import CredentialsManager
import Theme
import UIComponents

public struct FreepassOrPairingEntryView: View {
    private enum Step {
        case scanner
        case typedEntry
        case pairing
    }

    private let onFinish: (FreepassOrPairingOutcome) -> Void

    @ObservedObject private var pairingManager = PairingManager.shared
    @State private var step: Step
    @State private var isTypedEntryPresented = false
    @State private var validator: ScannedCodeRouter
    @State private var redeemViewModel: RedeemCodeViewModel

    public init(startsWithScanner: Bool, onFinish: @escaping (FreepassOrPairingOutcome) -> Void) {
        self.onFinish = onFinish
        let validator = ScannedCodeRouter()
        _validator = State(wrappedValue: validator)
        _redeemViewModel = State(wrappedValue: RedeemCodeViewModel(validator: validator))
        _step = State(wrappedValue: startsWithScanner && QRScanner.isSupported ? .scanner : .typedEntry)
    }

    public var body: some View {
        content
            .hidesWhenCaptured()
            .onAppear {
                redeemViewModel.onAccepted = { onAccepted($0) }
            }
            .onDisappear {
                // Leaving ends a session that hasn't signed in.
                guard step == .pairing, pairingManager.state != .signedIn else { return }
                Task { await pairingManager.cancel() }
            }
    }
}

private extension FreepassOrPairingEntryView {
    @ViewBuilder
    var content: some View {
        switch step {
        case .scanner:
            QRScanner(
                validator: validator,
                secondaryAction: QRScanAction(label: "redeemCode.enterInstead".localizedString) {
                    isTypedEntryPresented = true
                },
                isPaused: isTypedEntryPresented,
                bottomContent: { isEnabled in
                    AnyView(
                        NymCheckbox(
                            "qrScanner.connectWhenDone".localizedString,
                            isOn: $redeemViewModel.connectAfter,
                            isEnabled: isEnabled,
                            labelColor: .white
                        )
                    )
                },
                onResult: { result in
                    guard let code = ScannedQRCode.parse(result.contents) else { return }
                    onAccepted(code)
                },
                onClose: { onFinish(.cancelled) }
            )
            .sheet(
                isPresented: $isTypedEntryPresented,
                onDismiss: { redeemViewModel.reset() },
                content: {
                    RedeemCodeView(viewModel: redeemViewModel) {
                        isTypedEntryPresented = false
                    }
                    .presentationDetents([.medium, .large])
                    // A redeem in flight can't be cancelled, so the sheet stays open.
                    .interactiveDismissDisabled(redeemViewModel.isLoading)
                    .hidesWhenCaptured()
                }
            )
        case .typedEntry:
            RedeemCodeView(viewModel: redeemViewModel) {
                onFinish(.cancelled)
            }
        case .pairing:
            PairingSignInView(
                pairingManager: pairingManager,
                onSignedIn: { onFinish(.pairingSignedIn(connectAfter: redeemViewModel.connectAfter)) },
                onBack: {
                    Task { await pairingManager.cancel() }
                    onFinish(.cancelled)
                }
            )
        }
    }

    func onAccepted(_ code: ScannedQRCode) {
        switch code {
        case .freepass:
            onFinish(.freepassRedeemed(connectAfter: redeemViewModel.connectAfter))
        case .pairing:
            isTypedEntryPresented = false
            step = .pairing
        }
    }
}
#endif
