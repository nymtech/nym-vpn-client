import SwiftUI
import Constants
import ExternalLinkManager
import UIComponents

@MainActor final class SupportViewModel: ObservableObject {
    typealias SupportSection = AnySettingsSection<SupportSectionKind>

    private let externalLinkManager: ExternalLinkManager
    private let faqLink = Constants.supportURL.rawValue
    private let newSupportRequest = Constants.newSupportRequest.rawValue
    private let githubIssueLink = Constants.ghIssuesLink.rawValue
    private let telegramLink = Constants.telegramLink.rawValue
    private let matrixLink = Constants.matrixLink.rawValue
    private let discordLink = Constants.discordLink.rawValue
    let title = "settings.supportAndFeedback".localizedString

    @Binding var path: NavigationPath
    @Published var isResetVPNProfileDisplayed = false

    var sections: [SupportSection] {
        [
            SupportSection(SettingsSection(viewModels: faqRows())),
            SupportSection(SettingsSection(viewModels: contactRows())),
            SupportSection(SettingsSection(viewModels: translateRows()))
        ]
    }

    init(
        path: Binding<NavigationPath>,
        externalLinkManager: ExternalLinkManager
    ) {
        _path = path
        self.externalLinkManager = externalLinkManager
    }
}

// MARK: - Navigation -
extension SupportViewModel {
    func navigateBack() {
        if !path.isEmpty { path.removeLast() }
    }

    func openExternalURL(urlString: String?) {
        try? externalLinkManager.openExternalURL(urlString: urlString)
    }

    func displayResetVPNProfileDialog() {
        isResetVPNProfileDisplayed = true
    }
}

// MARK: - Sections -

private extension SupportViewModel {
    func faqRows() -> [SettingsListRow<SupportFAQRow>] {
        [
            SettingsListRow(
                id: SupportFAQRow.faq,
                accessory: .externalLink,
                title: "checkFAQ".localizedString,
                imageName: "faq",
                position: SettingsListItemPosition(isFirst: true, isLast: true),
                action: { [weak self] in
                    self?.openExternalURL(urlString: self?.faqLink)
                }
            ),
            SettingsListRow(
                id: SupportFAQRow.getInTouch,
                accessory: .externalLink,
                title: "settings.getInTouch".localizedString,
                imageName: "email",
                position: SettingsListItemPosition(isFirst: true, isLast: true),
                action: { [weak self] in
                    self?.openExternalURL(urlString: self?.newSupportRequest)
                }
            )
        ]
    }

    func contactRows() -> [SettingsListRow<SupportContactRow>] {
        [
            SettingsListRow(
                id: SupportContactRow.githubIssue,
                accessory: .externalLink,
                title: "feedback.githubIssue".localizedString,
                imageName: "github",
                position: SettingsListItemPosition(isFirst: true, isLast: true),
                action: { [weak self] in
                    self?.openExternalURL(urlString: self?.githubIssueLink)
                }
            ),
            SettingsListRow(
                id: SupportContactRow.matrix,
                accessory: .externalLink,
                title: "joinMatrix".localizedString,
                imageName: "matrix",
                position: SettingsListItemPosition(isFirst: true, isLast: true),
                action: { [weak self] in
                    self?.openExternalURL(urlString: self?.matrixLink)
                }
            ),
            SettingsListRow(
                id: SupportContactRow.discord,
                accessory: .externalLink,
                title: "joinDiscord".localizedString,
                imageName: "discord",
                position: SettingsListItemPosition(isFirst: true, isLast: true),
                action: { [weak self] in
                    self?.openExternalURL(urlString: self?.discordLink)
                }
            ),
            SettingsListRow(
                id: SupportContactRow.telegram,
                accessory: .externalLink,
                title: "settings.chatOnTelegram".localizedString,
                imageName: "telegram",
                position: SettingsListItemPosition(isFirst: true, isLast: true),
                action: { [weak self] in
                    self?.openExternalURL(urlString: self?.telegramLink)
                }
            )
        ]
    }

    func translateRows() -> [SettingsListRow<SupportTranslationRow>] {
        [
            SettingsListRow(
                id: SupportTranslationRow.helpTranslate,
                accessory: .externalLink,
                title: "settings.helpTranslate.title".localizedString,
                subtitle: "settings.helpTranslate.subtitle".localizedString,
                systemImageName: "globe",
                action: { [weak self] in
                    self?.openExternalURL(urlString: Constants.crowdin.rawValue)
                }
            )
        ]
    }
}

private enum SupportFAQRow: SettingsRowKind {
    static var sectionKind: SupportSectionKind { .faq }

    case faq
    case getInTouch
}

private enum SupportContactRow: SettingsRowKind {
    static var sectionKind: SupportSectionKind { .contacts }

    case githubIssue
    case matrix
    case discord
    case telegram
}

private enum SupportTranslationRow: SettingsRowKind {
    static var sectionKind: SupportSectionKind { .translations }

    case helpTranslate
}
