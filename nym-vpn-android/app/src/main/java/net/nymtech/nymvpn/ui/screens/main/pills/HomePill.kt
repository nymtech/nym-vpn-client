package net.nymtech.nymvpn.ui.screens.main.pills

import net.nymtech.nymvpn.data.domain.Settings
import net.nymtech.vpn.model.config.CoreVpnConfig
import nym_vpn_lib_types.BridgeMode
import nym_vpn_lib_types.BridgeTransport

/** A setting that is off its default, shown on the home screen. */
sealed interface HomePill {
	/** [transport] is the pinned transport, null when left on Auto. */
	data class Bridge(val mode: BridgeMode, val transport: BridgeTransport?) : HomePill

	data object Tuning : HomePill

	data class SplitTunnel(val apps: Int) : HomePill

	data class Excluded(val regions: Int) : HomePill

	data object Dns : HomePill
}

/** The pills for the user's settings, in display order. Bridge is dVPN only, Tuning Mixnet only. Ad blocking has none. */
fun homePills(settings: Settings, config: CoreVpnConfig, bypassedApps: Int): List<HomePill> = buildList {
	if (config.mode.isTwoHop()) {
		if (settings.bridgeMode != BridgeMode.OFF) add(HomePill.Bridge(settings.bridgeMode, config.transportPreference))
	} else {
		if (settings.mixnetTrafficConfig != Settings.MIXNET_CONFIG_DEFAULT) add(HomePill.Tuning)
	}
	if (bypassedApps > 0) add(HomePill.SplitTunnel(bypassedApps))
	if (config.geoExclusionEnabled) add(HomePill.Excluded(config.geoExclusionCountries.size))
	if (config.customDnsEnabled) add(HomePill.Dns)
}
