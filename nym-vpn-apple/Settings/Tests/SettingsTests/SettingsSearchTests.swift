import XCTest
import Theme
import UIComponents
@testable import Settings

@MainActor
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
        SettingsListItemViewModel(accessory: .arrow, title: title, subtitle: subtitle, searchKeywords: { keywords }, action: {})
    }

    /// The English hint from the app's string catalog: the test bundle has none, so the code's default would be the bare key.
    private let hintFormat = "Includes %@"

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
    func testFoldingIgnoresTheUsersLocale() {
        let turkish = "QUIC".folding(options: [.caseInsensitive, .diacriticInsensitive], locale: Locale(identifier: "tr_TR"))
        XCTAssertNotEqual(turkish, "quic")
        XCTAssertEqual(SettingsSearch.fold("QUIC"), "quic")
        XCTAssertTrue(SettingsSearch.matchesKeyword("QUIC", query: "quic"))
        XCTAssertEqual(keywordTitles("quic"), ["Anti-censorship"])
        let ipv6 = [SettingsSection<AppSettingsSectionKind>(kind: .connection, viewModels: [row("Support IPv6")])]
        XCTAssertEqual(titles(SettingsSearch.filter(ipv6, query: "ipv6")), [["Support IPv6"]])
    }

    func testHanKanaAndHangulMatchInsideARun() {
        XCTAssertTrue(SettingsSearch.matchesKeyword("黑夜模式", query: "模式"))
        XCTAssertTrue(SettingsSearch.matchesKeyword("ダークモード", query: "モード"))
        XCTAssertTrue(SettingsSearch.matchesKeyword("다크모드", query: "모드"))
        XCTAssertTrue(SettingsSearch.matchesKeyword("SOCKS5ポート", query: "ポート"))
        XCTAssertFalse(SettingsSearch.matchesKeyword("Bridge transport", query: "ransport"))
        XCTAssertFalse(SettingsSearch.matchesKeyword("SOCKS5 port", query: "ock"))
    }

    func testHanKeywordFindsItsRowWithHint() {
        let sections = [SettingsSection<AppSettingsSectionKind>(kind: .app, viewModels: [keywordRow("外观", keywords: ["黑夜模式"])])]
        let rows = SettingsSearch.filter(sections, query: "模式", hintFormat: hintFormat).flatMap(\.rows)
        XCTAssertEqual(rows.map(\.title), ["外观"])
        XCTAssertEqual(rows.first.flatMap { SettingsSearch.matchedKeyword($0, query: "模式") }, "黑夜模式")
        XCTAssertEqual(rows.first?.subtitle.map { String($0.characters) }, includes("黑夜模式"))
    }

    // MARK: - Keywords follow what the subpage draws

    func testBridgeTransportsOnlyWhileBridgeModeIsOn() {
        XCTAssertEqual(SearchKeywords.antiCensorship(isBridgeModeOn: false), ["censorship.quic.title".localizedString])
        XCTAssertEqual(
            SearchKeywords.antiCensorship(isBridgeModeOn: true),
            (SearchKeywords.bridgeTransportKeys + ["censorship.quic.title"]).map(\.localizedString)
        )

        var isBridgeModeOn = false
        let sections = [
            SettingsSection<AppSettingsSectionKind>(
                kind: .connection,
                viewModels: [
                    SettingsListItemViewModel(
                        accessory: .arrow,
                        title: "Anti-censorship",
                        searchKeywords: { SearchKeywords.antiCensorship(isBridgeModeOn: isBridgeModeOn) },
                        action: {}
                    )
                ]
            )
        ]
        let hidden = SettingsSearch.filter(sections, query: "ssh")
        XCTAssertTrue(hidden.isEmpty)
        isBridgeModeOn = true
        XCTAssertEqual(SettingsSearch.filter(sections, query: "ssh").flatMap(\.rows).map(\.title), ["Anti-censorship"])
    }

    func testGeoExclusionControlsOnlyWhileEnabled() {
        XCTAssertEqual(SearchKeywords.geoExclusion(isEnabled: false), [])
        XCTAssertEqual(SearchKeywords.geoExclusion(isEnabled: true), SearchKeywords.geoExclusionEnabledKeys.map(\.localizedString))

        var isEnabled = false
        let sections = [
            SettingsSection<AppSettingsSectionKind>(
                kind: .routing,
                viewModels: [
                    SettingsListItemViewModel(
                        accessory: .arrow,
                        title: "Geo-exclusion",
                        searchKeywords: { SearchKeywords.geoExclusion(isEnabled: isEnabled) },
                        action: {}
                    )
                ]
            )
        ]
        let hidden = SettingsSearch.filter(sections, query: "socks5")
        XCTAssertTrue(hidden.isEmpty)
        isEnabled = true
        XCTAssertEqual(SettingsSearch.filter(sections, query: "socks5").flatMap(\.rows).map(\.title), ["Geo-exclusion"])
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
