import SwiftUI
import Theme
import UIComponents

/// Hidden when `exitIp` is nil; fades in and out with the connection.
struct ExitIpPill: View {
    let exitIp: String?

    var body: some View {
        ZStack {
            if let exitIp {
                Pill(label: "homePill.exitIp".localizedString, value: exitIp)
                    .transition(.opacity)
            }
        }
        .animation(.easeInOut(duration: 0.3), value: exitIp)
    }
}
