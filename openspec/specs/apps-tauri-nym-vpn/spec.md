# nym-vpn-app

## Purpose

`nym-vpn-app` is the NymVPN desktop client: a Tauri 2 shell (`nym-vpn-app/src-tauri`) hosting a React/TypeScript webview UI (`nym-vpn-app/src`). The UI is a thin front end over the `nym-vpnd` daemon, which it reaches through Tauri IPC commands and events. This domain covers the frontend bootstrap (`main.tsx`, `App.tsx`), the static route table (`router.tsx`), the shared constants and helpers that the screens import (`constants.ts`, `util.ts`), the Tauri bundle/updater configuration, the daemon version compatibility contract (`vpnd_compat.toml`, `build.rs`), the Windows NSIS installer template, and the Playwright page objects under `e2e/pages` that fix the accessible names and test ids the screens must expose.

## Requirements

### Requirement: NYM-VPN-REQ-00165 — The UI bootstraps from host-injected configuration and mocks IPC in browser dev mode
The frontend entry point `nym-vpn-app/src/main.tsx` SHALL read its launch configuration from `window._APP` (`devMode`, `startupError`, `defaultVpnMode`, `defaultBridgeMode`), which the Tauri host injects before `index.html` loads `src/dev.ts` and then `src/main.tsx`. When Vite runs with `MODE === 'dev-browser'`, `src/dev.ts` SHALL populate `window._APP` with development defaults (`defaultVpnMode: 'wg'`, `defaultBridgeMode: 'off'`, `devMode: true`, `noSplash: true`, `startupError: null`) plus a fake Linux `__TAURI_OS_PLUGIN_INTERNALS__`, and `main.tsx` SHALL install `mockTauriIPC()` so the UI runs without a Tauri host. In production builds the entry point SHALL disable the right-click context menu. Logging (`init()` from `./log`) SHALL only be initialised when running inside Tauri.

#### Scenario: NYM-VPN-SCE-00567 — Running under Vite in dev-browser mode
- **WHEN** the UI is served with `import.meta.env.MODE === 'dev-browser'`
- **THEN** `window._APP` is set to the development defaults from `src/dev.ts`, `mockTauriIPC()` is called, and the console reports that Tauri window and IPCs are mocked

#### Scenario: NYM-VPN-SCE-00568 — Production build in the Tauri webview
- **WHEN** the bundled UI loads inside the Tauri window with `import.meta.env.DEV` false
- **THEN** `document.oncontextmenu` prevents the default context menu and `init()` initialises logging because `isTauri()` is true

#### Scenario: NYM-VPN-SCE-00569 — Dev mode flag is set by the host
- **WHEN** `window._APP.devMode` is `true`
- **THEN** the entry point logs `dev mode enabled` and continues normal startup

### Requirement: NYM-VPN-REQ-00166 — Startup failures render a dedicated error screen instead of a blank window
The entry point SHALL keep a single React root for `#root` (creating a second root on the same container would detach the first). When `window._APP.startupError` is set, only the webview window whose label is `error` SHALL render `StartupError` with the error and the window's current theme; any other window SHALL return without rendering. If any awaited step before the first `App` render rejects, the entry point SHALL log `failed to start the UI: <describeError(e)>`, ask the current webview window to `show()` (the main window is otherwise only shown once `App` mounts), and render `FatalError` on the shared root. `App` itself SHALL be wrapped in `ErrorBoundary`.

#### Scenario: NYM-VPN-SCE-00570 — Host reports an unrecoverable startup error in the error window
- **WHEN** `window._APP.startupError` is non-null and `getCurrentWebviewWindow().label === 'error'`
- **THEN** the root renders `<StartupError error={startupError} theme={await window.theme()} />` and no daemon IPC is issued

#### Scenario: NYM-VPN-SCE-00571 — Host reports a startup error in the main window
- **WHEN** `window._APP.startupError` is non-null and the current window label is not `error`
- **THEN** the entry point logs `startup error` and returns without rendering anything

#### Scenario: NYM-VPN-SCE-00572 — A pre-render IPC call rejects
- **WHEN** `invoke('get_vpn_config')` or `invoke('daemon_status')` throws before `App` is rendered
- **THEN** the error is logged with `describeError`, the webview window is shown, and `FatalError` is rendered on the same root that `App` would have used

