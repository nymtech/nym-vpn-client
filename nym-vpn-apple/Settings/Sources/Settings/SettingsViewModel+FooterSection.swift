import SwiftUI
import UIComponents
import Theme

extension SettingsViewModel {
    /// Log out while signed in; the app version is a block drawn by SettingsView.
    func footerSection() -> AppSettingsSection {
        var viewModels = [SettingsListRow<FooterRow>]()
        if appSettings.isCredentialImported {
            viewModels.append(
                SettingsListRow(
                    id: FooterRow.logout,
                    accessory: .empty,
                    title: "settings.logout".localizedString,
                    systemImageName: "rectangle.portrait.and.arrow.right",
                    action: { [weak self] in
                        Task { @MainActor in
                            self?.impactGenerator.softImpact()
                            self?.isLogoutConfirmationDisplayed = true
                        }
                    }
                )
            )
        }
        return AppSettingsSection(SettingsSection(viewModels: viewModels))
    }
}

private enum FooterRow: SettingsRowKind {
    static var sectionKind: AppSettingsSectionKind { .footer }

    case logout
}
