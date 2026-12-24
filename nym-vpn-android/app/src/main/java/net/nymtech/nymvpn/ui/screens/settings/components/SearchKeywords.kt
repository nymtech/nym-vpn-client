package net.nymtech.nymvpn.ui.screens.settings.components

import androidx.compose.runtime.Composable
import androidx.compose.ui.res.stringResource
import net.nymtech.nymvpn.R

/**
 * Hand-picked subpage settings that search reaches, per row that opens them (#7186).
 * Picked for the words people type when they look for a feature, not every label on the subpage:
 * a name that repeats the row's own title, or says nothing on its own, stays out.
 * Only controls the subpage always shows are listed; a control shown only under a condition stays out.
 * The bridge transports (QUIC, TLS, SSH) are the exception: they name the feature, so they lead to the
 * page where bridges are turned on even while the transport picker is hidden.
 */
internal object SearchKeywords {
	val antiCensorship = listOf(
		R.string.censorship_quic_title,
		R.string.censorship_transport_quic_title,
		R.string.censorship_transport_tls_title,
		R.string.censorship_transport_ssh_title,
	)
	val mixnetTuning = listOf(R.string.mixnet_tuning_traffic_off_title, R.string.mixnet_tuning_delays_title)
	val logsAndData = listOf(R.string.optin_monitoring_title, R.string.privacy_diagnostic_tool)
	val appearance = listOf(R.string.dark_theme, R.string.light_theme, R.string.language, R.string.app_icon_title)
}

@Composable
internal fun searchKeywords(ids: List<Int>): List<String> = ids.map { stringResource(it) }