### Requirement: NYM-VPN-REQ-00167 — Initial application state is derived from the daemon config with fixed fallbacks
Before rendering `App`, the entry point SHALL call `invoke('get_vpn_config')` and `invoke('daemon_status')` and build an `InitState` where every field falls back to a documented default when the daemon config omits it: `vpnd` defaults to `'down'`; `vpnMode` to `window._APP.defaultVpnMode`; `entryNode` and `exitNode` to `DefaultNode` (the `SafestNode` selector); `bridgeMode` to `config.bridgeMode` else `window._APP.defaultBridgeMode`; `noIpv6`, `allowLan`, `enableAdBlocking`, `customDnsEnabled` default to `false`; `enableConflictDetection` to `true`; `transportPreference` to `null`; `customDns` to `[]`; `mixnetTrafficConfig` to `{ poissonParameterForLoopCoverStream: null, averagePacketDelay: null, messageSendingAverageDelay: null, disablePoissonRate: false, disableBackgroundCoverTraffic: false, minMixnodePerformance: null, minGatewayMixnetPerformance: null }` when `config?.mixnetTraffic` is absent; `mixnetTrafficDefaults` to its zeroed `MixnetTrafficDefaults` fallback when `config?.mixnetTrafficDefaults` is absent; `splitTunnel` to `{ enabled: false, apps: [] }`; `geoExclusion` to `{ enabled: false, listenPort: 1081, excludedCountries: ['CN'] }`; `gatewaySelectionAlgorithmConfig` to `{ enableGeoLocation: true }`; `frontingMode` to `'onRetry'`; `gatewayIndependenceNotifications` to `true`; and `technicalOptinSeen` from the `technical-optin-seen` key in the kv store, defaulting to `false`. `uiTheme` SHALL be taken from `useAppStore.getState().uiTheme`.
- **Implementation**: `DefaultNode::nym-vpn-app/src/constants.ts`

#### Scenario: NYM-VPN-SCE-00573 — Daemon is not running at startup
- **WHEN** `invoke('daemon_status')` resolves to `undefined`
- **THEN** `initState.vpnd` is `'down'` and the rest of the state is built from whatever `get_vpn_config` returned

#### Scenario: NYM-VPN-SCE-00574 — Daemon config carries bridge mode and custom DNS
- **WHEN** `get_vpn_config` resolves with `bridgeMode: 'on'`, `enableCustomDns: true` and `customDns: ['1.1.1.1']`
- **THEN** `initState.bridgeMode` is `'on'`, `initState.customDnsEnabled` is `true` and `initState.customDns` is `['1.1.1.1']`

#### Scenario: NYM-VPN-SCE-00575 — Daemon config is entirely absent
- **WHEN** `get_vpn_config` resolves to `undefined`
- **THEN** `entryNode` and `exitNode` are `DefaultNode`, `geoExclusion.listenPort` is `1081`, `geoExclusion.excludedCountries` is `['CN']`, `frontingMode` is `'onRetry'` and `gatewayIndependenceNotifications` is `true`

### Requirement: NYM-VPN-REQ-00168 — The UI theme is resolved from the stored preference, then the OS
The entry point SHALL seed `useAppStore.uiTheme` from `window.matchMedia('(prefers-color-scheme: dark)')` synchronously before any async work so an early error screen renders in the right theme, then SHALL refine it with `getTheme()`. `getTheme()` SHALL read the `ui-theme` key from the kv store and return `'light'` or `'dark'` when the stored `ThemeMode` is explicitly one of those; otherwise (mode `system` or unset) it SHALL return the Tauri webview window's `theme()`, mapping anything other than `'dark'` to `'light'`. A failure inside `getTheme()` SHALL be logged and SHALL NOT abort startup. `DefaultThemeMode` SHALL be `'system'`, and `ColorMainBgLight`/`ColorMainBgDark` SHALL supply the hex colors `useSystemTheme.ts` passes to the `set_background_color` Tauri command when the user changes theme; these are independent, hand-maintained values and are not currently kept in sync with the `--nv-surface-bg` tokens in `src/styles.css`.dark` class through the Tailwind `dark` custom variant.
- **Implementation**: `getTheme::nym-vpn-app/src/util.ts`
- **Implementation**: `DefaultThemeMode::nym-vpn-app/src/constants.ts`
- **Implementation**: `ColorMainBgLight::nym-vpn-app/src/constants.ts`
- **Implementation**: `ColorMainBgDark::nym-vpn-app/src/constants.ts`

#### Scenario: NYM-VPN-SCE-00576 — User has chosen an explicit theme
- **WHEN** the kv store holds `ui-theme = 'dark'`
- **THEN** `getTheme()` resolves to `'dark'` without consulting the webview window theme

