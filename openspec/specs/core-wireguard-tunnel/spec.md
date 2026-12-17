# wireguard-tunnel

## Purpose

NymVPN's Fast mode is a two-hop **wg-over-wg** data path: an independent WireGuard session to
the entry gateway carries a second, nested WireGuard session to the exit gateway. Both sessions
run on the same engine — **AmneziaWG** (a WireGuard fork adding traffic obfuscation), executed
through **wireguard-go** and embedded into the Rust tunnel via the `nym-wg-go` crate, which wraps
the Go `libwg` static/shared library over a C FFI boundary. `nym-wg-go` exposes two builds of the
same engine — `wireguard_go` (attaches to a real OS tun device or Wintun adapter) and `netstack`
(a userspace gVisor stack with no OS device, adding in-tunnel UDP/TCP forwarders) — both
configured through the same textual WireGuard UAPI protocol and both able to carry an
`AmneziaConfig` obfuscation layer on their interface.

This spec covers the engine/data-path layer: the `nym-wg-go` binding itself (tunnel start/stop,
UAPI encoding, AmneziaWG parameters, stats parsing), how a two-hop `WgNodeConfig` pair is
assembled per hop (client keypair, gateway public key, endpoint, allowed-IPs, PSK), how tun
devices are created and file descriptors plumbed into the engine per platform, how client
WireGuard keys and pre-shared keys are generated/stored/rotated, and how the in-tunnel bandwidth
metadata client reaches its endpoint. The tunnel state machine drives all of this — deciding
*when* to connect, *which* multihop mode and allowed-IPs shape to use, and *when* Amnezia or
bridge obfuscation is switched on — and is out of scope here.

## Requirements

### Requirement: NYM-VPN-REQ-00426 — The engine binds a classic or netstack WireGuard tunnel to its transport per platform
The system SHALL start a classic `wireguard_go::Tunnel` by converting its `Config` to a UAPI byte
blob and invoking `wgTurnOn` with a raw tun file descriptor on Unix, or with an interface name,
requested GUID and tunnel-type string on Windows (where the Go side itself creates the Wintun
adapter and returns its actual name and LUID via output parameters as a `WintunInterface`); on
Android it SHALL alternatively start a tunnel over a raw non-tun proxy socket fd via
`wgTurnOnWithProxyFd`, which does not call `TUNGETIFF` so a Unix-socket fd is accepted. The system
SHALL start a `netstack::Tunnel` by invoking `wgNetTurnOn` with the interface's local and DNS
addresses and no fd at all. Both tunnel kinds SHALL stop via their handle on `Drop` or an explicit
`stop()` call (`wgTurnOff`/`wgNetTurnOff`), SHALL support live peer-endpoint updates via
`update_peers` (re-encoded UAPI sent through `wgSetConfig`/`wgNetSetConfig`), and SHALL expose a
`stats_reader()` usable after the tunnel itself has been consumed by `stop()`.
- **Implementation**: `Tunnel::start::nym-vpn-core/crates/nym-wg-go/src/wireguard_go.rs`
- **Implementation**: `Tunnel::start_with_tun::nym-vpn-core/crates/nym-wg-go/src/wireguard_go.rs`
- **Implementation**: `Tunnel::start_with_proxy_fd::nym-vpn-core/crates/nym-wg-go/src/wireguard_go.rs`
- **Implementation**: `Tunnel::start_inner::nym-vpn-core/crates/nym-wg-go/src/wireguard_go.rs`
- **Implementation**: `Tunnel::stop::nym-vpn-core/crates/nym-wg-go/src/wireguard_go.rs`
- **Implementation**: `Tunnel::update_peers::nym-vpn-core/crates/nym-wg-go/src/wireguard_go.rs`
- **Implementation**: `Tunnel::start::nym-vpn-core/crates/nym-wg-go/src/netstack.rs`
- **Implementation**: `Tunnel::update_peers::nym-vpn-core/crates/nym-wg-go/src/netstack.rs`

