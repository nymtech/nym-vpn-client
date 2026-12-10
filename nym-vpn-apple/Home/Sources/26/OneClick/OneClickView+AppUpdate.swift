import SwiftUI
import ConfigurationManager
import Constants
import ExternalLinkManager

extension OneClickView {
    var appUpdatePresented: Binding<Bool> {
        Binding(
            get: {
                _ = appUpdateGeneration
                guard configuration.showsAppUpdatePrompt else { return false }
                // A required update waits for an active connection to end, so Disconnect and Stop stay reachable.
                return configuration.blocksConnectForAppUpdate
                    ? ![.connecting, .connected, .stop, .blocked].contains(viewModel.connectState)
                    : !configuration.appUpdatePromptDismissed
            },
            set: { presented in
                guard !presented else { return }
                if configuration.blocksConnectForAppUpdate {
                    appUpdateGeneration += 1
                } else {
                    configuration.appUpdatePromptDismissed = true
                }
            }
        )
    }

    func openUpdatePage() {
#if os(iOS)
        let link = Constants.appStoreLink
#else
        let link = Constants.downloadLinkMacOS
#endif
        try? ExternalLinkManager.shared.openExternalURL(urlString: link.rawValue)
    }

    var connectButtonDisabled: Bool {
        if configuration.blocksConnectForAppUpdate &&
            ![.connecting, .connected, .stop, .blocked].contains(viewModel.connectState) {
            return true
        }
        switch viewModel.connectState {
        case .noInternet:
            return true
        case .connecting, .disconnecting, .disconnected, .stop, .connected, .blocked, .noSubscription:
            return false
        }
    }
}
