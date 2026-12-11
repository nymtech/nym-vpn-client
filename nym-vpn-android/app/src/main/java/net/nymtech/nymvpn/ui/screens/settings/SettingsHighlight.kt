package net.nymtech.nymvpn.ui.screens.settings

import kotlinx.serialization.Serializable

/** The Settings row to highlight, for coming back from a page opened from a home pill. */
@Serializable
enum class SettingsHighlight {
	NONE,
	CENSORSHIP,
	MIXNET_TUNING,
	SPLIT_TUNNELING,
	GEO_EXCLUSION,
	DNS,
}
