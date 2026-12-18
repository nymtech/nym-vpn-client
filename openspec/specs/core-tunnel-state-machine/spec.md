# tunnel-state-machine

## Purpose

The `tunnel_state_machine` module of `nym-vpn-lib` drives the lifecycle of a Nym VPN tunnel. A `TunnelStateMachine` task consumes `TunnelCommand`s (`Connect`, `Disconnect`, `SetTunnelSettings`, `Block`) and emits `TunnelEvent`s as it moves between the `Disconnected`, `Connecting`, `Connected`, `Disconnecting`, `Error` and `Offline` states. Each state owns the platform network environment (firewall policy, DNS, routes, or the mobile tunnel provider), while a per-attempt `TunnelMonitor` task performs account and credential readiness checks, gateway selection through the `GatewayProvider`, gateway registration, WireGuard or mixnet tunnel start-up, and connectivity health monitoring. The module is consumed by the daemon `vpn_service`, and it depends on the platform tunnel provider (`OSTunProvider`/`AndroidTunProvider`), the ad-blocker, the SOCKS5 proxy manager, `nym-firewall`, `nym-routing`, `nym-dns`, `nym-gateway-directory`, `nym-favorites`, `nym-offline-monitor`, the account controller and the bandwidth controller.

## Requirements

### Requirement: NYM-VPN-REQ-00332 — The state machine is spawned with settings and publishes every state transition
The system SHALL construct a `TunnelStateMachine` from `TunnelSettings`, `TunnelConstants`, `NymConfig` and the injected control-plane handles, SHALL start in `Disconnected` when the connectivity monitor reports online and in `Offline { reconnect: false }` when it reports offline, SHALL enable the ad-blocker at start-up only when `enable_ad_blocking` is set, and on every state change SHALL log the new state, report it to the statistics sender and send `TunnelEvent::NewState`. The system SHALL additionally send `TunnelEvent::DiagnosticsSuggested` at most once per failure streak when a `Connecting` state reaches `retry_attempt >= 3` or an `Error` reason suggests running diagnostics, resetting the streak on `Connected` or `Disconnected`.
- **Implementation**: `TunnelSettings::nym-vpn-core/crates/nym-vpn-lib/src/tunnel_state_machine/mod.rs`
- **Implementation**: `TunnelConstants::nym-vpn-core/crates/nym-vpn-lib/src/tunnel_state_machine/mod.rs`
- **Implementation**: `DisconnectedState::nym-vpn-core/crates/nym-vpn-lib/src/tunnel_state_machine/states/disconnected_state.rs`
- **Implementation**: `OfflineState::nym-vpn-core/crates/nym-vpn-lib/src/tunnel_state_machine/states/offline_state.rs`

#### Scenario: NYM-VPN-SCE-01129 — Spawned while the device is online
- **WHEN** the state machine is spawned and the connectivity handle reports online
- **THEN** the initial state handler is `DisconnectedState` and the first published state after a `Connect` command is `Connecting`

#### Scenario: NYM-VPN-SCE-01130 — Spawned while the device is offline
- **WHEN** the state machine is spawned and the connectivity handle reports offline
- **THEN** the initial state handler is `OfflineState` with `reconnect: false` and no firewall block is applied

#### Scenario: NYM-VPN-SCE-01131 — Default tunnel constants
- **WHEN** `TunnelConstants::default()` is used
- **THEN** `private_entry_gateway_address` is the WireGuard tunnel device IPv4 address and `in_tunnel_bandwidth_metadata_endpoint` is that address on the WireGuard metadata port

#### Scenario: NYM-VPN-SCE-01132 — An ambiguous error triggers a diagnostics suggestion once
- **WHEN** the state machine publishes `Error(SetRouting)` (or any reason for which `ErrorStateReason::suggests_running_diagnostics` is true) and later publishes another such `Error` without an intervening `Connected` or `Disconnected`
- **THEN** exactly one `TunnelEvent::DiagnosticsSuggested(AmbiguousError(SetRouting))` is emitted after the first `TunnelEvent::NewState`, and the second `Error` emits none

### Requirement: NYM-VPN-REQ-00333 — Tunnel commands are interpreted according to the current state
The system SHALL handle `TunnelCommand::Connect`, `Disconnect`, `SetTunnelSettings` and `Block` in every state as follows: in `Disconnected`, `Connect` enters `Connecting` with `retry_attempt` 0 and `Disconnect`/`Block` are no-ops; in `Connecting` and `Connected`, `Connect` disconnects with a `Reconnect` action (in `Connecting` before the tunnel monitor has started it instead re-enters `Connecting` with the same `retry_attempt`), `Disconnect` disconnects with a `Nothing` action, and `Block(reason)` disconnects with an `Error(reason)` action; in `Disconnecting`, `Connect` and `Disconnect` rewrite the pending after-disconnect action to `Reconnect` or `Nothing` (or toggle `reconnect` when the pending action is `Offline`), and `Block` replaces any non-`Nothing` action with `Error(reason)`; in `Error`, `Connect` enters `Connecting` (or `Offline { reconnect: true }` when offline) and `Disconnect` enters `Disconnected` (or `Offline { reconnect: false }` when offline); in `Offline`, `Connect` arms `reconnect`, `Disconnect` disarms it (and on Android enters `Disconnected` immediately), and `Block` enters `Error`.
- **Implementation**: `DisconnectedState::nym-vpn-core/crates/nym-vpn-lib/src/tunnel_state_machine/states/disconnected_state.rs`
- **Implementation**: `ConnectingState::nym-vpn-core/crates/nym-vpn-lib/src/tunnel_state_machine/states/connecting_state.rs`
- **Implementation**: `ConnectedState::nym-vpn-core/crates/nym-vpn-lib/src/tunnel_state_machine/states/connected_state.rs`
- **Implementation**: `DisconnectingState::nym-vpn-core/crates/nym-vpn-lib/src/tunnel_state_machine/states/disconnecting_state.rs`
- **Implementation**: `ErrorState::nym-vpn-core/crates/nym-vpn-lib/src/tunnel_state_machine/states/error_state.rs`
- **Implementation**: `OfflineState::nym-vpn-core/crates/nym-vpn-lib/src/tunnel_state_machine/states/offline_state.rs`

#### Scenario: NYM-VPN-SCE-01133 — Connect while connected
- **WHEN** `TunnelCommand::Connect` is received in `Connected`
- **THEN** the state machine enters `Disconnecting { after_disconnect: Reconnect }` and, once the tunnel monitor returns its tombstone, enters `Connecting` with `retry_attempt` 0

#### Scenario: NYM-VPN-SCE-01134 — Block while connected
- **WHEN** `TunnelCommand::Block(reason)` is received in `Connected`
- **THEN** the state machine enters `Disconnecting { after_disconnect: Error }` and then `Error(reason)`

#### Scenario: NYM-VPN-SCE-01135 — Disconnect during a pending reconnect
- **WHEN** `TunnelCommand::Disconnect` is received in `Disconnecting` whose pending action is `Reconnect`
- **THEN** the pending action becomes `Nothing` and the state machine ends in `Disconnected`

#### Scenario: NYM-VPN-SCE-01136 — Connect in the error state while offline
- **WHEN** `TunnelCommand::Connect` is received in `Error` and the connectivity handle reports offline
- **THEN** the state machine enters `Offline { reconnect: true }` instead of `Connecting`

