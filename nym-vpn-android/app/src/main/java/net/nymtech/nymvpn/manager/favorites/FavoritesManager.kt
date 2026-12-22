package net.nymtech.nymvpn.manager.favorites

import kotlinx.coroutines.flow.StateFlow
import nym_vpn_lib_types.GatewaySelector
import nym_vpn_lib_types.FavoriteGatewaySelectors

interface FavoritesManager {

	val favoritesFlow: StateFlow<FavoriteGatewaySelectors>

	suspend fun addFavoriteEntry(selector: GatewaySelector)

	suspend fun addFavoriteExit(selector: GatewaySelector)

	suspend fun removeFavoriteEntry(selector: GatewaySelector)

	suspend fun removeFavoriteExit(selector: GatewaySelector)
}
