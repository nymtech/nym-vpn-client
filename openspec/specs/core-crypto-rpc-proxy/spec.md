# crypto-rpc-proxy

## Purpose

The `socks5` service module of `nym-vpn-lib` implements "wallet mode": a local SOCKS5 and
optional HTTP-RPC proxy that lets crypto-wallet clients (e.g. MetaMask) send RPC requests over
the Nym mixnet to an Exit Gateway's SOCKS5 network requester, hiding the user's real IP from the
RPC endpoint. It is independent of the `nym-socks5-proxy` crate (which implements geo-exclusion
routing for the always-on VPN tunnel) and of the dVPN tunnel's own mixnet client: it runs its own
lazily-initialized `Socks5MixnetClient` with a separate identity, sharing only the credential
store, and shuts itself down when idle or when the dVPN tunnel can already carry the traffic. The
`Socks5Service` is owned by `vpn_service`'s daemon actor, driven by `EnableSocks5`/`DisableSocks5`/
`GetSocks5Status` RPCs, and exposed to users through `nym-vpnc`'s `socks5` CLI subcommand and the
Tauri desktop app's wallet-mode panel.

## Requirements

### Requirement: NYM-VPN-REQ-00383 — Enabling the service validates listen addresses before starting the lazy wrapper
The system SHALL require a non-`None` SOCKS5 listen address in `Socks5EnableConfig`, SHALL reject
a listen address equal to the hardcoded internal Nym SDK address `127.0.0.1:1081`, and on success
SHALL spawn the `LazySocks5` wrapper task bound to the requested address, transition to
`Socks5State::Idle`, and optionally spawn an `HttpRpc` proxy task when an HTTP RPC listen address
was supplied, sharing one `CancellationToken` between both tasks.
- **Implementation**: `Socks5ServiceState.enable::nym-vpn-core/crates/nym-vpn-lib/src/service/socks5/mod.rs`
- **Implementation**: `Socks5Service.enable::nym-vpn-core/crates/nym-vpn-lib/src/service/socks5/mod.rs`
- **Implementation**: `Socks5EnableConfig::nym-vpn-core/crates/nym-vpn-lib/src/service/socks5/mod.rs`

#### Scenario: NYM-VPN-SCE-01306 — No SOCKS5 listen address supplied
- **WHEN** `Socks5EnableConfig.socks5_listen_address` is `None`
- **THEN** `enable` returns `Socks5Error::InvalidConfig("SOCKS5 listen address must be specified")` and no task is spawned

#### Scenario: NYM-VPN-SCE-01307 — Listen address collides with the internal SDK address
- **WHEN** `socks5_listen_address` is `127.0.0.1:1081`
- **THEN** `enable` returns `Socks5Error::InvalidConfig` naming the collision and no listener is bound

#### Scenario: NYM-VPN-SCE-01308 — Enable with only a SOCKS5 address
- **WHEN** `enable` is called with a valid `socks5_listen_address` and `http_rpc_proxy_listen_address: None`
- **THEN** the `LazySocks5` task is spawned, the state becomes `Idle`, and no `HttpRpc` task is started

### Requirement: NYM-VPN-REQ-00384 — Re-enabling is idempotent and self-heals from a finished or errored wrapper
The system SHALL, when `enable` is called while the state is `Idle` or `Connected` and the lazy
SOCKS5 task handle is still running, ignore the new configuration and return `Ok(())` without
restarting anything; when the handle has finished or the state is `Error`, it SHALL first run
`cleanup` (cancelling the shared token and awaiting both tasks) before applying the new
configuration.
- **Implementation**: `Socks5ServiceState.enable::nym-vpn-core/crates/nym-vpn-lib/src/service/socks5/mod.rs`
- **Implementation**: `Socks5ServiceState.cleanup::nym-vpn-core/crates/nym-vpn-lib/src/service/socks5/mod.rs`

#### Scenario: NYM-VPN-SCE-01309 — Duplicate enable while already running
- **WHEN** `enable` is called while `state` is `Idle` and `lazy_socks5_task` is not finished
- **THEN** the call logs "ignoring duplicate request", returns `Ok(())`, and the existing wrapper and listen addresses are left untouched

