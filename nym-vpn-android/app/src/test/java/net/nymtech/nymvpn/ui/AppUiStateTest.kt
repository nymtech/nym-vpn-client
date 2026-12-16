package net.nymtech.nymvpn.ui

import net.nymtech.nymvpn.ui.screens.main.profiles.Profile
import net.nymtech.vpn.backend.Tunnel
import net.nymtech.vpn.model.config.CoreVpnConfig
import nym_vpn_lib_types.BridgeMode
import nym_vpn_lib_types.BridgeTransport
import nym_vpn_lib_types.EntryPoint
import nym_vpn_lib_types.ExitPoint
import org.junit.Assert.assertEquals
import org.junit.Test

class AppUiStateTest {

	private fun profileFor(bridge: BridgeMode, transport: BridgeTransport?) = AppUiState(
		vpnConfig = CoreVpnConfig(
			entryPoint = EntryPoint.Auto(excludeUserCountry = false),
			exitPoint = ExitPoint.Auto(excludeEntryPointCountry = false, excludeUserCountry = false),
			mode = Tunnel.Mode.TWO_HOP_MIXNET,
			bridgeMode = bridge,
			transportPreference = transport,
		),
	).currentProfile

	@Test
	fun restrictedNeedsBridgeOnAndTls_otherwiseFastest() {
		assertEquals(Profile.RESTRICTED, profileFor(BridgeMode.ON, BridgeTransport.TLS))
		assertEquals(Profile.FASTEST, profileFor(BridgeMode.OFF, BridgeTransport.TLS))
	}
}
