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

    /// The English hint from the app's string catalog: the test bundle has none, so the code's default would be the bare key.
    private let hintFormat = "Includes %@"

    /// English catalog values of the app's own keyword lists, so the tests search what the app ships.
    private func english(_ keys: [String]) -> [String] {
        keys.map { (try? catalogEnglish($0)) ?? $0 }
    }

    /// The rows that carry keywords, with their English titles and subtitles; Geo-exclusion carries none.
    private var keywordSections: [SettingsSection<AppSettingsSectionKind>] {
        [
            SettingsSection(
                kind: .protection,
                viewModels: [
                    row("Kill switch"),
                    keywordRow(
                        "Mixnet tuning",
                        "Customize traffic patterns of Mixnet mode",
                        keywords: english(SearchKeywords.mixnetTuningKeys)
                    )
                ]
            ),
            SettingsSection(
                kind: .connection,
                viewModels: [keywordRow("Anti-censorship", keywords: english(SearchKeywords.antiCensorshipKeys))]
            ),
            SettingsSection(
                kind: .routing,
                viewModels: [
                    row("Geo-exclusion", "Specific IP ranges connect directly"),
                    keywordRow(
                        "App & wallet proxy",
                        "Route app traffic through mixnet",
                        keywords: english(SearchKeywords.proxyKeys)
                    )
                ]
            ),
            SettingsSection(
                kind: .app,
                viewModels: [keywordRow("Appearance", keywords: english(SearchKeywords.appearanceKeys))]
            ),
            SettingsSection(
                kind: .helpAndData,
                viewModels: [keywordRow("Data, privacy & logs", keywords: english(SearchKeywords.privacyAndDataKeys))]
            )
        ]
    }

    private func keywordFilter(_ query: String) -> [SettingsSearchSection] {
        SettingsSearch.filter(keywordSections, query: query, hintFormat: hintFormat)
    }

    private func keywordTitles(_ query: String) -> [String] {
        keywordFilter(query).flatMap { $0.rows.map(\.title) }
    }

    private func hint(_ query: String) -> String? {
        keywordFilter(query).first?.rows.first?.subtitle.map { String($0.characters) }
    }

    private func includes(_ keyword: String) -> String {
        "Includes \(keyword)"
    }

    /// The hint names the keyword that matched, so a wrong keyword fails the text check as well.
    private func assertHint(_ query: String, _ keyword: String, file: StaticString = #filePath, line: UInt = #line) {
        let row = keywordFilter(query).first?.rows.first
        XCTAssertEqual(row.flatMap { SettingsSearch.matchedKeyword($0, query: query) }, keyword, file: file, line: line)
        XCTAssertEqual(hint(query), includes(keyword), file: file, line: line)
    }

    func testDisguiseFindsAntiCensorshipWithHint() {
        XCTAssertEqual(keywordTitles("disguise"), ["Anti-censorship"])
        assertHint("disguise", "Disguise your traffic")
    }

    /// Bridge transports show only while bridge mode is on, so they are not keywords.
    func testTlsGivesNoKeywordHit() {
        XCTAssertTrue(keywordFilter("tls").isEmpty)
        XCTAssertTrue(keywordFilter("ssh").isEmpty)
    }

    /// Geo-exclusion draws its SOCKS5 port only while enabled, so it carries no keywords;
    /// "socks" reaches only the proxy row, whose SOCKS5 proxy title is always drawn.
    func testSocksGivesNoKeywordHitOnGeoExclusion() {
        XCTAssertFalse(keywordTitles("socks").contains("Geo-exclusion"))
        XCTAssertEqual(keywordTitles("socks"), ["App & wallet proxy"])
        assertHint("socks", "SOCKS5 proxy (for apps)")
        XCTAssertTrue(keywordFilter("port").isEmpty)
        XCTAssertTrue(keywordFilter("excluded").isEmpty)
    }

    func testCrashFindsTheLogsRow() {
        XCTAssertEqual(keywordTitles("crash"), ["Data, privacy & logs"])
        assertHint("crash", "Your app errors & crashes")
    }

    func testDarkFindsAppearance() {
        XCTAssertEqual(keywordTitles("dark"), ["Appearance"])
        assertHint("dark", "Dark theme")
    }

    func testFragmentInsideAWordFindsNothing() {
        XCTAssertTrue(keywordFilter("isguise").isEmpty)
        XCTAssertTrue(keywordFilter("ock").isEmpty)
        XCTAssertFalse(SettingsSearch.matchesKeyword("Disguise your traffic", query: "raffic"))
        XCTAssertTrue(SettingsSearch.matchesKeyword("Disguise your traffic", query: "your tr"))
        XCTAssertFalse(SettingsSearch.matchesKeyword("Dark theme", query: " "))
    }

    func testKeywordMatchIgnoresCaseAndAccents() {
        XCTAssertEqual(keywordTitles("DÀRK"), ["Appearance"])
        let sections = [SettingsSection<AppSettingsSectionKind>(kind: .app, viewModels: [keywordRow("Apparence", keywords: ["Thème sombre"])])]
        let rows = SettingsSearch.filter(sections, query: "THEME SOMBRE", hintFormat: hintFormat).flatMap(\.rows)
        XCTAssertEqual(rows.map(\.title), ["Apparence"])
        XCTAssertEqual(rows.first?.subtitle.map { String($0.characters) }, includes("Thème sombre"))
    }

    func testNoHintWhenTheRowsOwnTextMatches() {
        XCTAssertEqual(keywordTitles("censorship"), ["Anti-censorship"])
        XCTAssertNil(hint("censorship"))
        XCTAssertEqual(keywordTitles("traffic"), ["Mixnet tuning", "Anti-censorship", "App & wallet proxy"])
        XCTAssertEqual(
            keywordFilter("traffic").flatMap(\.rows).map { $0.subtitle.map { String($0.characters) } },
            ["Customize traffic patterns of Mixnet mode", includes("Disguise your traffic"), "Route app traffic through mixnet"]
        )
    }

    func testNerdFindsNothing() {
        XCTAssertTrue(keywordFilter("nerd").isEmpty)
    }

    func testBlankQueryShowsEveryRowWithoutHints() {
        let rows = keywordFilter("").flatMap(\.rows)
        XCTAssertEqual(
            rows.map(\.title),
            ["Kill switch", "Mixnet tuning", "Anti-censorship", "Geo-exclusion", "App & wallet proxy", "Appearance", "Data, privacy & logs"]
        )
        XCTAssertEqual(
            rows.map { $0.subtitle.map { String($0.characters) } },
            [
                nil,
                "Customize traffic patterns of Mixnet mode",
                nil,
                "Specific IP ranges connect directly",
                "Route app traffic through mixnet",
                nil,
                nil
            ]
        )
    }

    func testHintIsBuiltFromTheCatalogFormat() throws {
        XCTAssertEqual(try catalogEnglish(SearchKeywords.hintKey), hintFormat)
    }

    func testSectionTitleMatchKeepsRowsAsTheyAre() {
        let sectionTitle = "settings.section.protection".localizedString
        let sections = [
            SettingsSection<AppSettingsSectionKind>(
                kind: .protection,
                viewModels: [keywordRow("Kill switch", "Always on", keywords: ["\(sectionTitle) extras"])]
            )
        ]
        let rows = SettingsSearch.filter(sections, query: sectionTitle, hintFormat: hintFormat).flatMap(\.rows)
        XCTAssertEqual(rows.map(\.title), ["Kill switch"])
        XCTAssertEqual(rows.map { $0.subtitle.map { String($0.characters) } }, ["Always on"])
    }

    // MARK: - Locale and scripts

    /// Under a Turkish locale "I" folds to a dotless "ı", so a locale-aware fold misses "quic" in "QUIC".
    /// The tr_TR line goes through our fold, so it fails if the fold stops honouring its locale (for example back to `.current`).
    func testFoldingIgnoresTheUsersLocale() {
        XCTAssertEqual(SettingsSearch.fold("QUIC", locale: Locale(identifier: "tr_TR")), "qu\u{131}c")
        XCTAssertEqual(SettingsSearch.fold("QUIC", locale: nil), "quic")
        XCTAssertEqual(SettingsSearch.fold("QUIC"), "quic")
        XCTAssertTrue(SettingsSearch.matchesKeyword("QUIC", query: "quic"))
        let ipv6 = [SettingsSection<AppSettingsSectionKind>(kind: .connection, viewModels: [row("Support IPv6")])]
        XCTAssertEqual(titles(SettingsSearch.filter(ipv6, query: "ipv6")), [["Support IPv6"]])
    }

    func testHanAndKanaMatchInsideARun() {
        XCTAssertTrue(SettingsSearch.matchesKeyword("黑夜模式", query: "模式"))
        XCTAssertTrue(SettingsSearch.matchesKeyword("ダークモード", query: "モード"))
        XCTAssertTrue(SettingsSearch.matchesKeyword("SOCKS5ポート", query: "ポート"))
        XCTAssertFalse(SettingsSearch.matchesKeyword("Disguise your traffic", query: "isguise"))
        XCTAssertFalse(SettingsSearch.matchesKeyword("SOCKS5 proxy (for apps)", query: "ock"))
    }

    /// Han right after a Latin letter: the match itself starts on Han, so it counts as a word start.
    func testHanQueryRightAfterALatinLetterMatches() {
        XCTAssertTrue(SettingsSearch.matchesKeyword("VPN设置", query: "设置"))
    }

    /// Latin right after Han: the character before the match is Han, so it counts as a word start.
    func testLatinQueryRightAfterHanMatches() {
        XCTAssertTrue(SettingsSearch.matchesKeyword("使用VPN", query: "vpn"))
    }

    /// Korean is written with spaces, so Hangul needs a word start like Latin.
    func testHangulNeedsAWordStart() {
        XCTAssertFalse(SettingsSearch.matchesKeyword("다크모드", query: "모드"))
        XCTAssertTrue(SettingsSearch.matchesKeyword("다크 모드", query: "모드"))
        XCTAssertTrue(SettingsSearch.matchesKeyword("다크모드", query: "다크"))
    }

    func testHanKeywordFindsItsRowWithHint() {
        let sections = [SettingsSection<AppSettingsSectionKind>(kind: .app, viewModels: [keywordRow("外观", keywords: ["黑夜模式"])])]
        let rows = SettingsSearch.filter(sections, query: "模式", hintFormat: hintFormat).flatMap(\.rows)
        XCTAssertEqual(rows.map(\.title), ["外观"])
        XCTAssertEqual(rows.first.flatMap { SettingsSearch.matchedKeyword($0, query: "模式") }, "黑夜模式")
        XCTAssertEqual(rows.first?.subtitle.map { String($0.characters) }, includes("黑夜模式"))
    }

    // MARK: - Catalog

    func testEverySearchKeyExistsInTheStringCatalog() throws {
        for key in SearchKeywords.allKeys {
            let value = try catalogEnglish(key)
            XCTAssertFalse(value.isEmpty, key)
            XCTAssertNotEqual(value, key)
        }
    }

    /// English value of `key` in NymVPN/Resources/Localizable.xcstrings, read from disk.
    private func catalogEnglish(_ key: String, file: StaticString = #filePath) throws -> String {
        var url = URL(fileURLWithPath: "\(file)")
        for _ in 0..<4 { url.deleteLastPathComponent() }
        url = url.appendingPathComponent("NymVPN/Resources/Localizable.xcstrings")
        let json = try JSONSerialization.jsonObject(with: Data(contentsOf: url)) as? [String: Any]
        let strings = json?["strings"] as? [String: Any]
        let entry = strings?[key] as? [String: Any]
        let localizations = entry?["localizations"] as? [String: Any]
        let english = localizations?["en"] as? [String: Any]
        let unit = english?["stringUnit"] as? [String: Any]
        return try XCTUnwrap(unit?["value"] as? String, "Missing English entry for \(key)")
    }
}
