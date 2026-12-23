package net.nymtech.nymvpn.ui.screens.settings.censorship

import android.content.res.Configuration
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.Font
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.tooling.preview.Preview
import androidx.compose.ui.unit.dp
import androidx.hilt.lifecycle.viewmodel.compose.hiltViewModel
import net.nymtech.nymvpn.R
import net.nymtech.nymvpn.ui.AppUiState
import net.nymtech.nymvpn.ui.screens.settings.censorship.components.QuicSection
import net.nymtech.nymvpn.ui.screens.settings.censorship.components.StealthApiSection
import net.nymtech.nymvpn.ui.screens.settings.censorship.components.TransportPreferenceSection
import net.nymtech.nymvpn.ui.screens.settings.censorship.components.showsTransportPreference
import net.nymtech.nymvpn.ui.theme.NymVPNTheme
import net.nymtech.nymvpn.ui.theme.Theme
import net.nymtech.nymvpn.util.extensions.scaledWidth
import nym_vpn_lib_types.BridgeMode
import nym_vpn_lib_types.BridgeTransport

@Composable
fun CensorshipScreen(appUiState: AppUiState, viewModel: CensorshipViewModel = hiltViewModel()) {
	CensorshipScreen(
		bridgeMode = appUiState.settings.bridgeMode,
		onBridgeModeSelected = { mode -> viewModel.onBridgeModeSelected(mode) },
		stealthModeEnabled = appUiState.vpnConfig.stealthMode,
		onStealthModeEnable = { enabled -> viewModel.onStealthModeEnabled(enabled) },
		transportPreference = appUiState.vpnConfig.transportPreference,
		onTransportPreferenceSelected = { preference -> viewModel.onTransportPreferenceSelected(preference) },
	)
}

@Composable
fun CensorshipScreen(
	bridgeMode: BridgeMode,
	onBridgeModeSelected: (BridgeMode) -> Unit,
	stealthModeEnabled: Boolean = false,
	onStealthModeEnable: (Boolean) -> Unit = {},
	transportPreference: BridgeTransport? = null,
	onTransportPreferenceSelected: (BridgeTransport?) -> Unit = {},
) {
	val scrollState = rememberScrollState()
	Column(
		horizontalAlignment = Alignment.Start,
		modifier = Modifier
			.fillMaxSize()
			.verticalScroll(scrollState)
			.padding(horizontal = 12.dp.scaledWidth())
			.navigationBarsPadding(),
	) {
		Text(
			text = stringResource(R.string.censorship_description),
			style = MaterialTheme.typography.bodyMedium,
			color = MaterialTheme.colorScheme.onBackground,
			fontFamily = FontFamily(Font(R.font.lab_grotesque_regular)),
			modifier = Modifier
				.fillMaxWidth()
				.padding(top = 16.dp),
		)
		QuicSection(
			bridgeMode,
			onBridgeModeSelected,
			modifier = Modifier
				.fillMaxWidth()
				.padding(top = 24.dp),
		)
		// the transport pin belongs to Disguise your traffic, so it sits right under it
		if (showsTransportPreference(bridgeMode, transportPreference)) {
			TransportPreferenceSection(
				bridgeMode = bridgeMode,
				transportPreference = transportPreference,
				onTransportPreferenceSelected = onTransportPreferenceSelected,
				modifier = Modifier.fillMaxWidth().padding(top = 24.dp),
			)
		}
		StealthApiSection(
			isEnabled = stealthModeEnabled,
			onEnable = onStealthModeEnable,
			modifier = Modifier.fillMaxWidth().padding(top = 24.dp),
		)
	}
}

@Composable
@Preview(uiMode = Configuration.UI_MODE_NIGHT_YES)
internal fun PreviewCensorshipScreen() {
	NymVPNTheme(Theme.default()) {
		CensorshipScreen(bridgeMode = BridgeMode.AUTO, onBridgeModeSelected = {})
	}
}
