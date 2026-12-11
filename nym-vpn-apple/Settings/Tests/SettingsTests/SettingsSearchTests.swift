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

    /// The app's keyword lists under the English titles of the rows that carry them; Geo-exclusion carries none.
    private var keywords: [String: [String]] {
        [
            "Mixnet tuning": english(SearchKeywords.mixnetTuningKeys),
            "Anti-censorship": english(SearchKeywords.antiCensorshipKeys),
            "App & wallet proxy": english(SearchKeywords.proxyKeys),
            "Appearance": english(SearchKeywords.appearanceKeys),
            "Data, privacy & logs": english(SearchKeywords.privacyAndDataKeys)
        ]
    }

    private var keywordSections: [AnySettingsSection<AppSettingsSectionKind>] {
        [
            AnySettingsSection(
                SettingsSection(
                    viewModels: [
                        row(ProtectionRow.killSwitch),
                        row(ProtectionRow.mixnetTuning, "Customize traffic patterns of Mixnet mode")
                    ]
                )
            ),
            AnySettingsSection(SettingsSection(viewModels: [row(ConnectionRow.censorship)])),
            AnySettingsSection(
                SettingsSection(
                    viewModels: [
                        row(RoutingRow.geoExclusion, "Specific IP ranges connect directly"),
                        row(RoutingRow.proxy, "Route app traffic through mixnet")
                    ]
                )
            ),
            AnySettingsSection(SettingsSection(viewModels: [row(AppRow.appearanceEnglish)])),
            AnySettingsSection(SettingsSection(viewModels: [row(HelpAndDataRow.logs)]))
        ]
    }

    private func keywordFilter(_ query: String) -> [SettingsSearchSection] {
        SettingsSearch.filter(keywordSections, query: query, keywords: keywords, hintFormat: hintFormat)
    }

    private func subtitles(_ rows: [SettingsListItemViewModel]) -> [String?] {
        rows.map { $0.subtitle.map { String($0.characters) } }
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
        let rowKeywords = row.flatMap { keywords[$0.title] } ?? []
        XCTAssertEqual(SettingsSearch.matchedKeyword(in: rowKeywords, query: query), keyword, file: file, line: line)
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
        let sections = [AnySettingsSection(SettingsSection(viewModels: [row(AppRow.appearance)]))]
        let result = SettingsSearch.filter(
            sections,
            query: "THEME SOMBRE",
            keywords: ["Apparence": ["Thème sombre"]],
            hintFormat: hintFormat
        )
        let rows = result.flatMap(\.rows)
        XCTAssertEqual(rows.map(\.title), ["Apparence"])
        XCTAssertEqual(subtitles(rows), [includes("Thème sombre")])
    }

    func testNoHintWhenTheRowsOwnTextMatches() {
        XCTAssertEqual(keywordTitles("censorship"), ["Anti-censorship"])
        XCTAssertNil(hint("censorship"))
        XCTAssertEqual(keywordTitles("traffic"), ["Mixnet tuning", "Anti-censorship", "App & wallet proxy"])
        XCTAssertEqual(
            subtitles(keywordFilter("traffic").flatMap(\.rows)),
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
            subtitles(rows),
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
        let sections = [AnySettingsSection(SettingsSection(viewModels: [row(ProtectionRow.killSwitch, "Always on")]))]
        let result = SettingsSearch.filter(
            sections,
            query: sectionTitle,
            keywords: ["Kill switch": ["\(sectionTitle) extras"]],
            hintFormat: hintFormat
        )
        let rows = result.flatMap(\.rows)
        XCTAssertEqual(rows.map(\.title), ["Kill switch"])
        XCTAssertEqual(subtitles(rows), ["Always on"])
    }

    // MARK: - Locale and scripts

    /// Under a Turkish locale "I" folds to a dotless "ı", so a locale-aware fold misses "quic" in "QUIC".
    /// The tr_TR line goes through our fold, so it fails if the fold stops honouring its locale (for example back to `.current`).
    func testFoldingIgnoresTheUsersLocale() {
        XCTAssertEqual(SettingsSearch.fold("QUIC", locale: Locale(identifier: "tr_TR")), "qu\u{131}c")
        XCTAssertEqual(SettingsSearch.fold("QUIC", locale: nil), "quic")
        XCTAssertEqual(SettingsSearch.fold("QUIC"), "quic")
        XCTAssertTrue(SettingsSearch.matchesKeyword("QUIC", query: "quic"))
        let ipv6 = [AnySettingsSection(SettingsSection(viewModels: [row(ConnectionRow.ipv6)]))]
        XCTAssertEqual(titles(SettingsSearch.filter(ipv6, query: "ipv6")), [["Support IPv6"]])
    }

    func testHanAndKanaMatchInsideARun() {
        XCTAssertTrue(SettingsSearch.matchesKeyword("黑夜模式", query: "模式"))
        XCTAssertTrue(SettingsSearch.matchesKeyword("ダークモード", query: "モード"))
        XCTAssertTrue(SettingsSearch.matchesKeyword("SOCKS5ポート", query: "ポート"))
        XCTAssertFalse(SettingsSearch.matchesKeyword("Disguise your traffic", query: "isguise"))
        XCTAssertFalse(SettingsSearch.matchesKeyword("SOCKS5 proxy (for apps)", query: "ock"))
    }

    /// Full-width Latin from a CJK keyboard folds to plain Latin.
    func testFullWidthLatinMatches() {
        XCTAssertEqual(SettingsSearch.fold("ＳＯＣＫＳ"), "socks")
        XCTAssertTrue(SettingsSearch.matchesKeyword("SOCKS5 proxy (for apps)", query: "ＳＯＣＫＳ"))
        XCTAssertEqual(keywordTitles("ＳＯＣＫＳ"), ["App & wallet proxy"])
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
        let sections = [AnySettingsSection(SettingsSection(viewModels: [row(AppRow.appearanceChinese)]))]
        let rows = SettingsSearch.filter(sections, query: "模式", keywords: ["外观": ["黑夜模式"]], hintFormat: hintFormat).flatMap(\.rows)
        XCTAssertEqual(rows.map(\.title), ["外观"])
        XCTAssertEqual(SettingsSearch.matchedKeyword(in: ["黑夜模式"], query: "模式"), "黑夜模式")
        XCTAssertEqual(subtitles(rows), [includes("黑夜模式")])
    }

    // MARK: - Catalog

    func testEveryRowTitleKeyExistsInTheStringCatalog() throws {
        for key in SearchKeywords.keysByRowTitleKey.keys {
            XCTAssertNotEqual(try catalogEnglish(key), key)
        }
    }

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

private enum FooterRow: String, SettingsRowKind {
    static var sectionKind: AppSettingsSectionKind { .footer }

    case logout = "Log out"
}
