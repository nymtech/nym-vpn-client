# connectivity

## Purpose

The `connectivity` Android library module (`net.nymtech.connectivity`) reports whether the device currently has validated internet access, independent of the VPN tunnel itself. It exposes a single `NetworkService` interface whose `networkStatus` cold `Flow<NetworkStatus>` is backed by `NetworkConnectivityService`, which wraps the platform `ConnectivityManager` network-callback API and an airplane-mode broadcast receiver. The Android app's Hilt module binds `NetworkConnectivityService` as the `NetworkService` implementation for `NymVpn`, `AppViewModel`, `MainViewModel`, and `AppUiState`, which gate work on connectivity and derive the displayed connection state; the `core` module's `VpnConnectivityBridge` additionally constructs `NetworkConnectivityService` directly from the `VpnService` context and forwards each status to Rust `ConnectivityObserver`s.

## Requirements

### Requirement: NYM-VPN-REQ-00033 — Network status is modelled as a three-state sealed type behind an interface
The system SHALL expose connectivity through the `NetworkService` interface, whose only member is `networkStatus: Flow<NetworkStatus>`, and SHALL model status with the sealed class `NetworkStatus` having exactly three singleton cases: `Unknown`, `Connected`, and `Disconnected`. The service implementation SHALL only ever emit `Connected` or `Disconnected`; `Unknown` is reserved for consumers that have not yet observed an emission.
- **Implementation**: `NetworkService::nym-vpn-android/connectivity/src/main/java/net/nymtech/connectivity/NetworkService.kt`
- **Implementation**: `NetworkStatus::nym-vpn-android/connectivity/src/main/java/net/nymtech/connectivity/NetworkStatus.kt`
- **Implementation**: `Unknown::nym-vpn-android/connectivity/src/main/java/net/nymtech/connectivity/NetworkStatus.kt`
- **Implementation**: `Connected::nym-vpn-android/connectivity/src/main/java/net/nymtech/connectivity/NetworkStatus.kt`
- **Implementation**: `Disconnected::nym-vpn-android/connectivity/src/main/java/net/nymtech/connectivity/NetworkStatus.kt`

#### Scenario: NYM-VPN-SCE-00107 — Consumer compares status by identity
- **WHEN** a consumer receives a value from `networkStatus`
- **THEN** the value is one of the singleton objects `NetworkStatus.Connected` or `NetworkStatus.Disconnected` and can be compared with `==`

#### Scenario: NYM-VPN-SCE-00108 — Consumer has not yet collected
- **WHEN** app UI state is initialised before any emission has been observed
- **THEN** the consumer defaults to `NetworkStatus.Unknown`, a value the service never emits

#### Scenario: NYM-VPN-SCE-00109 — Exhaustive matching
- **WHEN** a consumer matches over `NetworkStatus` with a `when` expression
- **THEN** covering `Unknown`, `Connected`, and `Disconnected` is exhaustive with no `else` branch required

### Requirement: NYM-VPN-REQ-00034 — The service binds to the application context and ConnectivityManager at construction
The system SHALL construct `NetworkConnectivityService` from any `Context`, SHALL retain only `context.applicationContext`, and SHALL obtain the `ConnectivityManager` via `Context.CONNECTIVITY_SERVICE` eagerly during construction. Construction SHALL NOT register any callbacks or receivers; all registration is deferred until `networkStatus` is collected.
- **Implementation**: `NetworkConnectivityService::nym-vpn-android/connectivity/src/main/java/net/nymtech/connectivity/NetworkConnectivityService.kt`

#### Scenario: NYM-VPN-SCE-00110 — Constructed with an Activity context
- **WHEN** `NetworkConnectivityService(activity)` is created
- **THEN** the service holds a reference to the application context rather than the activity, so the activity is not leaked

#### Scenario: NYM-VPN-SCE-00111 — Constructed but never collected
- **WHEN** the service is created and `networkStatus` is never collected
- **THEN** no `ConnectivityManager.NetworkCallback` and no `BroadcastReceiver` are registered

#### Scenario: NYM-VPN-SCE-00112 — Provided through dependency injection
- **WHEN** the Android app's Hilt `AppModule` provides a `NetworkService`
- **THEN** it returns `NetworkConnectivityService(context)` built from the `@ApplicationContext`

### Requirement: NYM-VPN-REQ-00035 — Internet availability requires both INTERNET and VALIDATED capabilities
The system SHALL treat a network as having internet only when `ConnectivityManager.getNetworkCapabilities(network)` returns non-null capabilities that have both `NET_CAPABILITY_INTERNET` and `NET_CAPABILITY_VALIDATED`. A null network, null capabilities, or a network missing either capability SHALL be treated as having no internet.
- **Implementation**: `NetworkConnectivityService.networkStatus::nym-vpn-android/connectivity/src/main/java/net/nymtech/connectivity/NetworkConnectivityService.kt`

