# src-tauri

## Purpose

The `src-tauri` domain is the Rust backend of the NymVPN desktop application (`nym-vpn-app`), built on Tauri. It owns process startup and command-line handling, the embedded `sled` key/value settings database, creation and lifecycle of the main and startup-error webview windows, the event channel from the backend to the frontend, the `BackendError` contract shared with the UI, optional Sentry monitoring, runtime-toggleable file logging, host OS detection, synchronisation of daemon-side settings with app settings, the bridging types for favourites and countries, and platform-specific helpers (Linux binary-replacement watcher, Windows updater and executable icon extraction). It consumes the `nym-favorites` crate for favourite storage and the `vpnd` client module for daemon RPC.

## Requirements

### Requirement: NYM-VPN-REQ-00297 — Command-line arguments control startup and expose a database debugging CLI
The system SHALL parse the process arguments into a `Cli` structure before starting the Tauri runtime, SHALL short-circuit startup for `--clean-local-files` (remove app local files and exit), `--build-info` (print build information and exit), and the `db` subcommand (run the requested database operation and exit), SHALL accept the deprecated `-l`/`--log-file` flag as a hidden no-op for backward compatibility with old Windows shortcuts, and on Windows release builds SHALL attach a console to the parent process when a console-oriented flag (`-h`, `--help`, `-V`, `--version`, `-b`, `--build-info`, `help`, `db`) is present.
- **Implementation**: `Cli::nym-vpn-app/src-tauri/src/cli.rs`
- **Implementation**: `Commands::nym-vpn-app/src-tauri/src/cli.rs`
- **Implementation**: `DbCommands::nym-vpn-app/src-tauri/src/cli.rs`
- **Implementation**: `LogLevel::nym-vpn-app/src-tauri/src/cli.rs`
- **Implementation**: `db_command::nym-vpn-app/src-tauri/src/cli.rs`
- **Implementation**: `print_build_info::nym-vpn-app/src-tauri/src/cli.rs`
- **Implementation**: `attach_console::nym-vpn-app/src-tauri/src/cli.rs`

#### Scenario: NYM-VPN-SCE-01013 — Build information is requested
- **WHEN** the app is launched with `--build-info`
- **THEN** it prints name, version, Tauri version, target triple, profile, build date, rustc version and channel (plus commit sha and date when available) to stdout and exits without creating any window

#### Scenario: NYM-VPN-SCE-01014 — A database key is read from the CLI
- **WHEN** the app is launched with `db get <key>`
- **THEN** the embedded database is opened, the JSON value is printed if present, otherwise `key is not set` is printed, and the process exits

#### Scenario: NYM-VPN-SCE-01015 — A database key is set with invalid JSON
- **WHEN** the app is launched with `db set <key> <value>` and `<value>` is not valid JSON
- **THEN** the command fails with an `invalid value` error and no key is written

#### Scenario: NYM-VPN-SCE-01016 — Legacy log-file flag is passed
- **WHEN** the app is launched with `-l` or `--log-file`
- **THEN** argument parsing succeeds and the flag has no effect

### Requirement: NYM-VPN-REQ-00298 — The embedded settings database is opened under the app data directory with lock detection
The system SHALL open a `sled` database at `<APP_DATA_DIR>/db`, creating the directory if needed, SHALL map a `sled` I/O error whose message starts with `could not acquire lock` to `DbError::Locked` so a second running instance is distinguishable from other failures, SHALL log whether an existing database was recovered or a new one created, and after opening SHALL insert the default value `true` for the `network-stats-enabled` key only when that key is not yet set.
- **Implementation**: `Db::nym-vpn-app/src-tauri/src/db.rs`
- **Implementation**: `Db.new::nym-vpn-app/src-tauri/src/db.rs`
- **Implementation**: `Db.set_defaults::nym-vpn-app/src-tauri/src/db.rs`
- **Implementation**: `DbError::nym-vpn-app/src-tauri/src/db.rs`
- **Implementation**: `Key::nym-vpn-app/src-tauri/src/db.rs`

#### Scenario: NYM-VPN-SCE-01017 — Database is already locked by another instance
- **WHEN** `sled::open` fails with an I/O error whose message starts with `could not acquire lock`
- **THEN** `Db::new` returns `DbError::Locked` carrying the error text

