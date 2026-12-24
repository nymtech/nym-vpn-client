package net.nymtech.nymvpn.manager.excludedgatewayselector

import kotlinx.coroutines.flow.StateFlow
import nym_vpn_lib_types.GatewaySelector

/** Gateways, countries and regions the core never selects, kept by the core. */
interface ExcludedGatewaySelectorManager {

	val excludedFlow: StateFlow<List<GatewaySelector>>

	/** Reloads the list from the core; screens showing it call this when they open. */
	suspend fun refresh()

	suspend fun addExcluded(selector: GatewaySelector)

	suspend fun removeExcluded(selector: GatewaySelector)
}
