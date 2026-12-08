package net.nymtech.nymvpn.ui.screens.settings.components

import java.text.Normalizer

private val combiningMarks = Regex("\\p{M}+")

private fun foldForSearch(text: String) = Normalizer.normalize(text, Normalizer.Form.NFD).replace(combiningMarks, "").lowercase()

/** True when [text] contains [query], ignoring case and accents. */
fun matchesSearch(text: String, query: String): Boolean = foldForSearch(text).contains(foldForSearch(query))

/**
 * True when [query] starts a word in [keyword], ignoring case and accents: "ssh" finds SSH and "crash" finds
 * "errors & crashes", but a fragment inside a word does not, so keywords stay precise.
 */
fun matchesKeyword(keyword: String, query: String): Boolean {
	val text = foldForSearch(keyword)
	val search = foldForSearch(query)
	if (search.isEmpty()) return false
	var at = text.indexOf(search)
	while (at >= 0) {
		if (at == 0 || !text[at - 1].isLetterOrDigit()) return true
		at = text.indexOf(search, at + 1)
	}
	return false
}

private fun SettingsEntry.matchesOwnText(query: String): Boolean = matchesSearch(title, query) || description?.let { matchesSearch(it, query) } == true

/**
 * The subpage setting that made this entry match, or null when the entry matched on its own
 * title or description (or not at all). Shown under the row so a search for "TLS" says where TLS lives.
 */
fun matchedKeyword(entry: SettingsEntry, query: String): String? {
	val search = query.trim()
	if (search.isEmpty() || entry.matchesOwnText(search)) return null
	return entry.keywords.firstOrNull { matchesKeyword(it, search) }
}

private fun SettingsEntry.matchesSearch(query: String): Boolean = matchesOwnText(query) || keywords.any { matchesKeyword(it, query) }

/** Matching entries per section, in display order; a section title match keeps the whole section. */
fun filterSettingsEntries(entries: List<SettingsEntry>, query: String, sectionTitle: (SettingsSection) -> String?): Map<SettingsSection, List<SettingsEntry>> {
	val search = query.trim()
	return buildMap {
		SettingsSection.entries.forEach { section ->
			val sectionEntries = entries.filter { it.section == section }
			val title = sectionTitle(section)
			val matches = if (search.isEmpty() || (title != null && matchesSearch(title, search))) {
				sectionEntries
			} else {
				sectionEntries.filter { it.matchesSearch(search) }
			}
			if (matches.isNotEmpty()) put(section, matches)
		}
	}
}
