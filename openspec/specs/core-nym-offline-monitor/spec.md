# nym-offline-monitor

## Purpose

The `nym-offline-monitor` crate detects the loss and return of the device's physical network connectivity, independent of tunnel health, and exposes it as a `watch`-backed `Connectivity` stream behind a single `ConnectivityHandle`. It is consumed by the `nym-vpn-lib` tunnel state machine to decide when to enter or leave its `Offline` state and by other daemon components (such as the network discovery refresher) that need to gate work on host connectivity. Detection is implemented per platform: route-manager-driven IPv4/IPv6 probing on Linux, a default-route change callback combined with power-management (sleep/resume) tracking on Windows, a default-route listener with a synthetic offline pulse (optionally an Apple `NWPathMonitor`-based path monitor) on macOS, the shared `NWPathMonitor`-based path monitor on iOS, and an injected native adapter on Android.

## Requirements

### Requirement: NYM-VPN-REQ-00408 — The Connectivity type models online/offline status and fails toward presuming online
The system SHALL represent host connectivity as either a per-address-family `Status` (on Android a single `connected` flag; on every other platform independent `ipv4`/`ipv6` flags) or `PresumeOnline`, SHALL consider a non-Android host offline only when both `ipv4` and `ipv6` are false, SHALL consider an Android host offline only when `connected` is false, SHALL treat `PresumeOnline` as online, and SHALL provide `new_presume_offline` to synthesize a both-false `Status` for callers that must start pessimistic.
- **Implementation**: `Connectivity::nym-vpn-core/crates/nym-offline-monitor/src/lib.rs`
- **Implementation**: `Connectivity.is_offline::nym-vpn-core/crates/nym-offline-monitor/src/lib.rs`
- **Implementation**: `Connectivity.is_online::nym-vpn-core/crates/nym-offline-monitor/src/lib.rs`
- **Implementation**: `Connectivity.new_presume_offline::nym-vpn-core/crates/nym-offline-monitor/src/lib.rs`
- **Implementation**: `Connectivity.has_ipv6::nym-vpn-core/crates/nym-offline-monitor/src/lib.rs`

#### Scenario: NYM-VPN-SCE-01386 — Both address families are down on a desktop platform
- **WHEN** a non-Android `Connectivity::Status` has `ipv4: false` and `ipv6: false`
- **THEN** `is_offline` returns true and `is_online` returns false

#### Scenario: NYM-VPN-SCE-01387 — One address family remains up
- **WHEN** a non-Android `Connectivity::Status` has `ipv4: true` and `ipv6: false`
- **THEN** `is_offline` returns false

#### Scenario: NYM-VPN-SCE-01388 — Android reports a single connectivity flag
- **WHEN** an Android `Connectivity::Status { connected: false }` is evaluated
- **THEN** `is_offline` returns true regardless of any per-family detail, and `has_ipv6` returns false because it defers to `is_online`

#### Scenario: NYM-VPN-SCE-01389 — Unverifiable status presumes online
- **WHEN** a component holds `Connectivity::PresumeOnline`
- **THEN** `is_online` returns true and `is_offline` returns false

### Requirement: NYM-VPN-REQ-00409 — spawn_monitor selects the platform backend behind one handle and can be force-disabled
The system SHALL expose a single async `spawn_monitor` that starts the compile-time selected platform backend (Linux, Windows, macOS, iOS or Android) behind a `watch::channel` seeded with `Connectivity::PresumeOnline`, SHALL skip starting any backend and log that the monitor is disabled when the `NYM_DISABLE_OFFLINE_MONITOR` environment variable is set to a value other than `"0"`, and SHALL fall back to the same disabled behavior (logging a warning with the error chain) when the platform backend fails to start. Whether disabled by configuration or by a failed backend, `ConnectivityHandle::connectivity` SHALL always return `PresumeOnline` and `ConnectivityHandle::next` SHALL always return `None`. The returned handle SHALL hold a `DropGuard` that cancels the backend's shutdown token when the handle is dropped.
- **Implementation**: `spawn_monitor::nym-vpn-core/crates/nym-offline-monitor/src/lib.rs`
- **Implementation**: `ConnectivityHandle::nym-vpn-core/crates/nym-offline-monitor/src/lib.rs`
- **Implementation**: `ConnectivityHandle.connectivity::nym-vpn-core/crates/nym-offline-monitor/src/lib.rs`
- **Implementation**: `ConnectivityHandle.next::nym-vpn-core/crates/nym-offline-monitor/src/lib.rs`
- **Implementation**: `FORCE_DISABLE_OFFLINE_MONITOR::nym-vpn-core/crates/nym-offline-monitor/src/lib.rs`

