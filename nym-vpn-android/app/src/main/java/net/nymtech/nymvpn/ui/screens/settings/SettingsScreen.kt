package net.nymtech.nymvpn.ui.screens.settings

import android.app.Activity
import android.content.res.Configuration
import android.widget.Toast
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Search
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.tooling.preview.Preview
import androidx.compose.ui.unit.dp
import androidx.hilt.lifecycle.viewmodel.compose.hiltViewModel
import kotlinx.coroutines.flow.collectLatest
import net.nymtech.nymvpn.BuildConfig
import net.nymtech.nymvpn.R
import net.nymtech.nymvpn.ui.AppUiState
import net.nymtech.nymvpn.ui.AppViewModel
import net.nymtech.nymvpn.ui.AuthRoute
import net.nymtech.nymvpn.ui.Route
import net.nymtech.nymvpn.ui.common.deviceauth.rememberScreenLockGate
import net.nymtech.nymvpn.ui.common.events.UiEvent
import net.nymtech.nymvpn.ui.common.labels.GroupLabel
import net.nymtech.nymvpn.ui.common.navigation.LocalNavController
import net.nymtech.nymvpn.ui.common.snackbar.AlertController
import net.nymtech.nymvpn.ui.common.textbox.CustomTextField
import net.nymtech.nymvpn.ui.routeName
import net.nymtech.nymvpn.ui.screens.scan.RedeemCodeSheet
import net.nymtech.nymvpn.ui.screens.settings.components.ExpiryState
import net.nymtech.nymvpn.ui.screens.settings.components.LogoutDialog
import net.nymtech.nymvpn.ui.screens.settings.components.SettingsEntry
import net.nymtech.nymvpn.ui.screens.settings.components.SettingsEntryList
import net.nymtech.nymvpn.ui.screens.settings.components.SettingsRow
import net.nymtech.nymvpn.ui.screens.settings.components.SettingsSection
import net.nymtech.nymvpn.ui.screens.settings.components.SubscriptionUiState
import net.nymtech.nymvpn.ui.screens.settings.components.accountEntries
import net.nymtech.nymvpn.ui.screens.settings.components.appEntries
import net.nymtech.nymvpn.ui.screens.settings.components.connectionEntries
import net.nymtech.nymvpn.ui.screens.settings.components.filterSettingsEntries
import net.nymtech.nymvpn.ui.screens.settings.components.footerEntries
import net.nymtech.nymvpn.ui.screens.settings.components.helpDataEntries
import net.nymtech.nymvpn.ui.screens.settings.components.matchedKeyword
import net.nymtech.nymvpn.ui.screens.settings.components.protectionEntries
import net.nymtech.nymvpn.ui.screens.settings.components.routingEntries
import net.nymtech.nymvpn.ui.screens.settings.modal.PrivateDnsDialog
import net.nymtech.nymvpn.ui.theme.NymVPNTheme
import net.nymtech.nymvpn.ui.theme.Theme
import net.nymtech.nymvpn.ui.theme.iconSize
import net.nymtech.nymvpn.util.extensions.goFromRoot
import net.nymtech.nymvpn.util.extensions.isPrivateDnsEnabled
import net.nymtech.nymvpn.util.extensions.launchBatteryOptSettingsScreen
import net.nymtech.nymvpn.util.extensions.launchPrivateDnsSettings
import net.nymtech.nymvpn.util.extensions.launchVpnSettings
import net.nymtech.nymvpn.util.extensions.scaledWidth
import net.nymtech.qrscanner.isQrCameraAvailable
import nym_vpn_lib_types.BridgeMode
import kotlin.Boolean

// Search reaches subpage settings through each entry's keywords (#7186)
private const val SETTINGS_SEARCH_ENABLED = true

