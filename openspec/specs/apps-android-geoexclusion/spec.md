# geoexclusion

## Purpose

The `geoexclusion` domain is the Android settings screen for the geo-exclusion (region bypass) feature of the Nym VPN client. It lets the user toggle geo exclusion on and off, view and edit the local SOCKS5 proxy port that excluded traffic is routed through, copy the proxy address to the clipboard, and navigate to setup instructions. The screen is a Jetpack Compose composable backed by a Hilt `GeoExclusionViewModel` that persists changes through the `VpnConfigRepository` as `CoreVpnConfigUpdate` operations, and it is reached from the application's `MainActivity` navigation graph.

## Requirements

### Requirement: NYM-VPN-REQ-00044 — Screen state is derived from the shared VPN configuration
The system SHALL construct the geo-exclusion screen from the caller-supplied `AppUiState`, taking the enabled flag from `vpnConfig.geoExclusionEnabled` and the initial port text from `vpnConfig.geoExclusionPort`, and SHALL obtain its `GeoExclusionViewModel` through Hilt when one is not supplied.
- **Implementation**: `GeoExclusionScreen::nym-vpn-android/app/src/main/java/net/nymtech/nymvpn/ui/screens/settings/geoexclusion/GeoExclusionScreen.kt`
- **Implementation**: `GeoExclusionViewModel::nym-vpn-android/app/src/main/java/net/nymtech/nymvpn/ui/screens/settings/geoexclusion/GeoExclusionViewModel.kt`

#### Scenario: NYM-VPN-SCE-00140 — Screen opens with a stored port
- **WHEN** the screen is composed with an `AppUiState` whose `vpnConfig.geoExclusionPort` is `1081`
- **THEN** the port input field shows `1081` and `1081` is treated as the last valid port

#### Scenario: NYM-VPN-SCE-00141 — Stored port changes while the screen is visible
- **WHEN** `appUiState.vpnConfig.geoExclusionPort` changes to a new value
- **THEN** the port input text and the last valid port are reset to the new value, discarding any uncommitted edit

#### Scenario: NYM-VPN-SCE-00142 — Enabled flag is mirrored from configuration
- **WHEN** `appUiState.vpnConfig.geoExclusionEnabled` is `true`
- **THEN** the enable switch is rendered in the checked position

### Requirement: NYM-VPN-REQ-00045 — Toggling geo exclusion is persisted through the VPN config repository
The system SHALL apply `CoreVpnConfigUpdate.SetGeoExclusionEnabled(enabled)` to the `VpnConfigRepository` on a view-model coroutine when the enable switch is toggled, SHALL clear the failed-to-start flag on success, and SHALL log the error and set the failed-to-start flag only when an attempt to enable fails.
- **Implementation**: `GeoExclusionViewModel.onGeoExclusionEnabled::nym-vpn-android/app/src/main/java/net/nymtech/nymvpn/ui/screens/settings/geoexclusion/GeoExclusionViewModel.kt`

#### Scenario: NYM-VPN-SCE-00143 — Enabling succeeds
- **WHEN** the switch is turned on and the repository accepts `SetGeoExclusionEnabled(true)`
- **THEN** `failedToStart` is `false`

#### Scenario: NYM-VPN-SCE-00144 — Enabling fails
- **WHEN** the switch is turned on and the repository throws while applying `SetGeoExclusionEnabled(true)`
- **THEN** the error is logged under the `geo-exclusion-vm` tag and `failedToStart` becomes `true`

#### Scenario: NYM-VPN-SCE-00145 — Disabling fails
- **WHEN** the switch is turned off and the repository throws while applying `SetGeoExclusionEnabled(false)`
- **THEN** the error is logged and `failedToStart` is left unchanged

### Requirement: NYM-VPN-REQ-00046 — A failed start is surfaced as a warning
The system SHALL observe the view model's `failedToStart` state flow with lifecycle awareness and SHALL render a `WarningCard` containing the failed-start message at the top of the screen while the flag is `true`.
- **Implementation**: `GeoExclusionScreen::nym-vpn-android/app/src/main/java/net/nymtech/nymvpn/ui/screens/settings/geoexclusion/GeoExclusionScreen.kt`
- **Implementation**: `PreviewGeoExclusionScreenFailed::nym-vpn-android/app/src/main/java/net/nymtech/nymvpn/ui/screens/settings/geoexclusion/GeoExclusionScreen.kt`

#### Scenario: NYM-VPN-SCE-00146 — Start failure is shown
- **WHEN** `failedToStart` is `true`
- **THEN** a warning card with `geo_exclusion_error_failed_start_text` is displayed above the enable switch

#### Scenario: NYM-VPN-SCE-00147 — Failure clears after a successful toggle
- **WHEN** a subsequent toggle is applied successfully
- **THEN** the warning card is no longer displayed

### Requirement: NYM-VPN-REQ-00047 — Port input is validated on commit
The system SHALL keep the port text field as local, uncommitted state while the user types, SHALL clear any displayed port error as soon as the text changes, and on commit SHALL trim the text and parse it as an integer, rejecting port `1080` with the forbidden-port error and rejecting unparseable values or values outside `1024..65535` with the invalid-port error; on rejection the field SHALL be reverted to the last valid port.
- **Implementation**: `GeoExclusionScreen::nym-vpn-android/app/src/main/java/net/nymtech/nymvpn/ui/screens/settings/geoexclusion/GeoExclusionScreen.kt`

#### Scenario: NYM-VPN-SCE-00148 — Forbidden port is committed
- **WHEN** the user commits the text `1080`
- **THEN** the field reverts to the last valid port and `geo_exclusion_error_forbidden_port_text` is shown

