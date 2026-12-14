package net.nymtech.nymvpn.data.domain

import net.nymtech.vpn.backend.Tunnel
import net.nymtech.vpn.model.NymGateway
import net.nymtech.vpn.model.config.CoreVpnConfig
import nym_vpn_lib_types.EntryPoint
import nym_vpn_lib_types.ExitPoint
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class GatewaysTest {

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

	private val gateways = Gateways(entryGateways = listOf(gateway("a")), exitGateways = listOf(gateway("b")), wgGateways = listOf(gateway("w")))

	private fun unavailable(entry: EntryPoint, exit: ExitPoint, target: Tunnel.Mode, list: Gateways = gateways): Boolean =
		list.isPinnedNodeUnavailable(CoreVpnConfig(entryPoint = entry, exitPoint = exit), target)

	@Test
	fun pinnedNodeMustExistInTargetModeList() {
		assertTrue(unavailable(EntryPoint.Gateway("w"), ExitPoint.Gateway("w"), Tunnel.Mode.FIVE_HOP_MIXNET))
		assertFalse(unavailable(EntryPoint.Gateway("w"), ExitPoint.Gateway("w"), Tunnel.Mode.TWO_HOP_MIXNET))
		assertTrue(unavailable(EntryPoint.Gateway("a"), ExitPoint.Gateway("zzz"), Tunnel.Mode.FIVE_HOP_MIXNET))
		assertFalse(unavailable(EntryPoint.Gateway("a"), ExitPoint.Gateway("b"), Tunnel.Mode.FIVE_HOP_MIXNET))
		assertFalse(unavailable(EntryPoint.Gateway("a"), ExitPoint.Gateway("b"), Tunnel.Mode.FIVE_HOP_MIXNET, Gateways()))
		assertFalse(unavailable(EntryPoint.Auto(true), ExitPoint.Country("FR"), Tunnel.Mode.FIVE_HOP_MIXNET))
		assertFalse(unavailable(EntryPoint.Random, ExitPoint.Region("x"), Tunnel.Mode.TWO_HOP_MIXNET))
	}
}
