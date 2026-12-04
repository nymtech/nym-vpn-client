package net.nymtech.nymvpn.ui

import net.nymtech.nymvpn.data.domain.Gateways
import net.nymtech.vpn.backend.Tunnel
import net.nymtech.vpn.model.NymGateway
import net.nymtech.vpn.model.config.CoreVpnConfig
import nym_vpn_lib_types.EntryPoint
import nym_vpn_lib_types.ExitPoint
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class AppUiStateTest {

	private fun gateway(id: String) = NymGateway(
		identity = id,
		twoLetterCountryISO = "fr",
		description = null,
		mixnetScore = null,
		wgScore = null,
		wgLoad = null,
		wgUptime = null,
		lastUpdated = null,
		name = id,
		city = null,
		region = null,
		asn = null,
		asnName = null,
		asnKind = null,
		buildVersion = null,
		exitIpv4s = emptyList(),
		exitIpv6s = emptyList(),
		bridgeInformation = null,
	)

	private fun state(entry: EntryPoint, exit: ExitPoint) = AppUiState(
		gateways = Gateways(entryGateways = listOf(gateway("a")), exitGateways = listOf(gateway("b")), wgGateways = listOf(gateway("w"))),
		vpnConfig = CoreVpnConfig(entryPoint = entry, exitPoint = exit),
	)

	@Test
	fun pinnedNodeMustExistInTargetModeList() {
		val pinned = state(EntryPoint.Gateway("w"), ExitPoint.Gateway("w"))
		assertTrue(pinned.isPinnedNodeUnavailable(Tunnel.Mode.FIVE_HOP_MIXNET))
		assertFalse(pinned.isPinnedNodeUnavailable(Tunnel.Mode.TWO_HOP_MIXNET))
		assertTrue(state(EntryPoint.Gateway("a"), ExitPoint.Gateway("zzz")).isPinnedNodeUnavailable(Tunnel.Mode.FIVE_HOP_MIXNET))
		assertFalse(state(EntryPoint.Gateway("a"), ExitPoint.Gateway("b")).isPinnedNodeUnavailable(Tunnel.Mode.FIVE_HOP_MIXNET))
		assertFalse(AppUiState(vpnConfig = CoreVpnConfig(entryPoint = EntryPoint.Gateway("a"), exitPoint = ExitPoint.Gateway("b"))).isPinnedNodeUnavailable(Tunnel.Mode.FIVE_HOP_MIXNET))
		assertFalse(state(EntryPoint.Auto(true), ExitPoint.Country("FR")).isPinnedNodeUnavailable(Tunnel.Mode.FIVE_HOP_MIXNET))
		assertFalse(state(EntryPoint.Random, ExitPoint.Region("x")).isPinnedNodeUnavailable(Tunnel.Mode.TWO_HOP_MIXNET))
	}
}
