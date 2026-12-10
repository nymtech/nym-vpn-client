# nym-diagnostic

## Purpose

`nym-diagnostic` is the NymVPN self-test tool: it runs a battery of network and protocol checks against a chosen environment (`mainnet`, `sandbox` or `canary`) and emits a single pretty-printed JSON report on stdout. It ships as a standalone `nym-diagnostic` binary and is re-exported as a library so `nym-vpnc` can expose the identical `diagnostic run` / `diagnostic register` subcommands through the daemon, sharing the same argument types and report shapes. Desktop and mobile apps that surface a "run diagnostics" action ultimately invoke this crate's `DiagnosticHandler`.

The tool has two entry points. `run` performs read-only, unauthenticated checks — DNS resolution, NymVPN API HTTP reachability, an optional single-gateway TCP/WebSocket/LP probe, and a CTAP2.2 Hybrid Transport (caBLE) relay reachability probe — any of which can be individually skipped. `register` performs a full dVPN registration against one gateway (via the mixnet or the Lewes Protocol) using a real credential from an on-disk credential database, and then, unless skipped, pings across the resulting WireGuard tunnel; because it spends an entry ticket it is only reachable through the explicit `register` subcommand, never as part of `run`.

## Requirements

### Requirement: NYM-VPN-REQ-00400 — The CLI selects a network environment and dispatches to a JSON-reporting subcommand
The system SHALL parse `run` and `register` subcommands, each accepting `-v`/`--verbose` (repeatable, mapping to `INFO`/`DEBUG`/`TRACE`), `--no-log` and a global `--network` choice of `mainnet`, `sandbox` or `canary` (default `mainnet`). For `mainnet` the system SHALL build the network configuration from the compiled-in default without a discovery fetch; for `sandbox`/`canary` it SHALL resolve the named discovery endpoint and fetch network details from it, failing with an error for any other network name. On completion of either subcommand the system SHALL serialize the resulting report with `serde_json::to_string_pretty` and print it to stdout.
- **Implementation**: `CliArgs::nym-vpn-core/crates/nym-diagnostic/src/cli.rs`
- **Implementation**: `Command::nym-vpn-core/crates/nym-diagnostic/src/cli.rs`
- **Implementation**: `main::nym-vpn-core/crates/nym-diagnostic/src/main.rs`

#### Scenario: NYM-VPN-SCE-01358 — Mainnet skips discovery
- **WHEN** `--network` is omitted or set to `mainnet`
- **THEN** the network is built from `Network::mainnet_default()` and no discovery fetch is made

#### Scenario: NYM-VPN-SCE-01359 — Sandbox network is fetched through discovery
- **WHEN** `--network sandbox` is passed
- **THEN** a `Fetcher` is built from the sandbox `Discovery` endpoint, network details are fetched, and the network is constructed from the discovery result

#### Scenario: NYM-VPN-SCE-01360 — Unknown network name
- **WHEN** `--network` names an environment with no matching `Discovery` entry
- **THEN** the process exits with an error before any diagnostic runs

#### Scenario: NYM-VPN-SCE-01361 — Report printed regardless of internal failures
- **WHEN** either `run` or `register` completes, even if every individual check failed
- **THEN** a `DiagnosticReport` or `RegistrationReport` is still serialized to pretty JSON and printed, never an error exit from the report itself

### Requirement: NYM-VPN-REQ-00401 — The run command assembles independently skippable DNS, HTTP, gateway and hybrid-transport checks
The system SHALL run the DNS diagnostic unless `skip_dns`, the HTTP diagnostic unless `skip_http`, the hybrid-transport diagnostic unless `skip_hybrid_transport`, and the gateway diagnostic only when a `--gateway` id is supplied, combining whichever ran into one `DiagnosticReport`. An HTTP diagnostic failure SHALL be logged and still populate the report's `http` field as a failed result rather than aborting the other checks.
- **Implementation**: `DiagnosticHandler.run::nym-vpn-core/crates/nym-diagnostic/src/diagnostic/mod.rs`
- **Implementation**: `build_api_client::nym-vpn-core/crates/nym-diagnostic/src/diagnostic/mod.rs`