### Requirement: NYM-VPN-REQ-00334 — Settings changes are diffed and only reconnect-affecting fields restart the tunnel
The system SHALL compute a `TunnelSettingsDiff` between the stored and incoming `TunnelSettings`, SHALL ignore a `SetTunnelSettings` command whose diff is empty, SHALL forward the new settings to the `GatewayProvider`, SHALL apply live changes for `allow_lan` (firewall policy), split-tunnel paths and geo-exclusion (SOCKS5 proxy start/stop or excluded countries) and ad-blocking without reconnecting, and SHALL disconnect with a `Reconnect` action in `Connecting` or `Connected` when any changed field reports `should_reconnect` for the active tunnel type. Fields that require reconnect are `EnableIpv6`, `TunnelType`, `ResidentialExit`, `QUIC`, `EntryPoint`, `ExitPoint`, `GatewayPerformanceOptions`, `Dns`, `GatewaySelectionAlgorithmConfig`, `GatewayIndependence`, `EnableAdBlocking` on Android only, `MixnetTunnelOptions`/`MixnetPerformanceOptions` for the mixnet tunnel type and `WireguardTunnelOptions` for the WireGuard tunnel type. A change to the entry point, exit point or QUIC setting SHALL also discard any cached `SelectedGateways`.
- **Implementation**: `TunnelSettings.diff::nym-vpn-core/crates/nym-vpn-lib/src/tunnel_state_machine/mod.rs`
- **Implementation**: `TunnelSettingsDiff::nym-vpn-core/crates/nym-vpn-lib/src/tunnel_state_machine/mod.rs`
- **Implementation**: `TunnelSettingsDiffFields::nym-vpn-core/crates/nym-vpn-lib/src/tunnel_state_machine/mod.rs`
- **Implementation**: `TunnelSettingsDiffFields.should_reconnect::nym-vpn-core/crates/nym-vpn-lib/src/tunnel_state_machine/mod.rs`
- **Implementation**: `TunnelSettings.bridges_enabled::nym-vpn-core/crates/nym-vpn-lib/src/tunnel_state_machine/mod.rs`

#### Scenario: NYM-VPN-SCE-01137 — Identical settings are a no-op
- **WHEN** `SetTunnelSettings` carries settings equal to the stored ones
- **THEN** the state is unchanged and no gateway provider update or firewall change occurs

#### Scenario: NYM-VPN-SCE-01138 — Exit point changed while connected
- **WHEN** `SetTunnelSettings` changes only `exit_point` in `Connected`
- **THEN** the diff contains `ExitPoint`, the state machine enters `Disconnecting { after_disconnect: Reconnect }`, and the next `Connecting` selects fresh gateways

#### Scenario: NYM-VPN-SCE-01139 — Allow LAN toggled while connected
- **WHEN** `SetTunnelSettings` changes only `allow_lan` in `Connected` on a desktop platform
- **THEN** the connected firewall policy is re-applied with the new `allow_lan` value and the state remains `Connected`

#### Scenario: NYM-VPN-SCE-01140 — Ad-blocking toggled on Android while connected
- **WHEN** `SetTunnelSettings` changes only `enable_ad_blocking` in `Connected` on Android
- **THEN** `should_reconnect` is true and the tunnel is reconnected, whereas on other platforms the ad-blocker is toggled in place

### Requirement: NYM-VPN-REQ-00335 — Connecting resolves API hosts, applies backoff, selects bridge use and bounds reconnect attempts
The system SHALL, on desktop platforms, begin each `Connecting` attempt by disallowing networking, applying a `FirewallPolicy::Connecting` and resolving the gateway directory API hostnames, storing the result for reuse in the error state and retrying the attempt when resolution fails; on mobile platforms it SHALL start the tunnel monitor immediately. Before starting, `retry_attempt` 0 SHALL wait no time, attempts 1 and 2 SHALL wait 500 ms, and later attempts SHALL wait `2s * 2 * (attempt - 2)` capped at 15 s.
On initial entry the attempt SHALL use bridges only when `bridge_mode` is `On`. An attempt SHALL use bridges only when the tunnel type in use is WireGuard.
When a connection attempt fails without an error reason the system SHALL compute `next_attempt = retry_attempt + 1` and SHALL pass it to the reconnect decision, together with whether both the entry point and the exit point are pinned to specific gateways. It SHALL enter `Error(ConnectionAttemptsExceeded)` when `next_attempt >= 3`, and otherwise SHALL retry, discarding the previously selected gateways on even-numbered attempts and reusing them on odd-numbered attempts.
When retrying, the system SHALL choose bridge use for the next attempt from `bridge_mode`: with `Auto` it SHALL use the opposite of the current attempt's choice, with `On` it SHALL always use bridges, and with `Off` it SHALL never use bridges. If the next attempt uses bridges and the current attempt did not, the system SHALL also discard the previously selected gateways, because the kept gateways may not support bridges.
- **Implementation**: `ConnectingState::nym-vpn-core/crates/nym-vpn-lib/src/tunnel_state_machine/states/connecting_state.rs`
- **Implementation**: `TunnelParameters::nym-vpn-core/crates/nym-vpn-lib/src/tunnel_state_machine/tunnel_monitor.rs`

#### Scenario: NYM-VPN-SCE-01141 — Reconnect delay sequence
- **WHEN** `Connecting` is entered with `retry_attempt` values 0 through 6
- **THEN** the waits before starting are 0, 500 ms, 500 ms, 4 s, 8 s, 12 s and 15 s respectively

#### Scenario: NYM-VPN-SCE-01142 — Third consecutive failure aborts
- **WHEN** the tunnel monitor reports `Down` without an error reason while `retry_attempt` is 2
- **THEN** the state machine enters `Error(ConnectionAttemptsExceeded)` instead of retrying

#### Scenario: NYM-VPN-SCE-01143 — Second attempt reselects gateways
- **WHEN** the tunnel monitor reports `Down` without an error reason while `retry_attempt` is 1
- **THEN** `Connecting` is re-entered with `retry_attempt` 2 and `selected_gateways` set to `None`

#### Scenario: NYM-VPN-SCE-01144 — API hostname resolution fails on desktop
- **WHEN** resolving the gateway directory configuration returns an error
- **THEN** the attempt is treated as a failed connection and the reconnect decision above is applied

#### Scenario: NYM-VPN-SCE-01677 — Auto bridge mode switching to bridges reselects gateways
- **WHEN** `bridge_mode` is `Auto`, the tunnel type is WireGuard, the current attempt with `retry_attempt` 0 does not use bridges, and the tunnel monitor reports `Down` without an error reason
- **THEN** `Connecting` is re-entered with `retry_attempt` 1, bridge use turned on and `selected_gateways` set to `None`

#### Scenario: NYM-VPN-SCE-01678 — Bridge mode Off never uses bridges on reconnect
- **WHEN** `bridge_mode` is `Off` and a connection attempt fails without an error reason and is retried
- **THEN** the next attempt does not use bridges

