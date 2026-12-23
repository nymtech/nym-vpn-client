package net.nymtech.nymvpn.ui.screens.settings.components

import androidx.compose.runtime.Composable
import net.nymtech.nymvpn.ui.common.buttons.surface.SelectionItem

/**
 * A searchable item on the settings screen; [description] is null when absent or not plain text.
 * [keywords] are the names of settings on the subpage this entry opens, so search reaches them;
 * only a [SettingsRow] opens a subpage, so only rows carry them and show the matching one as a hint.
 */
sealed interface SettingsEntry {
	val section: SettingsSection
	val title: String
	val description: String?
	val keywords: List<String> get() = emptyList()
}

class SettingsRow(
	override val section: SettingsSection,
	override val title: String,
	override val description: String? = null,
	val item: SelectionItem,
	override val keywords: List<String> = emptyList(),
) : SettingsEntry

class SettingsBlock(override val section: SettingsSection, override val title: String, override val description: String? = null, val content: @Composable () -> Unit) : SettingsEntry
