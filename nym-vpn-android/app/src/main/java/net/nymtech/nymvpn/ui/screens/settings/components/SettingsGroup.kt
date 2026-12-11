package net.nymtech.nymvpn.ui.screens.settings.components

import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.res.stringResource
import net.nymtech.nymvpn.R
import net.nymtech.nymvpn.ui.common.buttons.surface.SelectionItem
import net.nymtech.nymvpn.ui.common.buttons.surface.SurfaceSelectionGroupButton

@Composable
fun SettingsGroup(items: List<SelectionItem>, modifier: Modifier = Modifier, background: Color = MaterialTheme.colorScheme.primaryContainer) {
	SurfaceSelectionGroupButton(
		items = items,
		background = background,
		modifier = modifier,
	)
}

/**
 * Consecutive rows share one [SettingsGroup]; blocks are drawn on their own.
 * A row found through a subpage keyword for [query] names that setting under its title.
 */
@Composable
fun SettingsEntryList(entries: List<SettingsEntry>, query: String = "") {
	var index = 0
	while (index < entries.size) {
		when (val entry = entries[index]) {
			is SettingsBlock -> {
				entry.content()
				index++
			}
			is SettingsRow -> {
				val rows = entries.drop(index).takeWhile { it is SettingsRow }.filterIsInstance<SettingsRow>()
				SettingsGroup(items = rows.map { it.itemWithSearchHint(query) })
				index += rows.size
			}
		}
	}
}

@Composable
private fun SettingsRow.itemWithSearchHint(query: String): SelectionItem {
	val keyword = matchedKeyword(this, query) ?: return item
	val hint = stringResource(R.string.settings_search_includes, keyword)
	return item.copy(
		description = {
			Text(hint, style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.primary)
		},
	)
}