### Requirement: NYM-VPN-REQ-00336 — The tunnel monitor establishes the tunnel in ordered phases and reports progress
The system SHALL run each connection attempt in a `TunnelMonitor` task that sends `TunnelMonitorEvent`s in order: it SHALL fail with `Ipv6Unavailable` when IPv6 is enabled in settings but disabled in the OS; SHALL send `AwaitingAccountReadiness` and wait for the account controller, forcing one account refresh when the controller is in a retryable error state; SHALL send `AwaitingCredentialsAvailability` and wait up to 120 s for the ticket types returned by `ticket_types_required` (`V1MixnetEntry` for mixnet; `V1WireguardEntry` and `V1WireguardExit` for WireGuard, plus `V1MixnetEntry` when LP registration is disabled); SHALL send `RefreshingGateways` and replace the gateway client with one honouring `gateway_performance_options`; SHALL send `SelectingGateways` and take the next `SelectedGateways` from the `GatewayProvider` unless gateways were supplied, then send `SelectedGateways` and wait up to 5 s for the acknowledgement; SHALL send `RegisteringWithGateways`, register in `Mixnet` or `Wireguard` mode, send `RegistrationFailed { gateway_id }` on failure naming the exit gateway when the error is `RegistrationClientError::ExitGatewayRegisterLp` and the entry gateway otherwise (forcing a clock-skew resync when the rejection mentions the timestamp, abandoned with a `Cancelled` error if the attempt is cancelled), and `RegisteredWithGateways` on success; SHALL send `InterfaceUp` once the tunnel device and routes exist; and SHALL always finish by sending `Down { error_state_reason }` and returning a `Tombstone`.
- **Implementation**: `TunnelMonitor::nym-vpn-core/crates/nym-vpn-lib/src/tunnel_state_machine/tunnel_monitor.rs`
- **Implementation**: `TunnelMonitorEvent::nym-vpn-core/crates/nym-vpn-lib/src/tunnel_state_machine/tunnel_monitor.rs`
- **Implementation**: `TunnelMonitorHandle::nym-vpn-core/crates/nym-vpn-lib/src/tunnel_state_machine/tunnel_monitor.rs`
- **Implementation**: `TunnelSettings.ticket_types_required::nym-vpn-core/crates/nym-vpn-lib/src/tunnel_state_machine/mod.rs`
- **Implementation**: `is_ipv6_enabled_in_os::nym-vpn-core/crates/nym-vpn-lib/src/tunnel_state_machine/ipv6_availability.rs`

#### Scenario: NYM-VPN-SCE-01145 — IPv6 requested but disabled by the OS
- **WHEN** `enable_ipv6` is true and the OS reports IPv6 disabled (Linux `/proc/sys/net/ipv6/conf/default/disable_ipv6` not `0`, or the Windows `DisabledComponents` tunnel bit set)
- **THEN** the monitor exits with `Error::Ipv6Unavailable` and the state machine enters `Error(Ipv6Unavailable)`

#### Scenario: NYM-VPN-SCE-01146 — Ticketbooks never become available
- **WHEN** the bandwidth controller does not report the required ticket types within 120 s
- **THEN** the monitor fails with a `BandwidthController` error and sends `Down`

#### Scenario: NYM-VPN-SCE-01147 — Registration rejected by the entry gateway
- **WHEN** the registration client returns an error other than `RegistrationClientError::ExitGatewayRegisterLp`
- **THEN** `RegistrationFailed` names the entry gateway identity, the `ConnectingState` blacklists it with `BlacklistReason::RegistrationFailed`, and the cached selection is cleared

#### Scenario: NYM-VPN-SCE-01679 — LP registration rejected by the exit gateway
- **WHEN** the registration client returns `RegistrationClientError::ExitGatewayRegisterLp`
- **THEN** `RegistrationFailed` names the exit gateway identity instead of the entry gateway

#### Scenario: NYM-VPN-SCE-01680 — Clock-skew resync interrupted by cancellation
- **WHEN** registration is rejected because of the timestamp and the attempt is cancelled while the clock-skew resync is running
- **THEN** the resync is abandoned and the monitor fails with a `Cancelled` error

#### Scenario: NYM-VPN-SCE-01148 — Progress is mirrored into the public state
- **WHEN** `ConnectingState` receives `AwaitingAccountReadiness`, `AwaitingCredentialsAvailability`, `RefreshingGateways`, `SelectingGateways` or `RegisteringWithGateways`
- **THEN** a new `Connecting` state is published whose `EstablishConnectionState` is the same-named variant; `RegisteredWithGateways` and `InterfaceUp` publish `EstablishConnectionState::ConnectingTunnel`, and `connection_data` carries the entry and exit gateway light info only once `RegisteredWithGateways` has been handled (or from the start when the attempt was entered with pre-selected gateways)

### Requirement: NYM-VPN-REQ-00337 — Tunnel health is verified before Connected and failures are blamed on the responsible gateway
The system SHALL, for WireGuard tunnels, poll the entry peer's stats for up to 10 s and, if its handshake never completes, send `EntryHandshakeFailed { entry_gateway_id }` and stop without blaming the exit; otherwise it SHALL poll the exit handshake for up to 10 s, then wait for both metadata endpoints to be reachable within 10 s (30 s when the exit handshake had not completed) and for the connectivity probe (ICMP, falling back to TCP) to report `Viable`, before sending `Up`; `Up` SHALL also be sent, without a `Viable` probe result, when both metadata endpoints are reachable and `should_treat_metadata_as_connect_viable` reports a recently healthy dual-leg metadata path. Mixnet tunnels SHALL skip the handshake and metadata checks. When the probe reports `Failed` (and the metadata-path health does not justify deferring) or the metadata endpoints are unreachable, the system SHALL send `ConnectionFailed { entry_gateway_id, exit_gateway_id, exit_handshake_completed }`; the `ConnectingState` SHALL then blacklist the exit gateway with `BlacklistReason::ConnectionFailed` and SHALL blacklist the entry gateway with `BlacklistReason::EntryBlamedForRepeatedFailures` once `EntryBlameTracker::record_failure` reports 2 consecutive pre-handshake failures through the same entry. A completed exit handshake or a successful `Up` SHALL clear the strike count.
- **Implementation**: `EntryBlameTracker::nym-vpn-core/crates/nym-vpn-lib/src/tunnel_state_machine/entry_blame.rs`
- **Implementation**: `EntryBlameTracker.record_failure::nym-vpn-core/crates/nym-vpn-lib/src/tunnel_state_machine/entry_blame.rs`
- **Implementation**: `EntryBlameTracker.clear::nym-vpn-core/crates/nym-vpn-lib/src/tunnel_state_machine/entry_blame.rs`
- **Implementation**: `TunnelHandle.get_entry_stats::nym-vpn-core/crates/nym-vpn-lib/src/tunnel_state_machine/tunnel/wireguard/connected_tunnel.rs`
- **Implementation**: `TunnelHandle.get_exit_stats::nym-vpn-core/crates/nym-vpn-lib/src/tunnel_state_machine/tunnel/wireguard/connected_tunnel.rs`
- **Implementation**: `AnyTunnelHandle.as_wireguard::nym-vpn-core/crates/nym-vpn-lib/src/tunnel_state_machine/tunnel/any_tunnel_handle.rs`

