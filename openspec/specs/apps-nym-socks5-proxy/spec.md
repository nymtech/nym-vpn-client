# nym-socks5-proxy

## Purpose

The `nym-socks5-proxy` crate is a SOCKS5 proxy that runs as a subprocess of the `nym-vpnd` daemon (spawned from `nym-vpn-lib`'s `socks5_proxy` module). It receives a `ProxyConfig` and subsequent control messages from the daemon as newline-delimited JSON on stdin, reports back with `ProxyMessage` lines on stdout, and listens for SOCKS5 TCP CONNECT requests on loopback. For each request it decides whether the destination should bypass the VPN tunnel via the host's default interface (geo-exclusion of selected countries such as CN and RU, by domain suffix or by IP range), be carried through the VPN tunnel, or be rejected because no tunnel can reach it. Geo-exclusion data files are seeded from built-in copies and refreshed periodically through `nym-file-updater`. The wire types are shared with the daemon through the `nym-socks5-proxy-ipc` crate.

## Requirements

### Requirement: NYM-VPN-REQ-00104 — Process bootstraps from a Configure message on stdin
The system SHALL read the first line from stdin, decode it as a `DaemonMessage`, and require it to be the `Configure` variant carrying a `ProxyConfig`; it SHALL then call `ProxyConfig::validate()` and, on any failure to receive, decode, or validate the configuration, or if shutdown is signalled before a line arrives, SHALL write a `ProxyMessage::Error` line to stdout and exit with a non-zero status. If the shared `FileUpdater` cannot be created the system SHALL write a `ProxyMessage::Error` prefixed "Failed to create file updater:" and exit with a non-zero status. Once the SOCKS5 listener is bound and the routing database is loaded, the system SHALL write a single `ProxyMessage::Ack` line to stdout to signal readiness to the daemon.
- **Implementation**: `main::nym-vpn-core/crates/nym-socks5-proxy/src/main.rs`
- **Implementation**: `read_initial_config::nym-vpn-core/crates/nym-socks5-proxy/src/main.rs`
- **Implementation**: `ProxyConfig.validate::nym-vpn-core/crates/nym-socks5-proxy-ipc/src/lib.rs`

#### Scenario: NYM-VPN-SCE-00355 — Valid Configure message received
- **WHEN** the first stdin line is `{"type":"Configure","data":{...}}` with a non-zero `listen_port`, existing `data_dir` and `log_dir`, non-empty `log_level`, and valid excluded country codes
- **THEN** the proxy initialises logging, binds the listener, and writes `{"type":"Ack"}` to stdout

#### Scenario: NYM-VPN-SCE-00356 — First message is not Configure
- **WHEN** the first stdin line decodes to `SetTunnelAddresses`, `SetExcludedCountries`, or `Terminate`
- **THEN** the proxy writes a `ProxyMessage::Error` whose message names the expected `Configure` variant and exits with an error

#### Scenario: NYM-VPN-SCE-00357 — Stdin closes before configuration arrives
- **WHEN** stdin reaches end-of-file before any line is read
- **THEN** the proxy writes a `ProxyMessage::Error` containing "Stdin closed before configuration was received" and exits with an error

#### Scenario: NYM-VPN-SCE-00358 — Configuration fails validation
- **WHEN** the received `ProxyConfig` has `listen_port` equal to 0, a `data_dir` or `log_dir` that is not an existing directory, an empty `log_level`, or an excluded country code that is not two uppercase ASCII letters
- **THEN** the proxy writes a `ProxyMessage::Error` prefixed with "Invalid configuration:" and exits with an error before binding any listener

### Requirement: NYM-VPN-REQ-00105 — Logs are written to a file under the configured log directory
The system SHALL create the file `nym-socks5-proxy.log` inside `ProxyConfig::log_dir` (truncating any existing file), SHALL write tracing output there without ANSI colour codes, and SHALL apply the filter `warn,nym_socks5_proxy=<log_level>,nym_file_updater=<log_level>` so that only the proxy and file-updater crates log at the configured level while all other crates are limited to `warn`. Failure to create the log file or initialise tracing SHALL be reported as a `ProxyMessage::Error` and cause the process to exit.
- **Implementation**: `init_tracing::nym-vpn-core/crates/nym-socks5-proxy/src/main.rs`

#### Scenario: NYM-VPN-SCE-00359 — Log level applied to own crates only
- **WHEN** `log_level` is `debug`
- **THEN** `nym_socks5_proxy` and `nym_file_updater` events at debug level are written to the log file while events from other crates below `warn` are suppressed

#### Scenario: NYM-VPN-SCE-00360 — Log file cannot be created
- **WHEN** `log_dir` is not writable
- **THEN** the proxy writes a `ProxyMessage::Error` containing "Failed to open log file" to stdout and exits with an error

### Requirement: NYM-VPN-REQ-00106 — Runtime daemon messages are handled line by line
After acknowledging readiness, the system SHALL continue reading stdin and, for each non-blank line, SHALL parse a `DaemonMessage` and act on it: `SetTunnelAddresses` MUST replace the shared VPN tunnel `InterfaceAddresses` and be answered with `Ack`; `SetExcludedCountries` MUST be validated with `validate_country_codes` and, when valid, replace the shared excluded-countries list and be answered with `Ack`, otherwise be answered with an `Error` and leave the list unchanged; a duplicate `Configure` MUST be ignored and answered with an `Error`; `Terminate` MUST initiate shutdown. Blank lines and lines that fail to parse SHALL be ignored (the latter logged at warn) without any stdout response.
- **Implementation**: `handle_daemon_message::nym-vpn-core/crates/nym-socks5-proxy/src/main.rs`
- **Implementation**: `validate_country_codes::nym-vpn-core/crates/nym-socks5-proxy-ipc/src/lib.rs`

#### Scenario: NYM-VPN-SCE-00361 — Tunnel addresses updated
- **WHEN** the daemon sends `{"type":"SetTunnelAddresses","data":{"v4_addr":"10.0.0.2","v6_addr":null}}`
- **THEN** subsequent connections see `v4_addr = 10.0.0.2` and `v6_addr = None` as the tunnel addresses and the proxy writes `{"type":"Ack"}`

#### Scenario: NYM-VPN-SCE-00362 — Excluded countries updated with invalid code
- **WHEN** the daemon sends `SetExcludedCountries` containing `"cn"` or a duplicated `"CN"`
- **THEN** the proxy writes a `ProxyMessage::Error` prefixed with "Invalid excluded countries:" and the active excluded-countries list is not changed

#### Scenario: NYM-VPN-SCE-00363 — Duplicate Configure after startup
- **WHEN** a second `Configure` message arrives after the readiness `Ack`
- **THEN** the proxy ignores the new configuration and writes a `ProxyMessage::Error` with message "Unexpected Configure message"

#### Scenario: NYM-VPN-SCE-00364 — Unparseable line
- **WHEN** a non-blank stdin line is not valid `DaemonMessage` JSON
- **THEN** the proxy logs a warning including the raw line and writes nothing to stdout

### Requirement: NYM-VPN-REQ-00107 — Shutdown is triggered by daemon, stdin, or signal
The system SHALL cancel a shared shutdown token, stop the accept loop, abort in-flight SOCKS5 connections, and exit with success when any of the following occurs: a `Terminate` message is received, stdin reaches end-of-file, a stdin read error occurs, `SIGTERM` or `SIGINT` is received on Unix, or Ctrl-C is received on Windows.
- **Implementation**: `install_signal_handlers::nym-vpn-core/crates/nym-socks5-proxy/src/main.rs`
- **Implementation**: `accept_loop::nym-vpn-core/crates/nym-socks5-proxy/src/proxy.rs`
- **Implementation**: `handle_connection::nym-vpn-core/crates/nym-socks5-proxy/src/proxy.rs`

#### Scenario: NYM-VPN-SCE-00365 — Daemon closes stdin
- **WHEN** the daemon closes the proxy's stdin pipe
- **THEN** the proxy logs "Stdin end-of-file; shutting down", cancels the shutdown token, and the process exits with status 0

#### Scenario: NYM-VPN-SCE-00366 — SIGTERM received on Unix
- **WHEN** the process receives `SIGTERM`
- **THEN** the shutdown token is cancelled and the accept loop logs "SOCKS5 accept loop shutting down" and stops

#### Scenario: NYM-VPN-SCE-00367 — Connection in progress during shutdown
- **WHEN** the shutdown token is cancelled while a SOCKS5 session is being served
- **THEN** the session future is dropped, the abort is logged at debug level for that peer, and no error is reported for it

### Requirement: NYM-VPN-REQ-00108 — SOCKS5 listener binds to loopback on the configured port
The system SHALL bind a TCP listener to `127.0.0.1:<listen_port>` before seeding data files or loading the routing database, and SHALL treat a bind failure as fatal, reporting a `ProxyMessage::Error` containing "Failed to bind SOCKS5 listener on 127.0.0.1:<listen_port>" and exiting.
- **Implementation**: `run::nym-vpn-core/crates/nym-socks5-proxy/src/proxy.rs`

#### Scenario: NYM-VPN-SCE-00368 — Port is free
- **WHEN** `listen_port` is 1080 and nothing else is bound to it
- **THEN** the listener is bound to `127.0.0.1:1080` and accepting begins after the routing database loads

#### Scenario: NYM-VPN-SCE-00369 — Port already in use
- **WHEN** another process already holds `127.0.0.1:<listen_port>`
- **THEN** the proxy writes a `ProxyMessage::Error` containing "Failed to bind SOCKS5 listener" and exits without writing `Ack`

### Requirement: NYM-VPN-REQ-00109 — Built-in geo-exclusion data is seeded for selected countries only
The system SHALL embed, for each supported country (`CN` and `RU`), a gzipped IP-range file (`<CC>-ip.json.gz`) and a gzipped domain list (`<CC>-domain.txt.gz`) together with an ETag sidecar; on startup and whenever a country is newly selected, it SHALL create `data_dir` if missing and, for each source whose country matches an excluded country (compared case-insensitively), write the built-in file and its trimmed ETag to `<data_dir>/<file_name>` and `<data_dir>/<file_name minus .gz>.etag` only when the destination does not already exist. Sources for countries that are not selected MUST NOT be written. A write failure during initial seeding SHALL be fatal to startup.
- **Implementation**: `SOURCES::nym-vpn-core/crates/nym-socks5-proxy/src/file_manager.rs`
- **Implementation**: `selected_sources::nym-vpn-core/crates/nym-socks5-proxy/src/file_manager.rs`
- **Implementation**: `init_files::nym-vpn-core/crates/nym-socks5-proxy/src/file_manager.rs`

#### Scenario: NYM-VPN-SCE-00370 — First run with CN selected
- **WHEN** `excluded_countries` is `["CN"]` and `data_dir` is empty
- **THEN** `CN-ip.json.gz`, `CN-ip.json.etag`, `CN-domain.txt.gz`, and `CN-domain.txt.etag` are created in `data_dir` and no `RU-*` files are written

#### Scenario: NYM-VPN-SCE-00371 — Data file already present
- **WHEN** `data_dir` already contains `RU-ip.json.gz` from a previous refresh and `RU` is selected
- **THEN** the existing `RU-ip.json.gz` is left untouched and only missing companions are seeded

#### Scenario: NYM-VPN-SCE-00372 — No countries selected
- **WHEN** `excluded_countries` is empty
- **THEN** `data_dir` is created if necessary but no data files are written and no updater sources are registered

### Requirement: NYM-VPN-REQ-00110 — Selected data sources are refreshed periodically through the file updater
The system SHALL register each selected source's download URL (`https://geo-exclusion.sos-ch-gva-2.exoscale-cdn.com/<file_name>`) and destination path with the shared `FileUpdaterHandle`, using an initial delay of 5 minutes and a refresh interval of 8 hours. When any registration reports `UpdateOutcome::Updated`, the system SHALL drain pending notifications from the same cycle and reload the routing database; `NotModified` SHALL be a no-op; updater errors SHALL be logged and otherwise ignored. A failure to register a single source SHALL be logged and skipped without affecting other sources or startup.
- **Implementation**: `register_country_sources::nym-vpn-core/crates/nym-socks5-proxy/src/proxy.rs`
- **Implementation**: `handle_db_updates::nym-vpn-core/crates/nym-socks5-proxy/src/proxy.rs`
- **Implementation**: `recv_any_update::nym-vpn-core/crates/nym-socks5-proxy/src/proxy.rs`

#### Scenario: NYM-VPN-SCE-00373 — Source file refreshed on the CDN
- **WHEN** the updater reports `Updated` for `CN-ip.json.gz`
- **THEN** the routing database is rebuilt from disk and the log records "SOCKS5 routing database reloaded after file update"

#### Scenario: NYM-VPN-SCE-00374 — Source unchanged
- **WHEN** the updater reports `NotModified` for a registered source
- **THEN** the routing database is not reloaded and connections continue using the current snapshot

#### Scenario: NYM-VPN-SCE-00375 — Registration of one source fails
- **WHEN** `FileUpdaterHandle::register` returns an error for `RU-domain.txt.gz`
- **THEN** an error is logged naming that file, the remaining sources are still registered, and the proxy still reports `Ack`

### Requirement: NYM-VPN-REQ-00111 — Excluded-countries changes take effect without restart
When the daemon-supplied excluded-countries list changes to a value different from the current one, the system SHALL seed built-in files and register updater sources for countries newly selected, SHALL drop the updater notification receivers of countries no longer selected (the file updater removes the registration after its next completed refresh attempt fails to deliver a notification), and SHALL reload the routing database for the new list. A change that yields an identical list SHALL be ignored. If the reload fails, the system SHALL log the error and keep serving with the previous routing database.
- **Implementation**: `handle_db_updates::nym-vpn-core/crates/nym-socks5-proxy/src/proxy.rs`
- **Implementation**: `reload_routing_database::nym-vpn-core/crates/nym-socks5-proxy/src/proxy.rs`

#### Scenario: NYM-VPN-SCE-00376 — Country added at runtime
- **WHEN** the list changes from `["CN"]` to `["CN","RU"]`
- **THEN** `RU-*` files are seeded if missing, the RU sources are registered with the updater, and the log records "SOCKS5 routing database reloaded after country list change"

#### Scenario: NYM-VPN-SCE-00377 — Country removed at runtime
- **WHEN** the list changes from `["CN","RU"]` to `["CN"]`
- **THEN** the RU updater receivers are dropped, the routing database is rebuilt without RU data, and files already on disk are not deleted

#### Scenario: NYM-VPN-SCE-00378 — Reload fails after change
- **WHEN** `RoutingDatabase::load` returns an error for the new list
- **THEN** an error prefixed "Failed to reload SOCKS5 routing database" is logged and the previously published database remains in use

### Requirement: NYM-VPN-REQ-00112 — Only unauthenticated SOCKS5 TCP CONNECT is served
The system SHALL accept each SOCKS5 client without authentication, read its command, and reject any command other than `TCPConnect` with `ReplyError::CommandNotSupported`. For a `TCPConnect` to a domain name the system SHALL evaluate domain exclusion before DNS resolution and then resolve `host:port` with the system resolver; for a `TCPConnect` to an IP literal it SHALL use that address directly. If resolution yields no addresses the system SHALL reply `HostUnreachable`.
- **Implementation**: `serve_socks5::nym-vpn-core/crates/nym-socks5-proxy/src/proxy.rs`

#### Scenario: NYM-VPN-SCE-00379 — BIND or UDP ASSOCIATE requested
- **WHEN** a client sends a SOCKS5 `Bind` or `UDPAssociate` command
- **THEN** the proxy replies `CommandNotSupported`, closes the session, and logs the unsupported command with the peer address

#### Scenario: NYM-VPN-SCE-00380 — Domain resolves to no addresses
- **WHEN** a client requests CONNECT to a hostname for which `lookup_host` returns an empty set
- **THEN** the proxy replies `HostUnreachable` and closes the session

#### Scenario: NYM-VPN-SCE-00381 — Handshake fails
- **WHEN** the client does not complete the SOCKS5 no-auth handshake
- **THEN** the session ends with an error naming the peer address and no outbound connection is attempted

#### Scenario: NYM-VPN-SCE-00382 — DNS lookup returns an error
- **WHEN** `lookup_host` fails with an I/O error for the requested hostname
- **THEN** the session ends with an error "DNS lookup failed for <host>:<port>" and no SOCKS5 reply is sent to the client

### Requirement: NYM-VPN-REQ-00113 — Route decision selects default interface, VPN tunnel, or rejection
The system SHALL decide a route for each resolved address. When the target host matches the excluded domain set, every address SHALL be routed via the default interface. Otherwise an address within an excluded IP range SHALL be routed via the default interface; a non-excluded address SHALL be routed via the VPN tunnel when the daemon has supplied a tunnel address for its family (`v4_addr` for IPv4, `v6_addr` for IPv6), and SHALL be decided `Reject` otherwise. When every address is decided `Reject`, the system SHALL reject the connection with `ReplyError::NetworkUnreachable`; otherwise the non-rejected addresses are attempted as described in NYM-VPN-REQ-00114. The routing database snapshot MUST be taken when the connection is accepted, and the tunnel and default-interface address snapshots MUST be taken when the connection begins to be served.
- **Implementation**: `decide_route_for_addr::nym-vpn-core/crates/nym-socks5-proxy/src/routing/mod.rs`
- **Implementation**: `is_excluded_domain::nym-vpn-core/crates/nym-socks5-proxy/src/routing/mod.rs`
- **Implementation**: `RoutingDecision::nym-vpn-core/crates/nym-socks5-proxy/src/routing/mod.rs`

#### Scenario: NYM-VPN-SCE-00383 — Excluded domain behind a CDN
- **WHEN** the requested host matches the excluded domain set but resolves to a non-excluded IP
- **THEN** the connection is routed via the default interface regardless of the resolved IP

#### Scenario: NYM-VPN-SCE-00384 — Excluded IP range
- **WHEN** the requested target is an IP literal that lies within an excluded country's IP ranges
- **THEN** the connection is routed via the default interface

#### Scenario: NYM-VPN-SCE-00385 — Non-excluded target with active tunnel
- **WHEN** the target resolves to an IPv4 address, it is not excluded, and the tunnel `v4_addr` is set
- **THEN** the connection is routed via the VPN tunnel

#### Scenario: NYM-VPN-SCE-00386 — Non-excluded target with no tunnel
- **WHEN** the target is not excluded and the tunnel has no address for any resolved address family
- **THEN** the proxy replies `NetworkUnreachable` and logs "no active VPN tunnel to carry it"

### Requirement: NYM-VPN-REQ-00114 — Outbound connections are established per route with per-platform interface binding
The system SHALL attempt in order each resolved address whose routing decision is not `Reject`, creating an IPv4 or IPv6 `TcpSocket` to match, and SHALL choose the binding for each address from that address's own routing decision. For an address routed via the default interface it SHALL set `SO_MARK` to `nym_firewall_config::TUNNEL_FWMARK` on Linux, set `IP_UNICAST_IF`/`IPV6_UNICAST_IF` to the default interface's index (derived from its LUID for the target's address family) on Windows, invoke the socket protector on Android, and bind to the default interface's IPv4 or IPv6 address when known; for an address routed via the VPN tunnel it SHALL bind to the unspecified address of the matching family so the host routing table directs traffic into the tunnel. A per-address failure SHALL be logged and the next address tried; when all attempted addresses fail the system SHALL reply `HostUnreachable` and return the last error. On success the system SHALL reply to the client with the outbound socket's local address and relay bytes bidirectionally until either side closes.
- **Implementation**: `connect_to_target::nym-vpn-core/crates/nym-socks5-proxy/src/proxy.rs`
- **Implementation**: `serve_socks5::nym-vpn-core/crates/nym-socks5-proxy/src/proxy.rs`
- **Implementation**: `set_socket_tunnel_fwmark::nym-vpn-core/crates/nym-socks5-proxy/src/default_interface/linux.rs`
- **Implementation**: `set_socket_interface_index::nym-vpn-core/crates/nym-socks5-proxy/src/default_interface/windows.rs`

#### Scenario: NYM-VPN-SCE-00387 — First address fails, second succeeds
- **WHEN** the target resolves to two non-rejected addresses and connecting to the first times out
- **THEN** the failure is logged at warn level, the second address is connected, and the client receives a success reply

#### Scenario: NYM-VPN-SCE-00388 — All addresses fail
- **WHEN** every non-rejected resolved address fails to bind or connect
- **THEN** the proxy replies `HostUnreachable` and the session error includes "Connect to <target> failed"

#### Scenario: NYM-VPN-SCE-00389 — Default-interface route on macOS
- **WHEN** the address's route is the default interface and the monitor reports `v4_addr = Some(192.168.1.10)` for an IPv4 target
- **THEN** the outbound socket is bound to `192.168.1.10:0` before connecting

#### Scenario: NYM-VPN-SCE-00390 — VPN-tunnel route
- **WHEN** the address's route is the VPN tunnel for an IPv6 target
- **THEN** the outbound socket is bound to `[::]:0` and no interface-specific mark or index is applied

#### Scenario: NYM-VPN-SCE-01640 — Rejected addresses are skipped
- **WHEN** a domain resolves to two addresses, the first decided `Reject` and the second decided `VpnTunnelInterface`
- **THEN** only the second address is attempted, and it is bound to the unspecified address of its family

### Requirement: NYM-VPN-REQ-00115 — Routing database is loaded from disk with embedded fallback
The system SHALL build a `RoutingDatabase` for the excluded-countries list by loading, per country code (uppercased), `<CC>-ip.json.gz` into a `GeoIpDatabase` and `<CC>-domain.txt.gz` into a `DomainSet`, reading each file from `data_dir` first and falling back to the embedded built-in copy when the file is absent or unreadable. A country whose IP data cannot be loaded or parsed SHALL be logged at warn and omitted from IP exclusion without failing the load; a country with no domain list on disk or embedded SHALL cause the load to fail. The `GeoIpDatabase` SHALL report an address as excluded when it lies in any loaded country's IPv4 or IPv6 CIDR set, and the `DomainSet` SHALL report a host as excluded when the host (trailing dot stripped) or any of its parent domains exactly matches a list entry.
- **Implementation**: `RoutingDatabase.load::nym-vpn-core/crates/nym-socks5-proxy/src/routing/mod.rs`
- **Implementation**: `GeoIpDatabase.load::nym-vpn-core/crates/nym-socks5-proxy/src/routing/ip.rs`
- **Implementation**: `GeoIpDatabase.is_excluded::nym-vpn-core/crates/nym-socks5-proxy/src/routing/ip.rs`
- **Implementation**: `DomainSet.load::nym-vpn-core/crates/nym-socks5-proxy/src/routing/domain.rs`
- **Implementation**: `DomainSet.is_excluded::nym-vpn-core/crates/nym-socks5-proxy/src/routing/domain.rs`

#### Scenario: NYM-VPN-SCE-00391 — Data file missing on disk
- **WHEN** `data_dir` contains no `CN-ip.json.gz` and `CN` is excluded
- **THEN** the embedded built-in `CN-ip.json.gz` is decompressed and parsed instead and the load succeeds

#### Scenario: NYM-VPN-SCE-00392 — Corrupt GeoIP file for one country
- **WHEN** `RU-ip.json.gz` on disk decompresses but is not valid JSON
- **THEN** a warning "Failed to load GeoIP data for RU" is logged, RU addresses are not IP-excluded, and the load still succeeds

#### Scenario: NYM-VPN-SCE-00393 — Subdomain of a listed domain
- **WHEN** the domain list contains `example.cn` and the requested host is `cdn.static.example.cn.`
- **THEN** `DomainSet::is_excluded` returns true

#### Scenario: NYM-VPN-SCE-00394 — Unknown country requested
- **WHEN** the excluded list contains a code with no built-in domain list and no file on disk
- **THEN** `RoutingDatabase::load` fails with "No domain list available for country <CC>"

### Requirement: NYM-VPN-REQ-00116 — Default interface addresses are monitored per platform
The system SHALL publish the host's default-route IPv4 and IPv6 addresses as a `DefaultInterface` through a `watch` channel started before the SOCKS5 listener. On macOS it SHALL take an initial snapshot via `nym_routing::RouteManagerHandle::get_default_routes` and re-snapshot on every `DefaultRouteEvent`; on Windows it SHALL query `get_best_default_route` per address family, record the interface LUID and address, and re-query on every default-route change callback; on Linux and Android it SHALL publish a `DefaultInterface::default()` (no addresses) and never update it. Failure to start or subscribe to the route monitor SHALL be logged at warn and leave the last published value in place.
- **Implementation**: `start_monitor::nym-vpn-core/crates/nym-socks5-proxy/src/default_interface/mod.rs`
- **Implementation**: `DefaultInterface::nym-vpn-core/crates/nym-socks5-proxy/src/default_interface/mod.rs`
- **Implementation**: `start_monitor::nym-vpn-core/crates/nym-socks5-proxy/src/default_interface/macos.rs`
- **Implementation**: `snapshot::nym-vpn-core/crates/nym-socks5-proxy/src/default_interface/windows.rs`

#### Scenario: NYM-VPN-SCE-00395 — Default route changes on macOS
- **WHEN** the route manager emits `DefaultRouteEvent::AddedOrChangedV4`
- **THEN** the default routes are re-queried and the new `v4_addr`/`v6_addr` are published so subsequent connections bind to them

#### Scenario: NYM-VPN-SCE-00396 — Linux host
- **WHEN** the proxy runs on Linux
- **THEN** `v4_addr` and `v6_addr` are always `None`, so default-interface connections bind to the unspecified address and rely on the `TUNNEL_FWMARK` socket mark

#### Scenario: NYM-VPN-SCE-00397 — Windows IPv4 and IPv6 defaults on different interfaces
- **WHEN** the best IPv4 and IPv6 default routes report different LUIDs
- **THEN** a warning is logged and both LUIDs and addresses are still published