#### Scenario: NYM-VPN-SCE-01310 — Re-enable after an error
- **WHEN** `enable` is called while `state` is `Error`
- **THEN** `cleanup` runs first (cancelling the token and awaiting both task handles until they stop) and then a fresh `LazySocks5` wrapper is created

#### Scenario: NYM-VPN-SCE-01311 — Wrapper task already finished
- **WHEN** `enable` is called while `state` is `Idle` but `lazy_socks5_task.is_finished()` is true
- **THEN** the service logs "handle finished, cleaning up before re-enabling", calls `cleanup`, and proceeds to start a new wrapper

### Requirement: NYM-VPN-REQ-00385 — Exit gateway selection prefers the VPN's connected gateway when it supports SOCKS5
The system SHALL, for `ExitPoint::Country` and `ExitPoint::Region` requests, check whether the VPN
tunnel is `Connected` and its exit gateway supports SOCKS5 (a VPN-API SOCKS5 probe score, or a
fallback check of `nr_address` plus `can_connect`), and use that gateway directly when it does;
otherwise it SHALL fall back to `find_best_socks5_gateway` filtered by residential/exit settings.
For `ExitPoint::Random` and `ExitPoint::Auto` it SHALL always perform a fresh random selection,
ignoring the VPN's exit gateway, to preserve exit-side anonymity/rotation. The system SHALL reject
enabling when the finally-selected gateway has no `nr_address`.
- **Implementation**: `handle_enable_socks5::nym-vpn-core/crates/nym-vpn-lib/src/service/vpn_service.rs`
- **Implementation**: `handle_socks5_location::nym-vpn-core/crates/nym-vpn-lib/src/service/vpn_service.rs`
- **Implementation**: `socks5_lookup::nym-vpn-core/crates/nym-vpn-lib/src/service/vpn_service.rs`

#### Scenario: NYM-VPN-SCE-01312 — VPN connected to a SOCKS5-capable gateway
- **WHEN** `EnableSocks5Request.exit_point` is `Country { .. }` and the VPN tunnel is `Connected` to a gateway whose SOCKS5 probe score is present
- **THEN** `handle_socks5_location` returns that gateway's identity and directory lookup is skipped

#### Scenario: NYM-VPN-SCE-01313 — Random exit point ignores the VPN gateway
- **WHEN** `exit_point` is `Random` or `Auto`
- **THEN** a new random gateway is selected via `find_best_socks5_gateway(ExitPoint::Random, ..)` even if the VPN is connected to a SOCKS5-capable gateway

#### Scenario: NYM-VPN-SCE-01314 — Selected gateway lacks a Network Requester
- **WHEN** the gateway resolved from `exit_point` has `nr_address: None`
- **THEN** `handle_enable_socks5` returns `Socks5Error::GatewayNotSupported` and the SOCKS5 service is not started