#### Scenario: NYM-VPN-SCE-01149 — Entry WireGuard handshake never completes
- **WHEN** the entry peer reports no handshake for 10 s
- **THEN** `EntryHandshakeFailed` is sent, the entry gateway is blacklisted with `BlacklistReason::EntryHandshakeFailed`, the exit gateway remains eligible, and the attempt ends with `Down` and no error reason

#### Scenario: NYM-VPN-SCE-01150 — Probe fails before the exit handshake ever completed
- **WHEN** `ConnectionFailed` arrives with `exit_handshake_completed: false` for entry gateway A twice in a row
- **THEN** the exit gateway of each attempt is blacklisted, and on the second event entry gateway A is blacklisted as well

#### Scenario: NYM-VPN-SCE-01151 — Entry changes between pre-handshake failures
- **WHEN** `ConnectionFailed` with `exit_handshake_completed: false` arrives for entry A and then for entry B
- **THEN** neither entry gateway is blacklisted and only the exits are

#### Scenario: NYM-VPN-SCE-01152 — Tunnel becomes viable
- **WHEN** both metadata endpoints report reachable and the probe reports `Viable`
- **THEN** `Up { tunnel_interface, connection_data }` is sent once, the entry strike count is cleared, and the state machine enters `Connected`

### Requirement: NYM-VPN-REQ-00338 — Gateway pairs are selected continuously according to settings, blacklist and independence rules
The system SHALL run a `GatewayProvider` whose `SelectionAlgorithm` continuously computes `SelectedGateways` into a stream buffered to at most 10 results, SHALL replace that stream whenever tunnel settings or the `use_bridges` flag passed with them change or a gateway is blacklisted, and SHALL expose `tentative_gateways` by peeking the stream for up to 100 ms. Selection SHALL: return `SameEntryAndExitGateway` when both points pin the same identity; use the `Wg` gateway list for WireGuard and the `MixnetEntry`/`MixnetExit` lists for mixnet; when `use_bridges` is set and the tunnel is WireGuard (never for mixnet), restrict entries to gateways offering the bridge transport selected by `transport_preference` (`Tls` → `TlsEnabled`, `Ssh` → `SshEnabled`, otherwise `QuicEnabled`) and return `EntryGatewayHasNoBridge` when an entry would be found only without that bridge filter; exclude blacklisted gateways, except that the blacklist SHALL NOT exclude an entry pinned by `Gateway` identity or an exit pinned by `Gateway` identity or `Address`; add `Exit` and `Residential` filters when `residential_exit` is set; require the exit to be independent of the entry per `GatewayIndependence` (distinct identity, and when enabled distinct ASN, distinct node family, non-overlapping ASN route); return `NeedsRelaxedIndependenceCriteria` when a pair exists only without the independence criteria; for an `Auto` entry point without a device location fall back to random entry ordering and send `GatewayProviderEvent::FallbackToRandomEntry`, and for an `Auto` exit point when neither the entry gateway's location nor a device location is available fall back to random exit ordering and send `GatewayProviderEvent::FallbackToRandomExit`, each event going to the `GatewayProviderEventSender` registered via `set_tunnel_monitor_event_sender` if one is registered; exclude gateways in the same jurisdiction as the device or entry when `exclude_user_country`/`exclude_entry_point_country` is set (same ISO code regardless of region, CN/TW/MO grouped) and otherwise order `Auto` entries by Haversine distance to the device and `Auto` exits by Haversine distance to the entry gateway (falling back to the device location); and load or create the WireGuard key pairs for both gateways from the `WireguardKeysDb`.
- **Implementation**: `GatewayProvider::nym-vpn-core/crates/nym-vpn-lib/src/tunnel_state_machine/tunnel/gateway_provider/mod.rs`
- **Implementation**: `GatewayProvider.tentative_gateways::nym-vpn-core/crates/nym-vpn-lib/src/tunnel_state_machine/tunnel/gateway_provider/mod.rs`
- **Implementation**: `GatewayProvider.blacklisted_gateways::nym-vpn-core/crates/nym-vpn-lib/src/tunnel_state_machine/tunnel/gateway_provider/mod.rs`
- **Implementation**: `GatewayProvider.set_tunnel_monitor_event_sender::nym-vpn-core/crates/nym-vpn-lib/src/tunnel_state_machine/tunnel/gateway_provider/mod.rs`
- **Implementation**: `GatewayProviderEvent::nym-vpn-core/crates/nym-vpn-lib/src/tunnel_state_machine/tunnel/gateway_provider/mod.rs`
- **Implementation**: `SelectionAlgorithm::nym-vpn-core/crates/nym-vpn-lib/src/tunnel_state_machine/tunnel/gateway_provider/algorithm.rs`
- **Implementation**: `SelectAndSend::nym-vpn-core/crates/nym-vpn-lib/src/tunnel_state_machine/tunnel/gateway_provider/algorithm.rs`
- **Implementation**: `SelectedGateways::nym-vpn-core/crates/nym-vpn-lib/src/tunnel_state_machine/tunnel/gateway_provider/selector.rs`
- **Implementation**: `GatewayWithKeys::nym-vpn-core/crates/nym-vpn-lib/src/tunnel_state_machine/tunnel/gateway_provider/selector.rs`
- **Implementation**: `OrderingCriteria::nym-vpn-core/crates/nym-vpn-lib/src/tunnel_state_machine/tunnel/gateway_provider/selector.rs`
- **Implementation**: `select_entry::nym-vpn-core/crates/nym-vpn-lib/src/tunnel_state_machine/tunnel/gateway_provider/selector.rs`
- **Implementation**: `select_exit::nym-vpn-core/crates/nym-vpn-lib/src/tunnel_state_machine/tunnel/gateway_provider/selector.rs`
- **Implementation**: `GatewayProviderError::nym-vpn-core/crates/nym-vpn-lib/src/tunnel_state_machine/tunnel/gateway_provider/error.rs`
- **Implementation**: `same_jurisdiction::nym-vpn-core/crates/nym-vpn-lib/src/tunnel_state_machine/tunnel/gateway_provider/geo_ip.rs`
- **Implementation**: `closest_gateway::nym-vpn-core/crates/nym-vpn-lib/src/tunnel_state_machine/tunnel/gateway_provider/geo_ip.rs`

#### Scenario: NYM-VPN-SCE-01153 — Same gateway pinned for entry and exit
- **WHEN** both `entry_point` and `exit_point` are `Gateway { identity }` with the same identity
- **THEN** selection returns `GatewayProviderError::SameEntryAndExitGateway` and the state machine maps it to `ErrorStateReason::SameEntryAndExitGateway`

#### Scenario: NYM-VPN-SCE-01154 — Only a non-independent pair exists
- **WHEN** the only two available gateways share an ASN and `gateway_independence` is active with `different_asn`
- **THEN** selection returns `NeedsRelaxedIndependenceCriteria` and `tentative_gateways` reports `TentativeGateways::NeedsRelaxedIndependenceCriteria`

#### Scenario: NYM-VPN-SCE-01155 — Auto entry without a known location
- **WHEN** `entry_point` is `Auto` and no device location has been obtained
- **THEN** selection does not fail on that account; entries are ordered randomly and `GatewayProviderEvent::FallbackToRandomEntry` is sent to the registered `GatewayProviderEventSender`, if any