#### Scenario: NYM-VPN-SCE-00577 — User follows the system theme
- **WHEN** the kv store holds `ui-theme = 'system'` or no value and the webview window reports `theme() === 'light'`
- **THEN** `getTheme()` resolves to `'light'`

#### Scenario: NYM-VPN-SCE-00578 — Theme lookup fails during startup
- **WHEN** `getTheme()` rejects
- **THEN** the entry point logs `failed to resolve the UI theme: ...` and continues with the `prefers-color-scheme` seed already in the store

### Requirement: NYM-VPN-REQ-00169 — Mounting the app shows the main window once and applies the UI language
`App` SHALL invoke the Tauri command `show_main_window` exactly once per page lifetime, guarded by a module-level `initialized` flag so React re-mounts do not repeat it, and SHALL log rather than throw if the command fails. On mount `App` SHALL read the `ui-language` kv key: when present it SHALL apply it as an `LngTag` via `useLang().set(stored, false)`, otherwise it SHALL apply `detectSystemLocale()`; a failure SHALL be logged as `failed to set the UI language: ...`. `App` SHALL set `dayjs.locale` to the active i18n language and SHALL compose the providers in the order `Toast.Provider(timeout 5000)` > `MainStateProvider(init)` > `TrayProvider` > `ThemeSetter` > `DialogProvider` > `GwIndependenceWarningProvider` > `TopBarProvider` > `AutologinProvider` > `RouterProvider`.

#### Scenario: NYM-VPN-SCE-00579 — App mounts for the first time
- **WHEN** `App` renders with the prepared `InitState`
- **THEN** `show_main_window` is invoked once and the log reads `show main window`

#### Scenario: NYM-VPN-SCE-00580 — A stored UI language exists
- **WHEN** the kv store holds `ui-language = 'fr'`
- **THEN** `set('fr', false)` is called and `detectSystemLocale()` is not consulted

#### Scenario: NYM-VPN-SCE-00581 — No stored UI language
- **WHEN** the kv store has no `ui-language` value
- **THEN** the language is taken from `detectSystemLocale()` and applied with `set(lng, false)`

### Requirement: NYM-VPN-REQ-00170 — Navigation uses a statically defined route table with layered error boundaries
`nym-vpn-app/src/router.tsx` SHALL export a `routes` constant mapping route names to paths (for example `root: '/home'`, `settings: '/settings'`, `dns: '/settings/dns'`, `nodeLocation: '/node-location'`, `nodeDetails: '/node-details'`, `welcome: '/welcome'`, `technicalOptin: '/technical-optin'`, `hideout: '/hideout'`, `onboarding: '/hideout/onboarding'`) and SHALL create the `createBrowserRouter` instance outside the React tree. The index path `/` SHALL render `StartupGate`. All main screens SHALL be children of `MainLayout` with `LayoutError` as the layout-level `errorElement` and a nested `Error` boundary one level down so a screen error keeps the layout and remains recoverable by navigation. The `/hideout` subtree SHALL render `MainLayout` with `noTopBar`, `noNotifications` and `noDaemonDot`. Screens SHALL navigate via `routes.<name>` rather than literal paths.
- **Implementation**: `routes::nym-vpn-app/src/router.tsx`

#### Scenario: NYM-VPN-SCE-00582 — Application starts at the root path
- **WHEN** the router resolves `/`
- **THEN** `StartupGate` is rendered as the index route, outside `MainLayout`

#### Scenario: NYM-VPN-SCE-00583 — A settings sub-screen throws during render
- **WHEN** a component under `/settings/...` throws
- **THEN** the nested `Error` element renders inside the still-mounted `MainLayout`, not `LayoutError`

#### Scenario: NYM-VPN-SCE-00584 — Onboarding is shown in the hideout layout
- **WHEN** the router resolves `/hideout/onboarding`
- **THEN** `Onboarding` renders inside a `MainLayout` with the top bar, notifications and daemon status dot disabled

#### Scenario: NYM-VPN-SCE-00585 — Legal licence lists share one component
- **WHEN** the router resolves `/settings/legal/licenses-rust` or `/settings/legal/licenses-js`
- **THEN** `LicenseList` renders with `language="rust"` or `language="js"` respectively