### Requirement: NYM-VPN-REQ-00386 — The SOCKS5 mixnet client is a separate, lazily-initialized identity
The system SHALL keep the mixnet client uninitialized (`None`) until the first inbound connection
requires a fresh tunnel, SHALL then build it under an `init_mutex` in a sibling directory named
`<mixnet_data_path_name>_socks5` that is removed and recreated on every initialization (fresh
identity, no migrations), and SHALL start with a random Network Requester address (excluding the
VPN's own exit gateway identity) rather than reusing the gateway resolved at enable time, unless a
fixed `network_requester_address` was configured.
- **Implementation**: `LazySocks5.ensure_backend_started::nym-vpn-core/crates/nym-vpn-lib/src/service/socks5/lazy_socks5.rs`
- **Implementation**: `LazySocks5.build_mixnet_client::nym-vpn-core/crates/nym-vpn-lib/src/service/socks5/lazy_socks5.rs`
- **Implementation**: `LazySocks5.select_random_network_requester::nym-vpn-core/crates/nym-vpn-lib/src/service/socks5/lazy_socks5.rs`

#### Scenario: NYM-VPN-SCE-01315 — First connection triggers backend initialization
- **WHEN** `ensure_backend_started` runs for the first time
- **THEN** the old `<data>_socks5` directory (if any) is removed, a fresh one is created, `StoragePaths::new_from_dir` is used for identity keys, and `mixnet_client` is set once connected

#### Scenario: NYM-VPN-SCE-01316 — Random Network Requester selection scores candidates
- **WHEN** `network_requester_address` is `None` and `select_random_network_requester` runs
- **THEN** nodes are filtered to exclude the configured `vpn_exit_gateway_identity`, high-SOCKS5-score nodes are preferred, medium-score nodes are used only if no high-score node exists, and low/offline/unscored nodes are excluded

#### Scenario: NYM-VPN-SCE-01317 — VPN's entry gateway unavailable while WireGuard is active
- **WHEN** connecting with the VPN's entry gateway ID fails with a "no gateway with id" error while the tunnel is in WireGuard mode
- **THEN** `ensure_backend_started` returns an internal error naming the firewall constraint instead of falling back to a different entry gateway

#### Scenario: NYM-VPN-SCE-01318 — Entry gateway unavailable outside WireGuard mode
- **WHEN** the same failure occurs while the tunnel is not in WireGuard mode
- **THEN** the system rebuilds the client with no requested gateway (random entry selection) and retries once

### Requirement: NYM-VPN-REQ-00387 — Inbound connections are routed via the existing dVPN tunnel or a fresh mixnet tunnel by tunnel state
The system SHALL inspect the shared `TunnelState` for every accepted connection: when it is
`Connected` with `TunnelConnectionData::Mixnet`, it SHALL route via `route_via_existing_tunnel`
(parsing the SOCKS5 request locally and opening a direct `TcpStream` so DNS and transport reuse
the existing tunnel); when it is `Connected` with `Wireguard`, `Disconnected`, or `Error`, it SHALL
route via `route_via_new_tunnel` (its own lazily-initialized mixnet client proxied to the internal
Nym SDK SOCKS5 server); and when it is `Connecting`, `Disconnecting`, or `Offline`, it SHALL reject
the connection immediately with a SOCKS5 general-failure reply.
- **Implementation**: `LazySocks5.run::nym-vpn-core/crates/nym-vpn-lib/src/service/socks5/lazy_socks5.rs`
- **Implementation**: `LazySocks5.route_via_existing_tunnel::nym-vpn-core/crates/nym-vpn-lib/src/service/socks5/lazy_socks5.rs`
- **Implementation**: `LazySocks5.route_via_new_tunnel::nym-vpn-core/crates/nym-vpn-lib/src/service/socks5/lazy_socks5.rs`

#### Scenario: NYM-VPN-SCE-01319 — Mixnet tunnel already connected
- **WHEN** a connection is accepted while `TunnelState::Connected { connection_data }` has `TunnelConnectionData::Mixnet`
- **THEN** `route_via_existing_tunnel` handles the SOCKS5 handshake itself and connects the target directly, without touching the lazy mixnet client

#### Scenario: NYM-VPN-SCE-01320 — WireGuard tunnel connected
- **WHEN** a connection is accepted while the tunnel is `Connected` with `TunnelConnectionData::Wireguard`
- **THEN** `route_via_new_tunnel` is used, ensuring the lazy backend is started and proxying through the internal SOCKS5 server

#### Scenario: NYM-VPN-SCE-01321 — Tunnel mid-transition
- **WHEN** a connection is accepted while `TunnelState` is `Connecting`, `Disconnecting`, or `Offline`
- **THEN** `send_socks5_error` writes a SOCKS5 general-failure reply and the connection is dropped without spawning a handler task

### Requirement: NYM-VPN-REQ-00388 — The mixnet backend shuts down to conserve bandwidth when idle or when the dVPN tunnel can carry the traffic
The system SHALL run an idle-timeout monitor that shuts down the mixnet backend after
`idle_timeout` has elapsed with zero active connections, SHALL run a tunnel-state monitor that
shuts the backend down the moment the dVPN tunnel becomes `Connected` in mixnet mode (so
cover traffic is not duplicated) or reconnects in WireGuard mode while the SOCKS5 backend is
running (so it is rebuilt against the VPN's entry gateway), and SHALL, at the `Socks5Service`
level, auto-disable the whole service when the VPN tunnel becomes `Disconnected` or `Error` while
SOCKS5 was enabled.
- **Implementation**: `LazySocks5.monitor_idle_timeout::nym-vpn-core/crates/nym-vpn-lib/src/service/socks5/lazy_socks5.rs`
- **Implementation**: `LazySocks5.monitor_tunnel_state::nym-vpn-core/crates/nym-vpn-lib/src/service/socks5/lazy_socks5.rs`
- **Implementation**: `handle_tunnel_event::nym-vpn-core/crates/nym-vpn-lib/src/service/vpn_service.rs`

#### Scenario: NYM-VPN-SCE-01322 — Idle timeout elapses with no active connections
- **WHEN** `active_connections` stays at 0 for at least `config.idle_timeout` after the last connection closed
- **THEN** `monitor_idle_timeout` calls `shutdown_backend`, disconnecting the mixnet client and resetting `is_mixnet_running` to false

#### Scenario: NYM-VPN-SCE-01323 — dVPN becomes available in mixnet mode
- **WHEN** the shared tunnel state transitions into `Connected { Mixnet }` while the SOCKS5 backend is running
- **THEN** `monitor_tunnel_state` shuts the backend down immediately to avoid duplicate cover traffic

#### Scenario: NYM-VPN-SCE-01324 — VPN disconnects while SOCKS5 is enabled
- **WHEN** `handle_tunnel_event` observes `TunnelState::Disconnected` or `TunnelState::Error(_)` and `socks5_service.is_enabled()` is true
- **THEN** the daemon spawns a task calling `socks5_service.disable()`, logging "VPN disconnected, auto-disabling SOCKS5 proxy"

### Requirement: NYM-VPN-REQ-00389 — The active Network Requester rotates periodically without disrupting in-flight connections
When `network_requester_rotation_interval` is configured, the system SHALL check once a minute
whether the mixnet backend is running and the dVPN tunnel is connected in WireGuard mode, and once
the configured interval has elapsed with zero active connections it SHALL shut the backend down so
the next connection selects a fresh random Network Requester; a rotation check found with one or
more active connections SHALL be skipped and retried at the next interval tick without resetting
the elapsed timer's next-due time.
- **Implementation**: `LazySocks5.monitor_network_requester_rotation::nym-vpn-core/crates/nym-vpn-lib/src/service/socks5/lazy_socks5.rs`
- **Implementation**: `LazySocks5.rotate_network_requester::nym-vpn-core/crates/nym-vpn-lib/src/service/socks5/lazy_socks5.rs`

#### Scenario: NYM-VPN-SCE-01325 — Rotation due with no active connections
- **WHEN** `rotation_interval` has elapsed, `is_mixnet_running` is true, the tunnel is `Connected { Wireguard }`, and `active_connections` is 0
- **THEN** `rotate_network_requester` calls `shutdown_backend` and logs that the next connection will use a new Network Requester

#### Scenario: NYM-VPN-SCE-01326 — Rotation due but connections are active
- **WHEN** the rotation interval has elapsed but `active_connections() > 0`
- **THEN** rotation is skipped, a log records the active-connection count, and the backend keeps running unchanged

#### Scenario: NYM-VPN-SCE-01327 — Rotation disabled
- **WHEN** `network_requester_rotation_interval` is `None`
- **THEN** `monitor_network_requester_rotation` returns immediately without starting its check loop

### Requirement: NYM-VPN-REQ-00390 — An optional local HTTP RPC proxy fronts the SOCKS5 listener for clients that cannot use SOCKS5 directly
The system SHALL, when configured, bind an HTTP listener and build a `reqwest` client whose proxy
is the `socks5h://` URL of the `LazySocks5` public listen address, extract the true target URL
from the request's `p` query parameter, forward the method, headers (excluding `host`,
`connection`, and `content-length`), and body through that client, and relay the upstream response
back verbatim; a missing or unparseable `p` parameter SHALL be rejected before any request is
forwarded, and a failed forward SHALL yield a generic gateway error without leaking the underlying
error detail to the client.
- **Implementation**: `HttpRpc.start::nym-vpn-core/crates/nym-vpn-lib/src/service/socks5/http_rpc.rs`
- **Implementation**: `HttpRpc.handle_request::nym-vpn-core/crates/nym-vpn-lib/src/service/socks5/http_rpc.rs`
- **Implementation**: `HttpRpc.extract_target_url::nym-vpn-core/crates/nym-vpn-lib/src/service/socks5/http_rpc.rs`

#### Scenario: NYM-VPN-SCE-01328 — Missing target parameter
- **WHEN** an inbound HTTP request's query string has no `p` parameter
- **THEN** `handle_request` responds `400 Bad Request` with "Missing or invalid 'p' parameter" and never calls `forward_request`

#### Scenario: NYM-VPN-SCE-01329 — Valid RPC request forwarded
- **WHEN** a request arrives with `?p=<url-encoded target>` and a JSON-RPC body
- **THEN** the body and non-hop-by-hop headers are sent to the decoded target through the SOCKS5 proxy, and the upstream status, headers, and body are returned to the caller

#### Scenario: NYM-VPN-SCE-01330 — Upstream forward fails
- **WHEN** `forward_request` returns an error (timeout, connection error, or body read failure)
- **THEN** `handle_request` responds `502 Bad Gateway` with body "Proxy error" instead of propagating the underlying error

### Requirement: NYM-VPN-REQ-00391 — Service status and control are exposed consistently across the daemon, GRPC, and CLI
The system SHALL derive `Socks5Status.state` as `Connected` whenever the lazy wrapper reports
`is_mixnet_running() == true`, regardless of the last explicitly stored state, and SHALL otherwise
report the stored state; `Socks5Status` SHALL always include both `Socks5Settings.listen_address`
and `HttpRpcSettings.listen_address` and the live `active_connections` count. The `EnableSocks5`,
`DisableSocks5`, and `GetSocks5Status` RPCs SHALL be backed one-to-one by `handle_enable_socks5`,
`handle_disable_socks5`, and `handle_get_socks5_status`, and the `nym-vpnc socks5` CLI SHALL query
`GetSocks5Status` before sending `Enable` and refuse to send new settings when the service is not
`Disabled`.
- **Implementation**: `Socks5ServiceState.get_status::nym-vpn-core/crates/nym-vpn-lib/src/service/socks5/mod.rs`
- **Implementation**: `handle_get_socks5_status::nym-vpn-core/crates/nym-vpn-lib/src/service/vpn_service.rs`
- **Implementation**: `Command.execute::nym-vpn-core/crates/nym-vpnc/src/commands/socks5.rs`

#### Scenario: NYM-VPN-SCE-01331 — Status reflects a live wrapper over a stale stored state
- **WHEN** `get_status` is called while `is_mixnet_running().await` is true, even if the stored `state` field is still `Idle`
- **THEN** the returned `Socks5Status.state` is `Connected`

#### Scenario: NYM-VPN-SCE-01332 — CLI blocks re-enabling over an active session
- **WHEN** `nym-vpnc socks5 enable` runs and `GetSocks5Status` reports a state other than `Disabled`
- **THEN** the CLI returns an error telling the user to disable the proxy before changing settings, without sending `EnableSocks5`

#### Scenario: NYM-VPN-SCE-01333 — Status reports both listener addresses
- **WHEN** SOCKS5 was enabled with both a `socks5_listen_address` and an `http_rpc_proxy_listen_address`
- **THEN** `Socks5Status.socks5_settings.listen_address` and `Socks5Status.http_rpc_settings.listen_address` both carry the configured addresses
