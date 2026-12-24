# bridges

## Purpose

Bridges are the NymVPN client's obfuscating transport layer: instead of sending
WireGuard directly to an entry gateway's UDP endpoint, the client connects to a
**bridge** — a server-side transparent forwarder colocated with the entry gateway —
over a protocol-mimicking transport (QUIC, TLS, or SSH), and the bridge unwraps the
traffic and forwards it to the gateway. WireGuard performs the ultimate
authentication, so the transport is only a wrapper whose purpose is to resist protocol
fingerprinting and endpoint blocking.

This spec is written from the perspective of the **NymVPN app as a client of the
bridge**. The transport protocols and the bridge server live in the separate
`nym-bridges` repository (consumed here as the `nym-bridges` / `nym-bridges-types`
crates); this spec captures the client-side integration in `nym-vpn-client`: gating,
descriptor selection, connection establishment, WireGuard endpoint redirection, and
firewall handling. As shipped, the client uses the QUIC (`quic_plain`) transport.

## Requirements

### Requirement: NYM-VPN-REQ-00490 — Bridges are gated by an enable flag on WireGuard tunnels
The system SHALL treat bridges as enabled only when the tunnel type is WireGuard and the
`enable_bridges` option is set, and SHALL expose toggling this option over the daemon
gRPC interface. When bridges are not enabled, the client SHALL connect WireGuard
directly to the entry gateway without a bridge.
- **Implementation**: `TunnelSettings.bridges_enabled::nym-vpn-core/crates/nym-vpn-lib/src/tunnel_state_machine/mod.rs`
- **Implementation**: `SetEnableBridges::nym-vpn-core/crates/nym-vpn-proto/proto/nym_vpn_service.proto`

#### Scenario: NYM-VPN-SCE-01600 — Bridges enabled on a WireGuard tunnel
- **WHEN** the tunnel type is WireGuard and `enable_bridges` is true
- **THEN** `bridges_enabled()` returns true and the bridge connection path is taken

#### Scenario: NYM-VPN-SCE-01601 — Bridges ignored on a non-WireGuard tunnel
- **WHEN** the tunnel type is Mixnet, regardless of `enable_bridges`
- **THEN** `bridges_enabled()` returns false and WireGuard is not established over a bridge

### Requirement: NYM-VPN-REQ-00491 — The client selects usable bridge transports from the entry gateway's bridge parameters
The system SHALL read the entry gateway's advertised bridge parameters (a descriptor carrying, per transport, one or more bridge addresses, the server identity key, and transport-specific options), and SHALL select a usable transport from them.
The system SHALL prefer the QUIC (`quic_plain`) transport, and `get_bridge_params` SHALL return the gateway's advertised QUIC transport parameters.
When fallback is allowed, the system SHALL also offer the gateway's usable TLS (`tls_plain`) and SSH (`ssh_plain`) bridges as fallback candidates, separate from the QUIC candidates. When fallback is not allowed, the system SHALL offer only QUIC bridges.
Advertised transport types that are not bridges (such as AmneziaWG) SHALL NOT be treated as bridges.
The system SHALL treat a gateway with no bridge parameters as having no bridge to offer.
- **Implementation**: `Gateway.get_bridge_params::nym-vpn-core/crates/nym-gateway-directory/src/entries/gateway/mod.rs`
- **Implementation**: `Gateway.bridge_candidates::nym-vpn-core/crates/nym-gateway-directory/src/entries/gateway/mod.rs`
- **Implementation**: `BridgeInformation::nym-vpn-core/crates/nym-vpn-proto/proto/nym_vpn_service.proto`

#### Scenario: NYM-VPN-SCE-01602 — QUIC transport is selected when advertised
- **WHEN** the entry gateway advertises a `quic_plain` transport in its bridge parameters
- **THEN** the client selects the QUIC transport parameters for the connection

#### Scenario: NYM-VPN-SCE-01603 — Gateway without bridge parameters offers no bridge
- **WHEN** the entry gateway has no bridge parameters
- **THEN** `get_bridge_params` returns none, `bridge_candidates` returns no QUIC and no fallback candidates, and no bridge connection is attempted

#### Scenario: NYM-VPN-SCE-01653 — TLS and SSH bridges are offered as fallbacks when allowed
- **WHEN** the entry gateway has usable `tls_plain` or `ssh_plain` transports and `bridge_candidates` is called with fallback allowed
- **THEN** those TLS and SSH bridges are returned as fallback candidates alongside the QUIC candidates