#### Scenario: NYM-VPN-SCE-01018 — App data directory is unavailable
- **WHEN** the app data directory cannot be resolved
- **THEN** `Db::new` returns `DbError::Other` with the message `failed to get app data dir`

#### Scenario: NYM-VPN-SCE-01019 — Defaults are applied on first run
- **WHEN** `set_defaults` runs and `network-stats-enabled` is absent
- **THEN** the key is inserted with the value `true`; when it is already present its value is left unchanged

### Requirement: NYM-VPN-REQ-00299 — Database values are stored as JSON and undecodable entries are self-healing
The system SHALL serialise every inserted value to JSON bytes and return the previous JSON value if any, SHALL deserialise values on read either as a raw `serde_json::Value` or as a typed value, SHALL remove a key and return `None` when its stored bytes fail to deserialise (logging a warning), SHALL redact logged values for the `custom-split-tunnel-apps` key and omit values for keys prefixed `cache-`, and SHALL expose an asynchronous `flush` that fsyncs dirty buffers.
- **Implementation**: `Db.get::nym-vpn-app/src-tauri/src/db.rs`
- **Implementation**: `Db.get_typed::nym-vpn-app/src-tauri/src/db.rs`
- **Implementation**: `Db.get_raw::nym-vpn-app/src-tauri/src/db.rs`
- **Implementation**: `Db.insert::nym-vpn-app/src-tauri/src/db.rs`
- **Implementation**: `Db.remove::nym-vpn-app/src-tauri/src/db.rs`
- **Implementation**: `Db.remove_raw::nym-vpn-app/src-tauri/src/db.rs`
- **Implementation**: `Db.flush::nym-vpn-app/src-tauri/src/db.rs`

#### Scenario: NYM-VPN-SCE-01020 — Typed read of a corrupt value
- **WHEN** `get_typed::<T>` is called for a key whose bytes do not deserialise into `T`
- **THEN** a warning is logged, the key is removed from the database, and `Ok(None)` is returned

#### Scenario: NYM-VPN-SCE-01021 — Insert returns the previous value
- **WHEN** `insert` is called for a key that already holds a JSON value
- **THEN** the new value is written and the previous value is returned as `Some(JsonValue)`

#### Scenario: NYM-VPN-SCE-01022 — Value cannot be serialised
- **WHEN** `insert` is called with a value that fails JSON serialisation
- **THEN** `DbError::Serialize` is returned and nothing is written

#### Scenario: NYM-VPN-SCE-01023 — Sensitive key is logged
- **WHEN** a value is set or read for the `custom-split-tunnel-apps` key
- **THEN** the debug log shows `<redacted_paths>` instead of the value

### Requirement: NYM-VPN-REQ-00300 — A dedicated error window replaces the main window when the database cannot be opened
The system SHALL, when `Db::new` fails during Tauri setup, hide the main window if present and create an `error`-labelled webview window titled `NymVPN - Error` loading `index.html`, SHALL inject a `window._APP` initialisation object whose `startupError` carries a key derived from the `DbError` (`db-locked` for `Locked`, `db-open` for `Db`, `internal` otherwise) and the error text as detail, SHALL exit the process with code 0 when that window is closed, and SHALL exclude the error window from window-state persistence.
- **Implementation**: `StartupError::nym-vpn-app/src-tauri/src/startup_error.rs`
- **Implementation**: `StartupError.new::nym-vpn-app/src-tauri/src/startup_error.rs`
- **Implementation**: `ErrorKey::nym-vpn-app/src-tauri/src/startup_error.rs`
- **Implementation**: `create_window::nym-vpn-app/src-tauri/src/startup_error.rs`

#### Scenario: NYM-VPN-SCE-01024 — Database is locked by another instance at startup
- **WHEN** `Db::new` returns `DbError::Locked`
- **THEN** the error window is created with `startupError.key` equal to `db-locked` and setup returns without creating the main window or daemon watcher

#### Scenario: NYM-VPN-SCE-01025 — User closes the error window
- **WHEN** a close is requested on the `error` window
- **THEN** the application exits with status 0

