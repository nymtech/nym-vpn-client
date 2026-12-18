import XCTest
import Theme
import UIComponents
@testable import Settings

final class SettingsSearchTests: XCTestCase {
    private func row<Row: SettingsRowKind & RawRepresentable<String>>(
        _ id: Row,
        _ subtitle: String? = nil,
        keywords: [String] = []
    ) -> SettingsListRow<Row> {
        SettingsListRow(id: id, accessory: .arrow, title: id.rawValue, subtitle: subtitle, searchKeywords: keywords, action: {})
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

    // MARK: - Subpage keywords (#7186)

    /// The English hint format from the app's string catalog; the test bundle has no catalog of its own.
    private var hintFormat: String {
        english([SearchKeywords.hintKey]).first ?? ""
    }

    /// English catalog values of `keys`, so the tests search what the app ships.
    private func english(_ keys: [String], file: StaticString = #filePath, line: UInt = #line) -> [String] {
        keys.map { key in
            do {
                return try catalogEnglish(key)
            } catch {
                XCTFail("Missing English entry for \(key)", file: file, line: line)
                return key
            }
        }
    }

    private var keywordSections: [AnySettingsSection<AppSettingsSectionKind>] {
        [
            AnySettingsSection(
                SettingsSection(
                    viewModels: [
                        row(ProtectionRow.killSwitch),
                        row(
                            ProtectionRow.mixnetTuning,
                            "Customize traffic patterns of Mixnet mode",
                            keywords: english(SearchKeywords.mixnetTuningKeys)
                        )
                    ]
                )
            ),
            AnySettingsSection(SettingsSection(viewModels: [row(ConnectionRow.censorship, keywords: english(SearchKeywords.antiCensorshipKeys))])),
            AnySettingsSection(
                SettingsSection(
                    viewModels: [
                        row(RoutingRow.geoExclusion, "Specific IP ranges connect directly"),
                        row(RoutingRow.proxy, "Route app traffic through mixnet", keywords: english(SearchKeywords.proxyKeys))
                    ]
                )
            ),
            AnySettingsSection(SettingsSection(viewModels: [row(AppRow.appearanceEnglish, keywords: english(SearchKeywords.appearanceKeys))])),
            AnySettingsSection(SettingsSection(viewModels: [row(HelpAndDataRow.logs, keywords: english(SearchKeywords.privacyAndDataKeys))]))
        ]
    }

    private func keywordFilter(_ query: String) -> [SettingsSearchSection] {
        SettingsSearch.filter(keywordSections, query: query, hintFormat: hintFormat)
    }

    /// Each row's subtitle as the list shows it: the search hint if there is one, else its own.
    private func subtitles(_ result: [SettingsSearchSection]) -> [String?] {
        result.flatMap { section in
            section.rows.map { section.hints[$0.id] ?? $0.subtitle.map { String($0.characters) } }
        }
    }

    private func keywordTitles(_ query: String) -> [String] {
        keywordFilter(query).flatMap { $0.rows.map(\.title) }
    }

    private func hint(_ query: String) -> String? {
        subtitles(keywordFilter(query)).first.flatMap { $0 }
    }

    private func includes(_ keyword: String) -> String {
        "Includes \(keyword)"
    }

    /// The hint names the keyword that matched.
    private func assertHint(_ query: String, _ keyword: String, file: StaticString = #filePath, line: UInt = #line) {
        XCTAssertEqual(hint(query), includes(keyword), file: file, line: line)
    }

    /// True when `query` finds a row through `keyword` alone: the row's title and section title match nothing.
    private func keywordMatches(_ keyword: String, _ query: String) -> Bool {
        let sections = [AnySettingsSection(SettingsSection(viewModels: [row(ProbeRow.probe, keywords: [keyword])]))]
        let found = SettingsSearch.filter(sections, query: query, hintFormat: hintFormat)
        return !found.isEmpty
    }

    func testDisguiseFindsAntiCensorshipWithHint() {
        XCTAssertEqual(keywordTitles("disguise"), ["Anti-censorship"])
        assertHint("disguise", "Disguise your traffic")
    }

    /// Bridge transports name the feature, so they find Anti-censorship even while the picker is hidden.
    func testBridgeTransportsFindAntiCensorshipWithHint() {
        for (query, transport) in [("quic", "QUIC"), ("tls", "TLS"), ("ssh", "SSH")] {
            XCTAssertEqual(keywordTitles(query), ["Anti-censorship"], query)
            assertHint(query, transport)
        }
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
        XCTAssertFalse(keywordMatches("Disguise your traffic", "raffic"))
        XCTAssertTrue(keywordMatches("Disguise your traffic", "your tr"))
    }

    func testKeywordMatchIgnoresCaseAndAccents() {
        XCTAssertEqual(keywordTitles("DÀRK"), ["Appearance"])
        let sections = [AnySettingsSection(SettingsSection(viewModels: [row(AppRow.appearance, keywords: ["Thème sombre"])]))]
        let result = SettingsSearch.filter(sections, query: "THEME SOMBRE", hintFormat: hintFormat)
        XCTAssertEqual(result.flatMap(\.rows).map(\.title), ["Apparence"])
        XCTAssertEqual(subtitles(result), [includes("Thème sombre")])
    }

    func testNoHintWhenTheRowsOwnTextMatches() {
        XCTAssertEqual(keywordTitles("censorship"), ["Anti-censorship"])
        XCTAssertNil(hint("censorship"))
        XCTAssertEqual(keywordTitles("traffic"), ["Mixnet tuning", "Anti-censorship", "App & wallet proxy"])
        XCTAssertEqual(
            subtitles(keywordFilter("traffic")),
            ["Customize traffic patterns of Mixnet mode", includes("Disguise your traffic"), "Route app traffic through mixnet"]
        )
    }

    func testNerdFindsNothing() {
        XCTAssertTrue(keywordFilter("nerd").isEmpty)
    }

    func testBlankQueryShowsEveryRowWithoutHints() {
        let result = keywordFilter("")
        XCTAssertEqual(
            result.flatMap(\.rows).map(\.title),
            ["Kill switch", "Mixnet tuning", "Anti-censorship", "Geo-exclusion", "App & wallet proxy", "Appearance", "Data, privacy & logs"]
        )
        XCTAssertEqual(
            subtitles(result),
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

    func testSectionTitleMatchKeepsRowsAsTheyAre() {
        let sectionTitle = "settings.section.protection".localizedString
        let killSwitch = row(ProtectionRow.killSwitch, "Always on", keywords: ["\(sectionTitle) extras"])
        let result = SettingsSearch.filter([AnySettingsSection(SettingsSection(viewModels: [killSwitch]))], query: sectionTitle, hintFormat: hintFormat)
        XCTAssertEqual(result.flatMap(\.rows).map(\.title), ["Kill switch"])
        XCTAssertEqual(subtitles(result), ["Always on"])
    }

    // MARK: - Locale and scripts

    func testFoldingIgnoresCase() {
        XCTAssertTrue(keywordMatches("QUIC", "quic"))
        let ipv6 = [AnySettingsSection(SettingsSection(viewModels: [row(ConnectionRow.ipv6)]))]
        XCTAssertEqual(titles(SettingsSearch.filter(ipv6, query: "ipv6")), [["Support IPv6"]])
    }

    func testHanAndKanaMatchInsideARun() {
        XCTAssertTrue(keywordMatches("黑夜模式", "模式"))
        XCTAssertTrue(keywordMatches("ダークモード", "モード"))
        XCTAssertTrue(keywordMatches("SOCKS5ポート", "ポート"))
        XCTAssertFalse(keywordMatches("Disguise your traffic", "isguise"))
        XCTAssertFalse(keywordMatches("SOCKS5 proxy (for apps)", "ock"))
    }

    /// Full-width Latin from a CJK keyboard folds to plain Latin.
    func testFullWidthLatinMatches() {
        XCTAssertTrue(keywordMatches("SOCKS5 proxy (for apps)", "ＳＯＣＫＳ"))
        XCTAssertEqual(keywordTitles("ＳＯＣＫＳ"), ["App & wallet proxy"])
    }

    /// Han right after a Latin letter: the match itself starts on Han, so it counts as a word start.
    func testHanQueryRightAfterALatinLetterMatches() {
        XCTAssertTrue(keywordMatches("VPN设置", "设置"))
    }

    /// Latin right after Han: the character before the match is Han, so it counts as a word start.
    func testLatinQueryRightAfterHanMatches() {
        XCTAssertTrue(keywordMatches("使用VPN", "vpn"))
    }

    /// Korean is written with spaces, so Hangul needs a word start like Latin.
    func testHangulNeedsAWordStart() {
        XCTAssertFalse(keywordMatches("다크모드", "모드"))
        XCTAssertTrue(keywordMatches("다크 모드", "모드"))
        XCTAssertTrue(keywordMatches("다크모드", "다크"))
    }

    func testHanKeywordFindsItsRowWithHint() {
        let sections = [AnySettingsSection(SettingsSection(viewModels: [row(AppRow.appearanceChinese, keywords: ["黑夜模式"])]))]
        let result = SettingsSearch.filter(sections, query: "模式", hintFormat: hintFormat)
        XCTAssertEqual(result.flatMap(\.rows).map(\.title), ["外观"])
        XCTAssertEqual(subtitles(result), [includes("黑夜模式")])
    }

    // MARK: - Catalog

    func testEverySearchKeyExistsInTheStringCatalog() throws {
        let keys = SearchKeywords.antiCensorshipKeys + SearchKeywords.mixnetTuningKeys + SearchKeywords.proxyKeys
            + SearchKeywords.privacyAndDataKeys + SearchKeywords.appearanceKeys + [SearchKeywords.appIconKey, SearchKeywords.hintKey]
        for key in keys {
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

private enum AccountRow: String, SettingsRowKind {
    static var sectionKind: AppSettingsSectionKind { .account }

    case redeemCode = "Redeem a code"
}

private enum ProtectionRow: String, SettingsRowKind {
    static var sectionKind: AppSettingsSectionKind { .protection }

    case blockAds = "Block ads"
    case killSwitch = "Kill switch"
    case mixnetTuning = "Mixnet tuning"
}

private enum ConnectionRow: String, SettingsRowKind {
    static var sectionKind: AppSettingsSectionKind { .connection }

    case censorship = "Anti-censorship"
    case dns = "Customize DNS"
    case ipv6 = "Support IPv6"
}

private enum RoutingRow: String, SettingsRowKind {
    static var sectionKind: AppSettingsSectionKind { .routing }

    case geoExclusion = "Geo-exclusion"
    case proxy = "App & wallet proxy"
}

private enum AppRow: String, SettingsRowKind {
    static var sectionKind: AppSettingsSectionKind { .app }

    case appearance = "Apparence"
    case display = "Écran"
    case appearanceEnglish = "Appearance"
    case appearanceChinese = "外观"
}

private enum HelpAndDataRow: String, SettingsRowKind {
    static var sectionKind: AppSettingsSectionKind { .helpAndData }

    case logs = "Data, privacy & logs"
}

/// Footer has no section title, so only the keyword can find this row.
private enum ProbeRow: String, SettingsRowKind {
    static var sectionKind: AppSettingsSectionKind { .footer }

    case probe = "#"
}

private enum FooterRow: String, SettingsRowKind {
    static var sectionKind: AppSettingsSectionKind { .footer }

    case logout = "Log out"
}