#### Scenario: NYM-VPN-SCE-00113 — Captive portal network
- **WHEN** the active network reports `NET_CAPABILITY_INTERNET` but not `NET_CAPABILITY_VALIDATED`
- **THEN** `hasInternet` returns `false`

#### Scenario: NYM-VPN-SCE-00114 — Fully validated network
- **WHEN** the network reports both `NET_CAPABILITY_INTERNET` and `NET_CAPABILITY_VALIDATED`
- **THEN** `hasInternet` returns `true`

#### Scenario: NYM-VPN-SCE-00115 — No active network
- **WHEN** `hasInternet` is called with `null`
- **THEN** `getNetworkCapabilities(null)` yields no capabilities and the function returns `false`

### Requirement: NYM-VPN-REQ-00036 — Collection emits an initial status and registers a filtered network callback
The system SHALL, when `networkStatus` is first collected, immediately emit `Connected` if `connectivityManager.activeNetwork` has internet and `Disconnected` otherwise, and SHALL then register a `ConnectivityManager.NetworkCallback` with a `NetworkRequest` that requires `NET_CAPABILITY_INTERNET` and `NET_CAPABILITY_NOT_VPN` and matches transports `TRANSPORT_WIFI`, `TRANSPORT_ETHERNET`, and `TRANSPORT_CELLULAR`.
- **Implementation**: `NetworkConnectivityService::nym-vpn-android/connectivity/src/main/java/net/nymtech/connectivity/NetworkConnectivityService.kt`

#### Scenario: NYM-VPN-SCE-00116 — Collection starts with validated Wi-Fi
- **WHEN** a collector subscribes while the active network has validated internet
- **THEN** the first value delivered is `NetworkStatus.Connected`

#### Scenario: NYM-VPN-SCE-00117 — Collection starts with no network
- **WHEN** a collector subscribes while `activeNetwork` is null
- **THEN** the first value delivered is `NetworkStatus.Disconnected`

#### Scenario: NYM-VPN-SCE-00118 — VPN tunnel network appears
- **WHEN** the device's own VPN tunnel network becomes available
- **THEN** it does not match the request (it lacks `NET_CAPABILITY_NOT_VPN`) and does not by itself trigger `Connected`

### Requirement: NYM-VPN-REQ-00037 — Networks gaining validated internet emit Connected
The system SHALL emit `Connected` and add the network to an internal set of networks with internet when `onAvailable` fires for a network that has internet, or when `onCapabilitiesChanged` reports capabilities containing both `NET_CAPABILITY_INTERNET` and `NET_CAPABILITY_VALIDATED`.
- **Implementation**: `NetworkConnectivityService.networkStatus::nym-vpn-android/connectivity/src/main/java/net/nymtech/connectivity/NetworkConnectivityService.kt`

#### Scenario: NYM-VPN-SCE-00119 — New validated network becomes available
- **WHEN** `onAvailable(network)` fires and `hasInternet(network)` is true
- **THEN** the network is tracked and `Connected` is sent to the flow

#### Scenario: NYM-VPN-SCE-00120 — Network becomes available before validation
- **WHEN** `onAvailable(network)` fires but the network is not yet `VALIDATED`
- **THEN** nothing is emitted from `onAvailable`; `Connected` is sent later when `onCapabilitiesChanged` reports `INTERNET` and `VALIDATED`

#### Scenario: NYM-VPN-SCE-00121 — Capabilities upgrade on an existing network
- **WHEN** `onCapabilitiesChanged` reports both `INTERNET` and `VALIDATED` for a tracked or untracked network
- **THEN** the network is added to the tracked set and `Connected` is sent

### Requirement: NYM-VPN-REQ-00038 — Losing the last usable network emits Disconnected
The system SHALL emit `Disconnected` on `onLost`, `onUnavailable`, or a capabilities change that drops `INTERNET`/`VALIDATED` only when the current `activeNetwork` is null or lacks internet; additionally, `onLost` SHALL emit `Disconnected` when the internal set of networks with internet becomes empty even if `activeNetwork` still reports internet. Lost or downgraded networks SHALL be removed from the internal set, and `onUnavailable` SHALL clear it entirely.
- **Implementation**: `NetworkConnectivityService.networkStatus::nym-vpn-android/connectivity/src/main/java/net/nymtech/connectivity/NetworkConnectivityService.kt`