#### Scenario: NYM-VPN-SCE-01026 — Error window sizing differs by platform
- **WHEN** the error window is created on Windows
- **THEN** its inner size is 360x400; on other platforms it is 480x600

### Requirement: NYM-VPN-REQ-00301 — The main window is created hidden with an injected environment and stays resident on close
The system SHALL create the `main` webview window hidden, titled `NymVPN`, loading `index.html` with inner size 328x710, minimum 290x200 on Linux (250x200 elsewhere) and maximum 800x1400, SHALL inject `window._APP` as the JSON of a `WindowInitEnv` (dev mode, updater enabled, no-splash, default VPN mode, default sentry/netstats flags, default bridge mode, optional startup error) falling back to `{}` when serialisation fails, SHALL treat `--nosplash` or a truthy `APP_NOSPLASH` environment variable as disabling the splash screen, SHALL set the webview background to `#ebeef4` (light) or `#242b2d` (dark) according to the saved `ui-theme` key or the system theme, SHALL hide rather than close the main window on a close request, SHALL raise the maximum size to 1000x1600 when the current monitor is wider than 2560 px, and SHALL show, unminimise and focus the main window (creating it if missing) when a second app instance is launched.
- **Implementation**: `AppWindow::nym-vpn-app/src-tauri/src/window.rs`
- **Implementation**: `AppWindow.create_main_window::nym-vpn-app/src-tauri/src/window.rs`
- **Implementation**: `AppWindow.set_bg_color::nym-vpn-app/src-tauri/src/window.rs`
- **Implementation**: `AppWindow.get_or_create::nym-vpn-app/src-tauri/src/window.rs`
- **Implementation**: `AppWindow.wake_up::nym-vpn-app/src-tauri/src/window.rs`
- **Implementation**: `AppWindow.is_visible::nym-vpn-app/src-tauri/src/window.rs`
- **Implementation**: `AppWindow.is_minimized::nym-vpn-app/src-tauri/src/window.rs`
- **Implementation**: `WindowInitEnv::nym-vpn-app/src-tauri/src/window.rs`
- **Implementation**: `WindowInitEnv.new::nym-vpn-app/src-tauri/src/window.rs`
- **Implementation**: `WindowInitEnv.to_json::nym-vpn-app/src-tauri/src/window.rs`
- **Implementation**: `handle_event::nym-vpn-app/src-tauri/src/window.rs`
- **Implementation**: `focus_main_window::nym-vpn-app/src-tauri/src/window.rs`
- **Implementation**: `WindowSize::nym-vpn-app/src-tauri/src/window.rs`
- **Implementation**: `WindowPosition::nym-vpn-app/src-tauri/src/window.rs`
- **Implementation**: `is_truthy::nym-vpn-app/src-tauri/src/env.rs`

#### Scenario: NYM-VPN-SCE-01027 — Close is requested on the main window
- **WHEN** a `CloseRequested` event arrives for the window labelled `main`
- **THEN** the window is hidden, the close is prevented, and the app keeps running in the background

#### Scenario: NYM-VPN-SCE-01028 — Saved theme is dark
- **WHEN** the `ui-theme` key holds `dark`
- **THEN** the webview background colour is set to RGB (36, 43, 45)

#### Scenario: NYM-VPN-SCE-01029 — Theme follows the system
- **WHEN** the `ui-theme` key is absent or `system` and the window theme cannot be read
- **THEN** the light background colour RGB (235, 238, 244) is used

#### Scenario: NYM-VPN-SCE-01030 — Second instance is launched
- **WHEN** the single-instance plugin reports another launch
- **THEN** the existing main window is shown if hidden, unminimised if minimised, and focused

#### Scenario: NYM-VPN-SCE-01031 — Main window is focused on KDE Wayland
- **WHEN** a `Focused(true)` event arrives for `main` on Linux with a Wayland display server
- **THEN** the window's resizable flag is toggled off and back on to restore title-bar buttons

