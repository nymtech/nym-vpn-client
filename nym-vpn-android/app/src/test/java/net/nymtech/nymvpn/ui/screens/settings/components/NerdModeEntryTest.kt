package net.nymtech.nymvpn.ui.screens.settings.components

import net.nymtech.nymvpn.ui.common.buttons.surface.SelectionItem
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class NerdModeEntryTest {

	@Test
	fun `the nerd mode switch appears only for a search for nerd while off`() {
		assertFalse(showNerdModeEntry(nerdMode = false, query = ""))
		assertFalse(showNerdModeEntry(nerdMode = false, query = "advanced"))
		assertFalse(showNerdModeEntry(nerdMode = false, query = "ne"))
		assertTrue(showNerdModeEntry(nerdMode = false, query = "Nerd"))
	}

	@Test
	fun `once on, the nerd mode switch stays listed so it can be turned off`() {
		assertTrue(showNerdModeEntry(nerdMode = true, query = ""))
	}

	@Test
	fun `a kept entry survives a query that does not match its translated title`() {
		val card = SettingsBlock(section = SettingsSection.FOOTER, title = "Mode expert", content = {})
		val entries = listOf(
			SettingsRow(section = SettingsSection.PROTECTION, title = "Kill switch", item = SelectionItem(title = {})),
			card,
		)
		val found = filterSettingsEntries(entries, "nerd", keep = { it === card }) { null }
		assertEquals(listOf(card), found.values.flatten())
		assertTrue(filterSettingsEntries(entries, "nerd") { null }.isEmpty())
	}
}
