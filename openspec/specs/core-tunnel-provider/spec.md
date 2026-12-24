# tunnel-provider

## Purpose

The `tunnel-provider` domain is the seam between the Rust tunnel state machine in `nym-vpn-lib` and the mobile operating system's tunnel facility: the packet tunnel provider (`NEPacketTunnelProvider`) on iOS and `VpnService` on Android. `nym-vpn-lib` defines a platform-neutral `TunnelSettings` value and one per-platform trait (`OSTunProvider` on iOS, `AndroidTunProvider` on Android) that the state machine calls to program the tunnel interface. The `nym-vpn-lib-uniffi` crate re-exports foreign-implementable versions of those traits over UniFFI and supplies adapter types (`OSTunProviderImpl`, `AndroidTunProviderImpl`) that wrap the Swift or Kotlin implementation, convert settings into the UniFFI `TunnelNetworkSettings` record, and map foreign `VpnError` failures to `std::io::Error`. On iOS the domain also locates the utun file descriptor already owned by the packet tunnel process. The domain is consumed by `tunnel_state_machine` (tunnel monitor, error state, WireGuard connected tunnel) and constructed by `vpn_service.rs` in the UniFFI crate.

## Requirements

### Requirement: NYM-VPN-REQ-00322 — Tunnel settings are expressed as a platform-neutral value
The system SHALL describe a tunnel configuration as a `TunnelSettings` value carrying the tunnel interface addresses (`Vec<IpNetwork>`), the DNS servers to set on the interface (`Vec<IpAddr>`), the remote addresses that MUST be excluded from tunnel routing to prevent a network loop (`Vec<IpAddr>`), the device MTU (`u16`), and an `exclude_vpn_app` flag that, when true on Android, excludes the VPN application itself from the tunnel so control-plane traffic can use the physical interface.
- **Implementation**: `TunnelSettings::nym-vpn-core/crates/nym-vpn-lib/src/tunnel_provider/mod.rs`
- **Implementation**: `blocking_tunnel_settings::nym-vpn-core/crates/nym-vpn-lib/src/tunnel_state_machine/blocking_tun.rs`

#### Scenario: NYM-VPN-SCE-01099 — Blocking placeholder tunnel excludes the VPN app
- **WHEN** the tunnel state machine builds settings for the blocking placeholder tunnel used during Connecting, reconnect, or Error
- **THEN** the `TunnelSettings` has `exclude_vpn_app` set to `true`

#### Scenario: NYM-VPN-SCE-01100 — Live tunnel keeps the VPN app inside the tunnel
- **WHEN** the tunnel monitor builds settings for an established mixnet or WireGuard tunnel
- **THEN** the `TunnelSettings` has `exclude_vpn_app` set to `false`

#### Scenario: NYM-VPN-SCE-01101 — iOS ignores the exclude flag
- **WHEN** a `TunnelSettings` with `exclude_vpn_app` set to `true` is delivered to the iOS packet tunnel provider
- **THEN** the flag has no effect because the Network Extension framework has no equivalent, and the remaining settings are applied normally

### Requirement: NYM-VPN-REQ-00323 — Each mobile platform exposes exactly one tunnel provider trait
The system SHALL compile an `OSTunProvider` trait only when the target OS is iOS, exposing a single asynchronous `set_tunnel_network_settings(TunnelSettings) -> io::Result<()>` operation, and SHALL compile an `AndroidTunProvider` trait only when the target OS is Android, exposing a synchronous `bypass(socket: i32)` operation and a synchronous `configure_tunnel(TunnelSettings) -> io::Result<RawFd>` operation. Both traits MUST be `Send + Sync + Debug` so the state machine can hold them behind an `Arc<dyn ...>`.
- **Implementation**: `OSTunProvider::nym-vpn-core/crates/nym-vpn-lib/src/tunnel_provider/mod.rs`
- **Implementation**: `AndroidTunProvider::nym-vpn-core/crates/nym-vpn-lib/src/tunnel_provider/mod.rs`

#### Scenario: NYM-VPN-SCE-01102 — iOS build surface
- **WHEN** `nym-vpn-lib` is compiled for `target_os = "ios"`
- **THEN** `tunnel_provider::OSTunProvider` and the `tunnel_provider::ios` module are available and `AndroidTunProvider` is not

#### Scenario: NYM-VPN-SCE-01103 — Android build surface
- **WHEN** `nym-vpn-lib` is compiled for `target_os = "android"`
- **THEN** `tunnel_provider::AndroidTunProvider` is available and neither `OSTunProvider` nor the `ios` module is compiled