#### Scenario: NYM-VPN-SCE-01156 — Blacklisting a gateway refreshes the selection stream
- **WHEN** `add_blacklisted_gateway` is called with an identity and reason
- **THEN** the identity is added to the shared `BlacklistedGateways`, a warning is logged, and a new selection stream is requested with the latest settings and `use_bridges` flag so subsequent selections exclude it

#### Scenario: NYM-VPN-SCE-01681 — Bridges requested but no entry offers the bridge
- **WHEN** `use_bridges` is set for a WireGuard tunnel and entries qualify only when the bridge filter derived from `transport_preference` is removed
- **THEN** selection returns `GatewayProviderError::EntryGatewayHasNoBridge`

### Requirement: NYM-VPN-REQ-00339 — Control-plane networking and geo-location queries are gated by tunnel state
The system SHALL pause the discovery refresher, raise the account controller's VPN-API firewall flag, pause the gateway cache and deactivate geo-location queries when networking is disallowed, and reverse the first three when networking is allowed. Networking SHALL be disallowed on entering `Disconnecting`, on entering `Connecting` on desktop until the API hostnames are resolved and the firewall exceptions applied, on entering `Offline { reconnect: true }`, and on desktop in `Error` when no API endpoints were resolved; it SHALL be allowed in `Disconnected`, in `Offline { reconnect: false }`, in `Connecting` after resolution (immediately on mobile), on desktop in `Error` when resolved API endpoints exist, on iOS always in `Error`, and on Android in `Error` when a blocking placeholder or retained tun covers the device. Geo-location SHALL be fetched through a `GeoIpFetcher` on an hourly timer and additionally whenever querying becomes permitted, only while both the user preference (`enable_geo_location`) and the state-driven activation flag permit querying, SHALL be deactivated before tunnels start and reactivated in `Disconnected` and in `Error` with resolved endpoints, and the selection algorithm SHALL wait at most 5 s for the initial location before proceeding without one.
- **Implementation**: `GatewayProvider.set_active_geo_location::nym-vpn-core/crates/nym-vpn-lib/src/tunnel_state_machine/tunnel/gateway_provider/mod.rs`
- **Implementation**: `GatewayProvider.set_gateway_cache_paused::nym-vpn-core/crates/nym-vpn-lib/src/tunnel_state_machine/tunnel/gateway_provider/mod.rs`
- **Implementation**: `GatewayProvider.replace_gateway_client::nym-vpn-core/crates/nym-vpn-lib/src/tunnel_state_machine/tunnel/gateway_provider/mod.rs`
- **Implementation**: `QueryControl::nym-vpn-core/crates/nym-vpn-lib/src/tunnel_state_machine/tunnel/gateway_provider/geo_ip.rs`
- **Implementation**: `QueryControl.do_not_query::nym-vpn-core/crates/nym-vpn-lib/src/tunnel_state_machine/tunnel/gateway_provider/geo_ip.rs`
- **Implementation**: `GeoIpFetcher::nym-vpn-core/crates/nym-vpn-lib/src/tunnel_state_machine/tunnel/gateway_provider/geo_ip.rs`
- **Implementation**: `GeoIpProvider.initial_location::nym-vpn-core/crates/nym-vpn-lib/src/tunnel_state_machine/tunnel/gateway_provider/geo_ip.rs`
- **Implementation**: `GeoIpProvider.new_location::nym-vpn-core/crates/nym-vpn-lib/src/tunnel_state_machine/tunnel/gateway_provider/geo_ip.rs`

#### Scenario: NYM-VPN-SCE-01157 — Entering Disconnecting
- **WHEN** `DisconnectingState` is entered
- **THEN** `DiscoveryRefresherCommand::Pause(true)` is sent, the account controller is told the VPN-API firewall is up, geo-location is deactivated and the gateway cache is paused

#### Scenario: NYM-VPN-SCE-01158 — Error state without resolved API endpoints
- **WHEN** `ErrorState` is entered on desktop and no API endpoints were resolved earlier
- **THEN** a warning that API communication will be blocked is logged and networking remains disallowed

#### Scenario: NYM-VPN-SCE-01159 — Geo-location disabled by the user
- **WHEN** `gateway_selection_algorithm_config.enable_geo_location` is false
- **THEN** `QueryControl::do_not_query` is true, any in-flight fetch is aborted, and selection proceeds with no device location

#### Scenario: NYM-VPN-SCE-01160 — Initial location arrives late
- **WHEN** the geo-IP fetch has not delivered a location within 5 s of the selection algorithm starting
- **THEN** a warning is logged and gateway selection runs with `device_location = None` until a location arrives

### Requirement: NYM-VPN-REQ-00340 — Each state owns the desktop firewall policy, DNS configuration and routes
The system SHALL, on Linux, macOS and Windows, apply `FirewallPolicy::Connecting` while connecting (allowing entry gateway WebSocket and LP endpoints, the WireGuard entry endpoint when bridges are disabled, bridge endpoints when enabled, resolved API endpoints and the default DNS servers), `FirewallPolicy::Connected` once connected (allowing the tunnel interface, entry and exit gateway WebSocket endpoints, the WireGuard entry endpoint or bridge remote endpoint, and the DNS servers from `allowed_dns_endpoints`), and `FirewallPolicy::Blocked` in `Error` and `Offline { reconnect: true }` (allowing only LAN when `allow_lan` and the resolved API endpoints), and SHALL reset the policy in `Disconnected` and `Offline { reconnect: false }`. IPv6 endpoints SHALL be included only when `enable_ipv6` is set. In `Connected` the system SHALL enable the local filtering resolver to forward to `resolver_config` (defaults, or the custom servers, filtered to IPv4 unless IPv6 is enabled), SHALL on Linux and Windows point the exit tunnel interface DNS at the filtering resolver, and SHALL on macOS point the `lo` interface at the filtering resolver while connecting and in error. Routes SHALL be installed from a `RoutingConfig` (`Mixnet`, `Wireguard`, `WireguardNetstack`) as a `0.0.0.0/0` default route plus `::/0` when IPv6 is enabled through the exit device, with per-gateway routes for the multihop WireGuard case, and SHALL be removed before disconnecting or reconnecting.
- **Implementation**: `BlockedPolicyParameters::nym-vpn-core/crates/nym-vpn-lib/src/tunnel_state_machine/states/error_state.rs`
- **Implementation**: `BlockedPolicyParameters.as_policy::nym-vpn-core/crates/nym-vpn-lib/src/tunnel_state_machine/states/error_state.rs`
- **Implementation**: `RouteHandler::nym-vpn-core/crates/nym-vpn-lib/src/tunnel_state_machine/route_handler.rs`
- **Implementation**: `RouteHandler.remove_routes::nym-vpn-core/crates/nym-vpn-lib/src/tunnel_state_machine/route_handler.rs`
- **Implementation**: `RoutingConfig::nym-vpn-core/crates/nym-vpn-lib/src/tunnel_state_machine/route_handler.rs`
- **Implementation**: `DnsHandlerHandle::nym-vpn-core/crates/nym-vpn-lib/src/tunnel_state_machine/dns_handler.rs`
- **Implementation**: `DnsHandlerHandle.set::nym-vpn-core/crates/nym-vpn-lib/src/tunnel_state_machine/dns_handler.rs`
- **Implementation**: `DnsHandlerHandle.reset::nym-vpn-core/crates/nym-vpn-lib/src/tunnel_state_machine/dns_handler.rs`
- **Implementation**: `DnsHandlerHandle.reset_before_interface_removal::nym-vpn-core/crates/nym-vpn-lib/src/tunnel_state_machine/dns_handler.rs`
- **Implementation**: `DnsOptionsResolver.resolver_config::nym-vpn-core/crates/nym-vpn-lib/src/tunnel_state_machine/dns_options_resolver.rs`
- **Implementation**: `DnsOptionsResolver.allowed_dns_endpoints::nym-vpn-core/crates/nym-vpn-lib/src/tunnel_state_machine/dns_options_resolver.rs`
- **Implementation**: `DnsOptionsResolver.allowed_default_dns_endpoints::nym-vpn-core/crates/nym-vpn-lib/src/tunnel_state_machine/dns_options_resolver.rs`