### Requirement: NYM-VPN-REQ-00302 — Backend state changes are emitted to the frontend as named Tauri events
The system SHALL emit `vpnd-status`, `vpn-config`, `tunnel-state`, `account-state`, `mixnet-event`, `diagnostics-suggested`, `conflict-detected` and (Linux only) `update-pending` events through the Tauri `AppHandle`, SHALL wrap tunnel state in a `TunnelStateEvent` containing the state and an optional `BackendError`, SHALL map mixnet events `EntryGwDown`, `ExitGwDownIpv4`, `ExitGwDownIpv6`, `ExitGwRoutingErrorIpv4`, `ExitGwRoutingErrorIpv6` and `NoBandwidth` to `MixnetEventPayload::Error` with the matching `ErrorKey` while passing all other mixnet events through as `MixnetEventPayload::Event`, and SHALL ignore emit failures.
- **Implementation**: `TunnelStateEvent::nym-vpn-app/src-tauri/src/events.rs`
- **Implementation**: `TunnelStateEvent.new::nym-vpn-app/src-tauri/src/events.rs`
- **Implementation**: `MixnetEventPayload::nym-vpn-app/src-tauri/src/events.rs`
- **Implementation**: `MixnetEventPayload.new::nym-vpn-app/src-tauri/src/events.rs`
- **Implementation**: `AppHandleEventEmitter.emit_disconnected::nym-vpn-app/src-tauri/src/events.rs`
- **Implementation**: `AppHandleEventEmitter.emit_mixnet_event::nym-vpn-app/src-tauri/src/events.rs`
- **Implementation**: `AppHandleEventEmitter.emit_conflict_detected::nym-vpn-app/src-tauri/src/events.rs`

#### Scenario: NYM-VPN-SCE-01032 — Tunnel disconnects with an error
- **WHEN** `emit_disconnected` is called with `Some(error)`
- **THEN** a `tunnel-state` event is emitted whose payload has state `Disconnected` and the given error

#### Scenario: NYM-VPN-SCE-01033 — Entry gateway goes down
- **WHEN** `emit_mixnet_event` is called with `MixnetEvent::EntryGwDown`
- **THEN** a `mixnet-event` is emitted with payload `{"error": "entry-gw-down"}`

#### Scenario: NYM-VPN-SCE-01034 — Remaining bandwidth is reported
- **WHEN** `emit_mixnet_event` is called with `MixnetEvent::RemainingBandwidth(n)`
- **THEN** a `mixnet-event` is emitted with the event wrapped in the `event` variant

#### Scenario: NYM-VPN-SCE-01650 — A conflict is detected
- **WHEN** `emit_conflict_detected` is called with a `ConflictDetected` value
- **THEN** a `conflict-detected` event is emitted with that value as its payload

### Requirement: NYM-VPN-REQ-00303 — Errors returned to the UI carry a localisation key, a debug message and optional data
The system SHALL represent every error passed to the frontend as a `BackendError` with a `message` (for logs), a kebab-case `key` from `ErrorKey`, and optional string `data`, SHALL provide `with_detail`/`internal_with_detail` constructors that store the detail under the `details` data entry, SHALL map `VpndError::AuthenticationRequired` to `auth-denied`, `VpndError::RpcClient` to `vpnd-client`, `VpndError::FailedToConnectIpc` to `not-connected-to-daemon`, and pass through `VpndError::Response` unchanged, SHALL map `GatewayType` values to `get-mixnet-entry-countries-query`, `get-mixnet-exit-countries-query` and `get-wg-countries-query`, and SHALL collapse `anyhow::Error`, `DbError` and `tauri_plugin_updater::Error` into `internal` errors with fixed messages.
- **Implementation**: `BackendError::nym-vpn-app/src-tauri/src/error.rs`
- **Implementation**: `BackendError.new::nym-vpn-app/src-tauri/src/error.rs`
- **Implementation**: `BackendError.with_detail::nym-vpn-app/src-tauri/src/error.rs`
- **Implementation**: `BackendError.internal::nym-vpn-app/src-tauri/src/error.rs`
- **Implementation**: `BackendError.internal_with_detail::nym-vpn-app/src-tauri/src/error.rs`
- **Implementation**: `ErrorKey::nym-vpn-app/src-tauri/src/error.rs`