#### Scenario: NYM-VPN-SCE-01104 — Desktop build surface
- **WHEN** `nym-vpn-lib` is compiled for a non-mobile target
- **THEN** only the `TunnelSettings` struct is exported from `tunnel_provider`

### Requirement: NYM-VPN-REQ-00324 — UniFFI exports foreign-implementable provider traits
The system SHALL export, through UniFFI with `with_foreign`, an iOS `OSTunProvider` trait whose `set_tunnel_network_settings` accepts a `TunnelNetworkSettings` record and returns `Result<(), VpnError>`, and an Android `AndroidTunProvider` trait whose `bypass(i32)` returns nothing and whose `configure_tunnel(TunnelNetworkSettings)` returns `Result<RawFd, VpnError>`, so that the Swift and Kotlin applications implement the operating-system interaction and Rust only calls it.
- **Implementation**: `OSTunProvider::nym-vpn-core/crates/nym-vpn-lib-uniffi/src/tunnel_provider/ios.rs`
- **Implementation**: `AndroidTunProvider::nym-vpn-core/crates/nym-vpn-lib-uniffi/src/tunnel_provider/android.rs`

#### Scenario: NYM-VPN-SCE-01105 — Swift packet tunnel implements the iOS trait
- **WHEN** the iOS application registers an object conforming to the generated `OsTunProvider` Swift protocol (UniFFI camel-cases the Rust `OSTunProvider` name)
- **THEN** Rust can invoke `set_tunnel_network_settings` on it and receive either success or a `VpnError`

#### Scenario: NYM-VPN-SCE-01106 — Kotlin VpnService implements the Android trait
- **WHEN** the Android application registers an object implementing the generated `AndroidTunProvider` interface
- **THEN** Rust can invoke `bypass` and `configure_tunnel` on it and receive a raw tunnel file descriptor or a `VpnError` from `configure_tunnel`

### Requirement: NYM-VPN-REQ-00325 — The iOS adapter bridges the foreign provider into the library trait
The system SHALL provide an `OSTunProviderImpl` adapter constructed from an `Arc<dyn OSTunProvider>` (the UniFFI trait) that implements `nym_vpn_lib::tunnel_provider::OSTunProvider` by converting the incoming `TunnelSettings` into `TunnelNetworkSettings`, awaiting the foreign `set_tunnel_network_settings`, and mapping any `VpnError` to `std::io::Error::other` carrying the error's display string. The adapter MUST be `Clone` and `repr(transparent)` over the inner `Arc`.
- **Implementation**: `OSTunProviderImpl::nym-vpn-core/crates/nym-vpn-lib-uniffi/src/tunnel_provider/ios.rs`
- **Implementation**: `OSTunProviderImpl.new::nym-vpn-core/crates/nym-vpn-lib-uniffi/src/tunnel_provider/ios.rs`

#### Scenario: NYM-VPN-SCE-01107 — Settings applied successfully
- **WHEN** the state machine calls `set_tunnel_network_settings` on an `OSTunProviderImpl` and the Swift implementation returns success
- **THEN** the adapter returns `Ok(())`

#### Scenario: NYM-VPN-SCE-01108 — Foreign implementation fails
- **WHEN** the Swift implementation returns a `VpnError`
- **THEN** the adapter returns an `io::Error` of kind `Other` whose message is the `VpnError`'s `to_string()` output

#### Scenario: NYM-VPN-SCE-01109 — Adapter is constructed by the VPN service
- **WHEN** `vpn_service.rs` starts the tunnel on iOS
- **THEN** it wraps the application-supplied provider in `OSTunProviderImpl::new` and hands the result to the tunnel state machine

### Requirement: NYM-VPN-REQ-00326 — The Android adapter bridges the foreign provider into the library trait
The system SHALL provide an `AndroidTunProviderImpl` adapter constructed from an `Arc<dyn AndroidTunProvider>` (the UniFFI trait) that implements `nym_vpn_lib::tunnel_provider::AndroidTunProvider` by forwarding `bypass(socket)` unchanged to the foreign implementation, and by converting the incoming `TunnelSettings` into `TunnelNetworkSettings` for `configure_tunnel`, returning the foreign `RawFd` on success and mapping any `VpnError` to `std::io::Error::other` carrying the error's display string.
- **Implementation**: `AndroidTunProviderImpl::nym-vpn-core/crates/nym-vpn-lib-uniffi/src/tunnel_provider/android.rs`
- **Implementation**: `AndroidTunProviderImpl.new::nym-vpn-core/crates/nym-vpn-lib-uniffi/src/tunnel_provider/android.rs`

