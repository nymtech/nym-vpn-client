package net.nymtech.nymvpn.manager.backend.model

import nym_vpn_lib_types.ConnectionData
import nym_vpn_lib_types.EstablishConnectionData
import nym_vpn_lib_types.GatewayLightInfo
import nym_vpn_lib_types.OffsetDateTime
import nym_vpn_lib_types.TunnelConnectionData

/**
 * [connectedAt] is when the tunnel to the current entry and exit nodes came up (the home timer).
 * [sessionStartedAt] is when the session began (its first Connected event); it survives offline gaps,
 * reconnects and node changes (session time, for a stats view). [connectedNodeKey] names the node pair [connectedAt]
 * belongs to, so a reconnect to the same nodes keeps the timer and a new node restarts it.
 */
data class ConnectionInfo(
	var entryGateway: GatewayLightInfo,
	var exitGateway: GatewayLightInfo,
	var connectedAt: OffsetDateTime?,
	var tunnel: TunnelConnectionData?,
	var sessionStartedAt: OffsetDateTime? = null,
	var connectedNodeKey: String? = null,
)

fun ConnectionInfo.nodeKey(): String = "${entryGateway.id}|${exitGateway.id}"

fun EstablishConnectionData.toInfo(): ConnectionInfo = ConnectionInfo(this.entryGateway, this.exitGateway, null, this.tunnel)

fun ConnectionData.toInfo(): ConnectionInfo = ConnectionInfo(this.entryGateway, this.exitGateway, this.connectedAt, this.tunnel)