#### Scenario: NYM-VPN-SCE-01654 — TLS and SSH bridges are not offered when fallback is disallowed
- **WHEN** the entry gateway has usable `tls_plain` or `ssh_plain` transports and `bridge_candidates` is called with fallback not allowed
- **THEN** no fallback candidates are returned and only QUIC bridges are offered

### Requirement: NYM-VPN-REQ-00492 — Entry-gateway selection is restricted to gateways supporting the bridge transport when bridges are used
The system SHALL, when bridges are used for a WireGuard tunnel, restrict entry-gateway selection to gateways that support the required bridge transport, so that a bridge connection can actually be established.
The required transport SHALL be TLS when the user's transport preference is TLS, SSH when the preference is SSH, and QUIC otherwise.
The system SHALL NOT apply the bridge restriction to mixnet tunnels; the mixnet entry list is never narrowed to bridge-capable gateways.
The system SHALL, when no entry gateway passes the bridge restriction but a gateway would be selectable without it, fail selection with an EntryGatewayHasNoBridge error.
- **Implementation**: `selector::nym-vpn-core/crates/nym-vpn-lib/src/tunnel_state_machine/tunnel/gateway_provider/selector.rs`

#### Scenario: NYM-VPN-SCE-01604 — Entry gateways filtered to bridge-capable
- **WHEN** entry-gateway selection runs for a WireGuard tunnel with bridges used and no transport preference
- **THEN** only gateways with QUIC bridges enabled are considered as entry candidates

#### Scenario: NYM-VPN-SCE-01655 — Pinned bridge transport selects matching entry gateways
- **WHEN** entry-gateway selection runs for a WireGuard tunnel with bridges used and the transport preference set to TLS or SSH
- **THEN** only gateways that have the pinned transport enabled are considered as entry candidates

#### Scenario: NYM-VPN-SCE-01656 — Mixnet entry selection is not narrowed to bridges
- **WHEN** entry-gateway selection runs for a mixnet tunnel with bridges requested
- **THEN** the entry candidates are not restricted to bridge-capable gateways

#### Scenario: NYM-VPN-SCE-01657 — Entry gateway without a bridge yields a dedicated error
- **WHEN** bridges are used for a WireGuard tunnel and the only entry gateway that would otherwise be selectable (for example, a pinned entry gateway) does not support the required bridge transport
- **THEN** selection fails with EntryGatewayHasNoBridge

### Requirement: NYM-VPN-REQ-00493 — Bridge addresses are filtered to IPv4 before connecting
The system SHALL remove non-IPv4 addresses from the selected transport parameters before
attempting a bridge connection.
- **Implementation**: `filter_bridge_params_ipv4_only::nym-vpn-core/crates/nym-vpn-lib/src/tunnel_state_machine/tunnel/transports/mod.rs`

#### Scenario: NYM-VPN-SCE-01605 — IPv6 bridge addresses removed
- **WHEN** the selected transport parameters contain both IPv4 and IPv6 addresses
- **THEN** only the IPv4 addresses remain in the parameters used to connect

### Requirement: NYM-VPN-REQ-00494 — The bridge transport connection is established with a bounded timeout and tunnel-bypassed socket
The system SHALL establish the transport connection to the bridge using the transport's
handshake (the QUIC handshake, or TCP connect plus the TLS or SSH handshake), verifying
the server identity against the descriptor's identity key, bounded by a connect timeout
(10 seconds) and cancellable via a shutdown token. On Linux and Android the system SHALL
bypass the bridge socket out of the tunnel — setting the tunnel firewall mark on Linux
and calling the tunnel provider's bypass on Android — so the bridge's own packets are not
routed back into the tunnel being built.
- **Implementation**: `BridgeConn.try_connect::nym-vpn-core/crates/nym-vpn-lib/src/tunnel_state_machine/tunnel_monitor.rs`
- **Implementation**: `BRIDGE_CONNECT_TIMEOUT::nym-vpn-core/crates/nym-vpn-lib/src/tunnel_state_machine/tunnel/transports/mod.rs`

#### Scenario: NYM-VPN-SCE-01606 — Transport connects within the timeout
- **WHEN** the transport handshake completes before the connect timeout elapses
- **THEN** a bridge connection is returned with the bridge's remote address as its endpoint

