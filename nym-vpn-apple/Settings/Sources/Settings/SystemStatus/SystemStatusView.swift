import SwiftUI
import Constants
import ImpactGenerator
import ExternalLinkManager
import UIComponents
import Theme

@MainActor public struct SystemStatusView: View {
    typealias SystemStatusSection = AnySettingsSection<SystemStatusSectionKind>
    @EnvironmentObject private var impactGenerator: ImpactGenerator
    @EnvironmentObject private var externalLinkManger: ExternalLinkManager

    @Binding private var path: NavigationPath

    public var body: some View {
        VStack(spacing: 0) {
            navbar()
            Spacer()
                .frame(height: 24)
            VStack(spacing: 24) {
                SettingsList(viewModel: SettingsListViewModel(sections: sections()))
            }
            .frame(maxWidth: MagicNumbers.maxWidth)
            .padding(.horizontal, 16)
            Spacer()
        }
        .navigationBarBackButtonHidden(true)
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .ignoresSafeArea(edges: [.bottom])
        .background {
            Color.Nym.background
                .ignoresSafeArea()
        }
    }

    public init(path: Binding<NavigationPath>) {
        _path = path
    }
}

private extension SystemStatusView {
    func navbar() -> some View {
        CustomNavBar(
            title: "settings.systemStatus".localizedString,
            leftButton: CustomNavBarButton(type: .back, action: { navigateBack() })
        )
    }

    func sections() -> [SystemStatusSection] {
        [
            SystemStatusSection(
                SettingsSection(
                    viewModels: [
                        SettingsListRow(
                            id: SystemStatusNetworkRow.networkStatus,
                            accessory: .externalLink,
                            title: "settings.systemStatus.networkStatus".localizedString,
                            imageName: "browse",
                            action: {
                                impactGenerator.softImpact()
                                try? externalLinkManger.openExternalURL(urlString: Constants.networkAndApiStatus.rawValue)
                            }
                        )
                    ]
                )
            ),
            SystemStatusSection(
                SettingsSection(
                    viewModels: [
                        SettingsListRow(
                            id: SystemStatusServerRow.serverExplorer,
                            accessory: .externalLink,
                            title: "settings.systemStatus.serverExplorer".localizedString,
                            imageName: "dns",
                            action: {
                                impactGenerator.softImpact()
                                try? externalLinkManger.openExternalURL(urlString: Constants.serverExplorer.rawValue)
                            }
                        ),
                        SettingsListRow(
                            id: SystemStatusServerRow.serverMonitoring,
                            accessory: .externalLink,
                            title: "settings.systemStatus.serverMonitoring".localizedString,
                            imageName: "monitoring",
                            action: {
                                impactGenerator.softImpact()
                                try? externalLinkManger.openExternalURL(urlString: Constants.serverMonitoring.rawValue)
                            }
                        )
                    ]
                )
            )
        ]
    }
}

private extension SystemStatusView {
    func navigateBack() {
        if !path.isEmpty { path.removeLast() }
    }
}

private enum SystemStatusNetworkRow: SettingsRowKind {
    static var sectionKind: SystemStatusSectionKind { .network }

    case networkStatus
}

private enum SystemStatusServerRow: SettingsRowKind {
    static var sectionKind: SystemStatusSectionKind { .server }

    case serverExplorer
    case serverMonitoring
}