#### Scenario: NYM-VPN-SCE-01442 — Android tunnel over a DNS-filter proxy socket
- **WHEN** `TunnelFd::Proxy(proxy_fd)` is passed to `Tunnel::start` on Android
- **THEN** `start_with_proxy_fd` calls `wgTurnOnWithProxyFd` instead of `wgTurnOn`, so the Unix
  datagram fd is wrapped without a `TUNGETIFF` ioctl

#### Scenario: NYM-VPN-SCE-01443 — Windows tunnel creation returns the real adapter identity
- **WHEN** `Tunnel::start` is called on Windows with a requested interface name and GUID
- **THEN** the returned `Tunnel` carries a `WintunInterface { name, luid }` populated from the
  FFI out-parameters, which may differ from the requested name if an adapter with that name
  already exists

#### Scenario: NYM-VPN-SCE-01444 — Stats can still be read after the tunnel handle is stopped elsewhere
- **WHEN** `stats_reader()` is called before `stop()` and then `get_stats()` is called after the
  owning `Tunnel` has been stopped
- **THEN** the reader's stored handle is observed as no longer valid and `get_stats()` returns
  `Error::TunnelStopped` instead of dereferencing a freed handle

### Requirement: NYM-VPN-REQ-00427 — Interface and peer configuration is encoded as a WireGuard UAPI text blob
The system SHALL build every interface/peer configuration through `UapiConfigBuilder::add`, which
appends `key=value\n` lines and hex-encodes byte values (private keys, public keys, the PSK) while
writing string values (endpoints, port numbers, `replace_peers`/`replace_allowed_ips` flags)
verbatim; the final blob SHALL be terminated with a trailing blank line via `into_bytes`.
`Config::into_uapi_config` SHALL emit, in order, `private_key`, an optional `listen_port` (classic
tunnels only — netstack has no listen port), an optional Linux `fwmark`, any `AmneziaConfig`
parameters, then `replace_peers=true` followed by each peer's `public_key`, optional
`preshared_key`, `endpoint`, `replace_allowed_ips=true` and its `allowed_ip` entries. A live
peer-endpoint update SHALL reuse the same builder to emit only `public_key` and `endpoint` for the
affected peer, touching no interface fields.
- **Implementation**: `UapiConfigBuilder::add::nym-vpn-core/crates/nym-wg-go/src/uapi.rs`
- **Implementation**: `UapiConfigBuilder::into_bytes::nym-vpn-core/crates/nym-wg-go/src/uapi.rs`
- **Implementation**: `Config::into_uapi_config::nym-vpn-core/crates/nym-wg-go/src/wireguard_go.rs`
- **Implementation**: `Config::into_uapi_config::nym-vpn-core/crates/nym-wg-go/src/netstack.rs`
- **Implementation**: `PeerConfig::append_to::nym-vpn-core/crates/nym-wg-go/src/lib.rs`
- **Implementation**: `PeerEndpointUpdate::append_to::nym-vpn-core/crates/nym-wg-go/src/lib.rs`

#### Scenario: NYM-VPN-SCE-01445 — A byte value is hex-encoded, a string value is not
- **WHEN** `UapiConfigBuilder::add("private_key", private_key_bytes)` and
  `add("listen_port", "51820")` are both called
- **THEN** the private key line contains the lower-case hex encoding of the bytes while the
  listen-port line contains the literal string `51820`

#### Scenario: NYM-VPN-SCE-01446 — A peer with no PSK omits the preshared_key line
- **WHEN** `PeerConfig::append_to` runs for a peer whose `preshared_key` is `None`
- **THEN** the emitted UAPI blob contains `public_key`, `endpoint`, `replace_allowed_ips` and
  `allowed_ip` lines but no `preshared_key` line

#### Scenario: NYM-VPN-SCE-01447 — Netstack config omits listen_port entirely
- **WHEN** a `netstack::Config` is converted via `into_uapi_config`
- **THEN** no `listen_port` line is ever emitted, unlike the classic `wireguard_go::Config` path

