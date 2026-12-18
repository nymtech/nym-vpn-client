import SwiftUI
import UIComponents
import Theme

extension SettingsViewModel {
    func helpAndDataSection() -> AppSettingsSection {
        AppSettingsSection(
            SettingsSection(
                viewModels: [
                    SettingsListRow(
                        id: HelpAndDataRow.supportAndFeedback,
                        accessory: .arrow,
                        title: "settings.supportAndFeedback".localizedString,
                        imageName: "support",
                        action: { [weak self] in
                            Task { @MainActor in
                                self?.navigate(to: .support)
                            }
                        }
                    ),
                    SettingsListRow(
                        id: HelpAndDataRow.privacyAndData,
                        accessory: .arrow,
                        title: "settings.privacyAndData".localizedString,
                        systemImageName: "lock.doc",
                        searchKeywords: SearchKeywords.privacyAndData,
                        action: { [weak self] in
                            Task { @MainActor in
                                self?.navigate(to: .privacyAndData)
                            }
                        }
                    ),
                    SettingsListRow(
                        id: HelpAndDataRow.legal,
                        accessory: .arrow,
                        title: "legal".localizedString,
                        systemImageName: "doc.text",
                        action: { [weak self] in
                            Task { @MainActor in
                                self?.navigate(to: .legal)
                            }
                        }
                    )
                ]
            )
        )
    }
}

private enum HelpAndDataRow: SettingsRowKind {
    static var sectionKind: AppSettingsSectionKind { .helpAndData }

    case supportAndFeedback
    case privacyAndData
    case legal
}
