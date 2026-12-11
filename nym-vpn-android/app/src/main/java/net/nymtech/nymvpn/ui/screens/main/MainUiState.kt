package net.nymtech.nymvpn.ui.screens.main

import net.nymtech.nymvpn.ui.model.ConnectionState
import net.nymtech.nymvpn.ui.screens.main.pills.HomePill
import net.nymtech.nymvpn.util.StringValue

data class MainUiState(
	val snackbarMessage: StringValue = StringValue.Empty,
	val connectionState: ConnectionState = ConnectionState.Disconnected,
	val connectionTime: Long? = null,
	val pills: List<HomePill> = emptyList(),
)