#### Scenario: NYM-VPN-SCE-01161 — Connected policy includes both gateways' WebSocket endpoints
- **WHEN** `ConnectedState` is entered on desktop with entry and exit gateways that announce WS/WSS ports
- **THEN** the `FirewallPolicy::Connected` peer endpoints contain a TCP endpoint for every IP/port combination of both gateways (falling back to port 80 when neither port is announced)

#### Scenario: NYM-VPN-SCE-01162 — Custom DNS with IPv6 disabled
- **WHEN** `dns` is `Custom([1.1.1.1, 2606:4700::1111])` and `enable_ipv6` is false
- **THEN** `resolver_config` and `allowed_dns_endpoints` contain only `1.1.1.1` (UDP and TCP port 53) and the IPv6 server is dropped

#### Scenario: NYM-VPN-SCE-01163 — Firewall policy cannot be applied when entering Connected
- **WHEN** applying `FirewallPolicy::Connected` fails
- **THEN** the state machine enters `Disconnecting { after_disconnect: Error }` and then `Error(SetFirewallPolicy)`

#### Scenario: NYM-VPN-SCE-01164 — Intentional disconnect resets the environment
- **WHEN** `DisconnectedState` is entered
- **THEN** DNS is reset, the firewall policy is reset, the shared DNS resolver's pre-resolve table is cleared, and the SOCKS5 proxy is told the tunnel addresses are `None`

### Requirement: NYM-VPN-REQ-00341 — Loss of connectivity and tunnel teardown are handled through Offline and Disconnecting
The system SHALL react to a connectivity change reporting offline by entering `Offline { reconnect: false }` from `Disconnected`, and by disconnecting with an `Offline { reconnect: true, gateways }` action from `Connecting` or `Connected`; `Connecting::enter` while offline SHALL go straight to `Offline { reconnect: true }`. When connectivity returns, `Offline` SHALL enter `Connecting` with `retry_attempt` 0 and the remembered gateways when `reconnect` is set, and `Disconnected` otherwise. `DisconnectingState` SHALL abort the status listener, cancel the `TunnelMonitorHandle`, await its `Tombstone`, and then perform the pending action (`Nothing` to `Disconnected`, `Reconnect` to `Connecting`, `Offline` to `Offline`, `Error` to `Error`); the `Tombstone` SHALL carry the no-longer-used tun devices (and, on Windows, the WireGuard instances that own their adapters) so they are dropped only after routes are reset. On shutdown, `Disconnecting` SHALL wait for the tunnel to exit and then enter `Disconnected`, and the state machine loop SHALL finish by stopping the SOCKS5 proxy, DNS handler, route manager, filtering resolver and ad-blocker.
- **Implementation**: `OfflineState::nym-vpn-core/crates/nym-vpn-lib/src/tunnel_state_machine/states/offline_state.rs`
- **Implementation**: `DisconnectingState::nym-vpn-core/crates/nym-vpn-lib/src/tunnel_state_machine/states/disconnecting_state.rs`
- **Implementation**: `TunnelMonitorHandle.cancel::nym-vpn-core/crates/nym-vpn-lib/src/tunnel_state_machine/tunnel_monitor.rs`
- **Implementation**: `TunnelMonitorHandle.wait::nym-vpn-core/crates/nym-vpn-lib/src/tunnel_state_machine/tunnel_monitor.rs`
- **Implementation**: `Tombstone::nym-vpn-core/crates/nym-vpn-lib/src/tunnel_state_machine/tunnel/tombstone.rs`
- **Implementation**: `Tombstone.with_tun_device::nym-vpn-core/crates/nym-vpn-lib/src/tunnel_state_machine/tunnel/tombstone.rs`
- **Implementation**: `Tombstone.with_tun_devices::nym-vpn-core/crates/nym-vpn-lib/src/tunnel_state_machine/tunnel/tombstone.rs`
- **Implementation**: `Tombstone.with_wg_instances::nym-vpn-core/crates/nym-vpn-lib/src/tunnel_state_machine/tunnel/tombstone.rs`
- **Implementation**: `AnyTunnelHandle::nym-vpn-core/crates/nym-vpn-lib/src/tunnel_state_machine/tunnel/any_tunnel_handle.rs`
- **Implementation**: `AnyTunnelHandle.cancel::nym-vpn-core/crates/nym-vpn-lib/src/tunnel_state_machine/tunnel/any_tunnel_handle.rs`
- **Implementation**: `AnyTunnelHandle.wait::nym-vpn-core/crates/nym-vpn-lib/src/tunnel_state_machine/tunnel/any_tunnel_handle.rs`

#### Scenario: NYM-VPN-SCE-01165 — Network drops while connected
- **WHEN** the connectivity handle reports offline in `Connected`
- **THEN** the state machine enters `Disconnecting { after_disconnect: Offline }` and then `Offline { reconnect: true }` remembering the current `SelectedGateways`

#### Scenario: NYM-VPN-SCE-01166 — Network returns with reconnect armed
- **WHEN** the connectivity handle reports online in `Offline { reconnect: true }`
- **THEN** the state machine enters `Connecting` with `retry_attempt` 0 and the remembered gateways (or `None` if the entry point, exit point or QUIC setting changed meanwhile)

#### Scenario: NYM-VPN-SCE-01167 — Network returns with reconnect disarmed
- **WHEN** the connectivity handle reports online in `Offline { reconnect: false }`
- **THEN** the state machine enters `Disconnected`

#### Scenario: NYM-VPN-SCE-01168 — Mixnet tunnel join fails during teardown
- **WHEN** `AnyTunnelHandle::wait` cannot join the mixnet processor task
- **THEN** an error is logged and an empty `Tombstone` is returned so the state machine still completes the disconnect