#### Scenario: NYM-VPN-SCE-00122 — Wi-Fi lost while cellular remains active
- **WHEN** `onLost(wifi)` fires, `activeNetwork` is a validated cellular network, and the cellular network is still in the tracked set
- **THEN** no `Disconnected` is sent

#### Scenario: NYM-VPN-SCE-00123 — Only network lost
- **WHEN** `onLost(network)` fires and `activeNetwork` is null afterwards
- **THEN** the network is removed from the tracked set and `Disconnected` is sent

#### Scenario: NYM-VPN-SCE-00124 — Tracked set drains
- **WHEN** `onLost` removes the final network from the tracked set while `activeNetwork` still reports internet
- **THEN** `Disconnected` is sent

#### Scenario: NYM-VPN-SCE-00125 — Network loses validation
- **WHEN** `onCapabilitiesChanged` reports capabilities without `VALIDATED` and the active network has no internet
- **THEN** the network is removed from the tracked set and `Disconnected` is sent

### Requirement: NYM-VPN-REQ-00039 — Airplane mode is observed via broadcast and emits Disconnected when internet is gone
The system SHALL register a `BroadcastReceiver` for `Intent.ACTION_AIRPLANE_MODE_CHANGED` during collection and, when the intent's `state` extra is true and the active network is null or lacks internet, SHALL emit `Disconnected`. Turning airplane mode off SHALL NOT emit anything from the receiver; recovery is reported through the network callback.
- **Implementation**: `NetworkConnectivityService.networkStatus::nym-vpn-android/connectivity/src/main/java/net/nymtech/connectivity/NetworkConnectivityService.kt`

#### Scenario: NYM-VPN-SCE-00126 — Airplane mode enabled with no remaining internet
- **WHEN** an `ACTION_AIRPLANE_MODE_CHANGED` broadcast arrives with `state=true` and `activeNetwork` is null
- **THEN** `Disconnected` is sent to the flow

#### Scenario: NYM-VPN-SCE-00127 — Airplane mode enabled but Wi-Fi stays validated
- **WHEN** the broadcast arrives with `state=true` and the active network still has validated internet
- **THEN** nothing is emitted by the receiver

#### Scenario: NYM-VPN-SCE-00128 — Airplane mode disabled
- **WHEN** the broadcast arrives with `state=false`
- **THEN** the receiver emits nothing

### Requirement: NYM-VPN-REQ-00040 — Emissions are de-duplicated, moved off the main thread, and debounced
The system SHALL apply `distinctUntilChanged()` to suppress consecutive identical statuses, SHALL run the callback flow on `Dispatchers.IO`, and SHALL apply `debounce(500L)` after de-duplication so that a status is delivered to collectors only after 500 ms without a further distinct change.
- **Implementation**: `NetworkConnectivityService::nym-vpn-android/connectivity/src/main/java/net/nymtech/connectivity/NetworkConnectivityService.kt`

#### Scenario: NYM-VPN-SCE-00129 — Repeated Connected callbacks
- **WHEN** several networks report `Connected` in succession with no `Disconnected` between them
- **THEN** collectors receive a single `Connected` value

#### Scenario: NYM-VPN-SCE-00130 — Brief flap during a network handover
- **WHEN** `Connected`, `Disconnected`, and `Connected` are sent within 500 ms
- **THEN** collectors receive only the final `Connected`, delivered 500 ms after the last change

#### Scenario: NYM-VPN-SCE-00131 — Stable state change
- **WHEN** `Disconnected` is sent and no other status follows for 500 ms
- **THEN** collectors receive `Disconnected` roughly 500 ms after the loss event

### Requirement: NYM-VPN-REQ-00041 — Cancelling collection unregisters platform listeners
The system SHALL, when the collecting coroutine is cancelled and `awaitClose` runs, call `connectivityManager.unregisterNetworkCallback` for the registered callback and `appContext.unregisterReceiver` for the airplane-mode receiver, leaving no registrations behind.
- **Implementation**: `NetworkConnectivityService::nym-vpn-android/connectivity/src/main/java/net/nymtech/connectivity/NetworkConnectivityService.kt`

#### Scenario: NYM-VPN-SCE-00132 — Collector scope is cancelled
- **WHEN** the coroutine collecting `networkStatus` is cancelled
- **THEN** both the network callback and the broadcast receiver are unregistered

#### Scenario: NYM-VPN-SCE-00133 — Re-collection after cancellation
- **WHEN** `networkStatus` is collected again after a previous collector was cancelled
- **THEN** a fresh initial status is emitted and new callback and receiver registrations are created