#### Scenario: NYM-VPN-SCE-01362 — All checks skipped
- **WHEN** `skip_dns`, `skip_http` and `skip_hybrid_transport` are all set and no `--gateway` is given
- **THEN** the report has `dns`, `http`, `gateway` and `hybrid_transport` all `None`

#### Scenario: NYM-VPN-SCE-01363 — Gateway check runs only when requested
- **WHEN** `--gateway <id>` is supplied
- **THEN** `GatewayDiagnostic::run_diagnostic` is invoked for that id and its result populates `gateway`; otherwise `gateway` is `None`

#### Scenario: NYM-VPN-SCE-01364 — HTTP diagnostic error does not stop other checks
- **WHEN** `HttpDiagnostic::run_diagnostic` returns an `Err` (e.g. the network has no configured API URLs)
- **THEN** the error is logged, the report's `http` field carries a failed `DiagnosticResult`, and the DNS, gateway and hybrid-transport checks still run to completion

### Requirement: NYM-VPN-REQ-00402 — The DNS diagnostic resolves configured hostnames through the system resolver and a fixed set of public nameservers
The system SHALL derive the hostname list from the network's nym-api, nym-vpn-api and nyxd URLs (dropping any URL with no host component, with a warning), SHALL resolve all of them once using the OS-configured nameservers, and SHALL additionally resolve only the first hostname against six independent single-nameserver configurations built by pairing Quad9 and Cloudflare each over TLS, UDP+TCP and HTTPS. Every resolution SHALL use a resolver with zero retries, a disabled cache, dual IPv4/IPv6 lookup and a 2-second timeout, and SHALL record the elapsed resolution time in milliseconds alongside the resolved addresses or error.
- **Implementation**: `DnsDiagnostic.run_diagnostic::nym-vpn-core/crates/nym-diagnostic/src/diagnostic/dns.rs`
- **Implementation**: `DnsDiagnostic.create_resolver::nym-vpn-core/crates/nym-diagnostic/src/diagnostic/dns.rs`
- **Implementation**: `hostnames::nym-vpn-core/crates/nym-diagnostic/src/diagnostic/dns.rs`

#### Scenario: NYM-VPN-SCE-01365 — System DNS resolves every configured hostname
- **WHEN** the system diagnostic runs
- **THEN** every hostname derived from `nym_api_urls`, `nym_vpn_api_urls` and `nyxd_url` is resolved using the OS's configured name servers

#### Scenario: NYM-VPN-SCE-01366 — Per-nameserver diagnostic tests only one hostname
- **WHEN** the per-nameserver diagnostic runs
- **THEN** exactly six resolutions are attempted, one per Quad9/Cloudflare × TLS/UDP+TCP/HTTPS combination, each against only the first hostname in the list

#### Scenario: NYM-VPN-SCE-01367 — System resolver configuration cannot be read
- **WHEN** `hickory_resolver::system_conf::read_system_conf` fails
- **THEN** a warning is logged and the system diagnostic falls back to an empty nameserver list

#### Scenario: NYM-VPN-SCE-01368 — A configured URL has no host component
- **WHEN** one of the network's API or nyxd URLs has no host (e.g. a bare IP-less scheme)
- **THEN** that URL is skipped with a warning and excluded from the hostname list

### Requirement: NYM-VPN-REQ-00403 — The HTTP diagnostic checks NymVPN API health/skew/node-count and per-endpoint reachability, including domain-fronted variants
The system SHALL query the VPN API's health endpoint, its remote-time endpoint (to compute `ApiTimeSkew`) and the nym API's `nodes/described` endpoint (for a node count) once each, then SHALL separately test every configured nym-api and vpn-api URL for reachability: for each URL it SHALL build a plain client with fronting off and, if the URL declares front hosts, one additional client per front host with `FrontPolicy::Always`; every such client SHALL be built with hickory DNS disabled and zero retries. Each per-endpoint test SHALL record the endpoint's status and effective URL/front-hosts as a `DiagnosticEndpointResponse`, or the error, in `by_endpoint`.
- **Implementation**: `HttpDiagnostic.run_diagnostic::nym-vpn-core/crates/nym-diagnostic/src/diagnostic/http.rs`
- **Implementation**: `HttpDiagnostic.test_nym_apis::nym-vpn-core/crates/nym-diagnostic/src/diagnostic/http.rs`
- **Implementation**: `HttpDiagnostic.test_vpn_apis::nym-vpn-core/crates/nym-diagnostic/src/diagnostic/http.rs`
- **Implementation**: `build_nym_api_clients::nym-vpn-core/crates/nym-diagnostic/src/diagnostic/http.rs`
- **Implementation**: `build_vpn_api_clients::nym-vpn-core/crates/nym-diagnostic/src/diagnostic/http.rs`
- **Implementation**: `url_from_client::nym-vpn-core/crates/nym-diagnostic/src/diagnostic/http.rs`