#### Scenario: NYM-VPN-SCE-00149 — Out-of-range or non-numeric port is committed
- **WHEN** the user commits `80`, `70000`, or `abc`
- **THEN** the field reverts to the last valid port and `geo_exclusion_error_invalid_port_text` is shown

#### Scenario: NYM-VPN-SCE-00150 — Valid port with surrounding whitespace is committed
- **WHEN** the user commits ` 9050 `
- **THEN** the value is accepted, the last valid port becomes `9050`, and no error is shown

#### Scenario: NYM-VPN-SCE-00151 — User edits after an error
- **WHEN** an error is displayed and the user changes the text
- **THEN** the error is cleared before any further validation

### Requirement: NYM-VPN-REQ-00048 — A valid port is persisted through the VPN config repository
The system SHALL, when a committed port passes validation, record it as the last valid port and apply `CoreVpnConfigUpdate.SetGeoExclusionPort(port)` to the `VpnConfigRepository` on a view-model coroutine, and SHALL log but not surface a persistence failure.
- **Implementation**: `GeoExclusionScreen::nym-vpn-android/app/src/main/java/net/nymtech/nymvpn/ui/screens/settings/geoexclusion/GeoExclusionScreen.kt`
- **Implementation**: `GeoExclusionViewModel.onGeoExclusionPortChanged::nym-vpn-android/app/src/main/java/net/nymtech/nymvpn/ui/screens/settings/geoexclusion/GeoExclusionViewModel.kt`

#### Scenario: NYM-VPN-SCE-00152 — Port persists successfully
- **WHEN** port `9050` is committed and the repository accepts `SetGeoExclusionPort(9050)`
- **THEN** the call completes with no state change beyond the updated configuration

#### Scenario: NYM-VPN-SCE-00153 — Port persistence fails
- **WHEN** the repository throws while applying `SetGeoExclusionPort`
- **THEN** the error is logged under the `geo-exclusion-vm` tag, `failedToStart` is not modified, and the screen still shows the committed value

### Requirement: NYM-VPN-REQ-00049 — The SOCKS5 proxy address can be copied to the clipboard
The system SHALL copy plain-text values to the platform clipboard through `LocalClipboard` on a composition-scoped coroutine, using `127.0.0.1:<last valid port>` for the full address and `127.0.0.1` for the server-only copy.
- **Implementation**: `copyToClipboard::nym-vpn-android/app/src/main/java/net/nymtech/nymvpn/ui/screens/settings/geoexclusion/GeoExclusionScreen.kt`

#### Scenario: NYM-VPN-SCE-00154 — Copy full address
- **WHEN** the user taps copy on the address card with last valid port `1081`
- **THEN** the clipboard receives the plain text `127.0.0.1:1081`

#### Scenario: NYM-VPN-SCE-00155 — Copy server only
- **WHEN** the user taps copy on the server field
- **THEN** the clipboard receives the plain text `127.0.0.1`

#### Scenario: NYM-VPN-SCE-00156 — Copy uses the last valid port, not the draft text
- **WHEN** the user has typed `2000` but not yet committed it and taps copy
- **THEN** the clipboard receives the address built from the previously committed port

### Requirement: NYM-VPN-REQ-00050 — Screen content depends on whether geo exclusion is enabled
The system SHALL always render the enable switch in a settings group, and SHALL render the traffic-bypass warning, the `Socks5AddressCard`, the excluded-regions label with a `RegionsCard`, and a setup-instructions row only while geo exclusion is enabled; while disabled it SHALL instead render a description card and the beta notice.
- **Implementation**: `GeoExclusionScreen::nym-vpn-android/app/src/main/java/net/nymtech/nymvpn/ui/screens/settings/geoexclusion/GeoExclusionScreen.kt`
- **Implementation**: `PreviewGeoExclusionScreenOn::nym-vpn-android/app/src/main/java/net/nymtech/nymvpn/ui/screens/settings/geoexclusion/GeoExclusionScreen.kt`
- **Implementation**: `PreviewGeoExclusionScreenOff::nym-vpn-android/app/src/main/java/net/nymtech/nymvpn/ui/screens/settings/geoexclusion/GeoExclusionScreen.kt`

#### Scenario: NYM-VPN-SCE-00157 — Geo exclusion enabled
- **WHEN** `geoExclusionEnabled` is `true`
- **THEN** the screen shows the `geo_exclusion_traffic_bypass_text` warning, the SOCKS5 address card, the excluded-regions label and card, and a setup-instructions row with a trailing arrow

#### Scenario: NYM-VPN-SCE-00158 — Geo exclusion disabled
- **WHEN** `geoExclusionEnabled` is `false`
- **THEN** the screen shows the `geo_exclusion_description` card and the `geo_exclusion_beta_text` notice and no proxy or region controls

#### Scenario: NYM-VPN-SCE-00159 — Region actions are placeholders
- **WHEN** the user taps a region or the add-region control on the `RegionsCard`
- **THEN** no action is taken

### Requirement: NYM-VPN-REQ-00051 — Setup instructions are reached through the shared navigation controller
The system SHALL navigate to `Route.Setup` via `LocalNavController` when the setup-instructions row is tapped.
- **Implementation**: `GeoExclusionScreen::nym-vpn-android/app/src/main/java/net/nymtech/nymvpn/ui/screens/settings/geoexclusion/GeoExclusionScreen.kt`

#### Scenario: NYM-VPN-SCE-00160 — Setup row is tapped
- **WHEN** geo exclusion is enabled and the user taps the setup-instructions row
- **THEN** the navigation controller navigates to `Route.Setup`

#### Scenario: NYM-VPN-SCE-00161 — Setup row is unavailable when disabled
- **WHEN** geo exclusion is disabled
- **THEN** the setup-instructions row is not rendered and no navigation can occur from it