@Composable
fun SettingsScreen(appUiState: AppUiState, appViewModel: AppViewModel, showVpnSettings: Boolean = false, viewModel: SettingsViewModel = hiltViewModel()) {
	val context = LocalContext.current
	val navController = LocalNavController.current

	var loggingOut by remember { mutableStateOf(false) }
	var showLogoutDialog by remember { mutableStateOf(false) }
	val logoutFailedText = stringResource(R.string.log_out_failed)
	var showPrivateDnsDialog by remember { mutableStateOf(false) }
	var showRedeemCodeSheet by rememberSaveable { mutableStateOf(false) }
	val cameraAvailable = remember(context) { isQrCameraAvailable(context) }

	val lanReconnectingText = stringResource(R.string.settings_event_lan_reconnecting)
	LaunchedEffect(viewModel) {
		viewModel.events.collectLatest { event ->
			when (event) {
				UiEvent.ReconnectStarted ->
					Toast.makeText(context, lanReconnectingText, Toast.LENGTH_SHORT).show()
			}
		}
	}

	LaunchedEffect(appUiState.managerState.isMnemonicStored) {
		loggingOut = false
		showLogoutDialog = false
	}

	LogoutDialog(
		show = showLogoutDialog,
		isLoggingOut = loggingOut,
		onDismiss = { showLogoutDialog = false },
		onShowPassphrase = {
			showLogoutDialog = false
			navController.navigate(Route.Passphrase)
		},
		onConfirm = {
			loggingOut = true
			AlertController.dismiss()
			appViewModel.logout(
				onComplete = {
					navController.navigate(Route.Main()) {
						popUpTo(0) { inclusive = true }
						launchSingleTop = true
					}
				},
				onFailure = {
					loggingOut = false
					showLogoutDialog = false
					Toast.makeText(context, logoutFailedText, Toast.LENGTH_SHORT).show()
				},
			)
		},
	)

	PrivateDnsDialog(
		showPrivateDnsDialog = showPrivateDnsDialog,
		onDismiss = { showPrivateDnsDialog = false },
		onClickSettings = {
			showPrivateDnsDialog = false
			context.launchPrivateDnsSettings()
		},
	)

	if (showRedeemCodeSheet) {
		RedeemCodeSheet(accountStored = appUiState.managerState.isMnemonicStored, onDismiss = { showRedeemCodeSheet = false })
	}

	val shortcutsLockGate = rememberScreenLockGate(
		setupBody = R.string.screen_lock_setup_shortcuts_body,
		onLockSetAfterSetup = { viewModel.onAppShortcutsSelected(true) },
	)

	if (showVpnSettings) {
		LaunchedEffect(Unit) {
			context.launchVpnSettings()
		}
	}

	SettingsScreen(
		SettingsValues(
			isMnemonicStored = appUiState.managerState.isMnemonicStored,
			autoConnectEnabled = appUiState.settings.autoStartEnabled,
			bypassLanEnabled = appUiState.vpnConfig.bypassLan,
			adBlockingEnabled = appUiState.vpnConfig.adBlockingEnabled,
			autoselectServerEnabled = false,
			appShortcutsEnabled = appUiState.settings.isShortcutsEnabled,
			appDeviceStartupEnabled = false,
			appVersion = BuildConfig.VERSION_NAME,
			subscription = appUiState.subscription,
			bridgeOn = appUiState.settings.bridgeMode != BridgeMode.OFF,
			geoExclusionEnabled = appUiState.vpnConfig.geoExclusionEnabled,
		),
		SettingsActions(
			onGetStartedClick = {
				navController.goFromRoot(Route.Main(authRoute = AuthRoute.Welcome.routeName))
			},
			onAccountClick = {
				navController.navigate(Route.Account)
			},
			onPassphraseClick = {
				navController.navigate(Route.Passphrase)
			},
			onRedeemCodeClick = {
				if (cameraAvailable) navController.navigate(Route.QrScan()) else showRedeemCodeSheet = true
			},
			onSupportClick = {
				navController.navigate(Route.Support)
			},
			onResetClick = {
			},
			onLegalClick = {
				navController.navigate(Route.Legal)
			},
			onSystemStatusClick = {
			},
			onQuitClick = {
				(context as Activity).finishAffinity()
				context.finishAndRemoveTask()
			},
			onLogoutClick = {
				showLogoutDialog = true
			},
			onAppVersionClick = {
				navController.navigate(Route.Developer)
			},
			onSplitTunnelingClick = {
				navController.navigate(Route.SplitTunneling)
			},
			onAutoConnectEnable = { viewModel.onAutoConnectSelected(it) },
			onBypassLanEnable = { viewModel.onBypassLanSelected(it) },
			onAdBlockingEnable = {
				if (it && context.isPrivateDnsEnabled()) {
					showPrivateDnsDialog = true
				}
				viewModel.onAdBlockingSelected(it)
			},
			onAutoselectServerEnable = {
			},
			onShortcutsEnable = { enable ->
				if (!enable || shortcutsLockGate.isOpen()) viewModel.onAppShortcutsSelected(enable)
			},
			onDeviceStartupEnable = {
			},
			onKillSwitchClick = {
				context.launchVpnSettings()
			},
			onCensorshipClick = {
				navController.navigate(Route.Censorship)
			},
			onDnsClick = {
				navController.navigate(Route.Dns)
			},
			onAppearanceClick = {
				navController.navigate(Route.Appearance)
			},
			onPrivacyClick = {
				navController.navigate(Route.Privacy)
			},
			onNotificationsClick = {
				navController.navigate(Route.Notifications)
			},
			onBatterySettingsClick = {
				context.launchBatteryOptSettingsScreen()
			},
			onMixnetTuningClick = {
				navController.navigate(Route.MixnetTuning)
			},
			onGeoExclusionClick = {
				navController.navigate(Route.GeoExclusion)
			},
			onProfilesClick = {
				navController.navigate(Route.Profiles)
			},
		),
	)
}

