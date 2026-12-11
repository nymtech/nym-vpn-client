import Foundation
import Theme
import UIComponents

struct SettingsSearchSection: Hashable {
    let kind: AppSettingsSectionKind
    let rows: [SettingsListItemViewModel]
    let blocks: [SettingsBlock]
}

enum SettingsSearch {
    /// Matching rows and blocks per section, in display order; a section title match keeps the whole section.
    /// A row found only through one of its subpage keywords shows "Includes {keyword}" in place of its subtitle.
    static func filter(
        _ sections: [SettingsSection<AppSettingsSectionKind>],
        query: String,
        blocks: (AppSettingsSectionKind) -> [SettingsBlock] = { _ in [] }
    ) -> [SettingsSearchSection] {
        let query = query.trimmingCharacters(in: .whitespaces)
        func matches(_ text: String?) -> Bool {
            guard let text else { return false }
            return text.range(of: query, options: [.caseInsensitive, .diacriticInsensitive], locale: .current) != nil
        }
        func matchesOwnText(_ row: SettingsListItemViewModel) -> Bool {
            matches(row.title) || matches(row.subtitle.map { String($0.characters) })
        }
        func shown(_ row: SettingsListItemViewModel) -> SettingsListItemViewModel {
            guard !query.isEmpty, !matchesOwnText(row), let keyword = matchedKeyword(row, query: query) else { return row }
            return row.withSubtitle(String(format: "settings.search.includes".localizedString, keyword))
        }
        return sections.compactMap { section in
            let sectionBlocks = blocks(section.kind)
            let result: SettingsSearchSection
            if query.isEmpty || matches(section.kind.title) {
                result = SettingsSearchSection(kind: section.kind, rows: section.viewModels.map(shown), blocks: sectionBlocks)
            } else {
                result = SettingsSearchSection(
                    kind: section.kind,
                    rows: section.viewModels
                        .filter { matchesOwnText($0) || matchedKeyword($0, query: query) != nil }
                        .map(shown),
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
    static func matchesKeyword(_ keyword: String, query: String) -> Bool {
        let text = fold(keyword)
        let search = fold(query.trimmingCharacters(in: .whitespaces))
        guard !search.isEmpty else { return false }
        var searchRange = text.startIndex..<text.endIndex
        while let found = text.range(of: search, range: searchRange) {
            if found.lowerBound == text.startIndex || !isWordCharacter(text[text.index(before: found.lowerBound)]) {
                return true
            }
            searchRange = text.index(after: found.lowerBound)..<text.endIndex
        }
        return false
    }
}

private extension SettingsSearch {
    static func fold(_ text: String) -> String {
        text.folding(options: [.caseInsensitive, .diacriticInsensitive], locale: .current)
    }

    static func isWordCharacter(_ character: Character) -> Bool {
        character.isLetter || character.isNumber
    }
}