#### Scenario: NYM-VPN-SCE-01110 — Tunnel configured successfully
- **WHEN** the state machine calls `configure_tunnel` on an `AndroidTunProviderImpl` and the Kotlin implementation returns a file descriptor
- **THEN** the adapter returns `Ok(fd)` with that same raw descriptor

#### Scenario: NYM-VPN-SCE-01111 — Tunnel configuration fails
- **WHEN** the Kotlin implementation returns a `VpnError` from `configure_tunnel`
- **THEN** the adapter returns an `io::Error` of kind `Other` whose message is the `VpnError`'s `to_string()` output

#### Scenario: NYM-VPN-SCE-01112 — Socket bypass is forwarded without transformation
- **WHEN** any caller in the state machine (WireGuard connected tunnel, tunnel monitor websocket or bridge callbacks, SOCKS5 socket protector) calls `bypass(fd)` with a socket descriptor
- **THEN** the adapter calls the foreign `bypass` with the identical `i32` and returns nothing

### Requirement: NYM-VPN-REQ-00327 — Library settings are converted into the UniFFI network settings record
The system SHALL convert a `TunnelSettings` into a `TunnelNetworkSettings` record by partitioning interface addresses into IPv4 and IPv6 settings (omitting a family whose address list is empty), adding an included `Specific` route for each interface address (destination = network, mask/prefix = network prefix, gateway = the interface IP) plus a `Specific` catch-all route with unspecified destination and zero prefix per family (the `Default` variant is not used), setting `tunnel_remote_address` to `"127.0.0.1"`, copying `mtu` and `exclude_vpn_app`, and emitting DNS settings whose `servers` are the supplied DNS servers, whose `search_domains` is `None`, and whose `match_domains` is a single empty string. On Android the bypass list MUST contain the remote addresses plus any DNS server for which `nym_firewall_config::is_local_address` is true, each emitted as a host-prefix excluded route in its family; on iOS the bypass list MUST be empty. When a family's bypass list is empty its `excluded_routes` MUST be `None`.
- **Implementation**: `TunnelNetworkSettings::nym-vpn-core/crates/nym-vpn-lib-uniffi/src/tunnel_provider/tunnel_settings.rs`
- **Implementation**: `TunnelNetworkSettings.ipv4_settings::nym-vpn-core/crates/nym-vpn-lib-uniffi/src/tunnel_provider/tunnel_settings.rs`
- **Implementation**: `TunnelNetworkSettings.ipv6_settings::nym-vpn-core/crates/nym-vpn-lib-uniffi/src/tunnel_provider/tunnel_settings.rs`
- **Implementation**: `TunnelNetworkSettings.bypass_addresses::nym-vpn-core/crates/nym-vpn-lib-uniffi/src/tunnel_provider/tunnel_settings.rs`

#### Scenario: NYM-VPN-SCE-01113 — IPv4-only interface addresses
- **WHEN** `TunnelSettings.interface_addresses` contains only IPv4 networks
- **THEN** the resulting record has `ipv4_settings` populated with those addresses and `ipv6_settings` equal to `None`

#### Scenario: NYM-VPN-SCE-01114 — Android excludes remote and local DNS addresses
- **WHEN** the conversion runs on Android with remote addresses and a DNS server inside a local range, and the matching IP family has at least one interface address
- **THEN** each of those addresses appears as a host-prefix (`/32` or `/128`) excluded route in that family's settings; a bypass address whose family has no interface address is dropped

#### Scenario: NYM-VPN-SCE-01115 — iOS excludes nothing
- **WHEN** the conversion runs on iOS
- **THEN** no excluded routes are emitted, because connections initiated inside the packet tunnel already bypass the tunnel interface

### Requirement: NYM-VPN-REQ-00328 — The iOS packet tunnel's utun descriptor is located and duplicated
The system SHALL locate the tunnel file descriptor owned by the packet tunnel provider by probing descriptors 0 through 1023, accepting a descriptor only when `getpeername` succeeds with an `AF_SYSTEM` peer and a `CTLIOCGINFO` ioctl for the `com.apple.net.utun_control` control name yields a control id equal to the peer's `sc_id`. The system SHALL return a duplicated `OwnedFd` of the first match via `try_clone_to_owned` and MUST NOT close the original descriptor, which remains owned by the packet tunnel.
- **Implementation**: `get_tun_fd::nym-vpn-core/crates/nym-vpn-lib/src/tunnel_provider/ios.rs`

#### Scenario: NYM-VPN-SCE-01116 — Tunnel descriptor exists
- **WHEN** a descriptor below 1024 is a utun control socket
- **THEN** `get_tun_fd` returns an `OwnedFd` that is a `dup` of that descriptor and the original stays open

