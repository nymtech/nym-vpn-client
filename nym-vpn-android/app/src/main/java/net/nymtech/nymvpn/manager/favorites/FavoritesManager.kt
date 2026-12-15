package net.nymtech.nymvpn.manager.favorites

import kotlinx.coroutines.flow.StateFlow
import nym_vpn_lib_types.Selector
import nym_vpn_lib_types.FavoriteSelectors

interface FavoritesManager {

	val favoritesFlow: StateFlow<FavoriteSelectors>

	suspend fun addFavoriteEntry(selector: Selector)

	suspend fun addFavoriteExit(selector: Selector)

	suspend fun removeFavoriteEntry(selector: Selector)

	suspend fun removeFavoriteExit(selector: Selector)
}
