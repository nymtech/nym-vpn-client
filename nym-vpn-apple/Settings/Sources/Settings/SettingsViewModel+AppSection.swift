import SwiftUI
import UIComponents
import Theme

extension SettingsViewModel {
    func appSection() -> AppSettingsSection {
        AppSettingsSection(
            SettingsSection(
                viewModels: [
                    SettingsListRow(
                        id: AppRow.appearance,
                        accessory: .arrow,
                        title: "settings.appearance".localizedString,
                        imageName: "appearance",
                        searchKeywords: SearchKeywords.appearance,
                        action: { [weak self] in
                            Task { @MainActor in
                                self?.navigate(to: .appearance)
                            }
                        }
                    ),
                    SettingsListRow(
                        id: AppRow.notifications,
                        accessory: .arrow,
                        title: "settings.notifications.title".localizedString,
                        systemImageName: "bell",
                        action: { [weak self] in
                            Task { @MainActor in
                                self?.navigate(to: .notifications)
                            }
                        }
                    )
                ]
            )
        )
    }
}

private enum AppRow: SettingsRowKind {
    static var sectionKind: AppSettingsSectionKind { .app }

    case appearance
    case notifications
}
