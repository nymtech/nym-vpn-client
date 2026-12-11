package net.nymtech.nymvpn.ui.screens.settings.components

import net.nymtech.nymvpn.R
import net.nymtech.nymvpn.ui.common.buttons.surface.SelectionItem
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class SettingsSearchTest {

	private val sectionTitles = mapOf(
		SettingsSection.ACCOUNT to "Account",
		SettingsSection.PROTECTION to "Protection",
		SettingsSection.CONNECTION to "Connection",
		SettingsSection.ROUTING to "Routing",
		SettingsSection.APP to "App",
		SettingsSection.HELP_DATA to "Help and data",
		SettingsSection.FOOTER to null,
	)

	private val entries = listOf(
		block(SettingsSection.ACCOUNT, "Get started"),
		row(SettingsSection.ACCOUNT, "Redeem a code"),
		row(SettingsSection.PROTECTION, "Block ads", "Blocking ads and trackers"),
		row(SettingsSection.PROTECTION, "Kill switch"),
		row(SettingsSection.CONNECTION, "Customize DNS"),
		row(SettingsSection.ROUTING, "Split tunneling"),
		row(SettingsSection.ROUTING, "Geo-exclusion", "Specific IP ranges connect directly"),
		block(SettingsSection.FOOTER, "Log out"),
		row(SettingsSection.FOOTER, "Quit NymVPN"),
		block(SettingsSection.FOOTER, "App version: 2.2.2"),
	)

	private fun row(section: SettingsSection, title: String, description: String? = null) = SettingsRow(section = section, title = title, description = description, item = SelectionItem(title = {}))

	private fun block(section: SettingsSection, title: String) = SettingsBlock(section = section, title = title, content = {})

	private fun filter(query: String) = filterSettingsEntries(entries, query) { sectionTitles.getValue(it) }
		.mapValues { (_, sectionEntries) -> sectionEntries.map { it.title } }

	@Test
	fun `matches part of a text ignoring case`() {
		assertTrue(matchesSearch("Customize DNS", "dns"))
	}

	@Test
	fun `matches ignoring accents`() {
		assertTrue(matchesSearch("Écran de démarrage", "ecran"))
	}

	@Test
	fun `does not match unrelated text`() {
		assertFalse(matchesSearch("Kill switch", "zzz"))
	}

	@Test
	fun `blank query keeps every section that has entries, in display order`() {
		val result = filter("  ")
		assertEquals(
			listOf(SettingsSection.ACCOUNT, SettingsSection.PROTECTION, SettingsSection.CONNECTION, SettingsSection.ROUTING, SettingsSection.FOOTER),
			result.keys.toList(),
		)
		assertEquals(listOf("Log out", "Quit NymVPN", "App version: 2.2.2"), result[SettingsSection.FOOTER])
	}

	@Test
	fun `row title match keeps only that row under its section`() {
		assertEquals(mapOf(SettingsSection.CONNECTION to listOf("Customize DNS")), filter(" dns "))
	}

	@Test
	fun `row description match keeps that row`() {
		assertEquals(mapOf(SettingsSection.PROTECTION to listOf("Block ads")), filter("trackers"))
	}

	@Test
	fun `block title match keeps that block`() {
		assertEquals(mapOf(SettingsSection.ACCOUNT to listOf("Get started")), filter("get started"))
		assertEquals(mapOf(SettingsSection.FOOTER to listOf("Log out")), filter("log out"))
	}

	@Test
	fun `footer entries are found by their own titles`() {
		assertEquals(mapOf(SettingsSection.FOOTER to listOf("Quit NymVPN")), filter("quit"))
		assertEquals(mapOf(SettingsSection.FOOTER to listOf("App version: 2.2.2")), filter("version"))
	}

	@Test
	fun `section title match keeps the whole section`() {
		assertEquals(mapOf(SettingsSection.ROUTING to listOf("Split tunneling", "Geo-exclusion")), filter("routing"))
		assertEquals(mapOf(SettingsSection.ACCOUNT to listOf("Get started", "Redeem a code")), filter("account"))
	}

	@Test
	fun `no match returns no sections`() {
		assertTrue(filter("zzz").isEmpty())
	}

	// Subpage keywords (#7186)

	private val keywordEntries = listOf(
		row(SettingsSection.PROTECTION, "Kill switch"),
		SettingsRow(
			section = SettingsSection.CONNECTION,
			title = "Anti-censorship",
			item = SelectionItem(title = {}),
			keywords = listOf("Bridge transport", "TLS", "SSH"),
		),
		SettingsRow(
			section = SettingsSection.HELP_DATA,
			title = "Logs & data",
			item = SelectionItem(title = {}),
			keywords = listOf("Your app errors & crashes", "Diagnostic tool"),
		),
		SettingsRow(
			section = SettingsSection.ROUTING,
			title = "Geo-exclusion",
			description = "Specific IP ranges connect directly",
			item = SelectionItem(title = {}),
			keywords = listOf("SOCKS5 port", "Excluded regions"),
		),
		SettingsRow(
			section = SettingsSection.APP,
			title = "Appearance",
			item = SelectionItem(title = {}),
			keywords = listOf("Dark theme", "Light theme", "Language", "App icon"),
		),
	)

	private fun keywordFilter(query: String) = filterSettingsEntries(keywordEntries, query) { sectionTitles.getValue(it) }
		.values.flatten().map { it.title }

	@Test
	fun `a subpage keyword finds the row that opens that subpage`() {
		assertEquals(listOf("Anti-censorship"), keywordFilter("tls"))
		assertEquals(listOf("Logs & data"), keywordFilter("crash"))
		assertEquals(listOf("Appearance"), keywordFilter("dark"))
		assertEquals(listOf("Geo-exclusion"), keywordFilter("socks"))
	}

	@Test
	fun `port finds Geo-exclusion, because it starts a word in SOCKS5 port`() {
		assertEquals(listOf("Geo-exclusion"), keywordFilter("port"))
		assertEquals("SOCKS5 port", matchedKeyword(keywordEntries[3], "port"))
	}

	@Test
	fun `a keyword matches ignoring accents`() {
		assertTrue(matchesKeyword("Thème sombre", "theme"))
		assertEquals(listOf("Appearance"), keywordFilter("thème"))
	}

	@Test
	fun `there are no secret words`() {
		assertTrue(keywordFilter("nerd").isEmpty())
	}

	@Test
	fun `a keyword matches from the start of a word only`() {
		assertTrue(matchesKeyword("Your app errors & crashes", "errors"))
		assertTrue(matchesKeyword("Bridge transport", "bridge tr"))
		assertFalse(matchesKeyword("Bridge transport", "ridge"))
		assertFalse(matchesKeyword("Bridge transport", "port"))
		assertFalse(matchesKeyword("TLS", " "))
		assertTrue(keywordFilter("ransport").isEmpty())
	}

	@Test
	fun `matchedKeyword names the subpage setting, and nothing when the row matched itself`() {
		val antiCensorship = keywordEntries[1]
		assertEquals("TLS", matchedKeyword(antiCensorship, "tls"))
		assertEquals(null, matchedKeyword(antiCensorship, "censorship"))
		assertEquals(null, matchedKeyword(antiCensorship, " "))
		assertEquals(null, matchedKeyword(keywordEntries[3], "geo"))
	}

	@Test
	fun `nothing is hidden, every row shows in the browse view`() {
		assertEquals(listOf("Kill switch", "Anti-censorship", "Geo-exclusion", "Appearance", "Logs & data"), keywordFilter(""))
	}

	@Test
	fun `in Chinese, Japanese and Korean a keyword matches from any character`() {
		assertTrue(matchesKeyword("深色主题", "主题"))
		assertTrue(matchesKeyword("ダークテーマ", "テーマ"))
		assertTrue(matchesKeyword("다크테마", "테마"))
		assertFalse(matchesKeyword("深色主题", "外观"))
	}

	@Test
	fun `in Latin script a fragment inside a word still finds nothing`() {
		assertFalse(matchesKeyword("Bridge transport", "ransport"))
		assertFalse(matchesKeyword("SOCKS5 port", "ock"))
		assertFalse(matchesKeyword("深色主题 theme", "heme"))
	}

	// Search only what is visible: a keyword counts while its control is shown on the subpage

	private val englishLabels = mapOf(
		R.string.censorship_transport_tls_title to "TLS",
		R.string.censorship_transport_quic_title to "QUIC",
		R.string.censorship_transport_ssh_title to "SSH",
		R.string.censorship_transport_title to "Bridge transport",
		R.string.censorship_quic_title to "Disguise your traffic",
		R.string.geo_exclusion_sock55_title to "SOCKS5 port",
		R.string.geo_exclusion_excluded_regions_label to "Excluded regions",
	)

	private fun visibleEntries(bridgeOn: Boolean, geoExclusionOn: Boolean) = listOf(
		row(SettingsSection.PROTECTION, "Kill switch"),
		SettingsRow(
			section = SettingsSection.CONNECTION,
			title = "Anti-censorship",
			item = SelectionItem(title = {}),
			keywords = SearchKeywords.antiCensorship(bridgeOn).map(englishLabels::getValue),
		),
		SettingsRow(
			section = SettingsSection.ROUTING,
			title = "Geo-exclusion",
			description = "Specific IP ranges connect directly",
			item = SelectionItem(title = {}),
			keywords = SearchKeywords.geoExclusion(geoExclusionOn).map(englishLabels::getValue),
		),
	)

	private fun visibleFilter(query: String, bridgeOn: Boolean = false, geoExclusionOn: Boolean = false) =
		filterSettingsEntries(visibleEntries(bridgeOn, geoExclusionOn), query) { sectionTitles.getValue(it) }.values.flatten()

	@Test
	fun `with the bridge off, the transport picker is hidden and tls finds nothing`() {
		assertTrue(visibleFilter("tls", bridgeOn = false).isEmpty())
		assertTrue(visibleFilter("bridge transport", bridgeOn = false).isEmpty())
	}

	@Test
	fun `with the bridge on, tls finds Anti-censorship and names TLS`() {
		val found = visibleFilter("tls", bridgeOn = true)
		assertEquals(listOf("Anti-censorship"), found.map { it.title })
		assertEquals("TLS", matchedKeyword(found.single(), "tls"))
	}

	@Test
	fun `Disguise your traffic is always shown, so it is always found`() {
		listOf(false, true).forEach { bridgeOn ->
			val found = visibleFilter("disguise", bridgeOn = bridgeOn)
			assertEquals(listOf("Anti-censorship"), found.map { it.title })
			assertEquals("Disguise your traffic", matchedKeyword(found.single(), "disguise"))
		}
	}

	@Test
	fun `with geo-exclusion off, socks and port find nothing`() {
		assertTrue(visibleFilter("socks", geoExclusionOn = false).isEmpty())
		assertTrue(visibleFilter("port", geoExclusionOn = false).isEmpty())
		assertTrue(visibleFilter("excluded", geoExclusionOn = false).isEmpty())
	}

	@Test
	fun `with geo-exclusion on, socks finds Geo-exclusion and names SOCKS5 port`() {
		val found = visibleFilter("socks", geoExclusionOn = true)
		assertEquals(listOf("Geo-exclusion"), found.map { it.title })
		assertEquals("SOCKS5 port", matchedKeyword(found.single(), "socks"))
		assertEquals("Excluded regions", matchedKeyword(visibleFilter("excluded", geoExclusionOn = true).single(), "excluded"))
	}
}