### Requirement: NYM-VPN-REQ-00042 — App consumers gate work and derive UI state from the status flow
The system SHALL allow consumers to await connectivity with `networkStatus.first { it == NetworkStatus.Connected }` — in `NymVpn` this wait runs only when auto-start is enabled and is bounded by `withTimeoutOrNull(Constants.AUTO_START_NETWORK_WAIT_MS)` — and SHALL allow `MainViewModel.resolveConnectionState` to combine the latest `NetworkStatus` with `TunnelManagerState` so that `Disconnected` maps a restarting or `Tunnel.State.Down` tunnel to `ConnectionState.Offline` and any other non-`Down`, non-`Error`, non-`Offline` tunnel state to `ConnectionState.WaitingForConnection`, while `Tunnel.State.Offline` and `Tunnel.State.Error` are resolved without regard to `NetworkStatus` and a `BackendUiEvent.Failure`/`StartFailure` may still replace the derived state.
- **Implementation**: `NetworkService::nym-vpn-android/connectivity/src/main/java/net/nymtech/connectivity/NetworkService.kt`

#### Scenario: NYM-VPN-SCE-00134 — Auto-start waits for internet with a timeout
- **WHEN** `NymVpn` starts and `settingsRepository.isAutoStartEnabled()` is true
- **THEN** it awaits `networkService.networkStatus.first { it == NetworkStatus.Connected }` inside `withTimeoutOrNull(Constants.AUTO_START_NETWORK_WAIT_MS)` and continues start-up once `Connected` is observed or the timeout elapses; when auto-start is disabled no wait occurs

#### Scenario: NYM-VPN-SCE-00135 — Main screen reflects offline device
- **WHEN** `MainViewModel.resolveConnectionState` runs with `networkStatus == NetworkStatus.Disconnected` and `managerState.backendUiEvent` is null
- **THEN** a restarting or `Tunnel.State.Down` tunnel resolves to `ConnectionState.Offline`, an `Up` or connecting tunnel resolves to `ConnectionState.WaitingForConnection`, and a `Tunnel.State.Error` tunnel resolves via `ConnectionState.from` unaffected by network status

#### Scenario: NYM-VPN-SCE-00136 — Connection timer pauses while offline
- **WHEN** `MainViewModel.startConnectionTimer` is running and the most recently collected `NetworkStatus` is not `NetworkStatus.Connected`
- **THEN** the one-second tick leaves `_connectionSeconds` unchanged until a `Connected` value has been collected

### Requirement: NYM-VPN-REQ-00043 — The VPN service bridges network status to Rust connectivity observers
The system SHALL allow `VpnConnectivityBridge` in the `core` module to construct `NetworkConnectivityService` directly from the `VpnService` context, collect `networkStatus` into a `@Volatile` field initialised to `NetworkStatus.Unknown`, and on every emission and on every newly added observer call `ConnectivityObserver.onNetworkChange(true)` for `Connected` and `onNetworkChange(false)` for `Disconnected`; while the cached status is still `Unknown` no observer SHALL be notified, and an observer whose `id()` matches one already registered SHALL NOT be added.
- **Implementation**: `VpnConnectivityBridge::nym-vpn-android/core/src/main/java/net/nymtech/vpn/backend/VpnConnectivityBridge.kt`
- **Implementation**: `VpnConnectivityBridge.start::nym-vpn-android/core/src/main/java/net/nymtech/vpn/backend/VpnConnectivityBridge.kt`
- **Implementation**: `VpnConnectivityBridge.addObserver::nym-vpn-android/core/src/main/java/net/nymtech/vpn/backend/VpnConnectivityBridge.kt`
- **Implementation**: `VpnConnectivityBridge.notifyObservers::nym-vpn-android/core/src/main/java/net/nymtech/vpn/backend/VpnConnectivityBridge.kt`

#### Scenario: NYM-VPN-SCE-00137 — Status emission fans out to observers
- **WHEN** `start()` has been called and the collected flow delivers `NetworkStatus.Disconnected`
- **THEN** every registered `ConnectivityObserver` receives `onNetworkChange(false)`

#### Scenario: NYM-VPN-SCE-00138 — Observer added before first emission
- **WHEN** `addObserver` is called while the cached status is still `NetworkStatus.Unknown`
- **THEN** the observer is stored but `onNetworkChange` is not invoked until a status is collected

#### Scenario: NYM-VPN-SCE-00139 — Duplicate observer id
- **WHEN** `addObserver` is called with an observer whose `id()` equals that of an already registered observer
- **THEN** the observer is not added and no notification is sent
