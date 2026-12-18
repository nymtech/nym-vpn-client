# tray

## Purpose

The `tray` domain provides the desktop system-tray icon and context menu for the Nym VPN Tauri application. The Rust side (`nym-vpn-app/src-tauri/src/tray`) owns a `TrayManager` registered as Tauri managed state, which wraps one of two backends: the native Tauri tray (Windows, macOS, and the Linux fallback) or a Linux ksni `StatusNotifierItem` tray chosen at runtime when a `StatusNotifierWatcher` is present on the session bus. The React side (`nym-vpn-app/src/contexts/tray`) exposes a `TrayProvider` that watches the application store and pushes localised menu labels to the backend through `update_tray_*` Tauri commands. The tray icon itself is driven by the daemon tunnel state via `AppState`, and the menu offers show/hide of the main window and a quit action that disconnects an active tunnel before exiting.

## Requirements

### Requirement: NYM-VPN-REQ-00310 — The tray manager is built at startup and selects a platform backend
The system SHALL construct a `TrayManager` from the Tauri `AppHandle` during application setup and register it as Tauri managed state so that commands and `AppState` can obtain it with `app.state::<TrayManager>()`. On Windows and macOS the manager SHALL wrap only the native Tauri tray backend. On Linux the manager SHALL attempt exactly one immediate ksni spawn seeded from the default label cache and SHALL use the ksni backend if a `StatusNotifierWatcher` accepts the registration, otherwise it SHALL fall back to the native backend and log a warning naming the upgrade deadline.
- **Implementation**: `TrayManager::nym-vpn-app/src-tauri/src/tray/mod.rs`
- **Implementation**: `TrayManager.new::nym-vpn-app/src-tauri/src/tray/mod.rs`

#### Scenario: NYM-VPN-SCE-01058 — Native platform startup
- **WHEN** the application starts on Windows or macOS
- **THEN** a native Tauri tray with id `main`, the default application icon, tooltip `APP_NAME`, and the standard menu is created and `TrayManager::new` returns it wrapped in the manager

#### Scenario: NYM-VPN-SCE-01059 — Linux desktop with a StatusNotifierWatcher
- **WHEN** the application starts on Linux and the session bus already has a `StatusNotifierWatcher`
- **THEN** the ksni backend is used, an info log reports `using ksni (SNI) backend`, and no native tray or upgrade task is created

#### Scenario: NYM-VPN-SCE-01060 — Linux session without a StatusNotifierWatcher
- **WHEN** the application starts on Linux and the one-shot ksni spawn returns no handle (for example under i3)
- **THEN** the native XEmbed backend is built, a warning states that ksni will be used if a watcher appears within 120 seconds, and the upgrade task is started

#### Scenario: NYM-VPN-SCE-01061 — Native backend construction fails
- **WHEN** creating a native menu item or building the tray icon returns an error
- **THEN** `TrayManager::new` returns that error and application setup fails

### Requirement: NYM-VPN-REQ-00311 — Linux upgrades from the native tray to ksni when a watcher appears
On Linux, when the native fallback is in use, the system SHALL run a background thread named `ksni-tray-upgrade` that retries the ksni spawn every 200 milliseconds for up to 120 seconds. On success it SHALL swap the ksni backend in behind the manager mutex, drop the old native tray on the main thread, and re-seed the new tray from the cached label, icon, and entry-visibility state. On timeout it SHALL log a warning and keep the native tray for the rest of the session.
- **Implementation**: `TrayManager::nym-vpn-app/src-tauri/src/tray/mod.rs`

#### Scenario: NYM-VPN-SCE-01062 — Watcher appears within the deadline
- **WHEN** a ksni spawn succeeds on a later probe attempt
- **THEN** the manager's backend becomes ksni, the native tray is dropped on the main thread, and all cached values (show/hide, quit, status, mode, entry, exit, entry visibility, icon) are pushed to the new tray