#### Scenario: NYM-VPN-SCE-01117 — No tunnel descriptor found
- **WHEN** none of descriptors 0 through 1023 matches the utun control socket
- **THEN** `get_tun_fd` returns an `io::Error` of kind `NotFound` with the message `"Cannot locate the tunnel device descriptor"`

#### Scenario: NYM-VPN-SCE-01118 — Duplication fails
- **WHEN** the matching descriptor is found but the `fcntl`-based duplication fails
- **THEN** `get_tun_fd` returns the underlying `io::Error` from `try_clone_to_owned`

### Requirement: NYM-VPN-REQ-00329 — The tunnel state machine drives providers through the library traits
The system SHALL let the tunnel state machine program the OS tunnel exclusively through `nym_vpn_lib::tunnel_provider` traits: on iOS the tunnel monitor MUST first call `get_tun_fd` (surfacing failure as `Error::LocateTunDevice`) and then `set_tunnel_network_settings`, and the error state MUST reapply the blocking placeholder settings through `set_tunnel_network_settings`; on Android the tunnel monitor MUST call `configure_tunnel` to obtain the live tunnel descriptor, the state machine MUST call `configure_tunnel` with `blocking_tunnel_settings` to install the blocking placeholder and retain its `OwnedFd`, and `bypass` MUST be called for WireGuard UDP sockets, the gateway websocket, bridge sockets, and SOCKS5 proxy sockets so they stay off the tunnel. Any `io::Error` returned by `configure_tunnel` or `set_tunnel_network_settings` during tunnel bring-up MUST be surfaced as `Error::ConfigureTunnelProvider` carrying the error's display string. When the iOS error state fails to apply the blocking placeholder settings, the helper MUST log the error and return, and the error state MUST keep its original reason rather than surface `Error::ConfigureTunnelProvider`.
- **Implementation**: `TunnelMonitor.create_tun_device::nym-vpn-core/crates/nym-vpn-lib/src/tunnel_state_machine/tunnel_monitor.rs`
- **Implementation**: `ErrorState.set_blocking_network_settings::nym-vpn-core/crates/nym-vpn-lib/src/tunnel_state_machine/states/error_state.rs`
- **Implementation**: `SharedState.install_android_blocking_tun::nym-vpn-core/crates/nym-vpn-lib/src/tunnel_state_machine/mod.rs`

#### Scenario: NYM-VPN-SCE-01119 — iOS tunnel bring-up
- **WHEN** the tunnel monitor starts a tunnel on iOS
- **THEN** it obtains a duplicated utun descriptor via `get_tun_fd`, and if that fails the tunnel fails with `Error::LocateTunDevice`; otherwise it builds the tun device with `close_fd_on_drop(false)` and then calls `set_tunnel_network_settings` with the converted settings

#### Scenario: NYM-VPN-SCE-01120 — Android tunnel bring-up
- **WHEN** the tunnel monitor starts a tunnel on Android
- **THEN** it calls `configure_tunnel` with the converted settings and uses the returned descriptor as the tunnel device

#### Scenario: NYM-VPN-SCE-01121 — WireGuard sockets bypass the tunnel on Android
- **WHEN** the WireGuard connected tunnel obtains its IPv4 or IPv6 UDP socket descriptor on Android
- **THEN** it calls the provider's `bypass` with that descriptor so handshake traffic uses the physical interface

#### Scenario: NYM-VPN-SCE-01122 — Provider rejects the settings
- **WHEN** `configure_tunnel` (Android) or `set_tunnel_network_settings` (iOS) returns an `io::Error`
- **THEN** the tunnel bring-up fails with `Error::ConfigureTunnelProvider` whose payload is the error's `to_string()`, and the resulting error state reason is `ErrorStateReason::TunnelProvider`