### Requirement: NYM-VPN-REQ-00342 — Internal errors are mapped to public error-state reasons or trigger a retry
The system SHALL convert a failed connection attempt into an `ErrorStateReason` and enter `Error` when one is defined, and SHALL otherwise treat the failure as retryable per the reconnect policy. Defined mappings include: `AddRoutes` to `SetRouting`; `SetDns` to `SetDns`; `SetFirewallPolicy` to `SetFirewallPolicy`; `CreateTunDevice`, `GetTunDeviceName`, `SetTunDeviceIpv6Addr`, `SetupWintunAdapter` and `LocateTunDevice` to `TunDevice`; `ConfigureTunnelProvider` to `TunnelProvider`; `Ipv6Unavailable` to `Ipv6Unavailable`; `SameEntryAndExitGateway` to `SameEntryAndExitGateway`; `EntryGatewayUnavailable`/`ExitGatewayUnavailable` to `InvalidEntryGatewayIdentity`/`InvalidExitGatewayIdentity` when the directory error is `NoMatchingGateway` or `GatewayFilteredOut` and to `PerformantEntryGatewayUnavailable`/`PerformantExitGatewayUnavailable` otherwise; `NeedsRelaxedIndependenceCriteria` and `NeedsDeviceLocation` to the same-named reasons; a non-retryable bandwidth error on the entry or exit gateway, or a registration error after a credential was sent, to `CredentialWastedOnEntryGateway`/`CredentialWastedOnExitGateway`; `TicketbookFetchFailed` to `CredentialFetchingFailed`; `TicketbooksUnavailable` to `NoCredentialAvailable`; and account controller states `NoAccountStored`, `AccountStatusNotActive`, `BandwidthExceeded`, `InactiveSubscription` and `MaxDeviceReached` to `DeviceLoggedOut`, `InactiveAccount`, `BandwidthExceeded`, `InactiveSubscription` and `MaxDevicesReached`. `MixnetClient`, `Wireguard`, `Transport`, `Cancelled`, `NoIpAddressAnnounced` and `LookupGateways` errors SHALL have no reason and therefore retry.
- **Implementation**: `Error::nym-vpn-core/crates/nym-vpn-lib/src/tunnel_state_machine/tunnel/mod.rs`
- **Implementation**: `Error::nym-vpn-core/crates/nym-vpn-lib/src/tunnel_state_machine/account.rs`
- **Implementation**: `Error::nym-vpn-core/crates/nym-vpn-lib/src/tunnel_state_machine/route_handler.rs`
- **Implementation**: `Error::nym-vpn-core/crates/nym-vpn-lib/src/tunnel_state_machine/dns_handler.rs`
- **Implementation**: `GatewayProviderError::nym-vpn-core/crates/nym-vpn-lib/src/tunnel_state_machine/tunnel/gateway_provider/error.rs`

#### Scenario: NYM-VPN-SCE-01169 — Pinned entry gateway is blacklisted or unknown
- **WHEN** selection fails with `EntryGatewayUnavailable(GatewayFilteredOut)` or `EntryGatewayUnavailable(NoMatchingGateway)`
- **THEN** the state machine enters `Error(InvalidEntryGatewayIdentity)`

#### Scenario: NYM-VPN-SCE-01170 — No performant exit gateway
- **WHEN** selection fails with `ExitGatewayUnavailable` carrying any other directory error
- **THEN** the state machine enters `Error(PerformantExitGatewayUnavailable)`

#### Scenario: NYM-VPN-SCE-01171 — Account has no stored credentials
- **WHEN** waiting for account readiness fails with `AccountControllerError::NoAccountStored`
- **THEN** the state machine enters `Error(DeviceLoggedOut)`

#### Scenario: NYM-VPN-SCE-01172 — WireGuard runtime error
- **WHEN** the tunnel monitor fails with `tunnel::Error::Wireguard`
- **THEN** no error reason is produced, `Down { error_state_reason: None }` is sent, and the reconnect policy decides between retry and `ConnectionAttemptsExceeded`

### Requirement: NYM-VPN-REQ-00343 — WireGuard and mixnet tunnels are started in the platform-appropriate mode with bridge and mobile handling
The system SHALL start mixnet tunnels on a single tun device (MTU from `mixnet_tunnel_options.mtu`, else the detected route MTU on Linux/Windows, else 1500 on desktop and 1280 on mobile) and SHALL start WireGuard two-hop tunnels either in `TunTun` mode (two devices, default on desktop) or `Netstack` mode (one device with an in-tunnel UDP forwarder and a TCP proxy to the in-tunnel metadata endpoint, default on iOS and Android). The entry peer's allowed IPs SHALL be limited to the exit endpoint and the in-tunnel metadata endpoint, while the exit peer's allowed IPs SHALL be the specific set of networks that `allowed_ips` derives from the tunnel constants; Amnezia obfuscation SHALL be applied to the entry peer only when bridges are disabled. When `bridges_enabled` the system SHALL connect a bridge transport using only the IPv4 bridge addresses with a 10 s connect timeout, launch a local UDP forwarder with a 21 s initial timeout, and use the forwarder's listen address as the effective entry endpoint (and the bridge remote address for firewall and routing). On iOS the entry endpoint SHALL be re-resolved with DNS64 and peers updated on default-path changes; on Windows the entry socket SHALL be rebound on default-route changes; on Android a `DnsFilterProxy` SHALL answer NXDOMAIN for blocked DNS queries when ad-blocking is enabled. On Android the system SHALL keep a blocking placeholder interface (addresses `169.254.0.10` and `fdcc:9fc0:e75a:53c3:fa25:241f:21c0:70d0`, MTU 1280, VPN app excluded) installed during `Connecting`, `Error` and `Offline`, SHALL retain the previous live tun when the placeholder cannot be installed, SHALL publish `ErrorStateReason::TunnelProvider` when the device is left uncovered, and SHALL release the placeholder on `Connected` or `Disconnected`; iOS SHALL apply equivalent blocking network settings in `Error`.
- **Implementation**: `ConnectedTunnel::nym-vpn-core/crates/nym-vpn-lib/src/tunnel_state_machine/tunnel/wireguard/connected_tunnel.rs`
- **Implementation**: `TunnelOptions::nym-vpn-core/crates/nym-vpn-lib/src/tunnel_state_machine/tunnel/wireguard/connected_tunnel.rs`
- **Implementation**: `TunTunTunnelOptions::nym-vpn-core/crates/nym-vpn-lib/src/tunnel_state_machine/tunnel/wireguard/connected_tunnel.rs`
- **Implementation**: `NetstackTunnelOptions::nym-vpn-core/crates/nym-vpn-lib/src/tunnel_state_machine/tunnel/wireguard/connected_tunnel.rs`
- **Implementation**: `TunnelHandle::nym-vpn-core/crates/nym-vpn-lib/src/tunnel_state_machine/tunnel/wireguard/connected_tunnel.rs`
- **Implementation**: `TunnelHandle::nym-vpn-core/crates/nym-vpn-lib/src/tunnel_state_machine/tunnel/mixnet/connected_tunnel.rs`
- **Implementation**: `ConnectionData::nym-vpn-core/crates/nym-vpn-lib/src/tunnel_state_machine/tunnel/wireguard/mod.rs`
- **Implementation**: `ConnectionData.effective_entry_endpoint::nym-vpn-core/crates/nym-vpn-lib/src/tunnel_state_machine/tunnel/wireguard/mod.rs`
- **Implementation**: `ConnectionData.effective_remote_entry_endpoint::nym-vpn-core/crates/nym-vpn-lib/src/tunnel_state_machine/tunnel/wireguard/mod.rs`
- **Implementation**: `MetadataEvent::nym-vpn-core/crates/nym-vpn-lib/src/tunnel_state_machine/tunnel/wireguard/mod.rs`
- **Implementation**: `allowed_ips::nym-vpn-core/crates/nym-vpn-lib/src/tunnel_state_machine/tunnel/wireguard/allowed_ips.rs`
- **Implementation**: `filter_bridge_params_ipv4_only::nym-vpn-core/crates/nym-vpn-lib/src/tunnel_state_machine/tunnel/transports/mod.rs`
- **Implementation**: `DnsFilterProxy::nym-vpn-core/crates/nym-vpn-lib/src/tunnel_state_machine/tunnel/wireguard/dns_filter_proxy.rs`
- **Implementation**: `Error::nym-vpn-core/crates/nym-vpn-lib/src/tunnel_state_machine/tunnel/wireguard/dns64.rs`
- **Implementation**: `blocking_tunnel_settings::nym-vpn-core/crates/nym-vpn-lib/src/tunnel_state_machine/blocking_tun.rs`
- **Implementation**: `get_tun_name::nym-vpn-core/crates/nym-vpn-lib/src/tunnel_state_machine/tun_name.rs`
- **Implementation**: `set_ipv6_addr::nym-vpn-core/crates/nym-vpn-lib/src/tunnel_state_machine/tun_ipv6.rs`
- **Implementation**: `WintunAdapterConfig::nym-vpn-core/crates/nym-vpn-lib/src/tunnel_state_machine/wintun.rs`
- **Implementation**: `setup_wintun_adapter::nym-vpn-core/crates/nym-vpn-lib/src/tunnel_state_machine/wintun.rs`
- **Implementation**: `SetupWintunAdapterError::nym-vpn-core/crates/nym-vpn-lib/src/tunnel_state_machine/wintun.rs`