#### Scenario: NYM-VPN-SCE-01063 — Watcher never appears
- **WHEN** 120 seconds elapse without a successful ksni spawn
- **THEN** a warning reports that the native XEmbed tray is kept for this session and the probe thread exits

#### Scenario: NYM-VPN-SCE-01064 — Labels updated during the probe window
- **WHEN** the frontend updates a menu label while the native backend is still active
- **THEN** the update is applied to the native tray and stored in the cache so the eventual ksni tray is seeded with the latest value

### Requirement: NYM-VPN-REQ-00312 — The tray icon reflects the tunnel state with debouncing
The system SHALL map a `TunnelState` to an `IconKind` as follows: `Connected` to `Connected`; `Connecting` and `Disconnecting` to `Connecting`; `Disconnected` to `Disconnected`; `Error` and `Offline` to `Error`. Both backends SHALL apply an icon change only after a 300 millisecond debounce, cancelling any previously pending icon change, so that rapid state transitions produce a single icon update.
- **Implementation**: `IconKind::nym-vpn-app/src-tauri/src/tray/mod.rs`
- **Implementation**: `TrayManager.update_tray_icon::nym-vpn-app/src-tauri/src/tray/mod.rs`

#### Scenario: NYM-VPN-SCE-01065 — Tunnel becomes connected
- **WHEN** `update_tray_icon` is called with `TunnelState::Connected`
- **THEN** after 300 milliseconds the tray shows `tray_icon_connected.png`

#### Scenario: NYM-VPN-SCE-01066 — Rapid successive transitions
- **WHEN** `update_tray_icon` is called with `Connecting` and then with `Connected` within 300 milliseconds
- **THEN** the pending `Connecting` update is aborted and only the `Connected` icon is applied

#### Scenario: NYM-VPN-SCE-01067 — Offline or error state
- **WHEN** `update_tray_icon` is called with `TunnelState::Offline { .. }` or `TunnelState::Error(_)`
- **THEN** the tray shows `tray_icon_error.png`

### Requirement: NYM-VPN-REQ-00313 — Application state changes drive the tray icon
The system SHALL update the tray icon whenever `AppState::update_tunnel` stores a new tunnel state, and SHALL set the icon to the error variant by passing `TunnelState::Offline { reconnect: false }` when the daemon connection is reported down or the daemon denies authentication.
- **Implementation**: `TrayManager.update_tray_icon::nym-vpn-app/src-tauri/src/tray/mod.rs`

#### Scenario: NYM-VPN-SCE-01068 — Daemon reports a tunnel state change
- **WHEN** `AppState::update_tunnel` is invoked with a new `TunnelState`
- **THEN** `TrayManager::update_tray_icon` is called with that state before the tunnel update event is emitted to the frontend

#### Scenario: NYM-VPN-SCE-01069 — Daemon goes down
- **WHEN** `AppState::vpnd_down` runs
- **THEN** the tray icon is updated with `TunnelState::Offline { reconnect: false }`, producing the error icon

#### Scenario: NYM-VPN-SCE-01070 — Daemon denies authentication
- **WHEN** `AppState::vpnd_auth_denied` runs
- **THEN** the tray icon is updated with `TunnelState::Offline { reconnect: false }`, producing the error icon

### Requirement: NYM-VPN-REQ-00314 — The tray menu has a fixed layout with English default labels
The system SHALL build the tray context menu with items in this order: show/hide, separator, status, mode, exit, entry, separator, quit. The initial labels SHALL be `Show/Hide`, `Status: Initial`, `Mode: Initial`, `Exit: Initial`, `Entry: Initial`, and `Quit (disconnect)`. On the ksni backend the status, mode, exit, and entry items SHALL be disabled (non-activatable) and the tooltip SHALL carry `APP_NAME` as title with the current status label as description.
- **Implementation**: `TrayManager::nym-vpn-app/src-tauri/src/tray/mod.rs`

