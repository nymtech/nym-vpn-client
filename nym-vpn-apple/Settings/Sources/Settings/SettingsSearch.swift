import Foundation
import Theme
import UIComponents

struct SettingsSearchSection: Identifiable {
    let section: AnySettingsSection<AppSettingsSectionKind>
    let blocks: [SettingsBlock]
    /// "Includes {keyword}" by row id, for rows found only through a subpage keyword.
    var hints: [AnyHashable: String] = [:]

    var kind: AppSettingsSectionKind { section.kind }
    var rows: [SettingsListItemViewModel] { section.viewModels }
    var id: AppSettingsSectionKind { kind }
}

enum SettingsSearch {
    /// Matching rows and blocks per section; a section title match keeps the whole section.
    /// `hintFormat` defaults to the string catalog.
    static func filter(
        _ sections: [AnySettingsSection<AppSettingsSectionKind>],
        query: String,
        hintFormat: String? = nil,
        blocks: (AppSettingsSectionKind) -> [SettingsBlock] = { _ in [] }
    ) -> [SettingsSearchSection] {
        let search = fold(query.trimmingCharacters(in: .whitespaces))
        func matches(_ text: String?) -> Bool {
            guard let text else { return false }
            return fold(text).contains(search)
        }
        lazy var hint = hintFormat ?? SearchKeywords.hintKey.localizedString
        return sections.compactMap { section in
            let sectionBlocks = blocks(section.kind)
            let result: SettingsSearchSection
            if search.isEmpty || matches(section.kind.title) {
                result = SettingsSearchSection(section: section, blocks: sectionBlocks)
            } else {
                var hints: [AnyHashable: String] = [:]
                let rows = section.filter { row in
                    if matches(row.title) || matches(row.subtitle.map { String($0.characters) }) {
                        return true
                    }
                    guard let keyword = firstKeyword(in: row.searchKeywords, search: search) else {
                        return false
                    }
                    hints[row.id] = String(format: hint, keyword)
                    return true
                }
                result = SettingsSearchSection(section: rows, blocks: sectionBlocks.filter { matches($0.title) }, hints: hints)
            }
            return result.rows.isEmpty && result.blocks.isEmpty ? nil : result
        }
    }
}

private extension SettingsSearch {
    /// Folds case, accents and width without a locale, so a Turkish locale still matches "quic" to "QUIC".
    static func fold(_ text: String) -> String {
        text.folding(options: [.caseInsensitive, .diacriticInsensitive, .widthInsensitive], locale: nil)
    }

    static func firstKeyword(in keywords: [String], search: String) -> String? {
        keywords.first { startsWord(search, in: fold($0)) }
    }

    /// Keywords match from a word start; Han and Kana have no spaces, so they also match inside a run.
    static func startsWord(_ search: String, in text: String) -> Bool {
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

    static func isWordCharacter(_ character: Character) -> Bool {
        character.isLetter || character.isNumber
    }

    static func isCJK(_ character: Character) -> Bool {
        String(character).range(of: "^[\\p{Han}\\p{Hiragana}\\p{Katakana}]", options: .regularExpression) != nil
    }
}