#### Scenario: NYM-VPN-SCE-01173 — Bridges enabled for a WireGuard tunnel
- **WHEN** `wireguard_tunnel_options.enable_bridges` is true and the entry gateway announces bridge parameters
- **THEN** only IPv4 bridge addresses are tried, the entry WireGuard endpoint becomes the local UDP forwarder's listen address, the firewall allows the bridge remote endpoints instead of the WireGuard entry endpoint, and no Amnezia configuration is applied to the entry peer

#### Scenario: NYM-VPN-SCE-01174 — Entry gateway announces bridges but none are configured
- **WHEN** bridges are enabled and the selected entry gateway has no bridge parameters
- **THEN** starting the tunnel fails with a `TransportError` configuration error, which has no error-state reason and is retried

#### Scenario: NYM-VPN-SCE-01175 — Android blocking cover cannot be installed before reconnect
- **WHEN** `Disconnecting` finishes with a `Reconnect` action on Android and configuring the blocking placeholder through the tunnel provider fails
- **THEN** the previous tun device is retained and the state machine enters `Error(TunnelProvider)` instead of `Connecting`

#### Scenario: NYM-VPN-SCE-01176 — Ad-blocking on Android
- **WHEN** a WireGuard netstack tunnel is started on Android with `enable_ad_blocking` set
- **THEN** wireguard-go is given the `DnsFilterProxy` socket instead of the tun device, and DNS queries for blocked domains receive an NXDOMAIN response written back to the tun device

### Requirement: NYM-VPN-REQ-00478 — The Error state takes precedence over connectivity changes and is only left by explicit command
The system SHALL NOT subscribe the `Error` state to connectivity-change notifications: unlike `Disconnected`, `Connecting`, `Connected` and `Offline`, which all select on the connectivity handle's change stream and react immediately to a transition, `ErrorState::handle_event` SHALL only query current connectivity synchronously, and only while handling an explicit `TunnelCommand::Connect` or `Disconnect`, to decide whether the destination is `Connecting`/`Disconnected` or `Offline`. Consequently the device losing or regaining physical connectivity while the state machine is in `Error` SHALL NOT by itself cause any state transition.
- **Implementation**: `ErrorState::nym-vpn-core/crates/nym-vpn-lib/src/tunnel_state_machine/states/error_state.rs`
- **Implementation**: `ErrorState.handle_event::nym-vpn-core/crates/nym-vpn-lib/src/tunnel_state_machine/states/error_state.rs`

#### Scenario: NYM-VPN-SCE-01569 — Connectivity drops while in the Error state
- **WHEN** the connectivity handle reports offline while the state machine is in `Error`
- **THEN** the state machine remains in `Error` with the same reason, with no `TunnelEvent::NewState` published

#### Scenario: NYM-VPN-SCE-01570 — Connectivity flaps repeatedly while in the Error state
- **WHEN** the connectivity handle reports offline and then online again several times while no command is received in `Error`
- **THEN** each report is ignored and the state machine only leaves `Error` once a `Connect` or `Disconnect` command arrives, at which point that command's handler queries connectivity at that moment to choose between `Connecting`/`Disconnected` and `Offline`

### Requirement: NYM-VPN-REQ-00479 — The Error state accepts Block and settings updates without reconnecting
The system SHALL handle `TunnelCommand::Block(reason)` while already in `Error` by re-entering `ErrorState::enter` with the new reason, replacing the previously published reason and re-running its platform network setup (firewall policy, DNS/filtering-resolver and Android/iOS cover logic) for the new reason.
The system SHALL handle `TunnelCommand::SetTunnelSettings` while in `Error` the same way it does in `Connecting`/`Connected` for fields that do not require a reconnect — recomputing the settings diff, ignoring an empty diff, refreshing the default DNS servers when the default DNS setting changes, applying split-tunnel-path and geo-exclusion changes on macOS and Windows, starting or stopping the SOCKS5 proxy or updating its excluded countries, toggling ad-blocking in place regardless of platform, and re-applying the desktop `FirewallPolicy::Blocked` with the new `allow_lan` value — but SHALL NOT trigger a reconnect for any field, since no tunnel attempt is in progress while blocked.
- **Implementation**: `ErrorState.handle_event::nym-vpn-core/crates/nym-vpn-lib/src/tunnel_state_machine/states/error_state.rs`
- **Implementation**: `BlockedPolicyParameters::nym-vpn-core/crates/nym-vpn-lib/src/tunnel_state_machine/states/error_state.rs`

#### Scenario: NYM-VPN-SCE-01571 — Block received while already in Error
- **WHEN** `TunnelCommand::Block(reason)` is received while the state machine is in `Error(SetRouting)`
- **THEN** the state machine re-enters `Error` with the new reason, and the firewall/DNS/cover setup for `ErrorState::enter` runs again for that reason

#### Scenario: NYM-VPN-SCE-01572 — Allow-LAN toggled while in Error
- **WHEN** `SetTunnelSettings` changes only `allow_lan` while the state machine is in `Error` on a desktop platform
- **THEN** the `Blocked` firewall policy is re-applied with the new `allow_lan` value and the state remains `Error` with the same reason

#### Scenario: NYM-VPN-SCE-01573 — Ad-blocking toggled while in Error
- **WHEN** `SetTunnelSettings` changes only `enable_ad_blocking` while the state machine is in `Error`
- **THEN** the ad-blocker is toggled in place on every platform, including Android, and no reconnect is triggered

#### Scenario: NYM-VPN-SCE-01682 — Default DNS changed while in Error
- **WHEN** `SetTunnelSettings` changes the default DNS setting while the state machine is in `Error`
- **THEN** the default DNS servers are refreshed, the state remains `Error` with the same reason, and no reconnect is triggered