#### Scenario: NYM-VPN-SCE-01369 — Health, skew and node count are collected once regardless of per-endpoint results
- **WHEN** the HTTP diagnostic runs
- **THEN** `remote_time`, `health_response` and `nb_nymnodes` are each populated from a single VPN-API/nym-API call, independent of the outcome of the per-endpoint reachability tests

#### Scenario: NYM-VPN-SCE-01370 — A fronted URL produces one client per front host
- **WHEN** a configured nym-api or vpn-api URL declares two front hosts
- **THEN** `by_endpoint` contains one plain (unfronted) result and two additional fronted results for that URL, each tagged with its own front host

#### Scenario: NYM-VPN-SCE-01371 — Missing API URLs fail client construction
- **WHEN** the network has no configured nym-api or vpn-api URLs
- **THEN** building the corresponding client list fails with `Error::MissingApiUrl` and the whole HTTP diagnostic returns that error

### Requirement: NYM-VPN-REQ-00404 — The gateway diagnostic runs a progressive TCP/WebSocket/protocol probe plus an independent LP handshake against one identified gateway
The system SHALL decode the given gateway id as an ed25519 public key, look it up via a fresh `GatewayClient`, and stop early (recording only the fields reached so far) when the key is malformed, the client cannot be built, or the gateway is not found in the directory. Once a gateway with both an IP address and a WebSocket port is found, the system SHALL attempt, in order, a raw TCP connection, a WebSocket upgrade on that connection, and a `ClientControlRequest::SupportedProtocol` request/response over it — each step only attempted if the previous one succeeded — while separately and unconditionally attempting an LP handshake against the gateway's published Lewes Protocol endpoint whenever LP data is present and its signature verifies.
- **Implementation**: `GatewayDiagnostic.run_diagnostic::nym-vpn-core/crates/nym-diagnostic/src/diagnostic/gateway.rs`
- **Implementation**: `GatewayDiagnostic.setup_gateway_client::nym-vpn-core/crates/nym-diagnostic/src/diagnostic/gateway.rs`
- **Implementation**: `GatewayDiagnostic.lookup_gateway::nym-vpn-core/crates/nym-diagnostic/src/diagnostic/gateway.rs`
- **Implementation**: `GatewayDiagnostic.tcp_connection_test::nym-vpn-core/crates/nym-diagnostic/src/diagnostic/gateway.rs`
- **Implementation**: `GatewayDiagnostic.ws_connection_test::nym-vpn-core/crates/nym-diagnostic/src/diagnostic/gateway.rs`
- **Implementation**: `GatewayDiagnostic.ws_request_test::nym-vpn-core/crates/nym-diagnostic/src/diagnostic/gateway.rs`
- **Implementation**: `GatewayDiagnostic.lp_handshake_test::nym-vpn-core/crates/nym-diagnostic/src/diagnostic/gateway.rs`

#### Scenario: NYM-VPN-SCE-01372 — Invalid gateway key stops immediately
- **WHEN** the supplied `--gateway` value is not a valid base58 ed25519 public key
- **THEN** `gateway` is recorded as a failed result and no lookup, TCP, WebSocket or LP test is attempted

#### Scenario: NYM-VPN-SCE-01373 — Gateway not present in the directory
- **WHEN** the key decodes but no matching gateway is found by `lookup_all_nymnodes`
- **THEN** `gateway` is recorded as a successful result with value `None` and every other field is left unset