@Composable
fun SettingsScreen(values: SettingsValues, actions: SettingsActions) {
	Box(modifier = Modifier.fillMaxSize().background(MaterialTheme.colorScheme.background)) {
		Column(
			horizontalAlignment = Alignment.Start,
			verticalArrangement = Arrangement.spacedBy(14.dp, Alignment.Top),
			modifier = Modifier
				.verticalScroll(rememberScrollState())
				.fillMaxSize()
				.padding(top = 24.dp)
				.padding(horizontal = 16.dp.scaledWidth())
				.navigationBarsPadding()
				.imePadding(),
		) {
			var query by rememberSaveable { mutableStateOf("") }
			val entries = accountEntries(
				isMnemonicStored = values.isMnemonicStored,
				subscription = values.subscription,
				onGetStartedClick = actions.onGetStartedClick,
				onAccountClick = actions.onAccountClick,
				onPassphraseClick = actions.onPassphraseClick,
				onRedeemCodeClick = actions.onRedeemCodeClick,
			) + protectionEntries(values, actions) + connectionEntries(values, actions) + routingEntries(values, actions) + appEntries(values, actions) +
				helpDataEntries(onSupportClick = actions.onSupportClick, onPrivacyClick = actions.onPrivacyClick, onLegalClick = actions.onLegalClick) +
				footerEntries(
					isMnemonicStored = values.isMnemonicStored,
					appVersion = values.appVersion,
					onLogoutClick = actions.onLogoutClick,
					onQuitClick = actions.onQuitClick,
					onAppVersionClick = actions.onAppVersionClick,
				)
			val sectionTitles = SettingsSection.entries.associateWith { section -> section.title?.let { stringResource(it) } }
			if (SETTINGS_SEARCH_ENABLED) {
				CustomTextField(
					value = query,
					onValueChange = { query = it },
					modifier = Modifier.fillMaxWidth(),
					placeholder = {
						Text(
							stringResource(R.string.settings_search_placeholder),
							color = MaterialTheme.colorScheme.onBackground,
						)
					},
					singleLine = true,
					leading = {
						Icon(
							Icons.Rounded.Search,
							contentDescription = stringResource(R.string.search),
							modifier = Modifier.size(iconSize),
						)
					},
					label = {},
					showClearIcon = true,
					textStyle = MaterialTheme.typography.bodyLarge.copy(color = MaterialTheme.colorScheme.onBackground),
					containerColor = MaterialTheme.colorScheme.background,
				)
			}
			val visibleSections = filterSettingsEntries(entries, query) { sectionTitles.getValue(it) }
			visibleSections.forEach { (section, sectionEntries) ->
				sectionTitles.getValue(section)?.let { GroupLabel(it) }
				SettingsEntryList(entries = sectionEntries.map { it.withSearchHint(query) })
			}
			if (visibleSections.isEmpty()) {
				Text(
					stringResource(R.string.no_results_found),
					style = MaterialTheme.typography.bodyMedium,
					color = MaterialTheme.colorScheme.onBackground,
				)
			}
		}
	}
}

@Composable
@Preview(uiMode = Configuration.UI_MODE_NIGHT_YES)
internal fun PreviewSettingsScreen() {
	NymVPNTheme(Theme.default()) {
		SettingsScreen(
			SettingsValues(
				isMnemonicStored = true,
				subscription = SubscriptionUiState(
					isRecurring = false,
					validUntilDate = "December 24, 2026",
					expiryState = ExpiryState.NORMAL,
				),
			),
			SettingsActions(),
		)
	}
}

/** A row found through a subpage keyword names that setting under its title. */
@Composable
private fun SettingsEntry.withSearchHint(query: String): SettingsEntry {
	val keyword = matchedKeyword(this, query) ?: return this
	if (this !is SettingsRow) return this
	val hint = stringResource(R.string.settings_search_includes, keyword)
	return SettingsRow(
		section = section,
		title = title,
		description = description,
		keywords = keywords,
		item = item.copy(
			description = {
				Text(hint, style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.primary)
			},
		),
	)
}