#### Scenario: NYM-VPN-SCE-01035 — Daemon IPC is unreachable
- **WHEN** a `VpndError::FailedToConnectIpc` is converted to `BackendError`
- **THEN** the result has key `not-connected-to-daemon` and message `not connected to the daemon`

#### Scenario: NYM-VPN-SCE-01036 — Database error surfaces to the UI
- **WHEN** a `DbError` is converted to `BackendError`
- **THEN** the result has key `internal`, message `db error` and no data

#### Scenario: NYM-VPN-SCE-01037 — Error with detail is built
- **WHEN** `BackendError::with_detail("msg", key, "why")` is called
- **THEN** `data` contains exactly one entry `details` equal to `why`

### Requirement: NYM-VPN-REQ-00304 — Sentry monitoring is opt-in, DSN-gated and downgrades known noise
The system SHALL initialise Sentry only when the app config's `sentry_monitoring` is true (default false) and an `APP_SENTRY_DSN` is available from the process environment or compile-time environment, SHALL configure it with `send_default_pii: false`, sample rates of 1.0, a one-second shutdown timeout and server name `nym`, SHALL downgrade `Error`/`Warning` events whose lower-cased message contains any of the excluded substrings (daemon transport errors, `vpnd down`, `invalid passphrase`, `no device stored`, `no account stored`, `ac is offline`, `account already exists`, `maxdevicesreached`, `subscriptionexpired`) to `Info` (a tenth entry, `IO error: could not acquire lock on`, is present in `EXCLUDED_ERRORS` but can never match because it is not itself lower-cased before the comparison), and SHALL tag the scope with the OS version, Linux display server and GPU, and the anonymised OS hash as user id.
- **Implementation**: `init::nym-vpn-app/src-tauri/src/sentry.rs`

#### Scenario: NYM-VPN-SCE-01038 — DSN is missing
- **WHEN** Sentry is enabled but `APP_SENTRY_DSN` is neither set at runtime nor baked in at build time
- **THEN** a warning is logged and `init` returns `None` without starting a client

#### Scenario: NYM-VPN-SCE-01039 — Tracing events are forwarded
- **WHEN** Sentry is enabled and a tracing `WARN` or `ERROR` is emitted
- **THEN** it is captured as a Sentry event and log; `INFO` becomes a breadcrumb and log; lower levels are ignored

### Requirement: NYM-VPN-REQ-00305 — File logging can be toggled at runtime without restarting the subscriber
The system SHALL initialise a tracing subscriber once with a default `DEBUG` filter (overridable via `RUST_LOG`, with `hyper::proto` and `netlink_proto` pinned to `info`), a stdout layer, a reloadable file layer and an optional Sentry layer, SHALL expose a `DebugLogging` control whose `set(true)` rotates any existing `app.log` to `app.old.log`, starts a non-blocking appender at `<APP_LOG_DIR>/app.log` and keeps its worker guard alive, and whose `set(false)` swaps the file layer out and drops the guard, SHALL make `set` a no-op when the requested state matches the current one, and SHALL continue startup with file logging disabled when enabling it at startup fails.
- **Implementation**: `DebugLogging::nym-vpn-app/src-tauri/src/log.rs`
- **Implementation**: `DebugLogging.set::nym-vpn-app/src-tauri/src/log.rs`
- **Implementation**: `DebugLogging.enabled::nym-vpn-app/src-tauri/src/log.rs`

#### Scenario: NYM-VPN-SCE-01040 — File logging is enabled at startup by config
- **WHEN** the app config's `debug_logging` is true (the default) and the log directory resolves
- **THEN** an existing `app.log` is renamed to `app.old.log` and new log lines are written to `app.log` without ANSI codes

#### Scenario: NYM-VPN-SCE-01041 — Log directory cannot be resolved
- **WHEN** `set(true)` is called and `APP_LOG_DIR` is `None`
- **THEN** an error is returned, `enabled()` stays false, and at startup the app proceeds without file logging

#### Scenario: NYM-VPN-SCE-01042 — Redundant toggle
- **WHEN** `set(false)` is called while file logging is already disabled
- **THEN** no reload is performed and `Ok(())` is returned