### Requirement: NYM-VPN-REQ-00428 — AmneziaWG obfuscation parameters are encoded with preset-aware truncation and validated before use
The system SHALL represent AmneziaWG's nine parameters (`Jc`/`Jmin`/`Jmax`/`S1`/`S2`/`H1`-`H4`) in
an `AmneziaConfig`, SHALL ship an `OFF` preset (all junk sizes zero, default magic headers 1-4)
and a `BASE` preset (`Jc=4, Jmin=40, Jmax=70`, `S1`/`S2` zero, default magic headers), and
`AmneziaConfig::append_to` SHALL write nothing to the UAPI blob when the config equals `OFF`,
write only `jc`/`jmin`/`jmax` when it equals `BASE`, and otherwise write all nine keys. The system
SHALL reject (`validate()` returns `false`) any configuration where `junk_pkt_count > 128`,
`junk_pkt_max_size > 1280`, `junk_pkt_min_size > junk_pkt_max_size`, either junk-prefix size
exceeds 1280, or any of `H1`-`H4` collides with another of the four. `AmneziaConfig::rand` SHALL
generate a configuration within the recommended sub-ranges, retrying up to 16 times to avoid an
`H1`-`H4` collision and panicking only if 16 retries are exhausted.
- **Implementation**: `AmneziaConfig::append_to::nym-vpn-core/crates/nym-wg-go/src/amnezia.rs`
- **Implementation**: `AmneziaConfig::validate::nym-vpn-core/crates/nym-wg-go/src/amnezia.rs`
- **Implementation**: `AmneziaConfig::rand::nym-vpn-core/crates/nym-wg-go/src/amnezia.rs`

#### Scenario: NYM-VPN-SCE-01448 — OFF preset writes nothing
- **WHEN** `AmneziaConfig::OFF.append_to(&mut builder)` is called
- **THEN** the resulting bytes are just the blob terminator (`"\n"`) with no Amnezia keys at all

#### Scenario: NYM-VPN-SCE-01449 — BASE preset writes only the junk-packet keys
- **WHEN** `AmneziaConfig::BASE.append_to(&mut builder)` is called
- **THEN** the resulting bytes are exactly `jc=4\njmin=40\njmax=70\n\n`, with no `s1`/`s2`/`h1`-`h4`
  keys

#### Scenario: NYM-VPN-SCE-01450 — A custom configuration writes all nine keys
- **WHEN** a non-preset `AmneziaConfig` (e.g. `Jc=1`, distinct `H1`-`H4`) is passed to `append_to`
- **THEN** all of `jc`, `jmin`, `jmax`, `s1`, `s2`, `h1`, `h2`, `h3`, `h4` are written in that order

#### Scenario: NYM-VPN-SCE-01451 — A magic-header collision fails validation
- **WHEN** `validate()` is called on a configuration whose `H2` equals its `H1`
- **THEN** `validate()` returns `false`

### Requirement: NYM-VPN-REQ-00429 — Live peer handshake and traffic counters are read back through the UAPI GET path and parsed into typed stats
The system SHALL expose a `StatsReader` trait (`get_stats() -> Result<TunnelStats>`) implemented
by both the classic and netstack tunnel kinds, backed respectively by `wgGetConfig`/`wgNetGetConfig`
returning the same UAPI-format text used for config-set. `TunnelStats::parse` SHALL extract the
interface's `listen_port` plus, per peer block introduced by a `public_key` line, its `endpoint`,
`last_handshake_time` (built from `last_handshake_time_sec`/`_nsec`, or `None` when the seconds
field is zero), `rx_bytes` and `tx_bytes`. `PeerStats::has_completed_handshake` SHALL be `true`
exactly when a handshake time was parsed, and `TunnelStats::all_peers_connected` SHALL be `true`
only when the peer list is non-empty and every peer has completed its handshake.
- **Implementation**: `StatsReader::nym-vpn-core/crates/nym-wg-go/src/stats.rs`
- **Implementation**: `TunnelStats::parse::nym-vpn-core/crates/nym-wg-go/src/wireguard_go.rs`
- **Implementation**: `TunnelStatsReader::parse_tunnel_stats::nym-vpn-core/crates/nym-wg-go/src/wireguard_go.rs`
- **Implementation**: `PeerStats::has_completed_handshake::nym-vpn-core/crates/nym-wg-go/src/wireguard_go.rs`
- **Implementation**: `TunnelStats::all_peers_connected::nym-vpn-core/crates/nym-wg-go/src/wireguard_go.rs`

