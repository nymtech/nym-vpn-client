#if os(macOS)
import SwiftUI

public struct FreepassCodeEntryView: View {
    private let onFinish: (FreepassOrPairingOutcome) -> Void

    @State private var redeemViewModel: RedeemCodeViewModel

    public init(onFinish: @escaping (FreepassOrPairingOutcome) -> Void) {
        self.onFinish = onFinish
        _redeemViewModel = State(wrappedValue: RedeemCodeViewModel(validator: FreepassCodeValidator()))
    }

    public var body: some View {
        RedeemCodeView(viewModel: redeemViewModel) {
            onFinish(.cancelled)
        }
        .frame(width: 420)
        .frame(minHeight: 340)
        // A redeem in flight can't be cancelled, so the sheet stays open.
        .interactiveDismissDisabled(redeemViewModel.isLoading)
        .onAppear {
            redeemViewModel.onAccepted = { [redeemViewModel] _ in
                onFinish(.freepassRedeemed(connectAfter: redeemViewModel.connectAfter))
            }
        }
    }
}
#endif
