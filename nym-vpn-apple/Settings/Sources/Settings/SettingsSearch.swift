import Foundation
import Theme
import UIComponents

struct SettingsSearchSection: Hashable {
    let kind: AppSettingsSectionKind
    let rows: [SettingsListItemViewModel]
    let blocks: [SettingsBlock]
}

enum SettingsSearch {
    /// Matching rows and blocks per section, in display order; a section title match keeps the whole section as it is.
    /// A row listed only because of one of its subpage keywords shows the hint ("Includes {keyword}") in place of its subtitle.
    static func filter(
        _ sections: [SettingsSection<AppSettingsSectionKind>],
        query: String,
        hintFormat: String = SearchKeywords.hintKey.localizedString,
        blocks: (AppSettingsSectionKind) -> [SettingsBlock] = { _ in [] }
    ) -> [SettingsSearchSection] {
        let search = fold(query.trimmingCharacters(in: .whitespaces))
        func matches(_ text: String?) -> Bool {
            guard let text else { return false }
            return fold(text).contains(search)
        }
        func matchesOwnText(_ row: SettingsListItemViewModel) -> Bool {
            matches(row.title) || matches(row.subtitle.map { String($0.characters) })
        }
        return sections.compactMap { section in
            let sectionBlocks = blocks(section.kind)
            let result: SettingsSearchSection
            if search.isEmpty || matches(section.kind.title) {
                result = SettingsSearchSection(kind: section.kind, rows: section.viewModels, blocks: sectionBlocks)
            } else {
                result = SettingsSearchSection(
                    kind: section.kind,
                    rows: section.viewModels.compactMap { row in
                        if matchesOwnText(row) {
                            return row
                        }
                        guard let keyword = matchedKeyword(row, query: query) else { return nil }
                        return row.withSubtitle(String(format: hintFormat, keyword))
                    },
                    blocks: sectionBlocks.filter { matches($0.title) }
                )
            }
            return result.rows.isEmpty && result.blocks.isEmpty ? nil : result
        }
    }

    /// The first of the row's keywords that `query` matches, or nil.
    static func matchedKeyword(_ row: SettingsListItemViewModel, query: String) -> String? {
        row.searchKeywords.first { matchesKeyword($0, query: query) }
    }

    /// True when `query` starts a word in `keyword`, ignoring case and accents:
    /// "ssh" finds SSH and "crash" finds "errors & crashes", but a fragment inside a word finds nothing.
    /// Chinese and Japanese (Han, Hiragana, Katakana) have no spaces between words, so a match next to one of those counts too.
    /// Korean is written with spaces, so Hangul needs a word start like Latin.
    static func matchesKeyword(_ keyword: String, query: String) -> Bool {
        let text = fold(keyword)
        let search = fold(query.trimmingCharacters(in: .whitespaces))
        guard !search.isEmpty else { return false }
        var searchRange = text.startIndex..<text.endIndex
        while let found = text.range(of: search, range: searchRange) {
            if found.lowerBound == text.startIndex || isCJK(text[found.lowerBound]) {
                return true
            }
            let previous = text[text.index(before: found.lowerBound)]
            if !isWordCharacter(previous) || isCJK(previous) {
                return true
            }
            searchRange = text.index(after: found.lowerBound)..<text.endIndex
        }
        return false
    }

    /// Case and accent folding with no locale, so the result does not depend on the user's region:
    /// under a Turkish locale "QUIC" would fold to "quıc" and "quic" would miss it.
    /// `locale` is for tests only; the app always folds with nil.
    static func fold(_ text: String, locale: Locale? = nil) -> String {
        text.folding(options: [.caseInsensitive, .diacriticInsensitive], locale: locale)
    }
}

private extension SettingsSearch {
    static func isWordCharacter(_ character: Character) -> Bool {
        character.isLetter || character.isNumber
    }

    /// True when the character is Han, Hiragana or Katakana.
    static func isCJK(_ character: Character) -> Bool {
        String(character).range(of: "^[\\p{Han}\\p{Hiragana}\\p{Katakana}]", options: .regularExpression) != nil
    }
}