#### Scenario: NYM-VPN-SCE-01390 — Monitor forcibly disabled
- **WHEN** `NYM_DISABLE_OFFLINE_MONITOR=1` is set and `spawn_monitor` is called
- **THEN** no platform backend is started, an info line is logged, and the returned handle reports `PresumeOnline` from `connectivity()` and `None` from `next()`

#### Scenario: NYM-VPN-SCE-01391 — Platform backend fails to start
- **WHEN** the platform-specific `imp::spawn_monitor` returns an error
- **THEN** the error chain is logged as a warning and the handle behaves exactly as when force-disabled

#### Scenario: NYM-VPN-SCE-01392 — Backend starts successfully
- **WHEN** the platform backend spawns without error
- **THEN** `ConnectivityHandle::connectivity` delegates to the backend's current status and `next` awaits the underlying `watch::Receiver` changing, returning the new value once observed

### Requirement: NYM-VPN-REQ-00410 — The Linux backend derives connectivity from routes to public addresses and fails open on lookup errors
The system SHALL determine Linux connectivity by asking the `RouteManagerHandle` (scoped by the given `fwmark`, if any) whether a route exists to a fixed public IPv4 address (`1.1.1.1`) and a fixed public IPv6 address (`2606:4700:4700::1111`), SHALL re-run this check whenever the route manager's change listener emits an event, and SHALL notify subscribers only when the resulting `Connectivity` differs from the previous value. SHALL treat a failed IPv4 route lookup as `PresumeOnline` and a failed IPv6-only lookup as `ipv6: false` while keeping the successfully determined `ipv4` value.
- **Implementation**: `spawn_monitor::nym-vpn-core/crates/nym-offline-monitor/src/linux.rs`
- **Implementation**: `check_connectivity::nym-vpn-core/crates/nym-offline-monitor/src/linux.rs`
- **Implementation**: `ConnectivityHandle::nym-vpn-core/crates/nym-offline-monitor/src/linux.rs`

#### Scenario: NYM-VPN-SCE-01393 — Both route lookups succeed
- **WHEN** `get_destination_route` succeeds for both the public IPv4 and IPv6 addresses, finding a route for IPv4 only
- **THEN** `check_connectivity` returns `Connectivity::Status { ipv4: true, ipv6: false }`

#### Scenario: NYM-VPN-SCE-01394 — IPv4 route lookup fails
- **WHEN** the IPv4 `get_destination_route` call returns an error
- **THEN** `check_connectivity` returns `Connectivity::PresumeOnline` regardless of the IPv6 result

#### Scenario: NYM-VPN-SCE-01395 — IPv6 route lookup fails
- **WHEN** the IPv4 lookup succeeds with `ipv4: true` and the IPv6 lookup errors
- **THEN** `check_connectivity` returns `Connectivity::Status { ipv4: true, ipv6: false }`

#### Scenario: NYM-VPN-SCE-01396 — Route change with no net effect is not published
- **WHEN** the route manager's change listener fires but the recomputed `Connectivity` equals the previous value
- **THEN** the watch channel is not updated and no new value is observed by subscribers

### Requirement: NYM-VPN-REQ-00411 — The Windows backend combines default-route callbacks with power-management state and debounces the return to online
The system SHALL determine initial Windows connectivity from `get_best_default_route` for IPv4 and IPv6 (treating a lookup error as connectivity present), SHALL update per-family connectivity from default-route add/remove callbacks (ignoring `UpdatedDetails` events), SHALL force both `ipv4` and `ipv6` to false whenever the system is suspended (via `PowerManagementEvent::Suspend`) and SHALL only clear that suspended flag 5 seconds after `PowerManagementEvent::ResumeAutomatic`. On an offline transition the system SHALL cancel any pending online notification and notify immediately; on an online transition it SHALL wait `ONLINE_STABILIZATION_DELAY` (3 s) before notifying, and SHALL cancel that pending notification (without sending it) if the state goes offline again before the delay elapses.
- **Implementation**: `BroadcastListener.start::nym-vpn-core/crates/nym-offline-monitor/src/windows.rs`
- **Implementation**: `BroadcastListener.check_initial_connectivity::nym-vpn-core/crates/nym-offline-monitor/src/windows.rs`
- **Implementation**: `SystemState.apply_change::nym-vpn-core/crates/nym-offline-monitor/src/windows.rs`
- **Implementation**: `ConnectivityInner.into_connectivity::nym-vpn-core/crates/nym-offline-monitor/src/windows.rs`
- **Implementation**: `ONLINE_STABILIZATION_DELAY::nym-vpn-core/crates/nym-offline-monitor/src/windows.rs`