#### Scenario: NYM-VPN-SCE-01452 — A zero handshake timestamp means never handshaked
- **WHEN** a peer block's `last_handshake_time_sec` is `0`
- **THEN** `PeerStats::has_completed_handshake()` for that peer is `false` and
  `all_peers_connected()` is `false` even if other peers have handshaked

#### Scenario: NYM-VPN-SCE-01453 — Reading stats after the tunnel is stopped fails cleanly
- **WHEN** `get_stats()` is called on a `TunnelStatsReader` whose underlying handle is negative
  (tunnel stopped)
- **THEN** it returns `Error::TunnelStopped` without calling into the FFI layer

### Requirement: NYM-VPN-REQ-00430 — A two-hop node config is assembled per hop from the gateway's registration response and lowered to the engine's shape
The system SHALL build each hop's `WgNodeConfig` via `WgNodeConfig::with_wireguard_config`, taking
the client's `Arc<x25519::KeyPair>`, the caller-supplied `AllowedIps` and DNS/MTU, and mapping
`nym_registration_common::WireguardConfiguration`'s `public_key`, `psk` and `endpoint` onto the
peer, its `private_ipv4`/`private_ipv6` onto the interface addresses, and defaulting
`azwg_config` to `AmneziaConfig::OFF` (overridable via `with_amnezia_config`). The system SHALL
lower a `WgNodeConfig` to exactly one interface with exactly one peer, via
`into_wireguard_config` (classic engine) or `into_netstack_config` (netstack engine), computing
`allowed_ip` entries as `0.0.0.0/0`/`::/0` per address family present for `AllowedIps::All` or the
caller-supplied list for `AllowedIps::Specific`. `TwoHopConfig::new` SHALL fix the entry hop's MTU
to `ENTRY_MTU` and the exit hop's to `EXIT_MTU` (1360/1280 on iOS/Android, 1420/1340 elsewhere —
the entry MTU accounting for one extra layer of WireGuard/IP overhead), and SHALL force the exit
hop's WireGuard client to a fixed local `listen_port` so a UDP forwarder further down the chain
can filter on it.
- **Implementation**: `WgNodeConfig::with_wireguard_config::nym-vpn-core/crates/nym-vpn-lib/src/wg_config.rs`
- **Implementation**: `WgNodeConfig::into_wireguard_config::nym-vpn-core/crates/nym-vpn-lib/src/wg_config.rs`
- **Implementation**: `WgNodeConfig::into_netstack_config::nym-vpn-core/crates/nym-vpn-lib/src/wg_config.rs`
- **Implementation**: `WgNodeConfig::with_amnezia_config::nym-vpn-core/crates/nym-vpn-lib/src/wg_config.rs`
- **Implementation**: `TwoHopConfig::new::nym-vpn-core/crates/nym-vpn-lib/src/tunnel_state_machine/tunnel/wireguard/two_hop_config.rs`

#### Scenario: NYM-VPN-SCE-01454 — AllowedIps::All expands per address family present
- **WHEN** `WgNodeConfig::allowed_ips()` runs for a node whose interface addresses include both an
  IPv4 and an IPv6 entry and whose `allowed_ips` is `AllowedIps::All`
- **THEN** the lowered peer's `allowed_ips` contains both `0.0.0.0/0` and `::/0`

#### Scenario: NYM-VPN-SCE-01455 — Private key and PSK never appear in Debug output
- **WHEN** a `WgInterface` or `WgPeer` is formatted with `{:?}`
- **THEN** the private key field prints as `"(hidden)"` and the preshared key field prints as
  `"(hidden)"`, regardless of whether a PSK is actually present

#### Scenario: NYM-VPN-SCE-01456 — Entry MTU leaves room for the extra WireGuard layer
- **WHEN** `TwoHopConfig::new` runs on a non-mobile platform
- **THEN** `entry.interface.mtu` is `1420` (`ETHERNET_V2_MTU - WG_TUNNEL_OVERHEAD`) and
  `exit.interface.mtu` is `1340` (`ETHERNET_V2_MTU - 2 * WG_TUNNEL_OVERHEAD`)