### Requirement: NYM-VPN-REQ-00171 — Shared constants pin the cross-layer contracts with the Tauri host and stylesheet
`nym-vpn-app/src/constants.ts` SHALL export the Tauri event names the frontend subscribes to, which MUST match the names declared in `src-tauri/src/events.rs`: `TunnelStateEvent = 'tunnel-state'`, `AccountStateEvent = 'account-state'`, `DaemonEvent = 'vpnd-status'`, `MixnetEvent = 'mixnet-event'`, `VpnConfigEvent = 'vpn-config'`, `UpdatePendingEvent = 'update-pending'`, `DiagnosticsSuggestedEvent = 'diagnostics-suggested'`, `ConflictDetectedEvent = 'conflict-detected'`. It SHALL export `AppName = 'NymVPN'`, `DefaultRootFontSize = 14` (which MUST match the `text-[14px]` class on `<html>` in `index.html`), `GatewaysCacheDuration = 120` seconds, the ordered `PROFILES` list `['safest', 'mostPrivate', 'fastest', 'random']`, `countriesWithRegions = ['US', 'CA', 'AU', 'MX', 'BR', 'IN', 'CN']`, and the external support/legal URLs (`DownloadAppUrl`, `ContactSupportUrl`, `ToSUrl`, `PrivacyPolicyUrl`, `TranslationHelpUrl`, and others) used by the settings, node and dialog screens.
- **Implementation**: `TunnelStateEvent::nym-vpn-app/src/constants.ts`
- **Implementation**: `AccountStateEvent::nym-vpn-app/src/constants.ts`
- **Implementation**: `DaemonEvent::nym-vpn-app/src/constants.ts`
- **Implementation**: `ConflictDetectedEvent::nym-vpn-app/src/constants.ts`
- **Implementation**: `DefaultRootFontSize::nym-vpn-app/src/constants.ts`
- **Implementation**: `DownloadAppUrl::nym-vpn-app/src/constants.ts`
- **Implementation**: `ContactSupportUrl::nym-vpn-app/src/constants.ts`

#### Scenario: NYM-VPN-SCE-00586 — Frontend subscribes to daemon status changes
- **WHEN** `src/state/useTauriEvents.ts` listens for the daemon status event
- **THEN** it uses the string `'vpnd-status'` exported as `DaemonEvent`, matching the name emitted by `src-tauri/src/events.rs`

#### Scenario: NYM-VPN-SCE-00587 — Root font size is restored from user preference
- **WHEN** `UiScaler` or `createMainSlice` resets the root font size
- **THEN** it uses `DefaultRootFontSize` (14 px), the same value hard-coded on `<html>` in `index.html`

#### Scenario: NYM-VPN-SCE-00588 — Profiles menu renders the profile list
- **WHEN** `ProfilesMenu` or the `Profiles` settings screen iterates `PROFILES`
- **THEN** the profiles appear in the order safest, mostPrivate, fastest, random

### Requirement: NYM-VPN-REQ-00172 — Small formatting helpers behave deterministically
`nym-vpn-app/src/util.ts` SHALL provide `sleep(ms)` returning a promise resolved after `ms` milliseconds; `capFirst(s)` upper-casing only the first character; `formatGb(gb)` returning `Number(gb).toLocaleString()` followed by ` GB` for a `number` or `bigint`; and `setToString(obj)` returning the object's values joined by single spaces with a leading space.
- **Implementation**: `sleep::nym-vpn-app/src/util.ts`
- **Implementation**: `capFirst::nym-vpn-app/src/util.ts`
- **Implementation**: `formatGb::nym-vpn-app/src/util.ts`
- **Implementation**: `setToString::nym-vpn-app/src/util.ts`

#### Scenario: NYM-VPN-SCE-00589 — Formatting a bigint quota
- **WHEN** `formatGb(500n)` is called in an `en` locale
- **THEN** it returns `'500 GB'`

#### Scenario: NYM-VPN-SCE-00590 — Concatenating class-name sets
- **WHEN** `setToString({ a: 'foo', b: 'bar' })` is called
- **THEN** it returns `' foo bar'`

#### Scenario: NYM-VPN-SCE-00591 — Capitalising a label
- **WHEN** `capFirst('mixnet')` is called
- **THEN** it returns `'Mixnet'`

### Requirement: NYM-VPN-REQ-00173 — The client declares which daemon versions it supports
The supported `nym-vpnd` semver requirement SHALL live in `nym-vpn-app/vpnd_compat.toml` under the `version` key (currently `>=2026.18.0-beta.1`). `nym-vpn-app/src-tauri/build.rs` SHALL read and parse that file at build time and expose the requirement to the Rust host as the `VPND_COMPAT_REQ` compile-time environment variable, SHALL emit `cargo::warning` lines rather than failing the build when the file is missing, unparsable or lacks `version`, and SHALL declare `rerun-if-changed` on the file. The Debian package in `tauri.conf.json` SHALL depend on `nym-vpnd (>= 2026.18.0~beta.1)`, the same lower bound.