#### Scenario: NYM-VPN-SCE-01397 — Default route removed while connected
- **WHEN** `connectivity_callback` receives a `Removed` event for `AddressFamily::Ipv4` while `ipv6` is already false
- **THEN** `apply_change` marks the state offline and sends the new `Connectivity` immediately, cancelling any pending online timer

#### Scenario: NYM-VPN-SCE-01398 — Default route restored after being offline
- **WHEN** a default-route add callback brings the state back online after being offline
- **THEN** a 3-second stabilization timer is armed and only fires (sending the online `Connectivity`) if no further offline transition cancels it first

#### Scenario: NYM-VPN-SCE-01399 — Machine suspends and resumes
- **WHEN** `PowerManagementEvent::Suspend` is delivered and later `PowerManagementEvent::ResumeAutomatic` is delivered
- **THEN** the state is immediately forced offline on suspend, and the suspended flag is only cleared 5 seconds after the resume event, re-evaluating online/offline from the underlying route state at that point

#### Scenario: NYM-VPN-SCE-01400 — Initial route lookup fails
- **WHEN** `get_best_default_route` errors for an address family during `check_initial_connectivity`
- **THEN** that family is treated as connected (`true`) rather than failing startup

### Requirement: NYM-VPN-REQ-00412 — The macOS backend synthesizes a brief offline pulse on every default-route change and can delegate to the Apple path monitor
The system SHALL, by default, track macOS connectivity via `RouteManagerHandle::default_route_listener` and `get_default_routes`, initializing `ipv4`/`ipv6` from the current default routes and failing open (`ipv4: true, ipv6: true`) if that initial lookup errors. On every `DefaultRouteEvent` (added/changed/removed per family) it SHALL update the real per-family state, SHALL immediately publish a both-false `Connectivity` if the previously published state was online (to defeat macOS's connectivity-check caching against a stale route), and, once `SYNTHETIC_OFFLINE_DURATION` (1 s) has elapsed without another route event, SHALL publish the real state and notify if it is online. When the `NYM_USE_PATH_MONITOR` environment variable is set to a value other than `"0"`, the system SHALL instead delegate entirely to the shared Apple `path_monitor` backend and skip the route-listener implementation.
- **Implementation**: `spawn_monitor::nym-vpn-core/crates/nym-offline-monitor/src/apple/macos.rs`
- **Implementation**: `spawn_route_monitor::nym-vpn-core/crates/nym-offline-monitor/src/apple/macos.rs`
- **Implementation**: `ConnectivityHandle::nym-vpn-core/crates/nym-offline-monitor/src/apple/macos.rs`
- **Implementation**: `USE_PATH_MONITOR::nym-vpn-core/crates/nym-offline-monitor/src/apple/macos.rs`
- **Implementation**: `SYNTHETIC_OFFLINE_DURATION::nym-vpn-core/crates/nym-offline-monitor/src/apple/macos.rs`

#### Scenario: NYM-VPN-SCE-01401 — Default route changes while online
- **WHEN** a `DefaultRouteEvent::RemovedV4` arrives while the published state is online
- **THEN** a both-false `Connectivity` is published immediately as a synthetic offline pulse, and after 1 s without further events the real (possibly still-online) state is published

#### Scenario: NYM-VPN-SCE-01402 — Route-manager initialization fails
- **WHEN** `route_manager.get_default_routes()` returns an error during `spawn_route_monitor`
- **THEN** the initial state fails open to `ipv4: true, ipv6: true` instead of blocking connection

#### Scenario: NYM-VPN-SCE-01403 — Path monitor opted in
- **WHEN** `NYM_USE_PATH_MONITOR` is set to a non-`"0"` value
- **THEN** `spawn_monitor` starts the shared `path_monitor` backend instead of `spawn_route_monitor` and its `ConnectivityHandle` variant wraps that backend directly

### Requirement: NYM-VPN-REQ-00413 — The shared Apple path monitor derives connectivity from NWPathMonitor with a debounced, timeout-bounded initial state
The system SHALL, on iOS always and on macOS when opted in, start an `nym_apple_network::PathMonitor` on a dedicated serial dispatch queue, wait up to `INITIAL_STATE_TIMEOUT` (1 s) for its first path update (defaulting to `PresumeOnline` on timeout), and thereafter debounce path updates by `DEFAULT_PATH_DEBOUNCE` (1 s) before mapping each settled `Path` to a `Connectivity` and notifying only on change. `Satisfiable`/`Satisfied` paths SHALL map to `Status { ipv4: path.supports_ipv4(), ipv6: path.supports_ipv6() }`, `Unsatisfied` SHALL map to both flags false, and an `Unknown`/`Invalid` status SHALL map to `PresumeOnline` with a warning logged.
When built for a simulator target (`target_env = "sim"`), `Satisfiable`/`Satisfied` paths SHALL instead map to `PresumeOnline`, because the simulator falsely reports that the host network supports neither IPv4 nor IPv6.
- **Implementation**: `spawn_monitor::nym-vpn-core/crates/nym-offline-monitor/src/apple/path_monitor.rs`
- **Implementation**: `map_network_path_to_connectivity::nym-vpn-core/crates/nym-offline-monitor/src/apple/path_monitor.rs`
- **Implementation**: `start_path_monitor::nym-vpn-core/crates/nym-offline-monitor/src/apple/path_monitor.rs`
- **Implementation**: `INITIAL_STATE_TIMEOUT::nym-vpn-core/crates/nym-offline-monitor/src/apple/path_monitor.rs`
- **Implementation**: `DEFAULT_PATH_DEBOUNCE::nym-vpn-core/crates/nym-offline-monitor/src/apple/path_monitor.rs`

#### Scenario: NYM-VPN-SCE-01404 — Path is satisfied with dual-stack support
- **WHEN** on a non-simulator target the path monitor reports a `Satisfied` path supporting both IPv4 and IPv6
- **THEN** `map_network_path_to_connectivity` returns `Status { ipv4: true, ipv6: true }`

#### Scenario: NYM-VPN-SCE-01666 — Path is satisfied on a simulator target
- **WHEN** on a simulator target (`target_env = "sim"`) the path monitor reports a `Satisfiable` or `Satisfied` path
- **THEN** `map_network_path_to_connectivity` returns `PresumeOnline` regardless of the reported IPv4/IPv6 support

#### Scenario: NYM-VPN-SCE-01405 — Path is unsatisfied
- **WHEN** the path monitor reports an `Unsatisfied` path
- **THEN** the mapped `Connectivity` is `Status { ipv4: false, ipv6: false }`

#### Scenario: NYM-VPN-SCE-01406 — No initial update within the timeout
- **WHEN** no path update arrives within `INITIAL_STATE_TIMEOUT`
- **THEN** the initial connectivity defaults to `PresumeOnline` and a warning is logged

#### Scenario: NYM-VPN-SCE-01407 — Rapid successive path updates are debounced
- **WHEN** the OS delivers several path updates within one `DEFAULT_PATH_DEBOUNCE` window
- **THEN** only the last update in the window is mapped and, if it differs from the previously published value, a single notification is sent

### Requirement: NYM-VPN-REQ-00414 — The Android backend relays a coarse connected flag from an injected native adapter
The system SHALL accept a caller-supplied `NativeConnectivityAdapter` (implemented for `Box<T>` as well) whose `next_connectivity` yields `Some(bool)` for each update or `None` when the native event stream is exhausted, SHALL wait up to `INITIAL_STATE_TIMEOUT` (1 s) for the adapter's first update before defaulting to `PresumeOnline`, and SHALL forward subsequent updates as `Connectivity::Status { connected }` to the watch channel only when the value changes, exiting the background task when the adapter stream ends, sending fails, or the shutdown token is cancelled.
- **Implementation**: `spawn_monitor::nym-vpn-core/crates/nym-offline-monitor/src/android.rs`
- **Implementation**: `NativeConnectivityAdapter::nym-vpn-core/crates/nym-offline-monitor/src/android.rs`
- **Implementation**: `ConnectivityHandle::nym-vpn-core/crates/nym-offline-monitor/src/android.rs`
- **Implementation**: `INITIAL_STATE_TIMEOUT::nym-vpn-core/crates/nym-offline-monitor/src/android.rs`

#### Scenario: NYM-VPN-SCE-01408 — Adapter reports initial connectivity in time
- **WHEN** `next_connectivity` yields `Some(true)` within 1 s of `spawn_monitor` being called
- **THEN** the initial state is `Connectivity::Status { connected: true }` and is logged

#### Scenario: NYM-VPN-SCE-01409 — Adapter is slow to report
- **WHEN** no update arrives from the adapter within `INITIAL_STATE_TIMEOUT`
- **THEN** the initial state defaults to `PresumeOnline` and a warning is logged

#### Scenario: NYM-VPN-SCE-01410 — Adapter stream ends
- **WHEN** `next_connectivity` returns `None`
- **THEN** the background task breaks out of its loop and stops updating the shared state, leaving `ConnectivityHandle::connectivity` returning the last observed value

#### Scenario: NYM-VPN-SCE-01411 — Repeated identical updates are not re-notified
- **WHEN** the adapter yields the same boolean value it previously reported
- **THEN** the shared state is left unchanged and no notification is sent on the watch channel
