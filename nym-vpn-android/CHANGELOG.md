# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Changed
- Data, privacy & logs: the Settings entry is renamed from "Logs & data", the screen is reordered to match iOS and desktop, and Run diagnostics now sits on it and starts the run as soon as the diagnostic screen opens (https://github.com/nymtech/nym-vpn-client/pull/7244)
- Data, privacy & logs: logging is now one choice, Off, Basic or Debug, next to the other data choices. The Logs screen keeps Share logs, Save, Delete and the live view (https://github.com/nymtech/nym-vpn-client/pull/7244)

### Fixed
- Diagnostics: a failed run now says "Failed to run diagnostics. Please try again." instead of showing raw error text, including when a run ends without a report (https://github.com/nymtech/nym-vpn-client/pull/7244)

## [2026.18.0] - 2026-12-16

### Added
- Home screen: exit IP while connected, and pills for settings that are off their default (https://github.com/nymtech/nym-vpn-client/pull/7475)
- Settings search also finds settings inside subpages, such as Disguise your traffic, Packet mixing or Dark theme, and says which one matched (https://github.com/nymtech/nym-vpn-client/pull/7432)

### Changed
- Home screen: new connection marker animation (https://github.com/nymtech/nym-vpn-client/pull/7475)
- Home screen: the server card no longer shows which bridge is in use; the Bridge pill shows the bridge setting instead (https://github.com/nymtech/nym-vpn-client/pull/7475)
- Settings: Mixnet tuning moves above Kill switch in Protection (https://github.com/nymtech/nym-vpn-client/pull/7475)
- Mixnet tuning: the Send continuous traffic slider now runs from 0.7 Mbps (Less data) to 2 Mbps (+ Anonymity), traffic sliders are dimmed and locked while their switch is off, and Restore default settings is always shown (https://github.com/nymtech/nym-vpn-client/pull/7240)
- Mixnet tuning: Restore default settings only resets the controls, and Save custom settings saves them for the next connection, as on iOS and desktop. Leaving with unsaved changes asks to save or discard them (https://github.com/nymtech/nym-vpn-client/pull/7470)
- Mixnet tuning: saving custom settings shows a confirmation (https://github.com/nymtech/nym-vpn-client/pull/7470)

### Fixed
- The background cover traffic switch in Mixnet tuning is saved on its own instead of following the continuous traffic switch (https://github.com/nymtech/nym-vpn-client/pull/7240)
- Tapping a VPN alert notification returns to the open app instead of opening a second copy, and dismisses the alert (https://github.com/nymtech/nym-vpn-client/pull/7411)
- Tapping the VPN notification while the connection is starting now opens the app (https://github.com/nymtech/nym-vpn-client/pull/7411)

## [2026.17.0] - 2026-12-03

### Added
- Connect after redeeming a free pass or signing in with a QR code, with a checkbox to opt out (https://github.com/nymtech/nym-vpn-client/pull/7236)
- Anti-censorship: pin the bridge transport to QUIC, TLS or SSH, or let the app pick automatically (https://github.com/nymtech/nym-vpn-client/pull/7131)

### Changed
- Home screen shows the new connection marker: step-by-step connecting rings, a mode face for dVPN and Mixnet, and a blocked state when "Block connections without VPN" holds traffic offline (https://github.com/nymtech/nym-vpn-client/pull/7092)
- Free pass errors come from the core instead of matching API responses in the app (https://github.com/nymtech/nym-vpn-client/pull/7197)
- QR sign-in: take PIN code from event stream instead of return value of library call (https://github.com/nymtech/nym-vpn-client/pull/7193)
- Split tunneling shows one warning above the app list instead of two notes (https://github.com/nymtech/nym-vpn-client/pull/7230)
- Anti-censorship: the automatic bridge transport option reads "Auto" instead of "Default", as on iOS and macOS (https://github.com/nymtech/nym-vpn-client/pull/7299)
- Settings are now grouped into labeled sections. Settings search stays hidden until it also finds settings on subpages (https://github.com/nymtech/nym-vpn-client/pull/7170, https://github.com/nymtech/nym-vpn-client/pull/7305)

### Fixed
- Home screen: the selected connection mode now has an outline in the brand colour, so it is clear which one is on, also in dark mode (https://github.com/nymtech/nym-vpn-client/pull/7190)
- Prevent crash on connect when another VPN is set as always-on; show a warning instead (https://github.com/nymtech/nym-vpn-client/pull/7181)                                 
- Choosing a plan asks to confirm "Get a subscription"; "Renew" is kept only for an expired plan (https://github.com/nymtech/nym-vpn-client/pull/7302)
- Anti-censorship: Bridge transport sits under "Disguise your traffic", above "Disguise your Nym connection", as on desktop (https://github.com/nymtech/nym-vpn-client/pull/7300)
- Logging out while connected no longer fails silently: the app disconnects the VPN first, and shows an error if logout fails (https://github.com/nymtech/nym-vpn-client/pull/7274)

## [2026.16.0] - 2026-11-18

### Added
- Sign in by scanning a QR code from a signed-in device (https://github.com/nymtech/nym-vpn-client/pull/7085)
- Redeem a free pass by scanning or typing a code, from Welcome or Settings (https://github.com/nymtech/nym-vpn-client/pull/7085)
- `qrscanner` module for on-device QR scanning (https://github.com/nymtech/nym-vpn-client/pull/7085)

### Changed
- Build the server list off the main thread with search debounce (https://github.com/nymtech/nym-vpn-client/pull/6959)
- Decode only the gateway list that changed in DataStoreGatewayRepository (https://github.com/nymtech/nym-vpn-client/pull/6959)
- Cache flag resource IDs instead of calling getIdentifier for every row (https://github.com/nymtech/nym-vpn-client/pull/6959)
- Use countryCodesForRegionSupport instead of a hardcoded "us" (https://github.com/nymtech/nym-vpn-client/pull/6959)
- Let the Android Gradle plugin strip all native libraries, including `libjnidispatch.so` from JNA (https://github.com/nymtech/nym-vpn-client/pull/7018)
- Extract native debug symbols with the Android Gradle plugin for Google Play builds (https://github.com/nymtech/nym-vpn-client/pull/7021)

### Fixed
- Show a specific error when Enhanced connection is On and the entry server has no bridge (https://github.com/nymtech/nym-vpn-client/pull/6974)

## [2026.15.0] - 2026-11-05

### Added
- Hide overlay windows on sensitive screens (https://github.com/nymtech/nym-vpn-client/pull/6780)
- `playtest` build type for local Google Play billing testing (https://github.com/nymtech/nym-vpn-client/pull/6855)

### Changed
- Open server list instantly with saved servers and updates in the background (https://github.com/nymtech/nym-vpn-client/pull/6799)
- Google Play build keeps plan selection, renewal and subscription management on Google Play billing (https://github.com/nymtech/nym-vpn-client/pull/6855)

### Fixed
- Restore residential icon on exit servers list (https://github.com/nymtech/nym-vpn-client/pull/6793)
- Show connected server country before server list loads (https://github.com/nymtech/nym-vpn-client/pull/6858)
- Fix mixed "your country" subtitles after picking Auto (https://github.com/nymtech/nym-vpn-client/pull/6858)

## [2026.14.0] - 2026-10-22

### Added
- Show the app update prompt on Android. A dismissible prompt can be closed; a required one cannot and blocks new tunnels (https://github.com/nymtech/nym-vpn-client/pull/6451)
- In-app account deletion from the Account screen, behind device authentication and a final confirm (https://github.com/nymtech/nym-vpn-client/pull/6790)

### Changed
- Keystore-bound auth with PIN fallback for passphrase and subscription (https://github.com/nymtech/nym-vpn-client/pull/6727)
- Mask passphrase input with temporary reveal (https://github.com/nymtech/nym-vpn-client/pull/6727)
- Sync network stats preference to core, off by default (https://github.com/nymtech/nym-vpn-client/pull/6727)
- Flatten server list into per-row lazy items (https://github.com/nymtech/nym-vpn-client/pull/6736)
- Move row building and expand state to ViewModel (https://github.com/nymtech/nym-vpn-client/pull/6736)
- Free trial is offered only when the backend reports the account as trial eligible: the Play offer is selected explicitly (trial offer vs. regular offer) and the trial label is hidden whenever the regular offer will be launched
- Onboarding plan page and plan screens share one trial eligibility check (no stored account = eligible, otherwise the backend answer) and show a trial only when Play also offers one; the trial length comes from Play instead of a hardcoded 7 days, and the onboarding fallback pricing no longer claims a trial
- Purchase flow launches the base plan (never an intro-discount offer) when no trial applies, and reports an error instead of hanging when no base plan is available
- Trial labels and plan pricing no longer shift the layout when eligibility or Play pricing resolve

### Fixed
- Fix unclickable nodes in large countries (https://github.com/nymtech/nym-vpn-client/pull/6736)

## [2026.13.0] - 2026-10-09

### Added
- Changelog validation workflow for Play Store (https://github.com/nymtech/nym-vpn-client/pull/6128)
- Profiles: UI and logic (https://github.com/nymtech/nym-vpn-client/pull/6144)
- Set geo location for android command sender (https://github.com/nymtech/nym-vpn-client/pull/6144)
- Log prior process exit reasons on startup (https://github.com/nymtech/nym-vpn-client/pull/6236)
- Add Profiles screen to Settings (https://github.com/nymtech/nym-vpn-client/pull/6319)
- Six-month subscription kind with long-plan expiry warnings (https://github.com/nymtech/nym-vpn-client/pull/6320)
- Add error handling for Connect button (http://github.com/nymtech/nym-vpn-client/pull/6329)
- Enable ARM Memory Tagging Extension (MTE) in async mode (https://github.com/nymtech/nym-vpn-client/pull/6436)
- Log out asks every time whether the passphrase is saved (https://github.com/nymtech/nym-vpn-client/pull/6480)
- Screen lock confirmation for passphrase, subscription, social login and shortcuts (https://github.com/nymtech/nym-vpn-client/pull/6504)
- Screen lock required for account creation (https://github.com/nymtech/nym-vpn-client/pull/6504)
- Block screenshots on passphrase/PIN screens (https://github.com/nymtech/nym-vpn-client/pull/6562)
- Clear copied passphrase/PIN after 60s (https://github.com/nymtech/nym-vpn-client/pull/6562)

### Changed
- Maestro UI suite: repair the five flows broken by the dVPN rename, the Connection profiles settings row and the Passphrase download removal; replace assertions that could not fail; correct mock gateway uptime to a 0-1 fraction
- Remove score placeholder. Update animation (https://github.com/nymtech/nym-vpn-client/pull/6231)
- Bump toolchain version to 25 (https://github.com/nymtech/nym-vpn-client/pull/6296)
- Bump detekt (https://github.com/nymtech/nym-vpn-client/pull/6296)
- Separate workflow for Play Store metadata (https://github.com/nymtech/nym-vpn-client/pull/6411)
- Disable default PII in Sentry (https://github.com/nymtech/nym-vpn-client/pull/6440)
- Disable view hierarchy attachment in Sentry (https://github.com/nymtech/nym-vpn-client/pull/6533)
- Remove unused libs (https://github.com/nymtech/nym-vpn-client/pull/6442)
- Update notifications security (https://github.com/nymtech/nym-vpn-client/pull/6444)
- Remove camera usage (https://github.com/nymtech/nym-vpn-client/pull/6449)
- Download function removed from Passphrase screen (https://github.com/nymtech/nym-vpn-client/pull/6460)
- Remove unused permissions (https://github.com/nymtech/nym-vpn-client/pull/6479)
- Dismissible screen lock alert on Main Screen (https://github.com/nymtech/nym-vpn-client/pull/6562)
- Unify nav transitions and fix predictive back flash (https://github.com/nymtech/nym-vpn-client/pull/6647)

### Fixed
- Prefer validated WiFi or Ethernet over cellular when binding the VPN process on the cover TUN
- Fail cover TUN setup if bindProcessToNetwork returns false instead of logging success
- Proper status handling for Notification Manager (https://github.com/nymtech/nym-vpn-client/pull/6268)
- Fix Quick Tile crash after service destroy (https://github.com/nymtech/nym-vpn-client/pull/6232)
- Disable Sentry Session Replay to stop foreground ANR kills (https://github.com/nymtech/nym-vpn-client/pull/6248)
- Fail tunnel configure if the VPN app cannot be excluded from the blocking interface (https://github.com/nymtech/nym-vpn-client/pull/6213)
- Fix NavComponent crash after libs version update (https://github.com/nymtech/nym-vpn-client/pull/6442)
- Screen lock confirmation on Android 7–10 devices with only a PIN, pattern or password (https://github.com/nymtech/nym-vpn-client/pull/6504)
- Fix grey nav bar on bottom sheets (https://github.com/nymtech/nym-vpn-client/pull/6562)
- Fix TechOptView transition (https://github.com/nymtech/nym-vpn-client/pull/6647)

## [2026.12.3] - 2026-08-27

### Fixed
- Hide connection counter while offline, resume with session time (https://github.com/nymtech/nym-vpn-client/pull/6224)

## [2026.12.2] - 2026-08-25

### Added
- Add Kosovo flag (https://github.com/nymtech/nym-vpn-client/pull/6197)

### Fixed
- Restore offline "No internet" status and offline action (https://github.com/nymtech/nym-vpn-client/pull/6212)
- Fix server search crash and search bar height on short screens (https://github.com/nymtech/nym-vpn-client/pull/6197)
- Add error message for exceeded connection attempts (https://github.com/nymtech/nym-vpn-client/pull/6178)

## [2026.12.1] - 2026-08-21

### Added
- Add Server row to Geo Exclusion screen. Trim Setup Instructions (https://github.com/nymtech/nym-vpn-client/pull/6151)

### Fixed
- Fix home screen server score indicator (https://github.com/nymtech/nym-vpn-client/pull/6214)

## [2026.12.0] - 2026-08-18

### Added
- Recents support (https://github.com/nymtech/nym-vpn-client/pull/5922)
- Favorites support (https://github.com/nymtech/nym-vpn-client/pull/5922)
- Onboarding screen (https://github.com/nymtech/nym-vpn-client/pull/5968)
- Add Safest option for Servers list (https://github.com/nymtech/nym-vpn-client/pull/5996)
- Add new Icons for Random and Auto modes (https://github.com/nymtech/nym-vpn-client/pull/5996)

### Changed
- Changed UI for Server Details screen (https://github.com/nymtech/nym-vpn-client/pull/5922)
- Changed UI for Server List screen (https://github.com/nymtech/nym-vpn-client/pull/5922)
- Changed Mixnet tuning appearance in Settings (https://github.com/nymtech/nym-vpn-client/pull/5958)
- Update UI and sections for Mixnet Tuning screen (https://github.com/nymtech/nym-vpn-client/pull/5958)
- Update Selected item UI (https://github.com/nymtech/nym-vpn-client/pull/5996)
- Improved account signup and subscription flow (https://github.com/nymtech/nym-vpn-client/pull/6014)
- Select Auto for Entry and Exit independently (https://github.com/nymtech/nym-vpn-client/pull/5962)
- Onboarding colors, spacing and display logic updates (https://github.com/nymtech/nym-vpn-client/pull/5972)
- Remove Daemon version from Settings (https://github.com/nymtech/nym-vpn-client/pull/6039)

### Fixed
- Fix auto-connect getting stuck after boot (https://github.com/nymtech/nym-vpn-client/pull/5924)
- Fix Search across favorites (https://github.com/nymtech/nym-vpn-client/pull/5958)
- Fix for Geo Exclusion UI (https://github.com/nymtech/nym-vpn-client/pull/5958)
- Fix Region selection for Entry Server (https://github.com/nymtech/nym-vpn-client/pull/5996)
- Fix connect stalling when geo location is disabled (https://github.com/nymtech/nym-vpn-client/pull/5994)
- Fix deeplink flow (https://github.com/nymtech/nym-vpn-client/pull/6039)
- Fix routing from Generating screen (https://github.com/nymtech/nym-vpn-client/pull/6063)
- Handle NeedsDeviceLocation error. Fix deeplink routing (https://github.com/nymtech/nym-vpn-client/pull/6106)

## [v2026.11.3]

### Added
- Add 32-bit arch support (https://github.com/nymtech/nym-vpn-client/pull/5881)

### Fixed
- Fixes for old Android versions (https://github.com/nymtech/nym-vpn-client/pull/5884)

## [v2026.11.1]

### Added
- Add Icon Switcher to Appearance settings. With camouflage options (https://github.com/nymtech/nym-vpn-client/pull/5837)

### Changed
- Update Colors for light theme (https://github.com/nymtech/nym-vpn-client/pull/5843)

### Fixed
- Fix for the issue with bottom sheet dialogs overlapping (https://github.com/nymtech/nym-vpn-client/pull/5843)

## [v2026.11.0] - 10.07.2026

### Added
- Add allowed for Split Tunneling system apps list (https://github.com/nymtech/nym-vpn-client/pull/5563)
- Handle another VPN detection (https://github.com/nymtech/nym-vpn-client/pull/5570)
- Add Notifications screen (https://github.com/nymtech/nym-vpn-client/pull/5609)
- Add Node Families support (https://github.com/nymtech/nym-vpn-client/pull/5609)
- Add Geo Exclusion feature (https://github.com/nymtech/nym-vpn-client/pull/5626)
- Add UI for Setup Instructions screen (https://github.com/nymtech/nym-vpn-client/pull/5626)
- Add changes to the core sender for Geo Exclusion (https://github.com/nymtech/nym-vpn-client/pull/5626)

### Changed
- Enable Mixnet Tuning (https://github.com/nymtech/nym-vpn-client/pull/5563)
- Change AccountDetails.kt UI to match daily allowance (https://github.com/nymtech/nym-vpn-client/pull/5604)

## [v2026.10.0] - 09.06.2026

### Added
- Add local account creation flow for de-googled version (https://github.com/nymtech/nym-vpn-client/pull/5474)

### Changed
- Remove unused strings from strings.xml (https://github.com/nymtech/nym-vpn-client/pull/5480)
- Code clean up (https://github.com/nymtech/nym-vpn-client/pull/5480)
- Change colors for Split Tunneling screen (https://github.com/nymtech/nym-vpn-client/pull/5482)
- Change .apk naming format to match F-droid (https://github.com/nymtech/nym-vpn-client/pull/5482)

### Fixed
- Fix VPN revoke race and idle disconnect (https://github.com/nymtech/nym-vpn-client/pull/5483)

## [3.5.0] - 01.06.2026

### Added
- Add 1-click (https://github.com/nymtech/nym-vpn-client/pull/5236)
- Add auth view (https://github.com/nymtech/nym-vpn-client/pull/5236)
- Add code formatting (https://github.com/nymtech/nym-vpn-client/pull/5236)
- Enable domain fronting toggle (https://github.com/nymtech/nym-vpn-client/pull/5272)
- Add checks for Private DNS state and show dialog when it's not off when turning on the Ad-block toggle (https://github.com/nymtech/nym-vpn-client/pull/5308)
- Add pulsing effect for app logo (https://github.com/nymtech/nym-vpn-client/pull/5308)
- Add alert when subscription expired (https://github.com/nymtech/nym-vpn-client/pull/5416)

### Changed
- Update App theme, colors, typography (https://github.com/nymtech/nym-vpn-client/pull/5236)
- Clean up unused screens (https://github.com/nymtech/nym-vpn-client/pull/5236)
- Remove reconnect on Ad-block toggle (https://github.com/nymtech/nym-vpn-client/pull/5269)
- Remove PQ toggle (https://github.com/nymtech/nym-vpn-client/pull/5272)
- Allow back press on Passphrase screen when passphrase revealed (https://github.com/nymtech/nym-vpn-client/pull/5276)
- Update App icons (https://github.com/nymtech/nym-vpn-client/pull/5416)

### Fixed
- Fix spinner position for Auto login dialog (https://github.com/nymtech/nym-vpn-client/pull/5287)
- Update Connect panel to fix the positions of server info when connected (https://github.com/nymtech/nym-vpn-client/pull/5308)
- Fix jumping logo on Splash screen (https://github.com/nymtech/nym-vpn-client/pull/5308)
- Fix Connection Status view jumps when the connection time showed (https://github.com/nymtech/nym-vpn-client/pull/5308)
- Fix wrapping of app count label on Split tunneling screen (https://github.com/nymtech/nym-vpn-client/pull/5308)
- Don't allow user to connect when subscription expired (https://github.com/nymtech/nym-vpn-client/pull/5416)

## [3.4.0] - 8.05.2026

### Added
- Add Ad blocking (https://github.com/nymtech/nym-vpn-client/pull/5033)
- Add Pending subscription status (https://github.com/nymtech/nym-vpn-client/pull/5111)

### Changed
- Update the login/account creation flow for status checks (https://github.com/nymtech/nym-vpn-client/pull/5102)
- Change copy for Lewes protocol toggle (https://github.com/nymtech/nym-vpn-client/pull/5108)

### Fixed
- Fix issue with disappearing password manager dialog (https://github.com/nymtech/nym-vpn-client/pull/5102)

## [3.3.0] - 15.04.2026

### Added
- Add Lewes protocol toggle to SettingsScreen.kt (https://github.com/nymtech/nym-vpn-client/pull/5049)
- Add fallback to TimberTree when Logcat not available (https://github.com/nymtech/nym-vpn-client/pull/5049)

### Changed
- Clean up SettingsScreen.kt (https://github.com/nymtech/nym-vpn-client/pull/5028)
- Clean up SupportScreen.kt (https://github.com/nymtech/nym-vpn-client/pull/5028)
- Clean up HopScreen.kt (https://github.com/nymtech/nym-vpn-client/pull/5028)
- Update date formatting for subscription (https://github.com/nymtech/nym-vpn-client/pull/5062)

### Fixed
- Fix wording for Lewes protocol toggle (https://github.com/nymtech/nym-vpn-client/pull/5062)

## [3.2.0] - 31.03.2026

### Added
- Add Diagnostic tool (https://github.com/nymtech/nym-vpn-client/pull/4923)
- Add Lewes Protocol do Developer screen (https://github.com/nymtech/nym-vpn-client/pull/4928)
- Add autologin UI and logic (https://github.com/nymtech/nym-vpn-client/pull/4929)
- Add Random options to Entry/Exit locations list (https://github.com/nymtech/nym-vpn-client/pull/4963)
- Add info banner for subscription state (https://github.com/nymtech/nym-vpn-client/pull/4962)
- Add restricted apps update on reconnect (https://github.com/nymtech/nym-vpn-client/pull/5014)

### Changed
- Use isLinked() for Privy checks (https://github.com/nymtech/nym-vpn-client/pull/4924)

### Fixed
- Fix Crowdin config (remove video.txt) (https://github.com/nymtech/nym-vpn-client/pull/5019)

## [3.1.2] - 21.03.2026

### Changed
- Use webkpi instead of ruslts-platform-verifier and android only

## [3.1.1] - 19.03.2026

### Added
- Add Subscription and Bandwidth information (https://github.com/nymtech/nym-vpn-client/pull/4817)

### Changed
- AGP version update (https://github.com/nymtech/nym-vpn-client/pull/4586)
- Clean up QUIC feature flag usage (https://github.com/nymtech/nym-vpn-client/pull/4805)
- Welcome screen images update (https://github.com/nymtech/nym-vpn-client/pull/4814)

### Fixed
- Fix issue with the Details button for exit server (https://github.com/nymtech/nym-vpn-client/pull/4805)
- Fix issue with language list (https://github.com/nymtech/nym-vpn-client/pull/4846)

## [3.0.0] - 03.03.2026

### Added
- Add subscription checks after login (https://github.com/nymtech/nym-vpn-client/pull/4683)
- Expose account summary for handling Account state (https://github.com/nymtech/nym-vpn-client/pull/4683)
- Add Social linking check for Account Screen (https://github.com/nymtech/nym-vpn-client/pull/4714)

### Changed
- Handle login input as password (https://github.com/nymtech/nym-vpn-client/pull/4708)
- Remove "Logout" button from settings screen (https://github.com/nymtech/nym-vpn-client/pull/4708)

### Fixed
- Fix No subscription error handling on Main screen (https://github.com/nymtech/nym-vpn-client/pull/4685)
- Error handling during login (https://github.com/nymtech/nym-vpn-client/pull/4708)
- Fix Boot receiver (https://github.com/nymtech/nym-vpn-client/pull/4730)

## [2.9.0] - 18.02.2026

### Added
- Add support for account creation and registration in VpnService API (https://github.com/nymtech/nym-vpn-client/pull/4533)
- Add Mixnet tuning UI and logic (https://github.com/nymtech/nym-vpn-client/pull/4555)
- Add Privy account linking (https://github.com/nymtech/nym-vpn-client/pull/4571)
- Add Error state for Tunnel (https://github.com/nymtech/nym-vpn-client/pull/4621)

### Changed
- Refactor VPN service architecture (https://github.com/nymtech/nym-vpn-client/pull/4517)
- Implement dynamic reconnectTunnel for config updates (https://github.com/nymtech/nym-vpn-client/pull/4533)
- Optimize DnsViewModel logic (https://github.com/nymtech/nym-vpn-client/pull/4533)
- Clean up locales (https://github.com/nymtech/nym-vpn-client/pull/4568)
- Move translation download to build (https://github.com/nymtech/nym-vpn-client/pull/4568)
- Update Account Info screen UI and logic (https://github.com/nymtech/nym-vpn-client/pull/4571)
- Update notification status for Tunnel state (https://github.com/nymtech/nym-vpn-client/pull/4621)
- Update UI for Connection state handling (https://github.com/nymtech/nym-vpn-client/pull/4621)

### Fixed
- Fix fdsan crashes (https://github.com/nymtech/nym-vpn-client/pull/4533)
- Fix Always-On VPN behavior on system restart (https://github.com/nymtech/nym-vpn-client/pull/4533)
- Fix auth issue for Passphrase screen (https://github.com/nymtech/nym-vpn-client/pull/4556)
- Fix deeplink handling issue (https://github.com/nymtech/nym-vpn-client/pull/4621)

## [2.8.0]

### Added
- Add deeplinks support for Main Screen (https://github.com/nymtech/nym-vpn-client/pull/4441)
- Add logs templates for non-ui screens and modules (https://github.com/nymtech/nym-vpn-client/pull/4457)
- Add Enable Logs toggle on Logs screen (https://github.com/nymtech/nym-vpn-client/pull/4457)
- Add Enable Debug Verbose toggle on Logs screen (https://github.com/nymtech/nym-vpn-client/pull/4457)
- Add free trial line to Select Plan screen (https://github.com/nymtech/nym-vpn-client/pull/4472)

### Changed
- Add auth check for shortcuts actions (https://github.com/nymtech/nym-vpn-client/pull/4444)
- Updated format for logs export zip (folder, logs grouping) (https://github.com/nymtech/nym-vpn-client/pull/4457)
- Updated action handling for NavBar (https://github.com/nymtech/nym-vpn-client/pull/4457)
- Removed logs noise (https://github.com/nymtech/nym-vpn-client/pull/4457)

### Fixed
- Fix Auto start handling (https://github.com/nymtech/nym-vpn-client/pull/4442)
- Fix system paddings for Select Plan screen (https://github.com/nymtech/nym-vpn-client/pull/4472)

## [2.7.0] - 2026.01.16

### Added
- Locale for high/low copy on Details screen (https://github.com/nymtech/nym-vpn-client/pull/4274)
- Add reconnect on LAN bypass (https://github.com/nymtech/nym-vpn-client/pull/4282)
- Add Onboarding flow (https://github.com/nymtech/nym-vpn-client/pull/4322)
- Add technical opt screen after login/purchase (https://github.com/nymtech/nym-vpn-client/pull/4322)

### Changed
- Replace mnemonic and access code with passphrase (https://github.com/nymtech/nym-vpn-client/pull/4274)
- Replace gateway with server (https://github.com/nymtech/nym-vpn-client/pull/4274)
- Grey-out AmneziaWG and Stealth API toggles on Censorship screen (https://github.com/nymtech/nym-vpn-client/pull/4277)
- Change sections order on Server Details screen (https://github.com/nymtech/nym-vpn-client/pull/4277)
- Disable Custom DNS toggle if DNS list is empty (https://github.com/nymtech/nym-vpn-client/pull/4277)
- Updates for Split tunneling screen: reconnect and save changes logic (https://github.com/nymtech/nym-vpn-client/pull/4282)
- Changes for Custom DNS screen reconnecting logic (https://github.com/nymtech/nym-vpn-client/pull/4282)
- Remove reconnect modals for QUIC on Censorship screen, add snack bar and debounce (https://github.com/nymtech/nym-vpn-client/pull/4282)
- Promote VPN to foreground immediately at service entry (https://github.com/nymtech/nym-vpn-client/pull/4291)
- UI changes for User welcome screen (https://github.com/nymtech/nym-vpn-client/pull/4322)
- Play Store visual updates (https://github.com/nymtech/nym-vpn-client/pull/4363)

### Fixed
- "Add" button on DNS screen now expand to the left for verbose languages (https://github.com/nymtech/nym-vpn-client/pull/4277)
- Censorship screen blank on Chinese phones (https://github.com/nymtech/nym-vpn-client/pull/4277)
- Clear notifications after successful connection (https://github.com/nymtech/nym-vpn-client/pull/4327)
- Clear notifications when another VPN started (https://github.com/nymtech/nym-vpn-client/pull/4327)
- Bypass traffic to local DNS server when LAN bypass is disabled. Align LAN bypass rules with desktop (https://github.com/nymtech/nym-vpn-client/pull/4366)

## [2.6.0] - 2025.12.18

### Added
- Add Exit and Entry points to notification (https://github.com/nymtech/nym-vpn-client/pull/4133)
- Let user view Server details from home screen (https://github.com/nymtech/nym-vpn-client/pull/4163)
- Add Custom DNS settings (https://github.com/nymtech/nym-vpn-client/pull/4189)
- Add restartTunnel with proper VpnService lifecycle handling (https://github.com/nymtech/nym-vpn-client/pull/4237)

### Changed
- Reorder for Censorship screen sections (https://github.com/nymtech/nym-vpn-client/pull/4131)
- More informative logs with steps for tunnel configuration (https://github.com/nymtech/nym-vpn-client/pull/4162)
- Refactor service CompletableDeferred with StateFlow to fix VPN restart race (https://github.com/nymtech/nym-vpn-client/pull/4237)

### Fixed
- Add restricted apps for tunnel configurations (https://github.com/nymtech/nym-vpn-client/pull/4162)
- Fix for connection timer random reset (https://github.com/nymtech/nym-vpn-client/pull/4174)
- Fir for QUIC reconnection logic (https://github.com/nymtech/nym-vpn-client/pull/4237)

## [2.5.0] - 2025-12-03

### Added
- Node details added in quick settings notification (https://github.com/nymtech/nym-vpn-client/pull/4029)
- AmneziaWG section added to censorship screen (https://github.com/nymtech/nym-vpn-client/pull/4033)
- Revoke implementation added for VPN service (https://github.com/nymtech/nym-vpn-client/pull/4041)
- Account screen added (https://github.com/nymtech/nym-vpn-client/pull/4060)
- Android: Bi-mode Split Tunneling (https://github.com/nymtech/nym-vpn-client/pull/4049
- "Help with translation" link added to Languages screen (https://github.com/nymtech/nym-vpn-client/pull/4086)
- Allow user to logout when tunnel is Up (https://github.com/nymtech/nym-vpn-client/pull/4103)

### Changed
- UI changes and updates for Settings screen (https://github.com/nymtech/nym-vpn-client/pull/4060)
- Fixes for Privacy & Censorship screens (https://github.com/nymtech/nym-vpn-client/pull/4060)
- UI update for Navigation bar style (https://github.com/nymtech/nym-vpn-client/pull/4060)
- UI updates for Languages screen, Censorship screen, Create account screen (https://github.com/nymtech/nym-vpn-client/pull/4086)

### Fixed
- Connection error notification cleared after successfully connecting (https://github.com/nymtech/nym-vpn-client/pull/4029)
- Fix connection drops after language change (https://github.com/nymtech/nym-vpn-client/pull/4034)
- Fix QUIC autostart issue (https://github.com/nymtech/nym-vpn-client/pull/4040)
- Fix for Sentry toggle (https://github.com/nymtech/nym-vpn-client/pull/4060)

## [2.4.0] - 2025-11-19

### Added
- Crowdin Translations (https://github.com/nymtech/nym-vpn-client/pull/2777)

### Changed
- IAP enabled

### Fixed
- Split by US state and allow to connect to US state (https://github.com/nymtech/nym-vpn-client/pull/3895)
- Remove VerticalDivider for gateway trailing content (https://github.com/nymtech/nym-vpn-client/pull/3912)
- Fixes for servers display (https://github.com/nymtech/nym-vpn-client/pull/3911)

## [2.3.0] - 2025-11-06

### Added

- Add QUIC status and server description (https://github.com/nymtech/nym-vpn-client/pull/3696)
- Add streaming icon on home and Exit + update tooltip (https://github.com/nymtech/nym-vpn-client/pull/3774)
- Added In App purchases (https://github.com/nymtech/nym-vpn-client/pull/3754)
- Passphrase screen added (https://github.com/nymtech/nym-vpn-client/pull/3754)
- Account creation flow added (https://github.com/nymtech/nym-vpn-client/pull/3754)
- Android QUIC feature support (https://github.com/nymtech/nym-vpn-client/pull/3798)
- Modal dialogs for Logs screen (https://github.com/nymtech/nym-vpn-client/pull/3800)

### Changed

- Android: On Entry/Exit screens, display city instead of server key ID (https://github.com/nymtech/nym-vpn-client/pull/3733)
- In "Gateway details", use relative time in last update. (https://github.com/nymtech/nym-vpn-client/pull/3748)

### Fixed

- Display server up-time. (https://github.com/nymtech/nym-vpn-client/pull/3749)
- UI updates and changes (https://github.com/nymtech/nym-vpn-client/pull/3754)

## [2.1.0] - 2025-09-27

### Added

- Themed icons support (https://github.com/nymtech/nym-vpn-client/pull/3429)
- Random option added for EntryPoint (https://github.com/nymtech/nym-vpn-client/pull/3448)
- Server details screen (https://github.com/nymtech/nym-vpn-client/pull/3472)
- UI for Domain fronting (https://github.com/nymtech/nym-vpn-client/pull/3490)
- UI for QUIC (https://github.com/nymtech/nym-vpn-client/pull/3490)
- Feature flag support (https://github.com/nymtech/nym-vpn-client/pull/3490)

### Changed

- Detailed info status for Connecting state (https://github.com/nymtech/nym-vpn-client/pull/3448)
- Server name now displayed below Country on Main Screen (https://github.com/nymtech/nym-vpn-client/pull/3465)
- App metadata changed for Play Store (https://github.com/nymtech/nym-vpn-client/pull/3537)

### Fixed

- UI state updates after logout (https://github.com/nymtech/nym-vpn-client/pull/3448)
- UI fixes for (https://github.com/nymtech/nym-vpn-client/pull/3490)

## [2.0.0] - 2025-09-10

### Added

- Disengage the kill switch screens and functionality (https://github.com/nymtech/nym-vpn-client/pull/3360)

### Changed

- Updated error messages (https://github.com/nymtech/nym-vpn-client/pull/3354)
- Updated connection data (https://github.com/nymtech/nym-vpn-client/pull/3354)

### Fixed

- Fix the backstack for Welcome screen (https://github.com/nymtech/nym-vpn-client/pull/3366)

## [1.9.1] - 2025-08-29

### Fixed

- Changes and fixes for F-Droid

## [1.9.0] - 2025-08-27

### Added

- Download button for Logs Screen (https://github.com/nymtech/nym-vpn-client/pull/3197)
- Privacy & Data Screen (https://github.com/nymtech/nym-vpn-client/pull/3237)
- Network Monitoring flow (https://github.com/nymtech/nym-vpn-client/pull/3237)
- Welcome screen (https://github.com/nymtech/nym-vpn-client/pull/3256)

### Changed

- Updated UI for Modals (https://github.com/nymtech/nym-vpn-client/pull/3237)
- Changes and updates for SnackBar (https://github.com/nymtech/nym-vpn-client/pull/3237)
- Updates for Data Store (https://github.com/nymtech/nym-vpn-client/pull/3256)

### Fixed

- Fix for hardware crashes for specific devices (https://github.com/nymtech/nym-vpn-client/pull/3282)
- Fix for log reader crash (specific devices) (https://github.com/nymtech/nym-vpn-client/pull/3282)
- Fixes for Main Screen modals (https://github.com/nymtech/nym-vpn-client/pull/3325)

## [1.8.0] - 2025-07-31

### Fixed

- Clear backstack after login (https://github.com/nymtech/nym-vpn-client/pull/3102)
- Minor UI and routing fixes

## [1.7.0] - 2025-07-18

### Added

- Battery optimization prompt to guide users in improving background performance (https://github.com/nymtech/nym-vpn-client/pull/3024)
- Separate tabs for logs to enhance readability and organization (https://github.com/nymtech/nym-vpn-client/pull/3060)

### Fixed

- Crashes and ANRs reported by the Google Play Store (https://github.com/nymtech/nym-vpn-client/pull/3016)

### Changed

- Improved connection stability and reliability (https://github.com/nymtech/nym-vpn-client/pull/3017)
