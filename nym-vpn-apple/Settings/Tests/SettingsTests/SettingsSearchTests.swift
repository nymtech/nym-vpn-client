import XCTest
import Theme
import UIComponents
@testable import Settings

final class SettingsSearchTests: XCTestCase {
    private func row<Row: SettingsRowKind & RawRepresentable<String>>(
        _ id: Row,
        _ subtitle: String? = nil
    ) -> SettingsListRow<Row> {
        SettingsListRow(id: id, accessory: .arrow, title: id.rawValue, subtitle: subtitle, action: {})
    }

    private var sections: [AnySettingsSection<AppSettingsSectionKind>] {
        [
            AnySettingsSection(SettingsSection(viewModels: [row(AccountRow.redeemCode)])),
            AnySettingsSection(
                SettingsSection(
                    viewModels: [row(ProtectionRow.blockAds, "Blocking ads and trackers"), row(ProtectionRow.killSwitch)]
                )
            ),
            AnySettingsSection(SettingsSection(viewModels: [row(ConnectionRow.censorship), row(ConnectionRow.dns)])),
            AnySettingsSection(SettingsSection(viewModels: [row(AppRow.appearance), row(AppRow.display)])),
            AnySettingsSection(SettingsSection(viewModels: [row(FooterRow.logout)]))
        ]
    }

    private func blocks(_ kind: AppSettingsSectionKind) -> [SettingsBlock] {
        switch kind {
        case .account:
            [.getStarted]
        case .footer:
            [.appVersion("Version 2.2.2")]
        default:
            []
        }
    }

    private func filter(_ query: String) -> [SettingsSearchSection] {
        SettingsSearch.filter(sections, query: query, blocks: blocks)
    }

    private func titles(_ result: [SettingsSearchSection]) -> [[String]] {
        result.map { $0.blocks.map(\.title) + $0.rows.map(\.title) }
    }

    func testBlankQueryKeepsEverySectionInOrder() {
        let result = filter("  ")
        XCTAssertEqual(result.map(\.kind), [.account, .protection, .connection, .app, .footer])
        XCTAssertEqual(result.first?.blocks, [.getStarted])
    }

    func testRowTitleMatchStaysUnderItsSection() {
        let result = filter(" dns ")
        XCTAssertEqual(result.map(\.kind), [.connection])
        XCTAssertEqual(titles(result), [["Customize DNS"]])
    }

    func testMatchIgnoresCaseAndAccents() {
        XCTAssertEqual(titles(filter("ECRAN")), [["Écran"]])
    }

    func testRowSubtitleMatchKeepsThatRow() {
        XCTAssertEqual(titles(filter("trackers")), [["Block ads"]])
    }

    func testSectionTitleMatchKeepsTheWholeSection() {
        let result = filter("settings.section.protection".localizedString)
        XCTAssertEqual(result.map(\.kind), [.protection])
        XCTAssertEqual(titles(result), [["Block ads", "Kill switch"]])
    }

    func testBlocksAreFoundByTheirTitles() {
        XCTAssertEqual(titles(filter(SettingsBlock.getStarted.title)), [[SettingsBlock.getStarted.title]])
        XCTAssertEqual(titles(filter("version")), [["Version 2.2.2"]])
        XCTAssertEqual(titles(filter("log out")), [["Log out"]])
    }

    func testNoMatchReturnsNothing() {
        XCTAssertTrue(filter("zzz").isEmpty)
    }
}

private enum AccountRow: String, SettingsRowKind {
    static var sectionKind: AppSettingsSectionKind { .account }

    case redeemCode = "Redeem a code"
}

private enum ProtectionRow: String, SettingsRowKind {
    static var sectionKind: AppSettingsSectionKind { .protection }

    case blockAds = "Block ads"
    case killSwitch = "Kill switch"
}

private enum ConnectionRow: String, SettingsRowKind {
    static var sectionKind: AppSettingsSectionKind { .connection }

    case censorship = "Anti-censorship"
    case dns = "Customize DNS"
}

private enum AppRow: String, SettingsRowKind {
    static var sectionKind: AppSettingsSectionKind { .app }

    case appearance = "Apparence"
    case display = "Écran"
}

private enum FooterRow: String, SettingsRowKind {
    static var sectionKind: AppSettingsSectionKind { .footer }

    case logout = "Log out"
}