#### Scenario: NYM-VPN-SCE-01071 — Menu before the frontend has loaded
- **WHEN** the tray is opened before any `update_tray_*` command has been received
- **THEN** the menu shows the English default labels in the fixed order

#### Scenario: NYM-VPN-SCE-01072 — ksni tooltip
- **WHEN** the ksni tray is hovered
- **THEN** the tooltip title is `APP_NAME` and its description is the current status label

#### Scenario: NYM-VPN-SCE-01073 — Informational items on ksni
- **WHEN** a user activates the status, mode, exit, or entry item on the ksni tray
- **THEN** nothing happens because those items are disabled

### Requirement: NYM-VPN-REQ-00315 — Menu labels are updated through Tauri commands
The system SHALL expose the Tauri commands `update_tray_mode`, `update_tray_state`, `update_tray_entry`, `update_tray_exit`, `update_tray_show_hide`, `update_tray_quit`, and `update_tray_entry_visible`, each of which SHALL forward its single argument to the corresponding `TrayManager` method and return `Ok(())`. Each label method SHALL replace the text of the matching menu item; on Linux it SHALL also store the value in the manager's cache. Failures to set native menu text SHALL be ignored rather than propagated.
- **Implementation**: `TrayManager.update_tray_mode::nym-vpn-app/src-tauri/src/tray/mod.rs`
- **Implementation**: `TrayManager.update_tray_state::nym-vpn-app/src-tauri/src/tray/mod.rs`
- **Implementation**: `TrayManager.update_tray_entry::nym-vpn-app/src-tauri/src/tray/mod.rs`
- **Implementation**: `TrayManager.update_tray_exit::nym-vpn-app/src-tauri/src/tray/mod.rs`
- **Implementation**: `TrayManager.update_tray_show_hide::nym-vpn-app/src-tauri/src/tray/mod.rs`
- **Implementation**: `TrayManager.update_tray_quit::nym-vpn-app/src-tauri/src/tray/mod.rs`

#### Scenario: NYM-VPN-SCE-01074 — Frontend sets the state label
- **WHEN** the frontend invokes `update_tray_state` with `State: Connected`
- **THEN** the status menu item text becomes `State: Connected` and the command resolves successfully

#### Scenario: NYM-VPN-SCE-01075 — Native set_text fails
- **WHEN** the underlying menu item rejects the new text
- **THEN** the error is discarded and the command still returns `Ok(())`

#### Scenario: NYM-VPN-SCE-01076 — ksni label update
- **WHEN** a label command is received while the ksni backend is active
- **THEN** the tray model is updated through the ksni handle and the menu is re-published over D-Bus

### Requirement: NYM-VPN-REQ-00316 — Entry item visibility is toggled idempotently
The system SHALL show or hide the entry menu item via `update_tray_entry_visible` and SHALL treat a request that matches the current visibility as a no-op that performs no menu mutation. On the native backend showing SHALL insert the entry item at position 5 and hiding SHALL remove it, logging an error and leaving the recorded visibility unchanged if the menu mutation fails. On the ksni backend the tray model's `entry_visible` flag SHALL be updated so the menu is rebuilt without the entry item when hidden.
- **Implementation**: `TrayManager.update_tray_entry_visible::nym-vpn-app/src-tauri/src/tray/mod.rs`

#### Scenario: NYM-VPN-SCE-01077 — Hiding the entry item
- **WHEN** `update_tray_entry_visible` is called with `false` while the entry item is visible
- **THEN** the entry item is removed from the menu and the recorded visibility becomes `false`

#### Scenario: NYM-VPN-SCE-01078 — Repeated request with the same value
- **WHEN** `update_tray_entry_visible` is called with `true` while the entry item is already visible
- **THEN** no menu insert or remove is performed

#### Scenario: NYM-VPN-SCE-01079 — Native menu mutation fails
- **WHEN** the native menu insert or remove returns an error
- **THEN** an error is logged and the recorded visibility keeps its previous value