#### Scenario: NYM-VPN-SCE-01374 — Gateway missing IP or WebSocket port
- **WHEN** the found gateway has no resolvable IP address or no announced `clients_ws_port`
- **THEN** `tcp` is recorded as a failed result reporting the missing IP/port and no WebSocket, request or LP test runs

#### Scenario: NYM-VPN-SCE-01375 — LP handshake result is independent of the TCP/WebSocket chain
- **WHEN** the gateway has valid, signature-verified LP data but the TCP connection subsequently fails
- **THEN** `lp_handshake` still reflects the outcome of the LP handshake attempt, unaffected by the TCP failure

### Requirement: NYM-VPN-REQ-00405 — The hybrid-transport diagnostic verifies reachability of Google's CTAP2.2 caBLE relay with routing-id proof, not just a 101 response
The system SHALL open a TLS connection to `cable.ua5v.com:443`, send a WebSocket upgrade request to `/cable/new/<random 16-byte tunnel id>` with `Sec-WebSocket-Protocol: fido.cable`, and require the response to carry both an HTTP 101 and an `X-Cable-Routing-Id` header before reporting success; a 101 without that header SHALL be treated as a failure because it does not distinguish a genuine Google relay from a MITM or Apple's own relay completing the same upgrade. The whole probe SHALL be bounded by a 10-second timeout, and on success the report SHALL carry the routing id and the handshake duration in milliseconds.
- **Implementation**: `HybridTransportDiagnostic.run_diagnostic::nym-vpn-core/crates/nym-diagnostic/src/diagnostic/hybrid_transport.rs`
- **Implementation**: `probe::nym-vpn-core/crates/nym-diagnostic/src/diagnostic/hybrid_transport.rs`
- **Implementation**: `build_tls_config::nym-vpn-core/crates/nym-diagnostic/src/diagnostic/hybrid_transport.rs`

#### Scenario: NYM-VPN-SCE-01376 — 101 without routing-id header is a failure
- **WHEN** the relay (or an intercepting MITM) responds with HTTP 101 but no `X-Cable-Routing-Id` header
- **THEN** the diagnostic returns an error stating the header is missing, rather than treating the 101 as success

#### Scenario: NYM-VPN-SCE-01377 — Successful probe reports routing id and duration
- **WHEN** the response carries both HTTP 101 and an `X-Cable-Routing-Id` header
- **THEN** the report contains that routing id and the millisecond duration from TCP connect to the parsed upgrade response

#### Scenario: NYM-VPN-SCE-01378 — Handshake exceeds the timeout
- **WHEN** the TCP connect, TLS handshake or WebSocket upgrade together take longer than 10 seconds
- **THEN** the diagnostic returns a "handshake timed out after 10s" error and no partial report is produced

### Requirement: NYM-VPN-REQ-00406 — The register command performs a real dVPN registration over the mixnet or LP, spending a credential from an on-disk database
The system SHALL choose the mixnet registration path unless `--lp` is passed (mixnet is the default, and `--mixnet`/`--lp` are mutually exclusive), SHALL require a `--storage-path` pointing at an existing credential database before any bandwidth-ticket-consuming step runs, and SHALL explicitly close the credential storage on every exit path (success or failure) so its OS file handles are released promptly. In mixnet mode the system SHALL build an ephemeral mixnet client restricted to the requested gateway, connect with a 10-second timeout, connect to the gateway's IP-packet-router, then register a `V1WireguardEntry` ticket with the gateway's authenticator over the mixnet. In LP mode the system SHALL perform an LP handshake directly against the gateway's published Lewes Protocol endpoint and then register the same ticket type via `LpRegistrationClient::register_dvpn`. A successful registration in either mode SHALL yield a `WireguardConfiguration` and keypair for the subsequent WireGuard ping test.
- **Implementation**: `RegisterParams::nym-vpn-core/crates/nym-diagnostic/src/cli.rs`
- **Implementation**: `RegistrationDiagnostic.run_diagnostic::nym-vpn-core/crates/nym-diagnostic/src/diagnostic/registration/mod.rs`
- **Implementation**: `setup_bandwidth_provider::nym-vpn-core/crates/nym-diagnostic/src/diagnostic/registration/mod.rs`
- **Implementation**: `MixnetClientRegistration.register_with_mixnet_client::nym-vpn-core/crates/nym-diagnostic/src/diagnostic/registration/mixnet_client.rs`
- **Implementation**: `LpClientRegistration.register_with_lp::nym-vpn-core/crates/nym-diagnostic/src/diagnostic/registration/lp_client.rs`
- **Implementation**: `setup_registration::nym-vpn-core/crates/nym-diagnostic/src/diagnostic/registration/lp_client.rs`