### Requirement: NYM-VPN-REQ-00330 — UniFFI route and settings records
The system SHALL export `Ipv4Route` and `Ipv6Route` as UniFFI enums with a `Default` variant and a `Specific` variant (`destination` plus `subnet_mask` for IPv4 or `prefix_length` for IPv6, and an optional `gateway`), each exposing exported `destination()` and `prefix_length()` accessors where `Default` yields the unspecified address and prefix 0 and IPv4 `Specific` derives its prefix from the mask via `ipv4_mask_to_prefix` falling back to 32. The system SHALL export `Ipv4Settings` and `Ipv6Settings` records carrying `addresses`, optional `included_routes`, and optional `excluded_routes`, a `DnsSettings` record carrying `servers`, optional `search_domains`, and optional `match_domains`, and a `TunnelNetworkSettings` record carrying `tunnel_remote_address`, optional `ipv4_settings`, optional `ipv6_settings`, optional `dns_settings`, `mtu`, and `exclude_vpn_app` with a UniFFI default of `false`.
- **Implementation**: `Ipv4Route::nym-vpn-core/crates/nym-vpn-lib-uniffi/src/tunnel_provider/tunnel_settings.rs`
- **Implementation**: `Ipv6Route::nym-vpn-core/crates/nym-vpn-lib-uniffi/src/tunnel_provider/tunnel_settings.rs`
- **Implementation**: `Ipv4Settings::nym-vpn-core/crates/nym-vpn-lib-uniffi/src/tunnel_provider/tunnel_settings.rs`
- **Implementation**: `Ipv6Settings::nym-vpn-core/crates/nym-vpn-lib-uniffi/src/tunnel_provider/tunnel_settings.rs`
- **Implementation**: `DnsSettings::nym-vpn-core/crates/nym-vpn-lib-uniffi/src/tunnel_provider/tunnel_settings.rs`

#### Scenario: NYM-VPN-SCE-01123 — Interface network becomes a specific route
- **WHEN** an `Ipv4Network` such as `10.0.0.5/24` is converted with `Ipv4Route::from`
- **THEN** the result is `Specific` with `destination` `10.0.0.0`, `subnet_mask` `255.255.255.0`, and `gateway` `Some(10.0.0.5)`, and `prefix_length()` returns 24

#### Scenario: NYM-VPN-SCE-01124 — Default route accessors
- **WHEN** `destination()` and `prefix_length()` are called on `Ipv4Route::Default` or `Ipv6Route::Default`
- **THEN** they return the unspecified address of that family and 0

#### Scenario: NYM-VPN-SCE-01125 — Foreign record omits exclude flag
- **WHEN** a foreign caller constructs `TunnelNetworkSettings` without supplying `exclude_vpn_app`
- **THEN** the field defaults to `false`

### Requirement: NYM-VPN-REQ-00331 — Android computes tunnel networks for VpnService routes
The system SHALL, on Android only, export `TunnelNetworkSettings.compute_tunnel_networks(allow_lan: bool) -> Vec<String>` which for each IP family builds an `IpRange` from the included routes, subtracts the range built from the excluded routes (skipping any route that cannot form a valid `Ipv4Net`/`Ipv6Net`, logging an error), and when `allow_lan` is true additionally subtracts `nym_firewall_config::ALLOWED_LAN_NETS` and `ALLOWED_LAN_MULTICAST_NETS` and then re-adds the single-host networks built from `nym_network_defaults::WG_TUN_DEVICE_IP_ADDRESS_V4` and `nym_network_defaults::WG_TUN_DEVICE_IP_ADDRESS_V6` (the exit metadata addresses). The result MUST be the IPv4 CIDR strings followed by the IPv6 CIDR strings; a family with no settings contributes nothing.
- **Implementation**: `TunnelNetworkSettings.compute_tunnel_networks::nym-vpn-core/crates/nym-vpn-lib-uniffi/src/tunnel_provider/tunnel_settings.rs`
- **Implementation**: `Ipv4Settings.tunnel_networks::nym-vpn-core/crates/nym-vpn-lib-uniffi/src/tunnel_provider/tunnel_settings.rs`
- **Implementation**: `Ipv6Settings.tunnel_networks::nym-vpn-core/crates/nym-vpn-lib-uniffi/src/tunnel_provider/tunnel_settings.rs`

#### Scenario: NYM-VPN-SCE-01126 — LAN bypass disabled
- **WHEN** `compute_tunnel_networks(false)` is called on settings whose IPv4 included routes are the interface network plus the catch-all and whose excluded routes are the remote gateway host
- **THEN** the returned CIDRs cover all of IPv4 space minus the gateway `/32`, followed by the IPv6 CIDRs if `ipv6_settings` is present

#### Scenario: NYM-VPN-SCE-01127 — LAN bypass enabled keeps exit metadata on tunnel
- **WHEN** `compute_tunnel_networks(true)` is called
- **THEN** the LAN and LAN-multicast networks are removed from the result and the host networks for `WG_TUN_DEVICE_IP_ADDRESS_V4` and `WG_TUN_DEVICE_IP_ADDRESS_V6` (for example `10.1.0.1`, `fc01::1`) are re-added so exit metadata still routes through the tunnel

#### Scenario: NYM-VPN-SCE-01128 — Missing family
- **WHEN** `ipv6_settings` is `None`
- **THEN** the result contains only IPv4 CIDR strings
