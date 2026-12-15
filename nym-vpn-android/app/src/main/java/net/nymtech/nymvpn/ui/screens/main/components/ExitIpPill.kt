package net.nymtech.nymvpn.ui.screens.main.components

import androidx.compose.animation.Crossfade
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import net.nymtech.nymvpn.R
import net.nymtech.nymvpn.ui.common.labels.Pill
import nym_vpn_lib_types.TunnelConnectionData

/** Hidden when [exitIp] is null. Crossfade keeps the last address on screen while it fades out. */
@Composable
fun ExitIpPill(exitIp: String?, modifier: Modifier = Modifier) {
	Crossfade(targetState = exitIp, label = "exitIp", modifier = modifier) { ip ->
		if (ip != null) Pill(label = stringResource(R.string.exit_ip), value = ip)
	}
}

/** The exit gateway's public address. */
fun TunnelConnectionData.exitIp(): String? {
	val ip = when (this) {
		is TunnelConnectionData.Wireguard -> hostOf(v1.exit.endpoint)
		is TunnelConnectionData.Mixnet -> v1.exitIp
	}
	return ip.trim().ifEmpty { null }
}

// "1.2.3.4:51820" -> "1.2.3.4", "[2001:db8::1]:51820" -> "2001:db8::1"
private fun hostOf(endpoint: String): String = when {
	endpoint.startsWith('[') -> endpoint.substringAfter('[').substringBefore(']')
	endpoint.count { it == ':' } == 1 -> endpoint.substringBefore(':')
	else -> endpoint
}
