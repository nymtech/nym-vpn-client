package net.nymtech.nymvpn.data.domain

import net.nymtech.vpn.backend.Tunnel
import net.nymtech.vpn.model.NymGateway
import net.nymtech.vpn.model.config.CoreVpnConfig
import nym_vpn_lib_types.EntryPoint
import nym_vpn_lib_types.ExitPoint

data class Gateways(val entryGateways: List<NymGateway> = emptyList(), val exitGateways: List<NymGateway> = emptyList(), val wgGateways: List<NymGateway> = emptyList()) {

	/** True when the pinned entry or exit node is missing from the target mode's list, so switching would leave it behind. */
	fun isPinnedNodeUnavailable(config: CoreVpnConfig, target: Tunnel.Mode): Boolean {
		val entry = config.entryPoint
		val exit = config.exitPoint
		val entries = if (target == Tunnel.Mode.FIVE_HOP_MIXNET) entryGateways else wgGateways
		val exits = if (target == Tunnel.Mode.FIVE_HOP_MIXNET) exitGateways else wgGateways
		return (entry is EntryPoint.Gateway && entries.isNotEmpty() && entries.none { it.identity == entry.identity }) ||
			(exit is ExitPoint.Gateway && exits.isNotEmpty() && exits.none { it.identity == exit.identity })
	}
}