#### Scenario: NYM-VPN-SCE-01607 — Bridge socket is bypassed on Linux and Android
- **WHEN** the bridge socket is opened on Linux or Android
- **THEN** the socket is marked with the tunnel firewall mark (Linux) or bypassed via the tunnel provider (Android) so its traffic egresses outside the tunnel

#### Scenario: NYM-VPN-SCE-01608 — Connection attempt times out
- **WHEN** the transport handshake does not complete within the connect timeout
- **THEN** the attempt fails and no bridge connection is produced

### Requirement: NYM-VPN-REQ-00495 — A local UDP forwarder carries WireGuard over the transport and redirects the WireGuard entry endpoint
The system SHALL launch a local UDP forwarder over the established transport connection,
obtain its local listen address, and set the WireGuard entry endpoint to that listen
address so WireGuard datagrams are carried over the bridge; the system SHALL record both
the local listen address and the remote bridge address as the connection's bridge
address. The forwarder SHALL wait for the first WireGuard datagram within a bounded time
(21 seconds, covering five handshake attempts at the 5-second rekey timeout) before
giving up.
- **Implementation**: `UdpForwarder::nym-vpn-core/crates/nym-vpn-lib/src/tunnel_state_machine/tunnel/transports/mod.rs`
- **Implementation**: `BridgeAddress::nym-vpn-core/crates/nym-vpn-lib-types/src/connection_data.rs`
- **Implementation**: `WireguardTunnelData.effective_entry_endpoint::nym-vpn-core/crates/nym-vpn-lib/src/tunnel_state_machine/tunnel/wireguard/mod.rs`

#### Scenario: NYM-VPN-SCE-01609 — Forwarder listen address becomes the WireGuard entry endpoint
- **WHEN** the bridge connection is up and the forwarder has been launched
- **THEN** the forwarder's local listen address is used as the effective WireGuard entry endpoint, and the remote bridge address is retained as the effective remote endpoint

#### Scenario: NYM-VPN-SCE-01610 — Bridge address records both ends
- **WHEN** the forwarder is launched
- **THEN** a bridge address holding the local listen address and the remote bridge address is stored on the connection data

#### Scenario: NYM-VPN-SCE-01611 — No initial WireGuard datagram
- **WHEN** no WireGuard datagram arrives at the forwarder within the initial forward timeout
- **THEN** the forwarder gives up

### Requirement: NYM-VPN-REQ-00496 — Firewall exceptions cover bridge endpoints and exclude the direct WireGuard entry endpoint for bridge attempts
The system SHALL decide for each connection attempt whether it uses bridges. An attempt uses bridges only when the tunnel type is WireGuard. With BridgeMode::On every attempt uses bridges, with BridgeMode::Off none does, and with BridgeMode::Auto the first attempt does not use bridges and each reconnect switches the setting on or off.
On desktop platforms the system SHALL, when the current attempt uses bridges and gateways are selected, add the entry gateway's bridge endpoint addresses to the connecting-state firewall exceptions. These addresses SHALL be derived from the entry gateway together with the network's bridge-transport fallback setting.
The system SHALL NOT add the direct WireGuard entry endpoint to the firewall when the current attempt uses bridges, because entry traffic reaches the gateway through the bridge rather than directly. When the attempt does not use bridges, the direct WireGuard entry endpoint SHALL be added.
- **Implementation**: `bridge_endpoints_for::nym-vpn-core/crates/nym-vpn-lib/src/tunnel_state_machine/states/connecting_state.rs`
- **Implementation**: `enter_with_bridges::nym-vpn-core/crates/nym-vpn-lib/src/tunnel_state_machine/states/connecting_state.rs`

#### Scenario: NYM-VPN-SCE-01612 — Bridge endpoints allowed through the firewall
- **WHEN** the connecting-state firewall policy is assembled for an attempt that uses bridges and gateways are selected
- **THEN** the bridge endpoint addresses derived from the entry gateway and the bridge-transport fallback setting are included in the allowed set

#### Scenario: NYM-VPN-SCE-01613 — Direct WireGuard entry endpoint not allowed in bridge mode
- **WHEN** the current connection attempt uses bridges
- **THEN** the direct WireGuard entry endpoint is not added to the firewall exceptions

#### Scenario: NYM-VPN-SCE-01658 — Auto bridge mode attempt without bridge allows the direct entry endpoint
- **WHEN** BridgeMode::Auto is configured and the current WireGuard attempt does not use bridges
- **THEN** no bridge endpoints are added and the direct WireGuard entry endpoint is added to the firewall exceptions
