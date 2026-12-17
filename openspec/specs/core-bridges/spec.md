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

### Requirement: NYM-VPN-REQ-00491 — The client selects a usable transport from the entry gateway's bridge parameters
The system SHALL read the entry gateway's advertised bridge parameters (a descriptor
carrying, per transport, one or more bridge addresses, the server identity key, and
transport-specific options), and SHALL select a usable transport from them. As shipped
the system SHALL select the QUIC (`quic_plain`) transport, and SHALL treat a gateway
with no bridge parameters as having no bridge to offer.
- **Implementation**: `Gateway.get_bridge_params::nym-vpn-core/crates/nym-gateway-directory/src/entries/gateway/mod.rs`
- **Implementation**: `BridgeInformation::nym-vpn-core/crates/nym-vpn-proto/proto/nym_vpn_service.proto`

#### Scenario: NYM-VPN-SCE-01602 — QUIC transport is selected when advertised
- **WHEN** the entry gateway advertises a `quic_plain` transport in its bridge parameters
- **THEN** the client selects the QUIC transport parameters for the connection

#### Scenario: NYM-VPN-SCE-01603 — Gateway without bridge parameters offers no bridge
- **WHEN** the entry gateway has no bridge parameters
- **THEN** `get_bridge_params` returns none and no bridge connection is attempted

### Requirement: NYM-VPN-REQ-00492 — Entry-gateway selection prefers bridge-capable gateways when bridges are enabled
The system SHALL, when bridges are enabled, restrict entry-gateway selection to gateways
that advertise bridge parameters, so that a bridge connection can actually be
established.
- **Implementation**: `selector::nym-vpn-core/crates/nym-vpn-lib/src/tunnel_state_machine/tunnel/gateway_provider/selector.rs`

#### Scenario: NYM-VPN-SCE-01604 — Entry gateways filtered to bridge-capable
- **WHEN** entry-gateway selection runs with bridges enabled
- **THEN** only gateways advertising bridge parameters are considered as entry candidates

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

### Requirement: NYM-VPN-REQ-00496 — Firewall exceptions cover bridge endpoints and exclude the direct WireGuard entry endpoint in bridge mode
The system SHALL, when bridges are enabled and the entry gateway has bridge parameters,
add the bridge endpoint addresses to the connecting-state firewall exceptions, and SHALL
NOT add the direct WireGuard entry endpoint to the firewall in bridge mode, because entry
traffic reaches the gateway through the bridge rather than directly.
- **Implementation**: `bridge_endpoints::nym-vpn-core/crates/nym-vpn-lib/src/tunnel_state_machine/states/connecting_state.rs`

#### Scenario: NYM-VPN-SCE-01612 — Bridge endpoints allowed through the firewall
- **WHEN** the connecting-state firewall policy is assembled with bridges enabled and bridge parameters present
- **THEN** the bridge endpoint addresses are included in the allowed set

#### Scenario: NYM-VPN-SCE-01613 — Direct WireGuard entry endpoint not allowed in bridge mode
- **WHEN** bridges are enabled
- **THEN** the direct WireGuard entry endpoint is not added to the firewall exceptions
