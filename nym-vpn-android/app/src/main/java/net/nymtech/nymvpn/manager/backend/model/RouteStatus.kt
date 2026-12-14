package net.nymtech.nymvpn.manager.backend.model

import androidx.annotation.StringRes
import net.nymtech.nymvpn.R

enum class RouteStatus(@StringRes val textRes: Int) {
	FRONT(R.string.connection_route_front),
	RELAY(R.string.connection_route_relay),
	LANDED(R.string.connection_route_landed),
}