### Requirement: NYM-VPN-REQ-00317 — Activating the tray shows, focuses, or toggles the main window
The system SHALL treat a left-click on the tray icon (and, on ksni, a middle-click) and the show/hide menu item as a window toggle request against the main window labelled `MAIN_WINDOW_LABEL`, creating the window if it does not exist. A hidden window SHALL be shown and focused; a visible, non-minimised window SHALL be hidden; a minimised window SHALL be unminimised and focused. Failures of individual window operations SHALL be logged as warnings and not propagated.
- **Implementation**: `show_window::nym-vpn-app/src-tauri/src/tray/mod.rs`

#### Scenario: NYM-VPN-SCE-01080 — Window is hidden
- **WHEN** the tray icon is left-clicked while the main window is not visible
- **THEN** the window is shown and given focus

#### Scenario: NYM-VPN-SCE-01081 — Window is visible and not minimised
- **WHEN** the show/hide menu item is activated while the main window is visible and not minimised
- **THEN** the window is hidden

#### Scenario: NYM-VPN-SCE-01082 — Window is minimised
- **WHEN** the tray icon is left-clicked while the main window is minimised
- **THEN** the window is unminimised and given focus

#### Scenario: NYM-VPN-SCE-01083 — Left-click does not open the menu on the native backend
- **WHEN** the native tray icon is left-clicked
- **THEN** the context menu is not shown; only a right-click opens the menu

### Requirement: NYM-VPN-REQ-00318 — Quitting from the tray disconnects an active tunnel before exiting
The system SHALL handle the quit menu item by spawning a task on the Tauri async runtime that inspects the shared application tunnel state, SHALL call `VpndClient::vpn_disconnect` when the tunnel is `Connected`, `Connecting`, `Offline { reconnect: true }`, or `Error`, and SHALL then log `app exit` and terminate the application with exit code 0. A failure of the disconnect call SHALL not prevent the exit.
- **Implementation**: `quit_app::nym-vpn-app/src-tauri/src/tray/mod.rs`

#### Scenario: NYM-VPN-SCE-01084 — Quit while connected
- **WHEN** the quit item is activated while the tunnel state is `Connected`
- **THEN** `vpn_disconnect` is requested and the application exits with code 0

#### Scenario: NYM-VPN-SCE-01085 — Quit while disconnected
- **WHEN** the quit item is activated while the tunnel state is `Disconnected` or `Disconnecting`
- **THEN** no disconnect request is sent and the application exits with code 0

#### Scenario: NYM-VPN-SCE-01086 — Disconnect request fails
- **WHEN** `vpn_disconnect` returns an error during quit
- **THEN** the error is ignored and the application still exits

### Requirement: NYM-VPN-REQ-00319 — The frontend TrayProvider publishes localised labels from the app store
The system SHALL provide a React `TrayProvider` that reads `vpnMode`, `state`, `entryNode`, `exitNode`, `tunnel`, `connectingState`, and `daemonStatus` from the application store and, using the `tray` translation namespace, invokes the `update_tray_*` commands whenever the relevant inputs or the active language change. On mount it SHALL invoke `update_tray_entry_visible` with `true` and SHALL set the show/hide and quit labels from the `show-hide` and `quit` translation keys. The provider SHALL render its children directly inside the `TrayContext` context element whose value is `null`.
- **Implementation**: `TrayProvider::nym-vpn-app/src/contexts/tray/provider.tsx`
- **Implementation**: `TrayProviderProps::nym-vpn-app/src/contexts/tray/provider.tsx`
- **Implementation**: `TrayContext::nym-vpn-app/src/contexts/tray/context.ts`

#### Scenario: NYM-VPN-SCE-01087 — Mode label for mixnet
- **WHEN** `vpnMode` is `mixnet` with the English locale
- **THEN** `update_tray_mode` is invoked with `Mode: Anonymous(mixnet)`

