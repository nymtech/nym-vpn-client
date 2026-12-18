# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Changed

- [iOS, macOS] Data, privacy & logs matches desktop and Android, and Run diagnostics starts from it (https://github.com/nymtech/nym-vpn-client/pull/7242)
- [iOS] Onboarding also offers "Your debug logs", after the two data-sharing choices (https://github.com/nymtech/nym-vpn-client/pull/7165)
- Gateway lists are no longer stored on device or shipped with the app; they are now fetched from the Nym gateway cache on iOS and from the daemon on macOS, fixing a macOS error when the saved list exceeded the system storage limit (https://github.com/nymtech/nym-vpn-client/pull/7547)

### Fixed

- [iOS] TestFlight: the "Your debug logs" toggle, which is always on there, no longer looks faded next to the other toggles (https://github.com/nymtech/nym-vpn-client/pull/7165)

## [2026.18.0] - 2026-12-16

### Added

- iOS, macOS: Home screen: exit IP while connected, and pills for settings that are off their default (https://github.com/nymtech/nym-vpn-client/pull/7476)
- [iOS, macOS] Connect automatically after redeeming a free pass, and on iOS after signing in with a QR code. A checkbox, on by default, turns it off (https://github.com/nymtech/nym-vpn-client/pull/7480)
- [iOS, macOS] Search in Settings. It also finds settings inside subpages, for example "dark" finds Appearance (https://github.com/nymtech/nym-vpn-client/pull/7477)

### Changed

- iOS, macOS: Home screen: new connection marker animation (https://github.com/nymtech/nym-vpn-client/pull/7476)
- iOS, macOS: Settings: Mixnet tuning moves above Kill switch in Protection (https://github.com/nymtech/nym-vpn-client/pull/7476)
- iOS, macOS: Home screen: the server card no longer shows which bridge is in use; the Bridge pill shows the bridge setting instead (https://github.com/nymtech/nym-vpn-client/pull/7476)
- Mixnet tuning: the continuous traffic slider now runs from Less data (0.7 Mbps) to + Anonymity (2 Mbps) (https://github.com/nymtech/nym-vpn-client/pull/7238)
- Mixnet tuning: the screen now matches Android and desktop (https://github.com/nymtech/nym-vpn-client/pull/7238)
- [iOS, macOS] Smoother connection state transitions (https://github.com/nymtech/nym-vpn-client/pull/7440)

### Removed

- [iOS] Remove LAN bypass. It's always on and based on our tests cannot be disabled without larger changes to the project. (https://github.com/nymtech/nym-vpn-client/pull/7440)

### Fixed

- Mixnet tuning: warnings no longer show the ⚠️ icon twice (https://github.com/nymtech/nym-vpn-client/pull/7238)
- macOS: The data-sharing toggles show the VPN service's own settings, and the choices made during onboarding are sent to it (https://github.com/nymtech/nym-vpn-client/pull/7278)
- Settings: toggling Block ads and trackers no longer crashes the app (https://github.com/nymtech/nym-vpn-client/pull/7484)

## [2026.17.0] - 2026-12-03

### Added

- iOS: Sign in by scanning a QR code from a signed-in device (https://github.com/nymtech/nym-vpn-client/pull/7122)
- iOS: Redeem a free pass by scanning or typing a code, from Welcome, the plan screen or Settings (https://github.com/nymtech/nym-vpn-client/pull/7122)
- iOS: Reusable QR scanner in UIComponents for on-device scanning (https://github.com/nymtech/nym-vpn-client/pull/7122)
- macOS: Redeem a free pass from Settings, whether signed in or out (https://github.com/nymtech/nym-vpn-client/pull/7178)
- macOS: Pair a device from Account & Devices by showing a QR code and confirming the PIN (https://github.com/nymtech/nym-vpn-client/pull/7178)
- Anti-censorship: pin the bridge transport to QUIC, TLS or SSH, or let NymVPN pick automatically (https://github.com/nymtech/nym-vpn-client/pull/7132)

### Changed

- Home screen shows the new connection marker: step-by-step connecting rings, a mode face for dVPN and Mixnet, and a blocked state when the kill switch holds traffic offline (https://github.com/nymtech/nym-vpn-client/pull/7093)
- Settings are now grouped into labeled sections. Settings search stays hidden until it also finds settings on subpages ([#7171](https://github.com/nymtech/nym-vpn-client/pull/7171), [#7306](https://github.com/nymtech/nym-vpn-client/pull/7306))
- iOS: Debug logging is now "Your troubleshooting detail" in Data, privacy & logs, with an info sheet explaining what it does (https://github.com/nymtech/nym-vpn-client/pull/7138)
- iOS, macOS: Free pass errors come from the core instead of matching API responses in the app (https://github.com/nymtech/nym-vpn-client/pull/7197)
- macOS: Split tunneling shows one warning above the app list instead of several notes (https://github.com/nymtech/nym-vpn-client/pull/7228)

### Fixed

- Home screen: the selected connection mode now has an outline in the brand colour, so it is clear which one is on, also in dark mode (https://github.com/nymtech/nym-vpn-client/pull/7191)
- iOS: The VPN connection's error reporting follows the "Your app errors & crashes" setting (https://github.com/nymtech/nym-vpn-client/pull/7138)


## [2026.16.0] - 2026-11-18

### Added

- macOS: Split tunneling settings explain that excluded apps' DNS lookups still go through NymVPN (https://github.com/nymtech/nym-vpn-client/pull/7104)

### Fixed

- iOS: when the Apple ID's subscription belongs to another NymVPN account, the plan screen now explains it and opens Apple's subscription settings instead of letting a second account pay into that subscription (https://github.com/nymtech/nym-vpn-client/pull/6915)
- Show a specific error when Enhanced connection is On and the entry server has no bridge (https://github.com/nymtech/nym-vpn-client/pull/6975)
- Show app window with quit prompt when attempting to quit from app menu with no visible windows (https://github.com/nymtech/nym-vpn-client/pull/6899)


## [2026.15.0] - 2026-11-05


## [2026.14.0] - 2026-10-22

### Added

- Show an update alert on iOS and macOS when below the minimum supported version. A required update blocks new connections, including from the menu bar (https://github.com/nymtech/nym-vpn-client/pull/6453)

### Changed

- iOS: free trial offered only to eligible Nym accounts (https://github.com/nymtech/nym-vpn-client/pull/6701)


## [2026.13.0] - 2026-10-09

### Added

- Six-month subscription kind (https://github.com/nymtech/nym-vpn-client/pull/6320)
- Add Profiles: UI & logic (https://github.com/nymtech/nym-vpn-client/pull/6364)
- Upcoming-expiry renewal reminder (https://github.com/nymtech/nym-vpn-client/pull/6507)
- Mixnet tuning: cover-traffic toggle and tuning slider (https://github.com/nymtech/nym-vpn-client/pull/6596)
- Italian and Indonesian locales (https://github.com/nymtech/nym-vpn-client/pull/6327)

### Changed

- Rename "Safest" to "Auto" (https://github.com/nymtech/nym-vpn-client/pull/6424)

### Removed

- Widget support for both iOS & macOS (https://github.com/nymtech/nym-vpn-client/pull/6255)

### Fixed

- Account bar refresh on iOS and macOS (https://github.com/nymtech/nym-vpn-client/pull/6458)
- Home and exit server caret alignment (https://github.com/nymtech/nym-vpn-client/pull/6464, https://github.com/nymtech/nym-vpn-client/pull/6518)
- Disable Sentry PII collection (https://github.com/nymtech/nym-vpn-client/pull/6441)
- Geo Exclusion port display format (https://github.com/nymtech/nym-vpn-client/pull/6070)

## [2026.12.3] - 2026-08-27

### Added

- macOS: launch app after pkg installation completes (https://github.com/nymtech/nym-vpn-client/pull/6205)

### Fixed

- Login processing stuck when setup carousel is interrupted (https://github.com/nymtech/nym-vpn-client/pull/6203)

## [2026.12.2] - 2026-08-25

### Fixed

- Show error when connection attempts are exceeded (https://github.com/nymtech/nym-vpn-client/pull/6178)

## [2026.12.1] - 2026-08-21

### Added

- Server row in Geo Exclusion settings, simplified setup instructions (https://github.com/nymtech/nym-vpn-client/pull/6148)

### Fixed

- Login processing bars stay in sequence with setup copy (https://github.com/nymtech/nym-vpn-client/pull/6152)
- Pre-auth drawer stranding on the Home screen (https://github.com/nymtech/nym-vpn-client/pull/6146)
- iOS: duplicate in-session account prepare after login; macOS: close control on critical snackbars (https://github.com/nymtech/nym-vpn-client/pull/6142)

## [2026.12.0] - 2026-08-18

### Added

- Recently used gateways section in server selection (https://github.com/nymtech/nym-vpn-client/pull/5911)
- Favorites for gateways, countries and regions (https://github.com/nymtech/nym-vpn-client/pull/5918)
- Auto and Safest options for entry and exit, with Random and Safest icons (https://github.com/nymtech/nym-vpn-client/pull/5962, https://github.com/nymtech/nym-vpn-client/pull/6009)
- New onboarding flow (https://github.com/nymtech/nym-vpn-client/pull/5964)

### Changed

- Default mixnet tunnel configuration name is now "NymVPN" (https://github.com/nymtech/nym-vpn-client/pull/5875)
- Connect circle color for mixnet mode (https://github.com/nymtech/nym-vpn-client/pull/6009)

### Fixed

- Fix switching between modes to always land on the last selected mode (https://github.com/nymtech/nym-vpn-client/pull/6023)
- Show full version in settings (https://github.com/nymtech/nym-vpn-client/pull/6032)
- Sync daemon settings on rpc connect. Fixes issues with stale configuration being displayed in UI (https://github.com/nymtech/nym-vpn-client/pull/6067)
- Handle `NeedsDeviceLocation` error and explain Safest routing errors (https://github.com/nymtech/nym-vpn-client/pull/6106)
- macOS: crash when logged out or during onboarding (https://github.com/nymtech/nym-vpn-client/pull/6082)
- macOS: favorites not persisted (https://github.com/nymtech/nym-vpn-client/pull/5929)

## [2.11.0]

### Added

- US region selection

### Fixed

- Country loosing selection state 

## [2.10.0] - 2025-10-02

### Added

- Connecting states
- Liquid glass icon
- Display server moniker below country in main view
- Improved server details view

### Fixed

- UI glitches in gateway/country list view
- macOS: daemon not able to update after vpnd service migration

## [2.9.0] - 2025-09-03

### Fixed

- macOS: window activation
- iOS: setting item subtitles partially visible on small screens

## [2.8.0] - 2025-07-31

### Added

- macOS: IPv6 toggle in settings

### Fixed

- Connection time jumping

## [2.7.0] - 2025-07-28

### Added

- In App Purchases functionality

### Fixed

- iOS: reconnect after changing mode or gateway/country
