package net.nymtech.nymvpn.manager.excluded

import kotlinx.coroutines.flow.StateFlow
import nym_vpn_lib_types.Selector

/** Gateways, countries and regions the core never selects, kept by the core. */
interface ExcludedManager {

	val excludedFlow: StateFlow<List<Selector>>

	/** Reloads the list from the core; screens showing it call this when they open. */
	suspend fun refresh()

	suspend fun addExcluded(selector: Selector)

	suspend fun removeExcluded(selector: Selector)
}