#### Scenario: NYM-VPN-SCE-01088 — Mode label for WireGuard
- **WHEN** `vpnMode` is `wg` with the English locale
- **THEN** `update_tray_mode` is invoked with `Mode: Fast(WireGuard)`

#### Scenario: NYM-VPN-SCE-01089 — Language changes
- **WHEN** the active i18n language changes
- **THEN** every label effect re-runs and the tray menu is re-published in the new language

#### Scenario: NYM-VPN-SCE-01090 — Provider is mounted
- **WHEN** `TrayProvider` first renders
- **THEN** `update_tray_entry_visible` is invoked with `{ visible: true }` and `update_tray_show_hide` / `update_tray_quit` are invoked with the localised static labels

### Requirement: NYM-VPN-REQ-00320 — The frontend state label reflects connection state and daemon authentication
The system SHALL compose the status label as `<State>: <value>` where the value is derived from the store `state`: `connected`, `disconnected`, `connecting`, `disconnecting`, and `offline` map to their own translations, while `error`, `offline-auto-reconnect`, and `unknown` map to the `error` translation. When `daemonStatus` is `auth-denied` the value SHALL be the `auth-denied` translation regardless of `state`.
- **Implementation**: `TrayProvider::nym-vpn-app/src/contexts/tray/provider.tsx`

#### Scenario: NYM-VPN-SCE-01091 — Connected state
- **WHEN** `state` is `connected` and `daemonStatus` is not `auth-denied`
- **THEN** `update_tray_state` is invoked with `State: Connected`

#### Scenario: NYM-VPN-SCE-01092 — Auto-reconnect state
- **WHEN** `state` is `offline-auto-reconnect`
- **THEN** `update_tray_state` is invoked with `State: Error`

#### Scenario: NYM-VPN-SCE-01093 — Daemon authentication denied
- **WHEN** `daemonStatus` is `auth-denied` while `state` is `connected`
- **THEN** `update_tray_state` is invoked with `State: Unauthenticated`

### Requirement: NYM-VPN-REQ-00321 — The frontend entry and exit labels describe the selected or resolved gateway
The system SHALL compose the entry and exit labels as `Entry: <value>` and `Exit: <value>`. The value SHALL be `<gateway name> (<city>, <country name>)` when a gateway can be resolved, either from an explicitly selected gateway node or from the `entryGwId`/`exitGwId` reported by the active tunnel or connecting state; otherwise it SHALL be the `random` translation for a `random` node, the `safest` translation for an auto node, the country name for a country node, and `<region>, <country name>` for a region node (defaulting the country to `US` when the region has no mapping). When no value can be derived the label SHALL fall back to `-`.
- **Implementation**: `TrayProvider::nym-vpn-app/src/contexts/tray/provider.tsx`

#### Scenario: NYM-VPN-SCE-01094 — Explicit gateway selected
- **WHEN** `entryNode` is a gateway node whose id resolves through the store gateway lookup
- **THEN** `update_tray_entry` is invoked with `Entry: <name> (<city>, <country>)`

#### Scenario: NYM-VPN-SCE-01095 — Auto node while connecting
- **WHEN** `exitNode` is an auto node and the daemon has reported an `exitGwId` that resolves to a gateway
- **THEN** `update_tray_exit` uses the resolved gateway description rather than the `safest` label

#### Scenario: NYM-VPN-SCE-01096 — Random node
- **WHEN** `entryNode` is `random`
- **THEN** `update_tray_entry` is invoked with `Entry: Random` in the English locale

#### Scenario: NYM-VPN-SCE-01097 — Country node
- **WHEN** `exitNode` is a country node with code `DE`
- **THEN** `update_tray_exit` is invoked with `Exit: <localised name for DE>`

#### Scenario: NYM-VPN-SCE-01098 — Nothing resolvable
- **WHEN** the selected node yields no display value and no gateway resolves
- **THEN** the label ends with `-`
