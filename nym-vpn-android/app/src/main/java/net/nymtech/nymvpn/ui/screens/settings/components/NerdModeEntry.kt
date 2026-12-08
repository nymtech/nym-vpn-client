package net.nymtech.nymvpn.ui.screens.settings.components

import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.DataObject
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.res.stringResource
import net.nymtech.nymvpn.R
import net.nymtech.nymvpn.ui.common.buttons.ScaledSwitch
import net.nymtech.nymvpn.ui.common.buttons.surface.SelectionItem
import net.nymtech.nymvpn.ui.screens.settings.SettingsActions
import net.nymtech.nymvpn.ui.screens.settings.SettingsValues

/**
 * Nerd mode, a secret: listed only for a search for "nerd" (see [showNerdModeEntry]), and kept listed once on.
 * Its own card at the end of Settings, just above the version line. It only adds detail on home.
 */
@Composable
fun nerdModeEntry(values: SettingsValues, actions: SettingsActions): SettingsEntry {
	val title = stringResource(R.string.settings_nerd_mode_title)
	val summary = stringResource(R.string.settings_nerd_mode_description)
	return SettingsBlock(
		section = SettingsSection.FOOTER,
		title = title,
		description = summary,
		content = {
			SettingsGroup(
				items = listOf(
					SelectionItem(
						leading = { SettingsIcon(Icons.Outlined.DataObject, title) },
						trailing = { ScaledSwitch(checked = values.nerdMode, onClick = actions.onNerdModeEnable) },
						title = { SettingsTitle(title) },
						description = {
							Text(summary, style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
						},
						onClick = { actions.onNerdModeEnable(!values.nerdMode) },
					),
				),
			)
		},
	)
}

/**
 * Nerd mode is a secret: its switch exists only as the answer to a search for "nerd", and stays
 * in the list once it is on, so it can be turned off. It only adds detail; it never hides a setting.
 */
fun showNerdModeEntry(nerdMode: Boolean, query: String): Boolean = nerdMode || query.contains(NERD_QUERY, ignoreCase = true)

private const val NERD_QUERY = "nerd"