### Requirement: NYM-VPN-REQ-00306 — Daemon-side sentry and network statistics settings are synchronised to the app settings on connect
The system SHALL, each time the daemon becomes reachable, compare the daemon's network statistics flag with the app's `network-stats-enabled` key (treating a missing or unreadable key as false) and call `enable_netstats`/`disable_netstats` to make the daemon match, and SHALL compare the daemon's sentry flag with the app's configured sentry setting and call `enable_sentry`/`disable_sentry` to make the daemon match, doing nothing when they already agree.
- **Implementation**: `netstats_check::nym-vpn-app/src-tauri/src/vpnd_check.rs`
- **Implementation**: `sentry_check::nym-vpn-app/src-tauri/src/vpnd_check.rs`

#### Scenario: NYM-VPN-SCE-01043 — App has netstats enabled but daemon does not
- **WHEN** `netstats_check` finds the daemon reports `false` and the database key is `true`
- **THEN** a mismatch is logged and `enable_netstats` is called on the daemon

#### Scenario: NYM-VPN-SCE-01044 — Settings already agree
- **WHEN** `sentry_check` finds the daemon's sentry flag equal to the app's
- **THEN** no RPC to change the setting is made and `Ok(())` is returned

#### Scenario: NYM-VPN-SCE-01045 — Daemon query fails
- **WHEN** the daemon call to read the current flag returns an error
- **THEN** the error is logged and returned, and no change is attempted

### Requirement: NYM-VPN-REQ-00307 — Host OS information is collected at startup and drives Linux rendering workarounds
The system SHALL build an `OsInfo` with the OS version, kernel version (or `unknown`), architecture, an anonymised hash identifier from `nym-platform-metadata`, and on Linux/OpenBSD the display server from `XDG_SESSION_TYPE` (`x11`, `wayland`, otherwise `Unknown`) and the GPU vendor parsed from the `VGA compatible controller` line of `lspci -nn` (`NVIDIA`, `AMD`, `Intel`, otherwise `Unknown`), and on Linux/OpenBSD SHALL set `WEBKIT_DISABLE_DMABUF_RENDERER=1` when an NVIDIA GPU is detected.
- **Implementation**: `OsInfo::nym-vpn-app/src-tauri/src/sys.rs`
- **Implementation**: `OsInfo.new::nym-vpn-app/src-tauri/src/sys.rs`
- **Implementation**: `OsInfo.linux_check::nym-vpn-app/src-tauri/src/sys.rs`
- **Implementation**: `OsInfo.print_linux_info::nym-vpn-app/src-tauri/src/sys.rs`
- **Implementation**: `GpuType::nym-vpn-app/src-tauri/src/sys.rs`
- **Implementation**: `DisplayServer::nym-vpn-app/src-tauri/src/sys.rs`

#### Scenario: NYM-VPN-SCE-01046 — NVIDIA GPU on Linux
- **WHEN** `lspci -nn` output contains a VGA controller line mentioning `nvidia`
- **THEN** `gpu` is `Nvidia` and `linux_check` sets the `WEBKIT_DISABLE_DMABUF_RENDERER` environment variable to `1`

#### Scenario: NYM-VPN-SCE-01047 — lspci is unavailable
- **WHEN** running `lspci` fails or exits non-zero on Linux
- **THEN** the error is logged and `gpu` is `Unknown(None)`

#### Scenario: NYM-VPN-SCE-01048 — Non-Linux platform
- **WHEN** `OsInfo::new` runs on Windows or macOS
- **THEN** `display_server` and `gpu` are both `None`