#### Scenario: NYM-VPN-SCE-00592 — Compatibility file is present and valid
- **WHEN** `vpnd_compat.toml` contains `version = ">=2026.18.0-beta.1"` and the Tauri crate is built
- **THEN** `VPND_COMPAT_REQ` is set to `>=2026.18.0-beta.1` for the compiled host

#### Scenario: NYM-VPN-SCE-00593 — Compatibility file is missing
- **WHEN** `../vpnd_compat.toml` cannot be read during the build
- **THEN** a `cargo::warning` is printed, `VPND_COMPAT_REQ` is not set, and the build continues into `build_info_build` and `tauri_build`

#### Scenario: NYM-VPN-SCE-00594 — Debian package installation
- **WHEN** the `.deb` produced from `tauri.conf.json` is installed
- **THEN** apt requires `nym-vpnd` at version `2026.18.0~beta.1` or newer

### Requirement: NYM-VPN-REQ-00174 — Tauri bundle, security and updater configuration
`nym-vpn-app/src-tauri/tauri.conf.json` SHALL set `productName` to `NymVPN` and `identifier` to `net.nymtech.vpn`, SHALL run `npm run dev` against `http://localhost:1420` for development and `npm run build` into `../dist` for production, and SHALL disable `withGlobalTauri`. The CSP SHALL be `default-src 'self' ipc: http://ipc.localhost; img-src 'self' asset: http://asset.localhost`, with the asset protocol enabled only for `$APPCACHE/**`, `$HOME/.local/share/icons/**/*`, `$HOME/.icons/**/*`, `$HOME/.local/share/flatpak/**/*`, `/var/lib/flatpak/exports/share/icons/**/*`, `/usr/share/icons/**/*`, `/usr/share/pixmaps/**/*`, `/tmp/**/*` and `/snap/**/*`. The updater plugin SHALL verify releases against the embedded minisign public key and fetch `.pkg/tauri-updater/stable.json` from the `develop` branch; `tauri.conf.dev.json` SHALL override the endpoint to `dev.json`; `updater.conf.json` SHALL enable `createUpdaterArtifacts`; Windows updates SHALL use `installMode: passive`. The desktop deep-link scheme SHALL be `nymvpn`. On Windows `tauri.windows.conf.json` SHALL name the main binary `NymVPN`, and NSIS SHALL use `bundle/windows/installer.nsi` with `perMachine` install mode and `scripts/sign.sh` as the sign command.

#### Scenario: NYM-VPN-SCE-00595 — Stable build checks for updates
- **WHEN** the app built with the base `tauri.conf.json` queries the updater
- **THEN** it requests `https://raw.githubusercontent.com/nymtech/nym-vpn-client/refs/heads/develop/.pkg/tauri-updater/stable.json` and validates the signature with the configured `pubkey`

#### Scenario: NYM-VPN-SCE-00596 — Dev build checks for updates
- **WHEN** the app is built with `tauri.conf.dev.json` merged over the base config
- **THEN** the updater endpoint is the `dev.json` manifest on the same branch

#### Scenario: NYM-VPN-SCE-00597 — Webview requests a remote image
- **WHEN** the UI attempts to load an image from an origin other than `'self'`, `asset:` or `http://asset.localhost`
- **THEN** the CSP blocks the request

#### Scenario: NYM-VPN-SCE-00598 — A `nymvpn://` link is opened on the desktop
- **WHEN** the operating system dispatches a URL with the `nymvpn` scheme
- **THEN** the deep-link plugin delivers it to the running NymVPN instance

### Requirement: NYM-VPN-REQ-00175 — The Windows installer provisions the daemon service and drivers
The NSIS template `nym-vpn-app/src-tauri/bundle/windows/installer.nsi` SHALL install `nym-vpnd.exe`, `nym-socks5-proxy.exe`, `libwg.dll`, `wintun.dll`, `winfw.dll` and the `nymvpn-split-tunnel.{sys,inf,cat}` driver files alongside the main binary. It SHALL run `nym-vpnd.exe install-service` and, on a non-zero exit, offer retry/cancel, then clean up copied files and abort; it SHALL then run `nym-vpnd.exe start-service` and on failure only notify the user and continue. Uninstall SHALL determine the daemon version via `nym-vpnd.exe -V`, use `--uninstall` for daemons older than 1.14 and `uninstall-service` otherwise, and MUST NOT abort when service removal fails. The uninstaller SHALL show a "Delete app data" checkbox; when checked and not in update mode it SHALL remove the per-user app data directories and `%ProgramData%\nym-vpnd`. It SHALL ensure WebView2 and the VC++ redistributable are present before installing.

