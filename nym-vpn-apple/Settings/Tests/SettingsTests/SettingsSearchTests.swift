import XCTest
import Theme
import UIComponents
@testable import Settings

final class SettingsSearchTests: XCTestCase {
    private func row(_ title: String, _ subtitle: String? = nil) -> SettingsListItemViewModel {
        SettingsListItemViewModel(accessory: .arrow, title: title, subtitle: subtitle, action: {})
    }

    private var sections: [SettingsSection<AppSettingsSectionKind>] {
        [
            SettingsSection(kind: .account, viewModels: [row("Redeem a code")]),
            SettingsSection(kind: .protection, viewModels: [row("Block ads", "Blocking ads and trackers"), row("Kill switch")]),
            SettingsSection(kind: .connection, viewModels: [row("Anti-censorship"), row("Customize DNS")]),
            SettingsSection(kind: .app, viewModels: [row("Apparence"), row("Écran")]),
            SettingsSection(kind: .footer, viewModels: [row("Log out")])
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

    // MARK: - Subpage keywords (#7186)

    private func keywordRow(_ title: String, _ subtitle: String? = nil, keywords: [String]) -> SettingsListItemViewModel {
        SettingsListItemViewModel(accessory: .arrow, title: title, subtitle: subtitle, searchKeywords: keywords, action: {})
    }

    private var keywordSections: [SettingsSection<AppSettingsSectionKind>] {
        [
            SettingsSection(
                kind: .protection,
                viewModels: [
                    row("Kill switch"),
                    keywordRow(
                        "Mixnet tuning",
                        "Customize traffic patterns of Mixnet mode",
                        keywords: ["Background cover traffic rate", "Packet mixing"]
                    )
                ]
            ),
            SettingsSection(
                kind: .connection,
                viewModels: [
                    keywordRow(
                        "Anti-censorship",
                        keywords: ["TLS", "QUIC", "SSH", "Bridge transport", "Disguise your traffic"]
                    )
                ]
            ),
            SettingsSection(
                kind: .routing,
                viewModels: [
                    keywordRow(
                        "Geo-exclusion",
                        "Specific IP ranges connect directly",
                        keywords: ["SOCKS5 port", "Excluded regions"]
                    )
                ]
            ),
            SettingsSection(
                kind: .app,
                viewModels: [keywordRow("Appearance", keywords: ["Dark theme", "Light theme", "Thème sombre"])]
            ),
            SettingsSection(
                kind: .helpAndData,
                viewModels: [keywordRow("Data, privacy & logs", keywords: ["Your app errors & crashes", "Diagnostic tool"])]
            )
        ]
    }

    private func keywordFilter(_ query: String) -> [SettingsSearchSection] {
        SettingsSearch.filter(keywordSections, query: query)
    }

    private func keywordTitles(_ query: String) -> [String] {
        keywordFilter(query).flatMap { $0.rows.map(\.title) }
    }

    private func hint(_ query: String) -> String? {
        keywordFilter(query).first?.rows.first?.subtitle.map { String($0.characters) }
    }

    private func includes(_ keyword: String) -> String {
        String(format: "settings.search.includes".localizedString, keyword)
    }

    /// The test bundle has no string catalog, so the hint text alone cannot tell keywords apart: check the keyword too.
    private func assertHint(_ query: String, _ keyword: String, file: StaticString = #filePath, line: UInt = #line) {
        let row = keywordFilter(query).first?.rows.first
        XCTAssertEqual(row.flatMap { SettingsSearch.matchedKeyword($0, query: query) }, keyword, file: file, line: line)
        XCTAssertEqual(hint(query), includes(keyword), file: file, line: line)
    }

    func testTlsFindsAntiCensorshipWithHint() {
        XCTAssertEqual(keywordTitles("tls"), ["Anti-censorship"])
        assertHint("tls", "TLS")
    }

    func testCrashFindsTheLogsRow() {
        XCTAssertEqual(keywordTitles("crash"), ["Data, privacy & logs"])
        assertHint("crash", "Your app errors & crashes")
    }

    func testDarkFindsAppearance() {
        XCTAssertEqual(keywordTitles("dark"), ["Appearance"])
        assertHint("dark", "Dark theme")
    }

    func testSocksFindsGeoExclusion() {
        XCTAssertEqual(keywordTitles("socks"), ["Geo-exclusion"])
        assertHint("socks", "SOCKS5 port")
    }

    func testPortStartsAWordInSocks5Port() {
        XCTAssertEqual(keywordTitles("port"), ["Geo-exclusion"])
        assertHint("port", "SOCKS5 port")
    }

    func testFragmentInsideAWordFindsNothing() {
        XCTAssertTrue(keywordFilter("ransport").isEmpty)
        XCTAssertTrue(keywordFilter("ock").isEmpty)
        XCTAssertFalse(SettingsSearch.matchesKeyword("Bridge transport", query: "ridge"))
        XCTAssertTrue(SettingsSearch.matchesKeyword("Bridge transport", query: "bridge tr"))
        XCTAssertFalse(SettingsSearch.matchesKeyword("TLS", query: " "))
    }

    func testKeywordMatchIgnoresCaseAndAccents() {
        XCTAssertEqual(keywordTitles("DÀRK"), ["Appearance"])
        XCTAssertEqual(keywordTitles("sombre"), ["Appearance"])
        assertHint("THEME SOMBRE", "Thème sombre")
    }

    func testNoHintWhenTheRowsOwnTextMatches() {
        XCTAssertEqual(keywordTitles("censorship"), ["Anti-censorship"])
        XCTAssertNil(hint("censorship"))
        XCTAssertEqual(keywordTitles("traffic"), ["Mixnet tuning", "Anti-censorship"])
        XCTAssertEqual(
            keywordFilter("traffic").flatMap(\.rows).map { $0.subtitle.map { String($0.characters) } },
            ["Customize traffic patterns of Mixnet mode", includes("Disguise your traffic")]
        )
        let antiCensorship = keywordFilter("traffic").flatMap(\.rows)[1]
        XCTAssertEqual(SettingsSearch.matchedKeyword(antiCensorship, query: "traffic"), "Disguise your traffic")
    }

    func testNerdFindsNothing() {
        XCTAssertTrue(keywordFilter("nerd").isEmpty)
    }

    func testBlankQueryShowsEveryRowWithoutHints() {
        let rows = keywordFilter("").flatMap(\.rows)
        XCTAssertEqual(rows.map(\.title), ["Kill switch", "Mixnet tuning", "Anti-censorship", "Geo-exclusion", "Appearance", "Data, privacy & logs"])
        XCTAssertEqual(rows.map { $0.subtitle.map { String($0.characters) } }, [nil, "Customize traffic patterns of Mixnet mode", nil, "Specific IP ranges connect directly", nil, nil])
    }
}