### Requirement: NYM-VPN-REQ-00431 — The netstack entry hop exposes loopback UDP/TCP forwarders that carry the exit hop's already-encrypted traffic
The system SHALL, for a netstack `Tunnel`, start an in-tunnel UDP connection proxy via
`start_in_tunnel_udp_connection_proxy(listen_port, client_port, endpoint)`, which asks the Go side
(`wgNetStartUDPConnectionProxy`) to bind a forwarder inside the netstack's own virtual network
(`127.0.0.1` for an IPv4 `endpoint`, `::1` for IPv6) and reports back the address it actually
bound; only traffic originating from `client_port` on that loopback address is forwarded to
`endpoint`. The system SHALL similarly start an in-tunnel TCP connection proxy via
`start_in_tunnel_tcp_connection_proxy(endpoint)` for in-tunnel bandwidth-metadata traffic, and both
proxy handles SHALL be closable independently of the owning tunnel (`close()`, and on `Drop`).
- **Implementation**: `Tunnel::start_in_tunnel_udp_connection_proxy::nym-vpn-core/crates/nym-wg-go/src/netstack.rs`
- **Implementation**: `Tunnel::start_in_tunnel_tcp_connection_proxy::nym-vpn-core/crates/nym-wg-go/src/netstack.rs`
- **Implementation**: `InTunnelUdpConnectionProxy::close::nym-vpn-core/crates/nym-wg-go/src/netstack.rs`
- **Implementation**: `InTunnelTcpConnectionProxy::close::nym-vpn-core/crates/nym-wg-go/src/netstack.rs`

#### Scenario: NYM-VPN-SCE-01457 — UDP forwarder binds on the loopback address matching the exit endpoint's family
- **WHEN** `start_in_tunnel_udp_connection_proxy` is called with an IPv6 `endpoint`
- **THEN** the Go side binds the forwarder on `::1` and the returned `listen_addr()` is an IPv6
  loopback address

#### Scenario: NYM-VPN-SCE-01458 — Closing a forwarder is idempotent
- **WHEN** `InTunnelUdpConnectionProxy::close()` is called and the value is then dropped
- **THEN** `wgNetStopUDPConnectionProxy` is invoked only once, because `close_inner` marks the
  proxy handle as already closed (`-1`) before `Drop::drop` runs

### Requirement: NYM-VPN-REQ-00432 — Tun devices are created and their file descriptors are handed to the engine per platform
On Linux and macOS the system SHALL create a wireguard tun device directly via
`tun::create_as_async` (`create_wireguard_device`), assigning the interface's IPv4 address and MTU
up front, disabling the `tun` crate's own route installation on macOS
(`platform_config.enable_routing(false)`, since `nym-routing` owns routing there), and separately
assigning any IPv6 address via `tun_ipv6::set_ipv6_addr` once the interface exists. On iOS and
Android the system SHALL instead obtain an already-existing fd (`create_tun_device`) — on iOS by
locating the NetworkExtension's own utun control-socket fd, on Android from
`AndroidTunProvider::configure_tunnel` — and wrap it as a `tun::Configuration` with
`close_fd_on_drop(false)` on iOS (since the NetworkExtension owns the real fd). Before handing any
Unix fd to `nym-wg-go`, the system SHALL duplicate it via `DupFd::dup_fd` (`libc::dup` plus
ensuring `O_NONBLOCK`) so the engine's close of its copy never closes the original device.
- **Implementation**: `TunnelMonitor::create_wireguard_device::nym-vpn-core/crates/nym-vpn-lib/src/tunnel_state_machine/tunnel_monitor.rs`
- **Implementation**: `TunnelMonitor::create_tun_device::nym-vpn-core/crates/nym-vpn-lib/src/tunnel_state_machine/tunnel_monitor.rs`
- **Implementation**: `DupFd::dup_fd::nym-vpn-core/crates/nym-vpn-lib/src/tunnel_state_machine/tunnel/wireguard/fd.rs`

