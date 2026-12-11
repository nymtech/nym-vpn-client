package net.nymtech.nymvpn.ui.screens.settings.components

import androidx.compose.runtime.Composable
import androidx.compose.ui.res.stringResource
import net.nymtech.nymvpn.R

/**
 * Hand-picked subpage settings that search reaches, per row that opens them (#7186).
 * Picked for the words people type when they look for a feature, not every label on the subpage:
 * a name that repeats the row's own title, or says nothing on its own, stays out.
 * A keyword counts only while its control is shown on the subpage, so each list takes the state that subpage uses.
 */
internal object SearchKeywords {
	/** The transport picker shows only while a bridge is in use (`bridgeMode != BridgeMode.OFF`). */
	fun antiCensorship(bridgeOn: Boolean): List<Int> = buildList {
		if (bridgeOn) {
			add(R.string.censorship_transport_tls_title)
			add(R.string.censorship_transport_quic_title)
			add(R.string.censorship_transport_ssh_title)
			add(R.string.censorship_transport_title)
		}
		add(R.string.censorship_quic_title)
	}

	val mixnetTuning = listOf(R.string.mixnet_tuning_traffic_off_title, R.string.mixnet_tuning_delays_title)

	/** The SOCKS5 port and the excluded regions show only while geo-exclusion is on. */
	fun geoExclusion(enabled: Boolean): List<Int> = if (enabled) {
		listOf(R.string.geo_exclusion_sock55_title, R.string.geo_exclusion_excluded_regions_label)
	} else {
		emptyList()
	}

	val logsAndData = listOf(R.string.optin_monitoring_title, R.string.privacy_diagnostic_tool)
	val appearance = listOf(R.string.dark_theme, R.string.light_theme, R.string.language, R.string.app_icon_title)
}

@Composable
internal fun searchKeywords(ids: List<Int>): List<String> = ids.map { stringResource(it) }
