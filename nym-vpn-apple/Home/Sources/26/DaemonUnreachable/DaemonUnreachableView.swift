#if os(macOS)
import SwiftUI
import Theme
import UIComponents

struct DaemonUnreachableView: View {
    let onOpenDaemonSettings: () -> Void

    var body: some View {
        VStack(spacing: NymSpacing.medium) {
            Image(systemName: "bolt.horizontal.circle")
                .font(.system(size: 48))
                .foregroundStyle(Color.Nym.textSecondary)
                .accessibilityHidden(true)
            Text("daemonUnreachable.title".localizedString)
                .nymTextStyle(.titleScreen)
                .multilineTextAlignment(.center)
            Text("daemonUnreachable.subtitle".localizedString)
                .nymTextStyle(.bodyDefault)
                .foregroundStyle(Color.Nym.textSecondary)
                .multilineTextAlignment(.center)
            ProgressView()
                .controlSize(.small)
            NymButton("daemonUnreachable.openSettings".localizedString, style: .primary) {
                onOpenDaemonSettings()
            }
            .padding(.top, NymSpacing.small)
        }
        .padding(NymSpacing.component)
        .frame(maxWidth: NymSpacing.drawerMaxWidth)
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .background {
            Color.Nym.background
                .ignoresSafeArea()
        }
    }
}

#if DEBUG
#Preview {
    DaemonUnreachableView(onOpenDaemonSettings: {})
}
#endif
#endif
