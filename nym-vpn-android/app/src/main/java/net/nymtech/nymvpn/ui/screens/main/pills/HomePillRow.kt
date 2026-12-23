package net.nymtech.nymvpn.ui.screens.main.pills

import androidx.compose.foundation.ScrollState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.graphics.BlendMode
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.CompositingStrategy
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.tooling.preview.Preview
import androidx.compose.ui.unit.dp
import net.nymtech.nymvpn.R
import net.nymtech.nymvpn.ui.common.labels.Pill
import net.nymtech.nymvpn.ui.theme.NymVPNTheme
import net.nymtech.nymvpn.ui.theme.Theme
import nym_vpn_lib_types.BridgeMode
import nym_vpn_lib_types.BridgeTransport

private val PillGap = 5.dp

// two rows of 24dp pills; past that the box scrolls
private val MaxHeight = 24.dp * 2 + PillGap
private const val FADE_START = 0.7f

/** Wraps into centred rows; past two rows it scrolls, with a fade at the bottom while more is below. */
@Composable
fun HomePillRow(pills: List<HomePill>, onPillClick: (HomePill) -> Unit, modifier: Modifier = Modifier) {
	if (pills.isEmpty()) return
	val scroll = rememberScrollState()
	FlowRow(
		horizontalArrangement = Arrangement.spacedBy(PillGap, Alignment.CenterHorizontally),
		verticalArrangement = Arrangement.spacedBy(PillGap),
		modifier = modifier
			.heightIn(max = MaxHeight)
			.fadeBottom(scroll)
			.verticalScroll(scroll),
	) {
		pills.forEach { pill ->
			val (label, value) = pill.text()
			Pill(label = label, value = value, onClickLabel = stringResource(R.string.home_pill_click_label), onClick = { onPillClick(pill) })
		}
	}
}

// a pinned transport shows only with bridges on; otherwise the bridge mode
private fun HomePill.Bridge.valueRes(): Int = when (transport.takeIf { mode == BridgeMode.ON }) {
	BridgeTransport.QUIC -> R.string.censorship_transport_quic_title
	BridgeTransport.TLS -> R.string.censorship_transport_tls_title
	BridgeTransport.SSH -> R.string.censorship_transport_ssh_title
	null -> if (mode == BridgeMode.ON) R.string.censorship_bridge_on_title else R.string.censorship_bridge_auto_title
}

@Composable
private fun HomePill.text(): Pair<String, String> = when (this) {
	is HomePill.Bridge -> stringResource(R.string.home_pill_bridge) to stringResource(valueRes())
	HomePill.Tuning -> stringResource(R.string.home_pill_tuning) to stringResource(R.string.home_pill_custom)
	is HomePill.SplitTunnel -> stringResource(R.string.home_pill_split_tunnel) to pluralStringResource(R.plurals.home_pill_apps, apps, apps)
	is HomePill.Excluded -> stringResource(R.string.home_pill_excluded) to pluralStringResource(R.plurals.home_pill_regions, regions, regions)
	HomePill.Dns -> stringResource(R.string.home_pill_dns) to stringResource(R.string.home_pill_custom)
}

private fun Modifier.fadeBottom(scroll: ScrollState): Modifier = this
	// offscreen only when the row can scroll, the only time the fade draws
	.graphicsLayer { compositingStrategy = if (scroll.maxValue > 0) CompositingStrategy.Offscreen else CompositingStrategy.Auto }
	.drawWithContent {
		drawContent()
		if (scroll.canScrollForward) {
			drawRect(
				brush = Brush.verticalGradient(FADE_START to Color.Black, 1f to Color.Transparent),
				blendMode = BlendMode.DstIn,
			)
		}
	}

@Preview(widthDp = 192, backgroundColor = 0xFF0A0A0A, showBackground = true)
@Composable
private fun HomePillRowPreview() {
	NymVPNTheme(Theme.DARK_MODE) {
		Surface(color = MaterialTheme.colorScheme.background) {
			HomePillRow(
				pills = listOf(HomePill.Bridge(BridgeMode.ON, BridgeTransport.QUIC), HomePill.SplitTunnel(3), HomePill.Excluded(2), HomePill.Dns),
				onPillClick = {},
				modifier = Modifier.padding(16.dp),
			)
		}
	}
}
