package net.nymtech.nymvpn.ui

import androidx.annotation.StringRes
import net.nymtech.connectivity.NetworkStatus
import net.nymtech.nymvpn.R
import net.nymtech.nymvpn.data.domain.Gateways
import net.nymtech.nymvpn.data.domain.Settings
import net.nymtech.nymvpn.manager.backend.model.TunnelManagerState
import net.nymtech.nymvpn.ui.screens.main.profiles.Profile
import net.nymtech.nymvpn.ui.screens.settings.components.SubscriptionUiState
import net.nymtech.nymvpn.util.Constants.countryCodesForRegionSupport
import net.nymtech.nymvpn.util.StringValue
import net.nymtech.nymvpn.util.extensions.toDisplayCountry
import net.nymtech.vpn.backend.Tunnel
import net.nymtech.vpn.model.config.CoreVpnConfig
import net.nymtech.vpn.model.NymGateway
import nym_vpn_lib_types.EntryPoint
import nym_vpn_lib_types.ExitPoint
import nym_vpn_lib_types.GatewayLightInfo

data class AppUiState(
	val settings: Settings = Settings(),
	val gateways: Gateways = Gateways(),
	val vpnConfig: CoreVpnConfig = CoreVpnConfig(),
	val managerState: TunnelManagerState = TunnelManagerState(),
	val networkStatus: NetworkStatus = NetworkStatus.Unknown,
	val subscription: SubscriptionUiState? = null,
	val hasSubscriptionHistory: Boolean = false,
) {

	// Derived from the live entry/exit/hop-mode combination only
	val currentProfile: Profile? = run {
		val entry = vpnConfig.entryPoint
		val exit = vpnConfig.exitPoint
		when {
			entry is EntryPoint.Auto &&
				exit is ExitPoint.Auto &&
				entry.excludeUserCountry &&
				vpnConfig.mode == Tunnel.Mode.TWO_HOP_MIXNET -> Profile.SAFEST
			entry is EntryPoint.Auto &&
				exit is ExitPoint.Auto &&
				entry.excludeUserCountry &&
				vpnConfig.mode == Tunnel.Mode.FIVE_HOP_MIXNET -> Profile.MOST_PRIVATE
			entry is EntryPoint.Auto &&
				exit is ExitPoint.Auto &&
				!entry.excludeUserCountry &&
				vpnConfig.mode == Tunnel.Mode.TWO_HOP_MIXNET -> Profile.FASTEST
			entry is EntryPoint.Random &&
				exit is ExitPoint.Random &&
				vpnConfig.mode == Tunnel.Mode.TWO_HOP_MIXNET -> Profile.RANDOM
			else -> null
		}
	}

	@StringRes
	private val autoTitleRes: Int = currentProfile?.titleRes ?: R.string.profiles_safest_title

	// Carries the country even when the gateway list is not cached yet
	private val connectedEntryGateway: GatewayLightInfo?
		get() = managerState.connectionData?.entryGateway?.takeIf { managerState.tunnelState != Tunnel.State.Down }

	private val connectedExitGateway: GatewayLightInfo?
		get() = managerState.connectionData?.exitGateway?.takeIf { managerState.tunnelState != Tunnel.State.Down }

	private val effectiveEntryPoint: EntryPoint
		get() {
			if (vpnConfig.entryPoint is EntryPoint.Random || vpnConfig.entryPoint is EntryPoint.Auto) {
				connectedEntryGateway?.id?.let { id ->
					return EntryPoint.Gateway(identity = id)
				}
			}
			return vpnConfig.entryPoint
		}

	private val effectiveExitPoint: ExitPoint
		get() {
			if (vpnConfig.exitPoint is ExitPoint.Random || vpnConfig.exitPoint is ExitPoint.Auto) {
				connectedExitGateway?.id?.let { id ->
					return ExitPoint.Gateway(identity = id)
				}
			}
			return vpnConfig.exitPoint
		}

	private fun connectedEntryCountry(identity: String): String? = connectedEntryGateway?.takeIf { it.id == identity }?.countryCode?.lowercase()

	private fun connectedExitCountry(identity: String): String? = connectedExitGateway?.takeIf { it.id == identity }?.countryCode?.lowercase()

	val entryPointCountry = when (val entry = effectiveEntryPoint) {
		is EntryPoint.Gateway -> entryGateways().firstOrNull { it.identity == entry.identity }?.twoLetterCountryISO
			?: connectedEntryCountry(entry.identity)
		is EntryPoint.Country -> entry.twoLetterIsoCountryCode
		is EntryPoint.Region -> entryGateways().firstOrNull { it.region.equals(entry.region, true) }?.twoLetterCountryISO
		else -> null
	}

	val exitPointCountry = when (val exit = effectiveExitPoint) {
		is ExitPoint.Address -> null
		is ExitPoint.Gateway -> exitGateways().firstOrNull { it.identity == exit.identity }?.twoLetterCountryISO
			?: connectedExitCountry(exit.identity)
		is ExitPoint.Country -> exit.twoLetterIsoCountryCode
		is ExitPoint.Region -> exitGateways().firstOrNull { it.region.equals(exit.region, true) }?.twoLetterCountryISO
		else -> null
	}

	val entryPointGateway = when (val entry = effectiveEntryPoint) {
		is EntryPoint.Country, is EntryPoint.Region -> {
			if (managerState.tunnelState == Tunnel.State.Up || managerState.tunnelState == Tunnel.State.EstablishingConnection) {
				managerState.connectionData?.let { data ->
					entryGateways().firstOrNull { it.identity == data.entryGateway.id }
				}
			} else {
				null
			}
		}
		is EntryPoint.Gateway -> entryGateways().firstOrNull { it.identity == entry.identity }
		else -> null
	}

	val exitPointGateway = when (val exit = effectiveExitPoint) {
		is ExitPoint.Country, is ExitPoint.Region -> {
			if (managerState.tunnelState == Tunnel.State.Up || managerState.tunnelState == Tunnel.State.EstablishingConnection) {
				managerState.connectionData?.let { data ->
					exitGateways().firstOrNull { it.identity == data.exitGateway.id }
				}
			} else {
				null
			}
		}
		is ExitPoint.Gateway -> exitGateways().firstOrNull { it.identity == exit.identity }
		else -> null
	}

	val entryPointName: StringValue = when (val entry = effectiveEntryPoint) {
		is EntryPoint.Gateway -> StringValue.DynamicString(
			entryGateways().firstOrNull { it.identity == entry.identity }?.name
				?: connectedEntryCountry(entry.identity)?.let(::toDisplayCountry)
				?: entry.identity,
		)
		is EntryPoint.Country -> StringValue.DynamicString(entry.toDisplayCountry())
		is EntryPoint.Region -> StringValue.DynamicString(
			entryGateways().firstOrNull { it.region.equals(entry.region, true) }?.entryPointNameForRegion() ?: entry.region,
		)
		is EntryPoint.Auto -> StringValue.StringResource(autoTitleRes)
		is EntryPoint.Random -> StringValue.StringResource(R.string.profiles_random_title)
	}

	val exitPointName: StringValue = when (val exit = effectiveExitPoint) {
		is ExitPoint.Address -> StringValue.DynamicString(exit.address)
		is ExitPoint.Gateway -> StringValue.DynamicString(
			exitGateways().firstOrNull { it.identity == exit.identity }?.name
				?: connectedExitCountry(exit.identity)?.let(::toDisplayCountry)
				?: exit.identity,
		)
		is ExitPoint.Country -> StringValue.DynamicString(exit.toDisplayCountry())
		is ExitPoint.Region -> StringValue.DynamicString(
			exitGateways().firstOrNull { it.region.equals(exit.region, true) }?.entryPointNameForRegion() ?: exit.region,
		)
		is ExitPoint.Auto -> StringValue.StringResource(autoTitleRes)
		is ExitPoint.Random -> StringValue.StringResource(R.string.profiles_random_title)
	}

	val entryPointLocation: StringValue? = when (val entry = effectiveEntryPoint) {
		is EntryPoint.Country -> entryPointGateway.serverLocationOnCountrySelection(entry.twoLetterIsoCountryCode)?.let(StringValue::DynamicString)
		is EntryPoint.Gateway -> entryGateways().firstOrNull {
			it.identity == entry.identity
		}?.let { StringValue.DynamicString(it.serverLocationOnGatewaySelection(it.twoLetterCountryISO.orEmpty())) }
		is EntryPoint.Region -> entryPointGateway?.serverLocationOnRegionSelection()?.let(StringValue::DynamicString)
		is EntryPoint.Auto -> autoLocation(entry.excludeUserCountry)
		is EntryPoint.Random -> StringValue.StringResource(R.string.node_location_random)
	}

	val exitPointLocation: StringValue? = when (val exit = effectiveExitPoint) {
		is ExitPoint.Country -> exitPointGateway.serverLocationOnCountrySelection(exit.twoLetterIsoCountryCode)?.let(StringValue::DynamicString)
		is ExitPoint.Gateway -> exitGateways().firstOrNull {
			it.identity == exit.identity
		}?.let { StringValue.DynamicString(it.serverLocationOnGatewaySelection(it.twoLetterCountryISO.orEmpty())) }
		is ExitPoint.Region -> exitPointGateway?.serverLocationOnRegionSelection()?.let(StringValue::DynamicString)
		is ExitPoint.Auto -> autoLocation(exit.excludeUserCountry)
		is ExitPoint.Random -> StringValue.StringResource(R.string.node_location_random)
		else -> null
	}

	val exitPointId = when (val exit = effectiveExitPoint) {
		is ExitPoint.Address -> exit.address
		is ExitPoint.Gateway -> exit.identity
		is ExitPoint.Country -> exit.twoLetterIsoCountryCode.lowercase()
		is ExitPoint.Region -> exit.region
		else -> null
	}

	val entryPointId = when (val entry = effectiveEntryPoint) {
		is EntryPoint.Gateway -> entry.identity
		is EntryPoint.Country -> entry.twoLetterIsoCountryCode.lowercase()
		is EntryPoint.Region -> entry.region
		else -> null
	}

	private fun autoLocation(excludeUserCountry: Boolean): StringValue = StringValue.StringResource(
		if (excludeUserCountry) R.string.node_location_excluding_country else R.string.node_location_including_country,
	)

	fun isPinnedNodeUnavailable(target: Tunnel.Mode): Boolean {
		val entry = vpnConfig.entryPoint
		val exit = vpnConfig.exitPoint
		val entries = entryGateways(target)
		val exits = exitGateways(target)
		return (entry is EntryPoint.Gateway && entries.isNotEmpty() && entries.none { it.identity == entry.identity }) ||
			(exit is ExitPoint.Gateway && exits.isNotEmpty() && exits.none { it.identity == exit.identity })
	}

	private fun entryGateways(mode: Tunnel.Mode = vpnConfig.mode): List<NymGateway> = when (mode) {
		Tunnel.Mode.FIVE_HOP_MIXNET -> gateways.entryGateways
		Tunnel.Mode.TWO_HOP_MIXNET -> gateways.wgGateways
	}

	private fun exitGateways(mode: Tunnel.Mode = vpnConfig.mode): List<NymGateway> = when (mode) {
		Tunnel.Mode.FIVE_HOP_MIXNET -> gateways.exitGateways
		Tunnel.Mode.TWO_HOP_MIXNET -> gateways.wgGateways
	}
}

private fun NymGateway?.serverLocationOnCountrySelection(twoLetterIsoCountryCode: String): String? {
	val region = this?.region.takeIf { countryCodesForRegionSupport.contains(twoLetterIsoCountryCode.lowercase()) }
	return this?.let { listOfNotNull(it.city, region).joinToString(", ") + " (${it.name})" }
}

private fun NymGateway.serverLocationOnGatewaySelection(twoLetterIsoCountryCode: String): String {
	val region = this.region.takeIf { countryCodesForRegionSupport.contains(twoLetterIsoCountryCode.lowercase()) }
	return listOfNotNull(this.city, region, toDisplayCountry(twoLetterIsoCountryCode)).joinToString(", ")
}

private fun NymGateway.serverLocationOnRegionSelection(): String = this.city.orEmpty() + " (${this.name})"

private fun NymGateway.entryPointNameForRegion(): String = listOfNotNull(toDisplayCountry(this.twoLetterCountryISO.orEmpty()), region).joinToString(", ")
