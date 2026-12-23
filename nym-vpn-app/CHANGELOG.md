# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added

- [Linux, Windows] You can now pair a new device by scanning a QR code and confirming a matching verification code, with expiry, cancel, and retry handling ([#7593](https://github.com/nymtech/nym-vpn-client/pull/7593))

### Changed

- Data, privacy & logs is reordered to match iOS and Android, and Run diagnostics now sits on it and starts the run as soon as the diagnostic page opens (https://github.com/nymtech/nym-vpn-client/pull/7243)
- Data, privacy & logs: debug logging moved here from the Logs screen as "Your debug logs", next to the other data choices (https://github.com/nymtech/nym-vpn-client/pull/7243)
- Logs is now "View & share logs", with a line saying logs stay on this device. Share logs and Delete logs are buttons on the page instead of in the menu. Share logs saves a zip of the app and daemon logs straight away; Delete logs still asks first (https://github.com/nymtech/nym-vpn-client/pull/7243)

## [2026.18.0] - 2026-12-16

### Added

- Home screen: pills under the timer show changed connection settings such as custom DNS or split tunneling; tap one to open that setting ([#7474](https://github.com/nymtech/nym-vpn-client/pull/7474))
- Settings search now reaches settings inside subpages, matching on keywords and showing a hint for which subpage contains a match. Search ignores accents and case, matches at word starts, and shows a clear no-results state when nothing matches ([#7478](https://github.com/nymtech/nym-vpn-client/pull/7478))

### Changed

- Home screen: the exit IP now appears in a pill at the top, with updated connection marker animation ([#7474](https://github.com/nymtech/nym-vpn-client/pull/7474))
- Anti-censorship: the automatic bridge transport option reads "Auto" instead of "Default", as on iOS and macOS (https://github.com/nymtech/nym-vpn-client/pull/7311)
- Home screen: while the kill switch is blocking traffic the button reads "Tap to disconnect" instead of "Tap to cancel", and after a disconnect the rings stay faded while they empty instead of flashing back to full strength, as on iOS and Android (https://github.com/nymtech/nym-vpn-client/pull/7254)
- Split tunneling shows one warning above the app list instead of several notes (https://github.com/nymtech/nym-vpn-client/pull/7229)
- [Linux] The Flatpak now runs on the GNOME 51 runtime. Flatpak no longer warns that the app uses the end-of-life GNOME 49 runtime
- Settings › Mixnet tuning: the Send continuous traffic slider now runs low to high ("Less data", 0.7 Mbps, on the left; "+ Anonymity", 2 Mbps, on the right), matching the other tuning sliders, and the mixing delay card reads "Default" at 15 ms. With the slider off, packet rate shows "Up to internet speed" and only the cover-traffic warning is displayed ([#7239](https://github.com/nymtech/nym-vpn-client/pull/7239))

### Fixed

- Home screen: the selected connection mode now shows in the brand colour with an outline, so it is clear which one is on, also in dark mode. In light mode the label takes the darker brand green so it stays readable (https://github.com/nymtech/nym-vpn-client/pull/7189)

### Fixed

- A failed diagnostic run no longer fails silently; it now shows "Failed to run diagnostics. Please try again." (https://github.com/nymtech/nym-vpn-client/pull/7243)

## [2026.17.0] - 2026-12-03

### Added

- While connected, the home screen shows "Your Nym IP is" and the exit gateway's public address under the connection timer (https://github.com/nymtech/nym-vpn-client/pull/7095)
- Anti-censorship: pin the bridge transport to QUIC, TLS or SSH, or let the app pick automatically (https://github.com/nymtech/nym-vpn-client/pull/7130)

### Changed

- Settings are now grouped into labeled sections. Settings search stays hidden until it also finds settings on subpages (https://github.com/nymtech/nym-vpn-client/pull/7169, https://github.com/nymtech/nym-vpn-client/pull/7304)
- Settings: switches come first in each section, Mixnet tuning moves into Protection, Account becomes "Your account", Profiles becomes "Connection profiles", and a grey Log out button sits at the bottom of Settings. Log out now asks first, here and on the account screen, since it disconnects the VPN and removes the account from this device, as on Android and iOS (https://github.com/nymtech/nym-vpn-client/pull/7169)
- Home screen: the connection rings show the new connection marker. Connecting fills the rings in yellow step by step, an error breaks every ring at the same point, and losing the network mid-session shows "Kill switch is blocking traffic" instead of an error. The centre shows the mode: two linked blocks for dVPN, the mix layers for Mixnet, with the route playing while connected. The connecting steps drop the "(n/7)" counter and use a smaller label than the state words. Connected shows "dVPN protection" or "Mixnet protection" in green above the timer, stopping reads "Disconnecting", and the rings fill more slowly in Mixnet mode, as on iOS and Android. (https://github.com/nymtech/nym-vpn-client/pull/7094)
- [Linux] The deb package now depends on `polkit-1-auth-agent`, so a polkit authentication agent is installed together with the app. This dependency used to come with `nym-vpnd` (https://github.com/nymtech/nym-vpn-client/pull/7175)

## [2026.16.1] - 2026-11-19

### Fixed

- [Windows] Sign bundled libwg.dll, winfw.dll and uninstall.exe. Fixes issue with Windows 11 Smart App Control (https://github.com/nymtech/nym-vpn-client/pull/7154, https://github.com/nymtech/nym-vpn-client/pull/7164)
- [Windows] Hide console window during system service registration invoked by installer (https://github.com/nymtech/nym-vpn-client/pull/7154)

## [2026.16.0] - 2026-11-18

### Added

- Split tunneling settings explain that excluded apps' DNS lookups still go through NymVPN (https://github.com/nymtech/nym-vpn-client/pull/7105)

### Fixed

- Show a specific error when Enhanced connection is On and the entry server has no bridge, and say the connection is reconnecting when the setting changes (https://github.com/nymtech/nym-vpn-client/pull/6973)

## [2026.15.0] - 2026-11-05

### Fixed

- Home screen: hide the server quality bar until a gateway is selected (https://github.com/nymtech/nym-vpn-client/issues/6557)

## [2026.14.0] - 2026-10-21

### Added

- Show the update dialog on Linux, macOS and Windows when the app or daemon is below the minimum supported version. A required update cannot be dismissed and blocks new connections (https://github.com/nymtech/nym-vpn-client/pull/6452)
- Log panics to the app log file, flushing queued log lines when the main thread panics (https://github.com/nymtech/nym-vpn-client/pull/6673)

## [2026.13.0] - 2026-10-09

### Added

- Connection profiles: Auto, Anonymous, Fastest and Random (https://github.com/nymtech/nym-vpn-client/pull/6141, https://github.com/nymtech/nym-vpn-client/pull/6314)
- Recently used servers (https://github.com/nymtech/nym-vpn-client/pull/6118)
- Upcoming-expiry renewal reminder (https://github.com/nymtech/nym-vpn-client/pull/6512)
- Mixnet tuning: cover-traffic toggle and tuning slider (https://github.com/nymtech/nym-vpn-client/pull/6598)
- Italian and Indonesian locales (https://github.com/nymtech/nym-vpn-client/pull/6327)

### Changed

- Rename "Safest" to "Auto" (https://github.com/nymtech/nym-vpn-client/pull/6424)
- Beta pill on the App & Wallet proxy setting (https://github.com/nymtech/nym-vpn-client/pull/6409)

### Fixed

- (windows) Fix `cannot move state from Destroyed` panic on shutdown, logoff or Restart Manager close by bumping tauri to 2.12.1 (tao 0.37) (https://github.com/nymtech/nym-vpn-client/pull/6617)

## [2026.12.4] - 2026-09-16

### Added

- Add support for Recents - recently connected servers (https://github.com/nymtech/nym-vpn-client/pull/6118)
- Suggest running diagnostics when connection errors occur (https://github.com/nymtech/nym-vpn-client/pull/6006)
- Add support for Profiles - tailored settings configuration (https://github.com/nymtech/nym-vpn-client/pull/6141)
- Add `six-months` subscription kind (https://github.com/nymtech/nym-vpn-client/pull/6320)

### Fixed

- Replace lottie animations with manual css animations (https://github.com/nymtech/nym-vpn-client/pull/6260)
- Improve error handling to avoid blank screen crashes (https://github.com/nymtech/nym-vpn-client/pull/6260)
- (windows) Wait for the VPN service to be running after install and refresh daemon status on startup (https://github.com/nymtech/nym-vpn-client/pull/6245)
- (windows) Don't fail installation if vc_redist is already installed (https://github.com/nymtech/nym-vpn-client/pull/6051)

## [2026.12.3] - 2026-08-27

## [2026.12.2] - 2026-08-25

### Fixed

- Show error when connection attempts are exceeded or no credential is available (https://github.com/nymtech/nym-vpn-client/pull/6178)

## [2026.12.1] - 2026-08-21

### Added

- Add Server address row to Geo exclusion settings (https://github.com/nymtech/nym-vpn-client/pull/6149)

### Changed

- Simplify Geo exclusion setup instructions (https://github.com/nymtech/nym-vpn-client/pull/6149)

## [2026.12.0] - 2026-08-18

### Added

- Allow marking specific server, country or region as favorite (https://github.com/nymtech/nym-vpn-client/pull/5925)
- Add Safest server option for entry and exit (https://github.com/nymtech/nym-vpn-client/pull/5991)
- New onboarding screens (https://github.com/nymtech/nym-vpn-client/pull/5940)
- Select Auto for entry and exit independently (https://github.com/nymtech/nym-vpn-client/pull/5962)
- Add Russia to Geo exclusion regions (https://github.com/nymtech/nym-vpn-client/pull/5931)
- (windows) Install Visual C++ redistributable with the app (https://github.com/nymtech/nym-vpn-client/pull/5953)

### Changed

- Rename "Fast" mode to "dVPN" (https://github.com/nymtech/nym-vpn-client/pull/6093)
- Replace "Anonymous" with "Mixnet" wording in settings (https://github.com/nymtech/nym-vpn-client/pull/5946)
- Split mixnet tuning into continuous and background cover traffic controls (https://github.com/nymtech/nym-vpn-client/pull/6056)
- Unified layout for Appearance settings (https://github.com/nymtech/nym-vpn-client/pull/6093)
- Remove gray rings color for mixnet mode (https://github.com/nymtech/nym-vpn-client/pull/6035)

### Fixed

- Handle `NeedsDeviceLocation` error state (https://github.com/nymtech/nym-vpn-client/pull/6108)
- Fix server details navigation error (https://github.com/nymtech/nym-vpn-client/pull/5943)
- (windows) Clean up outdated shortcut arguments on update (https://github.com/nymtech/nym-vpn-client/pull/6065)

## [2026.11.0] - 2026-07-10

### Added

- Mixnet tuning settings
- Node families support
- Add new "Geo exclusion" settings to allow bypass the VPN tunnel when accessing from certain geographic regions. Currently only China is supported
- Add account refresh button to account settings page
- Debug logging settings toggle

### CHANGED

- Switch to daily allowance usage from monthly

## [2026.10.0] - 2026-06-09

### Added

- Allow adding custom apps (user selected) to split tunneling for Windows & Linux

## [1.30.0] - 2026-05-29

### Fixed

- Correctly handle Kosovo based nodes

### Added

- New UI 🚀
- Domain fronting (stealth api) toggle
- (linux) Prompt user for app restart after update

## [1.29.4] - 2026-05-07

## [1.29.3] - 2026-05-04

## [1.29.2] - 2026-05-01

## [1.29.0] - 2026-04-29

## [1.28.0] - 2026-04-14

### Added

- Split tunneling for Linux

## [1.28.0] - 2026-04-07

### Added

- Lewes protocol settings toggle
- Split tunneling for Windows

## [1.27.0] - 2026-03-31

### Added

- Autologin new user to the app upon account creation on web

## [1.26.0] - 2026-03-17

### Changed

- RPC client connection retries are triggered by UI

### Added

- Autologin user when navigating to web

## [1.25.0] - 2026-03-02

### Added

- Ad blocker
- Dynamic tray icon and menu reflecting current tunnel configuration
- See bandwidth usage and subscription expiry/renewal date
- Diagnostic settings

### Fixed

- Improve Accessibility for sliders
- Fix privy social linking check

## [1.24.0] - 2026-02-17

### Added

- Support for rtl languages
- Support account linking

### Changed

- Cleanup languages list

### Fixed

- Add missing translations

## [1.23.0] - 2026-02-02

### Added

- Privy social login
- Lewes Protocol switch in DEV settings

### Fixed

- UI styling

## [1.22.0] - 2026-01-16

## [1.22.0] - 2026-01-16

### Added

- Add new onboarding screens

## [1.21.0] - 2025-12-18

### Added

- Add custom DNS settings

### Changed

- Allow operating SOCKS5/RPC proxy independently from the main tunnel

## [1.20.3] - 2025-12-09

## [1.20.0] - 2025-12-02

### Added

- Allow seeing server details from home screen
- Auto focus node list search input
- Minimal obfuscation (AmneziaWG)
- Allow to connect dApps / wallets to the mixnet via SOCKS5 url or HTTP RPC url

### Changed

- Always show Anti-Censorship setting option
- Visual improvements

### Fixed

- Styling fixes and visual improvements

## [1.19.0] - 2025-11-19

### Added

- Add Greek, Bengali and Vietnamese translation languages
- Show "QUIC" label on the selected node only when truly connected
  over QUIC protocol
- Add a label to servers with a residential IP

### Changed

- Use custom icons for server score levels (good, normal, poor)
- Migrate daemon communication layer to RpcClient

## [1.18.0] - 2025-11-03

### Added

- Filter server list by QUIC protocol when QUIC mode is enabled in the settings,
  entry node only
- Add QUIC tags in server list and in home screen on the entry node input
- Add server description and QUIC support to server details screen
- Add US state as selectable location for entry and exit nodes
- Group US servers by states in server list
- Show server location like country, state and city in various places in the UI
- Sort server list by score when searching or filtering
- Search by city, region and server ID in server list
- Optimize server list filtering, searching and rendering performance

### Fixed

- Fix a race condition at app startup that could lead to
  selected nodes to be reset to default
- Fix incorrect JS kv store API types

## [1.17.1] - 2025-10-20

### Fixed

- Fix wrong binary version, bump to 1.17.1

## [1.17.0] - 2025-10-17

### Added

- When navigating from the _Server details_ screen back to the node list,
  restore previous expanded nodes and scroll to the last focused node
- [Windows] Improve NSIS installer when vpnd service fails
  to install, uninstall or start, show interactive dialog messages

### Fixed

- Fix initial scroll position when navigate to _Server details_ screen

## [1.16.0] - 2025-09-26

### Added

- Show the picked gateway name the tunnel is connected to, when
  connecting/connected and the selected node is a country
- Add QUIC mode and Domain-fronting (aka stealth API) settings options
  Note: disabled for now
- Add a new screen for gateway details

### Fixed

- [Linux] Fix deb package version for prerelease builds, and description

## [1.15.0] - 2025-09-10

### Added

- Add event progress messages while connecting, showing the steps daemon is
  performing

### Changed

- Max and min window size adjusted to support exotic screen resolutions
- Refactor UI early state initialization

### Fixed

- [Windows] Installer fails to uninstall daemon during upgrade
- Fix in-app update popup not showing after the Welcome screen
- Fix error window not opening on startup error

## [1.14.0] - 2025-08-26

### Added

- Add _Anonymous network stats_ toggle to the Welcome screen
- Add live update support of internal user account state from daemon (Account Controller)
- Add a UX flow to invite the user to select a plan (new subscription or renew)
- Show a message in UI when the user account has no active subscription
- Show a message in UI when the user account has exceeded its bandwidth usage
- Display the internal state of the user account in the settings
- [Windows] Add splash animation

### Changed

- Improve UI emphasis when connection to the daemon is down

### Fixed

- [Linux] Fix task-bar window icon
- [Linux] Fix window bar buttons (close, minimize, maximize) on Wayland

## [1.13.0] - 2025-07-30

### Added

- Add an option in the settings allowing to disable IPv6 support
- Add a new setting menu "Privacy and data" to control error monitoring
  and network statistics collection
- Remove libfuse2 dependency (EOL) on Linux AppImage

## [1.12.0] - 2025-07-18

### Added

- Add Sentry error monitoring at daemon level, controlled by
  the existing toggle in app settings (OFF by default)

### Changed

- Add additional system information in logs to help with debugging
- Update dependencies to latest versions

## [1.11.0] - 2025-06-18

### Added

- [Windows] Add auto-updater
