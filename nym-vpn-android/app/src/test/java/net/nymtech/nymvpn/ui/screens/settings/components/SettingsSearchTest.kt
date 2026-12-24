package net.nymtech.nymvpn.ui.screens.settings.components

import net.nymtech.nymvpn.R
import net.nymtech.nymvpn.ui.common.buttons.surface.SelectionItem
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File
import javax.xml.parsers.DocumentBuilderFactory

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

	// Subpage keywords (#7186): only controls the subpage always shows, plus the bridge transports

	// The keyword ids come from SearchKeywords, but their English text is copied from values/strings.xml:
	// update this map when one of those labels is renamed, or these tests check the old wording.
	private val englishLabels = mapOf(
		R.string.censorship_quic_title to "Disguise your traffic",
		R.string.censorship_transport_quic_title to "QUIC",
		R.string.censorship_transport_tls_title to "TLS",
		R.string.censorship_transport_ssh_title to "SSH",
		R.string.mixnet_tuning_traffic_off_title to "Background cover traffic rate",
		R.string.mixnet_tuning_delays_title to "Packet mixing",
		R.string.optin_monitoring_title to "Your app errors & crashes",
		R.string.privacy_diagnostic_tool to "Diagnostic tool",
		R.string.dark_theme to "Dark theme",
		R.string.light_theme to "Light theme",
		R.string.language to "Language",
		R.string.app_icon_title to "App icon",
	)

	private val stringsXml: Map<String, String> by lazy {
		// Gradle runs unit tests from the module dir; the other roots cover a run from the project or repo root
		val file = listOf("", "app/", "nym-vpn-android/app/").map { File("${it}src/main/res/values/strings.xml") }.first { it.isFile }
		val nodes = DocumentBuilderFactory.newInstance().newDocumentBuilder().parse(file).getElementsByTagName("string")
		(0 until nodes.length).map(nodes::item).associate { node ->
			node.attributes.getNamedItem("name").nodeValue to node.textContent.replace(Regex("""\\(.)""")) {
				when (val c = it.groupValues[1]) {
					"n" -> "\n"
					"t" -> "\t"
					else -> c
				}
			}
		}
	}

	private fun resourceName(id: Int) = R.string::class.java.fields.first { it.getInt(null) == id }.name

	@Test
	fun `englishLabels match strings xml for every keyword id`() {
		val keywordIds = SearchKeywords::class.java.declaredFields
			.filter { List::class.java.isAssignableFrom(it.type) }
			.flatMap { field -> field.apply { isAccessible = true }.get(SearchKeywords) as List<*> }
			.map { it as Int }
		assertTrue(keywordIds.isNotEmpty())
		keywordIds.forEach { id ->
			val name = resourceName(id)
			assertEquals("englishLabels for $name", stringsXml[name], englishLabels[id])
		}
		englishLabels.keys.forEach { id ->
			assertTrue("${resourceName(id)} is missing from strings.xml", resourceName(id) in stringsXml)
		}
	}

	private fun keywordRow(section: SettingsSection, title: String, keywords: List<Int>, description: String? = null) = SettingsRow(
		section = section,
		title = title,
		description = description,
		item = SelectionItem(title = {}),
		keywords = keywords.map(englishLabels::getValue),
	)

	private val keywordEntries = listOf(
		row(SettingsSection.PROTECTION, "Kill switch"),
		keywordRow(SettingsSection.PROTECTION, "Mixnet tuning", SearchKeywords.mixnetTuning),
		keywordRow(SettingsSection.CONNECTION, "Anti-censorship", SearchKeywords.antiCensorship),
		row(SettingsSection.ROUTING, "Geo-exclusion", "Specific IP ranges connect directly"),
		keywordRow(SettingsSection.APP, "Appearance", SearchKeywords.appearance),
		keywordRow(SettingsSection.HELP_DATA, "Logs & data", SearchKeywords.logsAndData),
		row(SettingsSection.HELP_DATA, "Support"),
	)

	private val antiCensorship = keywordEntries[2]
	private val geoExclusion = keywordEntries[3]

	private fun keywordFilter(query: String) = filterSettingsEntries(keywordEntries, query) { sectionTitles.getValue(it) }
		.values.flatten().map { it.title }

	@Test
	fun `a subpage keyword finds the row that opens that subpage`() {
		assertEquals(listOf("Logs & data"), keywordFilter("crash"))
		assertEquals(listOf("Appearance"), keywordFilter("dark"))
		assertEquals(listOf("Mixnet tuning"), keywordFilter("packet"))
	}

	@Test
	fun `disguise finds Anti-censorship and names Disguise your traffic`() {
		assertEquals(listOf("Anti-censorship"), keywordFilter("disguise"))
		assertEquals("Disguise your traffic", matchedKeyword(antiCensorship, "disguise"))
	}

	@Test
	fun `Anti-censorship keeps Disguise your traffic and the bridge transports, Geo-exclusion has no keywords`() {
		assertEquals(
			listOf(
				R.string.censorship_quic_title,
				R.string.censorship_transport_quic_title,
				R.string.censorship_transport_tls_title,
				R.string.censorship_transport_ssh_title,
			),
			SearchKeywords.antiCensorship,
		)
		assertTrue(geoExclusion.keywords.isEmpty())
	}

	@Test
	fun `quic, tls and ssh find Anti-censorship and name the transport`() {
		listOf("quic" to "QUIC", "tls" to "TLS", "ssh" to "SSH").forEach { (query, transport) ->
			assertEquals(listOf("Anti-censorship"), keywordFilter(query))
			assertEquals(transport, matchedKeyword(antiCensorship, query))
		}
	}

	@Test
	fun `socks finds no keyword`() {
		assertTrue(keywordFilter("socks").isEmpty())
	}

	@Test
	fun `port carries no hint on Anti-censorship or Geo-exclusion`() {
		val found = keywordFilter("port")
		assertFalse("Anti-censorship" in found)
		assertFalse("Geo-exclusion" in found)
		assertEquals(null, matchedKeyword(antiCensorship, "port"))
		assertEquals(null, matchedKeyword(geoExclusion, "port"))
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
		assertFalse(matchesKeyword("Disguise your traffic", " "))
		assertTrue(keywordFilter("ransport").isEmpty())
		assertTrue(keywordFilter("isguise").isEmpty())
	}

	@Test
	fun `matchedKeyword names the subpage setting, and nothing when the row matched itself`() {
		assertEquals("Dark theme", matchedKeyword(keywordEntries[4], "dark"))
		assertEquals(null, matchedKeyword(antiCensorship, "censorship"))
		assertEquals(null, matchedKeyword(antiCensorship, " "))
		assertEquals(null, matchedKeyword(geoExclusion, "geo"))
	}

	@Test
	fun `nothing is hidden, every row shows in the browse view`() {
		assertEquals(
			listOf("Kill switch", "Mixnet tuning", "Anti-censorship", "Geo-exclusion", "Appearance", "Logs & data", "Support"),
			keywordFilter(""),
		)
	}

	@Test
	fun `in Chinese and Japanese a keyword matches from any character`() {
		assertTrue(matchesKeyword("深色主题", "主题"))
		assertTrue(matchesKeyword("ダークテーマ", "テーマ"))
		assertFalse(matchesKeyword("深色主题", "外观"))
	}

	@Test
	fun `a Han query matches right after a Latin letter`() {
		assertTrue(matchesKeyword("Wi中", "中"))
	}

	@Test
	fun `a Latin query matches right after a Han character`() {
		assertTrue(matchesKeyword("中abc", "abc"))
	}

	@Test
	fun `in Korean, written with spaces, a keyword matches from the start of a word only`() {
		assertFalse(matchesKeyword("다크모드", "모드"))
		assertTrue(matchesKeyword("다크 모드", "모드"))
		assertTrue(matchesKeyword("다크테마", "다크"))
	}

	@Test
	fun `in Latin script a fragment inside a word still finds nothing`() {
		assertFalse(matchesKeyword("Bridge transport", "ransport"))
		assertFalse(matchesKeyword("SOCKS5 port", "ock"))
		assertFalse(matchesKeyword("深色主题 theme", "heme"))
		assertTrue(keywordFilter("ock").isEmpty())
	}
}