#### Scenario: NYM-VPN-SCE-01459 — macOS disables the tun crate's own routing
- **WHEN** `create_wireguard_device` runs on macOS
- **THEN** `platform_config.enable_routing(false)` is set on the `tun::Configuration` before the
  device is created, leaving route installation entirely to `nym-routing`

#### Scenario: NYM-VPN-SCE-01460 — IPv6 address is applied after device creation, not in the initial config
- **WHEN** `create_wireguard_device` is called with `interface_ipv6` set to `Some(addr)`
- **THEN** the device is first created and named, and only then is `tun_ipv6::set_ipv6_addr`
  called against that interface name to add the IPv6 address

#### Scenario: NYM-VPN-SCE-01461 — A duplicated fd survives the engine closing its copy
- **WHEN** `DupFd::dup_fd` is called on a tun device's raw fd and the duplicate is later closed by
  the WireGuard engine
- **THEN** the original tun device's fd remains open and usable, because `dup_fd` returned an
  independent `OwnedFd` over the same file description

### Requirement: NYM-VPN-REQ-00433 — Client WireGuard keypairs are generated per gateway, cached with a randomized TTL, and can be bulk-invalidated
The system SHALL hold one `entry_keypair` and one `exit_keypair` per gateway identity in a
`WireguardKeysDb`, backed by `OnDiskKeys` (SQLite) when a database directory is configured or
`InMemEphemeralKeys` otherwise. `load_or_create_keys(gateway_id)` SHALL return the stored keypair
pair unless no row exists or the stored `expiration_time` has passed, in which case it SHALL
generate a fresh x25519 keypair pair from a cryptographically secure RNG (`random_keys` passes
`rand::rng()` to `WireguardKeys::generate_new`, which requires a `CryptoRng`) and persist
it. `OnDiskKeys` SHALL assign each freshly generated row an expiration drawn uniformly between one
and two weeks from now (`random_timestamp_from`); `InMemEphemeralKeys` SHALL instead stamp
`expiration_time` as the current instant, so every ephemeral lookup is already expired and
therefore regenerates a keypair on essentially every call. `clear_keys()` SHALL delete every
persisted or in-memory keypair unconditionally (a bulk rotation, not a per-gateway one), and the
daemon SHALL refuse a rotate-keys request while the tunnel is not `Disconnected`.
- **Implementation**: `WireguardKeysDb::load_or_create_keys::nym-vpn-core/crates/nym-vpn-store/src/keys/wireguard/mod.rs`
- **Implementation**: `WireguardKeys::generate_new::nym-vpn-core/crates/nym-vpn-store/src/keys/wireguard/keys.rs`
- **Implementation**: `OnDiskKeys::load_or_create_keys::nym-vpn-core/crates/nym-vpn-store/src/keys/wireguard/persistence/on_disk.rs`
- **Implementation**: `InMemEphemeralKeys::load_or_create_keys::nym-vpn-core/crates/nym-vpn-store/src/keys/wireguard/persistence/ephemeral.rs`
- **Implementation**: `random_timestamp_from::nym-vpn-core/crates/nym-vpn-store/src/keys/wireguard/persistence/mod.rs`
- **Implementation**: `random_keys::nym-vpn-core/crates/nym-vpn-store/src/keys/wireguard/persistence/mod.rs`
- **Implementation**: `handle_rotate_keys::nym-vpn-core/crates/nym-vpn-account-controller/src/commands/handler.rs`

#### Scenario: NYM-VPN-SCE-01462 — An unexpired on-disk keypair is reused
- **WHEN** `OnDiskKeys::load_or_create_keys(gateway_id)` is called and a stored row exists whose
  `expiration_time` is in the future
- **THEN** the stored keypair is returned unchanged and no new row is written

#### Scenario: NYM-VPN-SCE-01463 — Ephemeral storage regenerates on every call
- **WHEN** no `database_dir` is configured and `load_or_create_keys(gateway_id)` is called twice in
  a row against `InMemEphemeralKeys`
- **THEN** the second call observes the first call's entry as already expired and returns a freshly
  generated keypair pair, not the one from the first call

#### Scenario: NYM-VPN-SCE-01464 — Rotate-keys is refused while connected
- **WHEN** a rotate-keys request is issued while the tunnel state is anything other than
  `Disconnected`