### Requirement: NYM-VPN-REQ-00308 — Favourite selectors and countries are bridged between core types and the frontend
The system SHALL expose a frontend-facing `Favorite` enum (`country { code }`, `gateway { id }`, `region`) convertible to and from `nym_vpn_lib_types::FavoriteSelector`, where a gateway `id` is a base58 node identity that MUST parse or the conversion fails, SHALL expose `Favorites` with `entry` and `exit` lists, SHALL hold the optional `FavoritesManager` in a `FavoritesState` mutex managed by Tauri (constructed on the main task before the runtime starts, and `None` when the app data directory is unavailable), and SHALL resolve a two-letter country code into a `Country` via ISO 3166-1, treating `XK` and `KS` as Kosovo with code `XK`.
- **Implementation**: `Favorite::nym-vpn-app/src-tauri/src/favorites.rs`
- **Implementation**: `Favorites::nym-vpn-app/src-tauri/src/favorites.rs`
- **Implementation**: `FavoritesState::nym-vpn-app/src-tauri/src/favorites.rs`
- **Implementation**: `FavoritesState.new::nym-vpn-app/src-tauri/src/favorites.rs`
- **Implementation**: `Country::nym-vpn-app/src-tauri/src/country.rs`
- **Implementation**: `Country.try_new_from_code::nym-vpn-app/src-tauri/src/country.rs`

#### Scenario: NYM-VPN-SCE-01049 — Gateway favourite with invalid identity
- **WHEN** `Favorite::Gateway { id }` is converted to `FavoriteSelector` and `id` is not a valid base58 node identity
- **THEN** the conversion returns an error

#### Scenario: NYM-VPN-SCE-01050 — Kosovo code alias
- **WHEN** `Country::try_new_from_code("KS")` is called
- **THEN** it returns `Country { name: "Kosovo", code: "XK" }`

#### Scenario: NYM-VPN-SCE-01051 — Unknown country code
- **WHEN** `Country::try_new_from_code` is called with a code not in ISO 3166-1
- **THEN** it returns `None`

#### Scenario: NYM-VPN-SCE-01052 — App data directory missing at startup
- **WHEN** `APP_DATA_DIR` cannot be resolved before the Tauri runtime starts
- **THEN** an error is logged and `FavoritesState` is managed with `None`, making favourites unavailable

### Requirement: NYM-VPN-REQ-00309 — Platform-specific update detection and icon extraction
The system SHALL on Linux spawn a watcher that resolves the running binary via `/proc/self/exe` (stripping a trailing ` (deleted)` suffix), emits `update-pending` exactly once when the binary is already replaced at startup or when a create/modify/remove event for the binary's file name is observed and the on-disk inode differs from the running one (or the file is gone), and stops after firing; SHALL on Windows check for updates through the Tauri updater plugin, using the compile-time `UPDATER_ENDPOINT` when set, keeping any found `Update` in a `PendingUpdate` mutex, and sleeping 400 ms before exit so the UI can finish rendering; and SHALL on Windows extract an executable's large shell icon to a 32-bit RGBA PNG named by the 16-hex-digit hash of the path inside a cache directory, returning the cached path immediately when it already exists and `None` on any extraction failure.
- **Implementation**: `spawn::nym-vpn-app/src-tauri/src/linux_update_watcher.rs`
- **Implementation**: `check::nym-vpn-app/src-tauri/src/updater.rs`
- **Implementation**: `PendingUpdate::nym-vpn-app/src-tauri/src/updater.rs`
- **Implementation**: `extract_icon_to_cache::nym-vpn-app/src-tauri/src/icon_extractor.rs`

#### Scenario: NYM-VPN-SCE-01053 — Binary replaced before watcher starts
- **WHEN** `spawn` runs and `/proc/self/exe` is marked deleted or its inode differs from the file at the binary path
- **THEN** `update-pending` is emitted once and no file watcher thread is started

#### Scenario: NYM-VPN-SCE-01054 — Unrelated file changes in the binary directory
- **WHEN** the watcher receives an event whose paths do not include the binary's file name
- **THEN** the event is ignored and no `update-pending` event is emitted

#### Scenario: NYM-VPN-SCE-01055 — Updater endpoint override
- **WHEN** `UPDATER_ENDPOINT` was set at compile time but does not parse as a URL
- **THEN** `check` logs the parse error and returns it without contacting any endpoint

#### Scenario: NYM-VPN-SCE-01056 — Icon already cached
- **WHEN** `extract_icon_to_cache` is called for a path whose hashed PNG already exists in the cache directory
- **THEN** the existing path is returned without calling the Windows shell API

#### Scenario: NYM-VPN-SCE-01057 — Monochrome icon
- **WHEN** the shell icon has no colour bitmap
- **THEN** GDI handles are released and `None` is returned
