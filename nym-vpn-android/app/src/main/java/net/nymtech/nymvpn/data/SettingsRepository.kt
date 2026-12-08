package net.nymtech.nymvpn.data

import kotlinx.coroutines.flow.Flow
import net.nymtech.nymvpn.data.domain.Settings
import net.nymtech.nymvpn.ui.theme.Theme
import nym_vpn_lib_types.BridgeMode
import nym_vpn_lib_types.MixnetTrafficConfig

interface SettingsRepository {

	suspend fun getTheme(): Theme
	suspend fun setTheme(theme: Theme)

	suspend fun isAutoStartEnabled(): Boolean
	suspend fun setAutoStart(enabled: Boolean)

	suspend fun isApplicationShortcutsEnabled(): Boolean
	suspend fun setApplicationShortcuts(enabled: Boolean)

	suspend fun setManualGatewayOverride(enabled: Boolean)

	suspend fun setCredentialMode(enabled: Boolean?)
	suspend fun isCredentialMode(): Boolean?

	suspend fun getLocale(): String?
	suspend fun setLocale(locale: String)

	suspend fun setBatteryDialogSkipped(skip: Boolean)
	suspend fun isBatteryDialogSkipped(): Boolean

	suspend fun getDismissedUpdateFloor(): String?
	suspend fun setDismissedUpdateFloor(floor: String)

	suspend fun getStatisticsEnabled(): Boolean
	suspend fun migrateStatsConsent()
	suspend fun setStatisticsEnabled(enabled: Boolean)

	suspend fun isStatsDialogSkipped(): Boolean
	suspend fun setStatsDialogSkipped(skip: Boolean)

	suspend fun setTechnicalOptScreenCompleted()
	suspend fun isTechnicalOptScreenCompleted(): Boolean

	suspend fun getBridgeMode(): BridgeMode
	suspend fun setBridgeMode(mode: BridgeMode)

	suspend fun getIsStreamServerBannerDisplayed(): Boolean
	suspend fun setIsStreamServerBannerDisplayed(displayed: Boolean)

	suspend fun getIsPerAppSecurityBannerDisplayed(): Boolean
	suspend fun setIsPerAppSecurityBannerDisplayed(displayed: Boolean)

	suspend fun getLogsEnabled(): Boolean
	suspend fun setLogsEnabled(enabled: Boolean)

	suspend fun isWelcomeShown(): Boolean
	suspend fun setWelcomeShown(shown: Boolean)

	suspend fun isOnboardingCompleted(): Boolean
	suspend fun setOnboardingCompleted(completed: Boolean)

	val settingsFlow: Flow<Settings>

	suspend fun getMixnetTrafficConfig(): MixnetTrafficConfig
	suspend fun setMixnetTrafficConfig(config: MixnetTrafficConfig)

	suspend fun getPanelCollapsed(): Boolean
	suspend fun setPanelCollapsed(collapsed: Boolean)

	// Nerd mode (a secret, found by searching "nerd") adds detail on home; it never hides or changes a setting.
	suspend fun setNerdMode(enabled: Boolean)
}