#### Scenario: NYM-VPN-SCE-01379 — Mixnet is the default registration mode
- **WHEN** neither `--mixnet` nor `--lp` is passed to `register`
- **THEN** `RegistrationMode::from_cli_flags` yields `Mixnet` and `MixnetClientRegistration::register_with_mixnet_client` runs

#### Scenario: NYM-VPN-SCE-01380 — Missing or invalid storage path aborts before any network activity
- **WHEN** `--storage-path` is omitted, or the credential database file at that path does not exist
- **THEN** `setup_bandwidth_provider` returns an error before any mixnet client or LP handshake is attempted, and the report records the setup failure

#### Scenario: NYM-VPN-SCE-01381 — Credential storage is closed after a failed dVPN registration
- **WHEN** the authenticator's `register_wireguard` (mixnet mode) or `register_dvpn` (LP mode) call fails
- **THEN** `bandwidth_provider.close()` is still called before the function returns `None`

#### Scenario: NYM-VPN-SCE-01382 — LP mode skips the mixnet client entirely
- **WHEN** `--lp` is passed
- **THEN** registration proceeds via a direct LP handshake and `register_dvpn` to the gateway's control port, without building a mixnet client or connecting to an IP-packet-router

### Requirement: NYM-VPN-REQ-00407 — The WireGuard ping test validates the registered tunnel with address-family-aware ICMP echoes
Unless `--skip-wireguard` is set, the system SHALL, after a successful registration, bind a UDP socket to the tunnel endpoint's address family (IPv4 or IPv6), build a WireGuard tunnel from the ephemeral local key and the registration's peer configuration, and send up to 10 ICMP echo requests — to `1.1.1.1` for IPv4 endpoints or Cloudflare's IPv6 DNS address for IPv6 endpoints — spaced 100 ms apart, bounded overall by a 10-second timeout. Each ping SHALL be reported individually with its round-trip time in milliseconds or its error, and a reply SHALL only be accepted when its decapsulated ICMP identifier and sequence number match the request that was sent.
- **Implementation**: `WireguardDiagnostic.run_diagnostic::nym-vpn-core/crates/nym-diagnostic/src/diagnostic/registration/wireguard.rs`
- **Implementation**: `WireguardDiagnostic.ping_diagnostic::nym-vpn-core/crates/nym-diagnostic/src/diagnostic/registration/wireguard.rs`
- **Implementation**: `WireguardDiagnostic.send_ping_and_check_response::nym-vpn-core/crates/nym-diagnostic/src/diagnostic/registration/wireguard.rs`
- **Implementation**: `check_ipv4_reply::nym-vpn-core/crates/nym-diagnostic/src/diagnostic/registration/wireguard.rs`
- **Implementation**: `check_ipv6_reply::nym-vpn-core/crates/nym-diagnostic/src/diagnostic/registration/wireguard.rs`

#### Scenario: NYM-VPN-SCE-01383 — IPv6 endpoint selects the IPv6 path end-to-end
- **WHEN** the registered `WireguardConfiguration.endpoint` is an IPv6 address
- **THEN** the socket binds `[::]:0`, the private IP is the configuration's IPv6 address, and pings target Cloudflare's IPv6 DNS address using ICMPv6 echo packets

#### Scenario: NYM-VPN-SCE-01384 — Ping loop stops at the overall timeout
- **WHEN** 10 seconds elapse before all 10 pings complete
- **THEN** the diagnostic returns only the pings gathered so far, without error

#### Scenario: NYM-VPN-SCE-01385 — Mismatched reply is rejected
- **WHEN** a decapsulated packet's ICMP identifier or sequence number does not match the ping just sent
- **THEN** `check_ipv4_reply`/`check_ipv6_reply` returns an error and that ping's `delay_ms` is recorded as a failure