#### Scenario: NYM-VPN-SCE-00599 — Service installation fails
- **WHEN** `nym-vpnd.exe install-service` exits non-zero and the user chooses Cancel
- **THEN** the installer deletes the files it copied (`Cleanup`) and aborts the installation

#### Scenario: NYM-VPN-SCE-00600 — Service starts but the daemon fails to launch
- **WHEN** `nym-vpnd.exe start-service` exits non-zero
- **THEN** a warning message box is shown and installation continues to completion

#### Scenario: NYM-VPN-SCE-00601 — Uninstalling with a legacy daemon
- **WHEN** `nym-vpnd.exe -V` reports major version 1 and minor version below 14
- **THEN** the uninstaller runs `nym-vpnd.exe --uninstall` instead of `uninstall-service`

#### Scenario: NYM-VPN-SCE-00602 — User opts to delete app data
- **WHEN** the "Delete app data" checkbox is checked during a non-update uninstall
- **THEN** `%APPDATA%`/`%LOCALAPPDATA%` app directories and `%ProgramData%\nym-vpnd` are removed recursively

### Requirement: NYM-VPN-REQ-00176 — Screens expose the accessible names and test ids relied on by the e2e page objects
The UI SHALL keep stable the selectors encoded in `nym-vpn-app/e2e/pages`. The home screen SHALL expose mode buttons named `dVPN` (the `wg`/Fast mode) and `Mixnet` carrying `aria-pressed`, labels `Entry server`/`Exit server` each followed by a `role="button"` server row, a connect control named `Tap to connect` (with `Tap to cancel`/`Tap to disconnect` variants), and test ids `connection-status-text` and `connection-timer`. The node location screen at `/node-location` SHALL expose `Entry`/`Exit` tabs, a `Search location` textbox filtered incrementally on key presses, per-country test ids `country-name-<CC>`, `country-flag-<CC>`, `country-info-<CC>`, the view toggle test ids `node-list-view-{favorites,recents,all}`, and recents states `recents-list`, `recents-empty`, `recents-no-results`, `recents-error` with `gateway-row` items. The settings screens SHALL expose `client-version-value`, `daemon-version-value`, `network-name-value`, a `Quit NymVPN` button, theme radios `Automatic`/`Light theme`/`Dark theme`, a `theme-setter` wrapper carrying `data-test-theme`, and custom-DNS controls (`Use custom DNS servers`, `IPv4 or IPv6 address`, `Add`, `Save changes`, error text `Invalid DNS address format`). The server details screen at `/node-details` SHALL expose a `Select server` button and the `link-why-is-there-missing-or-incorrect-info` test id.
- **Implementation**: `MainPage::nym-vpn-app/e2e/pages/MainPage.ts`
- **Implementation**: `NodeListPage::nym-vpn-app/e2e/pages/NodeList.ts`
- **Implementation**: `SettingsPage::nym-vpn-app/e2e/pages/SettingsPage.ts`
- **Implementation**: `NodeInfoPage::nym-vpn-app/e2e/pages/NodeInfo.ts`

#### Scenario: NYM-VPN-SCE-00603 — Determining the selected VPN mode
- **WHEN** `MainPage.selectedMode()` inspects the `dVPN` and `Mixnet` buttons
- **THEN** it returns `'Fast'` if `dVPN` has `aria-pressed="true"`, `'Mixnet'` if the `Mixnet` button does, and `null` otherwise

#### Scenario: NYM-VPN-SCE-00604 — Picking a country in the node list
- **WHEN** `NodeListPage.pickCountry('DE')` is called
- **THEN** it clicks the element with test id `country-info-DE`

#### Scenario: NYM-VPN-SCE-00605 — Reading recent server names
- **WHEN** `NodeListPage.recentNames()` is called after `showRecents()`
- **THEN** it returns the first paragraph text of each `gateway-row` inside `recents-list`, in render order

#### Scenario: NYM-VPN-SCE-00606 — Opening a settings row by label
- **WHEN** `SettingsPage.openRow('Display mode')` is called
- **THEN** the first button whose accessible name matches `/Display mode/` is clicked