- **THEN** the daemon returns an error and does not call `clear_keys()`, per the guard in
  `vpn_service.rs`'s `handle_rotate_keys`

### Requirement: NYM-VPN-REQ-00434 — The pre-shared key is an opaque per-registration secret with no client-side generation, storage or rotation
The system SHALL treat a hop's pre-shared key purely as `wireguard_config.psk:
Option<PresharedKey>` carried in the gateway's registration response and copied verbatim onto
`WgPeer::preshared_key`; `nym-vpn-lib`/`nym-vpn-store` SHALL NOT generate, persist, or rotate a PSK
independently of that per-connection registration response. The system SHALL redact the PSK from
every `Debug` implementation that touches it (`WgPeer`, `wireguard_go::InterfaceConfig`/`PeerConfig`
analogues) and SHALL hex-encode it onto the UAPI `preshared_key` key only when present, never
logging or persisting the raw bytes.
- **Implementation**: `WgPeer::nym-vpn-core/crates/nym-vpn-lib/src/wg_config.rs`
- **Implementation**: `WgNodeConfig::with_wireguard_config::nym-vpn-core/crates/nym-vpn-lib/src/wg_config.rs`
- **Implementation**: `PeerConfig::append_to::nym-vpn-core/crates/nym-wg-go/src/lib.rs`

#### Scenario: NYM-VPN-SCE-01465 — A registration response without a PSK produces a keyless peer
- **WHEN** `wireguard_config.psk` is `None` in the registration response passed to
  `with_wireguard_config`
- **THEN** the resulting `WgPeer::preshared_key` is `None` and the UAPI blob for that peer omits
  the `preshared_key` line entirely

#### Scenario: NYM-VPN-SCE-01466 — A PSK is never visible in logs
- **WHEN** a `WgPeer` carrying `Some(psk)` is formatted via its `Debug` impl for logging
- **THEN** the output shows `preshared_key: "(hidden)"` rather than the key material

### Requirement: NYM-VPN-REQ-00435 — The in-tunnel bandwidth metadata client resolves its endpoint from a signal carrying either an interface name or a TCP proxy address
The system SHALL construct a `MetadataClient` bound to a `gateway_id`, `base_url` and `bind_ip`,
holding a `TunUpReceiver` it has not yet consumed. On first use, `lazy_client()` SHALL await that
receiver's `TunUpSendData`, then build the underlying HTTP client (`LazyMetadataClient::new`):
when the signal carries `TunUpSendDataType::InterfaceName`, the client SHALL bind its requests to
that interface (Linux/iOS unconditionally, Android only when the running kernel is 5.7 or newer,
per `kernel_supports_interface_binding`) and to `bind_ip`; when it carries
`TunUpSendDataType::TcpProxy(addr)`, the client SHALL instead rewrite `base_url`'s host and port to
that proxy address. The client SHALL report endpoint reachability back over
`metadata_endpoint_reachable_tx` based on whether an initial `client.version()` call succeeded, and
SHALL expose `query_bandwidth`/`topup_bandwidth`/`check_upgrade_mode` dispatching to the `v1` or
`v2` wire types matching the negotiated `Version`.
- **Implementation**: `MetadataClient::new::nym-vpn-core/crates/nym-wg-metadata-client/src/lib.rs`
- **Implementation**: `MetadataClient::lazy_client::nym-vpn-core/crates/nym-wg-metadata-client/src/lib.rs`
- **Implementation**: `LazyMetadataClient::new::nym-vpn-core/crates/nym-wg-metadata-client/src/lib.rs`
- **Implementation**: `MetadataClient::query_bandwidth::nym-vpn-core/crates/nym-wg-metadata-client/src/lib.rs`
- **Implementation**: `MetadataEvent::new_proxy::nym-vpn-core/crates/nym-vpn-lib/src/tunnel_state_machine/tunnel/wireguard/mod.rs`
- **Implementation**: `MetadataEvent::new_tunnel::nym-vpn-core/crates/nym-vpn-lib/src/tunnel_state_machine/tunnel/wireguard/mod.rs`

#### Scenario: NYM-VPN-SCE-01467 — Netstack mode signals a TCP proxy address instead of an interface name
- **WHEN** `MetadataEvent::new_proxy(tx, addr)` is converted `Into<TunUpSendData>`
- **THEN** the resulting `data_type` is `TunUpSendDataType::TcpProxy(addr)`, and
  `LazyMetadataClient::new` rewrites `base_url`'s host/port to that address rather than binding an
  interface

#### Scenario: NYM-VPN-SCE-01468 — Android skips interface binding on an old kernel
- **WHEN** `TunUpSendDataType::InterfaceName` is signalled on Android and
  `kernel_supports_interface_binding()` returns `false`
- **THEN** the reqwest builder is left without `.interface(...)`, only `.local_address(bind_ip)`

#### Scenario: NYM-VPN-SCE-01469 — An unreachable metadata endpoint is still recorded, not just an error
- **WHEN** the initial `client.version()` call inside `LazyMetadataClient::new` fails
- **THEN** `false` is still sent over `metadata_endpoint_reachable_tx` before the error is returned
  to the caller

### Requirement: NYM-VPN-REQ-00436 — Android's ad-block DNS filter operates by packet-level substitution between the tun device and the engine
The system SHALL, when a `DnsFilter` is supplied for the Android netstack exit hop, create an
`AF_UNIX SOCK_DGRAM` socket pair via `DnsFilterProxy::start`, hand one end to `wireguard-go` as its
`TunnelFd::Proxy` "tun device", and run the other end (plus the real tun device) in a background
task (`run_proxy`). For each packet read from the tun device, the system SHALL parse it as IPv4 or
IPv6 (`maybe_nxdomain_v4`/`maybe_nxdomain_v6`), inspect UDP destination-port-53 payloads as a DNS
query, and — only when `dns_filter.should_block(domain)` reports a block — synthesize an NXDOMAIN
DNS response (`build_nxdomain_dns`), wrap it in a checksum-correct reply UDP/IP packet
(`build_udp_response_v4`/`_v6`) with source and destination swapped, and write that reply straight
back to the tun device instead of forwarding the query to `wireguard-go`. Every other packet SHALL
be forwarded unmodified to the proxy socket end feeding `wireguard-go`, and every packet received
from that socket SHALL be written back to the tun device unmodified.
- **Implementation**: `DnsFilterProxy::start::nym-vpn-core/crates/nym-vpn-lib/src/tunnel_state_machine/tunnel/wireguard/dns_filter_proxy.rs`
- **Implementation**: `run_proxy::nym-vpn-core/crates/nym-vpn-lib/src/tunnel_state_machine/tunnel/wireguard/dns_filter_proxy.rs`
- **Implementation**: `build_nxdomain_dns::nym-vpn-core/crates/nym-vpn-lib/src/tunnel_state_machine/tunnel/wireguard/dns_filter_proxy.rs`
- **Implementation**: `build_udp_response_v4::nym-vpn-core/crates/nym-vpn-lib/src/tunnel_state_machine/tunnel/wireguard/dns_filter_proxy.rs`

#### Scenario: NYM-VPN-SCE-01470 — A blocked domain never reaches the WireGuard session
- **WHEN** a DNS query for a domain that `dns_filter.should_block` reports as blocked arrives on
  the tun device
- **THEN** an NXDOMAIN response is written back to the tun device and the original query packet is
  never sent to the `wireguard-go` proxy socket

#### Scenario: NYM-VPN-SCE-01471 — Non-DNS traffic passes through untouched
- **WHEN** a TCP packet (or any UDP packet not addressed to port 53) is read from the tun device
- **THEN** `maybe_nxdomain` returns `None` and the packet is forwarded verbatim to the proxy socket

#### Scenario: NYM-VPN-SCE-01472 — An IPv6 NXDOMAIN reply recomputes the correct UDP checksum
- **WHEN** `build_udp_response_v6` constructs a reply for a blocked IPv6 DNS query
- **THEN** the reply's UDP checksum is computed via `udp::ipv6_checksum` over the swapped
  source/destination addresses, not copied from the original query
