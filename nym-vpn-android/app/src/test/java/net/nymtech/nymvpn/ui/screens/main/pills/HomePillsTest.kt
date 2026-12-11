package net.nymtech.nymvpn.ui.screens.main.pills

import net.nymtech.nymvpn.data.domain.Settings
import net.nymtech.vpn.backend.Tunnel
import net.nymtech.vpn.model.config.CoreVpnConfig
import nym_vpn_lib_types.BridgeMode
import nym_vpn_lib_types.BridgeTransport
import org.junit.Assert.assertEquals
import org.junit.Test

class HomePillsTest {

	private val dvpn = CoreVpnConfig(mode = Tunnel.Mode.TWO_HOP_MIXNET)
	private val mixnet = CoreVpnConfig(mode = Tunnel.Mode.FIVE_HOP_MIXNET)

	@Test
	fun `defaults show no pills`() {
		assertEquals(emptyList<HomePill>(), homePills(Settings(), dvpn, bypassedApps = 0))
		assertEquals(emptyList<HomePill>(), homePills(Settings(), mixnet, bypassedApps = 0))
	}

	@Test
	fun `bridge shows in dVPN when not off`() {
		assertEquals(
			listOf(HomePill.Bridge(BridgeMode.AUTO, null)),
			homePills(Settings(bridgeMode = BridgeMode.AUTO), dvpn, 0),
		)
		assertEquals(
			listOf(HomePill.Bridge(BridgeMode.ON, BridgeTransport.SSH)),
			homePills(Settings(bridgeMode = BridgeMode.ON), dvpn.copy(transportPreference = BridgeTransport.SSH), 0),
		)
		assertEquals(emptyList<HomePill>(), homePills(Settings(bridgeMode = BridgeMode.ON), mixnet, 0))
	}

	@Test
	fun `tuning shows in Mixnet when not default`() {
		val tuned = Settings(mixnetTrafficConfig = Settings.MIXNET_CONFIG_DEFAULT.copy(disablePoissonRate = true))
		assertEquals(listOf(HomePill.Tuning), homePills(tuned, mixnet, 0))
		assertEquals(emptyList<HomePill>(), homePills(tuned, dvpn, 0))
	}

	@Test
	fun `pills keep their order`() {
		val all = homePills(
			Settings(bridgeMode = BridgeMode.ON),
			dvpn.copy(geoExclusionEnabled = true, geoExclusionCountries = listOf("CN", "RU"), customDnsEnabled = true),
			bypassedApps = 3,
		)
		assertEquals(
			listOf(HomePill.Bridge(BridgeMode.ON, null), HomePill.SplitTunnel(3), HomePill.Excluded(2), HomePill.Dns),
			all,
		)
	}
}
