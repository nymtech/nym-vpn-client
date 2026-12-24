# nym-vpn-proto

## Purpose

The `nym-vpn-proto` crate is the wire contract between the Nym VPN daemon (`nym-vpnd`) and its local clients. It compiles `proto/nym_vpn_service.proto` into Rust gRPC/prost types at build time and exposes them under the `proto` module. Behind the `conversions` feature it maps those generated types to and from the shared `nym-vpn-lib-types` domain types, and behind the `rpc_client` feature it provides `RpcClient`, a typed asynchronous wrapper around the generated `NymVpnServiceClient` that connects over the platform IPC socket, performs every daemon RPC, and normalises transport, RPC status, and conversion failures into a single `Error` enum. It is consumed with the `rpc_client` feature by the `nym-vpnc` CLI, the desktop Tauri application (`nym-vpn-app/src-tauri`), the macOS-only UniFFI RPC wrapper in `nym-vpn-lib-uniffi/src/rpc.rs`, the test manager and the test runner; the `nym-vpnd` daemon itself depends on it with only the `conversions` feature to serve the generated `proto` types.

## Requirements

### Requirement: NYM-VPN-REQ-00203 — Generated protocol types are exposed behind feature gates
The crate SHALL compile `proto/nym_vpn_service.proto` with `tonic_prost_build` in its build script and SHALL re-export the generated `nym_vpn_service` package, together with `prost_types::Timestamp`, under the public `proto` module. The `conversions` module SHALL be available only when the `conversions` feature is enabled, and the `rpc_client` module SHALL be available only when the `rpc_client` feature is enabled, which in turn SHALL enable `conversions`.

#### Scenario: NYM-VPN-SCE-00704 — Default features
- **WHEN** the crate is built with no features enabled
- **THEN** only the `proto` module of generated message and service types is available, and neither `conversions` nor `rpc_client` is compiled

#### Scenario: NYM-VPN-SCE-00705 — rpc_client feature enabled
- **WHEN** the crate is built with the `rpc_client` feature
- **THEN** the `conversions` module, the `rpc_client` module, and the `nym-vpn-lib-types` and `nym-ipc` dependencies are all compiled in

### Requirement: NYM-VPN-REQ-00204 — RpcClient connects to the daemon over the platform IPC socket
The system SHALL construct an `RpcClient` by connecting a tonic `Endpoint` through a custom connector that calls `nym_ipc::client::connect` with the platform socket path, which SHALL be `/var/run/nym-vpn.sock` on Unix and `\\.\pipe\nym-vpn` on Windows. The system SHALL also offer a serial-connector constructor that accepts any tower service producing a bidirectional byte stream and an optional request timeout, wrapping connection failures as `Error::Transport`.
When the IPC connect fails, the system SHALL inspect the second-level `source()` of the tonic transport error as a `std::io::Error`. On Linux, if that error wraps a `nym_ipc::client::NoAuthenticationAgent`, the system SHALL return `Error::NoAuthenticationAgent`. Otherwise, if its kind is `PermissionDenied`, the system SHALL return `Error::AuthenticationRequired`. In all other cases the system SHALL return `Error::Transport`.
- **Implementation**: `RpcClient::nym-vpn-core/crates/nym-vpn-proto/src/rpc_client.rs`
- **Implementation**: `RpcClient.new::nym-vpn-core/crates/nym-vpn-proto/src/rpc_client.rs`
- **Implementation**: `RpcClient.new_over_serial::nym-vpn-core/crates/nym-vpn-proto/src/rpc_client.rs`
- **Implementation**: `get_rpc_socket_path::nym-vpn-core/crates/nym-vpn-proto/src/rpc_client.rs`

#### Scenario: NYM-VPN-SCE-00706 — Daemon socket is reachable
- **WHEN** `RpcClient::new` is called and the IPC connect succeeds
- **THEN** a cloneable `RpcClient` wrapping a `NymVpnServiceClient` over the established channel is returned

#### Scenario: NYM-VPN-SCE-00707 — Socket access is denied
- **WHEN** the IPC connect fails and the second-level `source()` of the tonic transport error downcasts to a `std::io::Error` of kind `PermissionDenied` that does not wrap a `NoAuthenticationAgent` (on Linux)
- **THEN** `RpcClient::new` returns `Error::AuthenticationRequired`, whose message on Linux advises authenticating with a password when prompted or adding the user to the `nym-vpn` group to connect without a prompt

#### Scenario: NYM-VPN-SCE-00708 — Other transport failure
- **WHEN** the IPC connect fails for a reason other than permission denial or, on Linux, a missing authentication agent
- **THEN** `RpcClient::new` returns `Error::Transport` carrying the tonic transport error

#### Scenario: NYM-VPN-SCE-00709 — Connecting over a serial connector with a timeout
- **WHEN** `new_over_serial` is called with a connector and `Some(timeout)`
- **THEN** the endpoint is configured with that timeout before connecting, and a connect failure is returned as `Error::Transport`

#### Scenario: NYM-VPN-SCE-01673 — No polkit authentication agent on Linux
- **WHEN** on Linux the IPC connect fails and the second-level `source()` of the tonic transport error downcasts to a `std::io::Error` whose inner error is a `nym_ipc::client::NoAuthenticationAgent`
- **THEN** `RpcClient::new` returns `Error::NoAuthenticationAgent`, whose message advises starting a polkit agent or adding the user to the `nym-vpn` group

### Requirement: NYM-VPN-REQ-00205 — Service info and configuration are retrieved and decoded into domain types
The system SHALL fetch daemon information with the `info` RPC and decode it into `VpnServiceInfo`, and SHALL fetch the daemon configuration with the `get_config` RPC and decode its `config` field into `VpnServiceConfig`.
- **Implementation**: `RpcClient.get_info::nym-vpn-core/crates/nym-vpn-proto/src/rpc_client.rs`
- **Implementation**: `RpcClient.get_config::nym-vpn-core/crates/nym-vpn-proto/src/rpc_client.rs`

#### Scenario: NYM-VPN-SCE-00710 — Info is returned
- **WHEN** `get_info` is called and the daemon responds successfully
- **THEN** the proto `InfoResponse` is converted via `VpnServiceInfo::try_from` and returned

#### Scenario: NYM-VPN-SCE-00711 — Config response lacks the config field
- **WHEN** `get_config` receives a response whose `config` field is `None`
- **THEN** the call returns `Error::Rpc` wrapping a `tonic::Status::internal("Missing config in response")`

#### Scenario: NYM-VPN-SCE-00712 — Config cannot be converted
- **WHEN** `get_config` receives a `config` that fails `VpnServiceConfig::try_from`
- **THEN** the call returns `Error::InvalidResponse` carrying the `ConversionError`

### Requirement: NYM-VPN-REQ-00206 — Entry and exit points are set through proto node conversions
The system SHALL convert an `EntryPoint` into a `proto::EntryNode` and an `ExitPoint` into a `proto::ExitNode` and send them with the `set_entry_point` and `set_exit_point` RPCs, returning unit on success.
- **Implementation**: `RpcClient.set_entry_point::nym-vpn-core/crates/nym-vpn-proto/src/rpc_client.rs`
- **Implementation**: `RpcClient.set_exit_point::nym-vpn-core/crates/nym-vpn-proto/src/rpc_client.rs`

#### Scenario: NYM-VPN-SCE-00713 — Entry point accepted
- **WHEN** `set_entry_point` is called with an `EntryPoint` and the daemon acknowledges
- **THEN** the call returns `Ok(())`

#### Scenario: NYM-VPN-SCE-00714 — Daemon rejects the exit point
- **WHEN** `set_exit_point` is called and the daemon replies with a non-OK `tonic::Status`
- **THEN** the call returns `Error::Rpc` carrying that status

### Requirement: NYM-VPN-REQ-00207 — Boolean daemon settings are forwarded as bare booleans
The system SHALL expose one setter per boolean daemon setting (disable IPv6, two-hop, ad blocking, netstack, allow LAN, bridges, residential exit, custom DNS enablement, geo-location, gateway independence, gateway-independence notifications, network-statistics collection, network-statistics-while-disconnected, and geo-exclusion enablement) that sends the boolean directly as the RPC request and returns unit on acknowledgement.
- **Implementation**: `RpcClient.set_disable_ipv6::nym-vpn-core/crates/nym-vpn-proto/src/rpc_client.rs`
- **Implementation**: `RpcClient.set_enable_two_hop::nym-vpn-core/crates/nym-vpn-proto/src/rpc_client.rs`
- **Implementation**: `RpcClient.set_enable_ad_blocking::nym-vpn-core/crates/nym-vpn-proto/src/rpc_client.rs`
- **Implementation**: `RpcClient.set_netstack::nym-vpn-core/crates/nym-vpn-proto/src/rpc_client.rs`
- **Implementation**: `RpcClient.set_allow_lan::nym-vpn-core/crates/nym-vpn-proto/src/rpc_client.rs`
- **Implementation**: `RpcClient.set_enable_bridges::nym-vpn-core/crates/nym-vpn-proto/src/rpc_client.rs`
- **Implementation**: `RpcClient.set_residential_exit::nym-vpn-core/crates/nym-vpn-proto/src/rpc_client.rs`
- **Implementation**: `RpcClient.set_enable_custom_dns::nym-vpn-core/crates/nym-vpn-proto/src/rpc_client.rs`
- **Implementation**: `RpcClient.set_enable_geo_location::nym-vpn-core/crates/nym-vpn-proto/src/rpc_client.rs`
- **Implementation**: `RpcClient.set_enable_gateway_independence::nym-vpn-core/crates/nym-vpn-proto/src/rpc_client.rs`
- **Implementation**: `RpcClient.set_gateway_independence_notifications::nym-vpn-core/crates/nym-vpn-proto/src/rpc_client.rs`
- **Implementation**: `RpcClient.network_stats_set_enabled::nym-vpn-core/crates/nym-vpn-proto/src/rpc_client.rs`
- **Implementation**: `RpcClient.network_stats_allow_disconnected::nym-vpn-core/crates/nym-vpn-proto/src/rpc_client.rs`
- **Implementation**: `RpcClient.set_geo_exclusion_enabled::nym-vpn-core/crates/nym-vpn-proto/src/rpc_client.rs`

#### Scenario: NYM-VPN-SCE-00715 — Enabling two-hop mode
- **WHEN** `set_enable_two_hop(true)` is called and the daemon acknowledges
- **THEN** the `set_enable_two_hop` RPC is invoked with `true` and the call returns `Ok(())`

#### Scenario: NYM-VPN-SCE-00716 — Disabling IPv6 fails on the daemon
- **WHEN** `set_disable_ipv6(true)` is called and the daemon returns an error status
- **THEN** the call returns `Error::Rpc` carrying the status and no value is returned

### Requirement: NYM-VPN-REQ-00208 — Structured settings are converted to proto request messages
The system SHALL convert a list of `DnsServer` into a `proto::DnsServerList` via `proto::DnsServerList::from` for `set_custom_dns`, SHALL send a network name string directly for `set_network`, and SHALL wrap a `FrontingMode` in a `proto::FrontingModeRequest` whose `mode` is the corresponding `proto::FrontingModes` value for `set_fronting_mode`.
- **Implementation**: `RpcClient.set_custom_dns::nym-vpn-core/crates/nym-vpn-proto/src/rpc_client.rs`
- **Implementation**: `RpcClient.set_network::nym-vpn-core/crates/nym-vpn-proto/src/rpc_client.rs`
- **Implementation**: `RpcClient.set_fronting_mode::nym-vpn-core/crates/nym-vpn-proto/src/rpc_client.rs`

#### Scenario: NYM-VPN-SCE-00717 — Custom DNS servers are set
- **WHEN** `set_custom_dns` is called with a `Vec<DnsServer>`
- **THEN** the list is converted with `proto::DnsServerList::from` into a `proto::DnsServerList` and sent with the `set_custom_dns` RPC

#### Scenario: NYM-VPN-SCE-00718 — Empty DNS list
- **WHEN** `set_custom_dns` is called with an empty vector
- **THEN** the `proto::DnsServerList` converted from the empty vector is sent and the call returns `Ok(())` on acknowledgement

#### Scenario: NYM-VPN-SCE-00719 — Fronting mode is set
- **WHEN** `set_fronting_mode` is called with a `FrontingMode`
- **THEN** the RPC request is a `proto::FrontingModeRequest` whose `mode` is the integer value of `proto::FrontingModes::from(fronting_mode)`

### Requirement: NYM-VPN-REQ-00209 — Read-only daemon queries decode compatibility, flag and list payloads
The system SHALL decode `get_system_messages` into a `Vec<SystemMessage>`, SHALL decode `get_app_compatibility` (backed by the daemon's `get_network_compatibility` RPC) into `AppCompatibility` via `AppCompatibility::from` applied to the whole response, SHALL decode `get_feature_flags` into `FeatureFlags`, and SHALL decode `get_default_dns` into a `Vec<DnsServer>` reporting conversion failure as `Error::InvalidResponse`.
- **Implementation**: `RpcClient.get_system_messages::nym-vpn-core/crates/nym-vpn-proto/src/rpc_client.rs`
- **Implementation**: `RpcClient.get_app_compatibility::nym-vpn-core/crates/nym-vpn-proto/src/rpc_client.rs`
- **Implementation**: `RpcClient.get_feature_flags::nym-vpn-core/crates/nym-vpn-proto/src/rpc_client.rs`
- **Implementation**: `RpcClient.get_default_dns::nym-vpn-core/crates/nym-vpn-proto/src/rpc_client.rs`

#### Scenario: NYM-VPN-SCE-01674 — App compatibility information is decoded
- **WHEN** `get_app_compatibility` receives a response from the daemon's `get_network_compatibility` RPC
- **THEN** the call returns `Ok` with the `AppCompatibility` value produced by `AppCompatibility::from` applied to the response

#### Scenario: NYM-VPN-SCE-00721 — System messages are present
- **WHEN** `get_system_messages` receives a response with N messages
- **THEN** each is converted via `SystemMessage::from` and a vector of N `SystemMessage` values is returned

#### Scenario: NYM-VPN-SCE-00722 — Default DNS response is malformed
- **WHEN** `get_default_dns` receives a response that fails conversion into `Vec<DnsServer>`
- **THEN** the call returns `Error::InvalidResponse` carrying the `ConversionError`

### Requirement: NYM-VPN-REQ-00210 — Tunnel lifecycle commands and state are proxied to the daemon
The system SHALL issue `connect_tunnel`, `reconnect_tunnel`, and `disconnect_tunnel` as unit-argument RPCs and return the daemon's boolean reply unchanged, SHALL decode `get_tunnel_state` into `TunnelState`, and SHALL expose `listen_to_events` as a stream whose items are each daemon event decoded into `TunnelEvent`, with per-item RPC and conversion errors surfaced as `Error` values inside the stream.
- **Implementation**: `RpcClient.connect_tunnel::nym-vpn-core/crates/nym-vpn-proto/src/rpc_client.rs`
- **Implementation**: `RpcClient.reconnect_tunnel::nym-vpn-core/crates/nym-vpn-proto/src/rpc_client.rs`
- **Implementation**: `RpcClient.disconnect_tunnel::nym-vpn-core/crates/nym-vpn-proto/src/rpc_client.rs`
- **Implementation**: `RpcClient.get_tunnel_state::nym-vpn-core/crates/nym-vpn-proto/src/rpc_client.rs`
- **Implementation**: `RpcClient.listen_to_events::nym-vpn-core/crates/nym-vpn-proto/src/rpc_client.rs`

#### Scenario: NYM-VPN-SCE-00723 — Connect is accepted
- **WHEN** `connect_tunnel` is called and the daemon replies `true`
- **THEN** the call returns `Ok(true)` without further interpretation

#### Scenario: NYM-VPN-SCE-00724 — Disconnect when no tunnel is up
- **WHEN** `disconnect_tunnel` is called and the daemon replies `false`
- **THEN** the call returns `Ok(false)` rather than an error

#### Scenario: NYM-VPN-SCE-00725 — Event stream carries an undecodable event
- **WHEN** a subscriber of `listen_to_events` receives a daemon event that fails `TunnelEvent::try_from`
- **THEN** that stream item is `Err(Error::InvalidResponse)` and the stream itself is not terminated by the client

#### Scenario: NYM-VPN-SCE-00726 — Event stream carries an RPC error
- **WHEN** the underlying event stream yields a `tonic::Status` error
- **THEN** that stream item is `Err(Error::Rpc)` carrying the status

### Requirement: NYM-VPN-REQ-00211 — Failures are normalised into a single Error enum
The system SHALL report every `RpcClient` failure as one of `Error::Transport` (tonic transport failure), `Error::Rpc` (non-OK `tonic::Status`), `Error::InvalidRequest` (a domain type could not be converted into its proto request, as in `list_gateways` and `set_profile`), `Error::InvalidResponse` (a proto response could not be converted into its domain type), `Error::AuthenticationRequired`, or, on Linux only, `Error::NoAuthenticationAgent` (the connection failed because no polkit authentication agent is running), and SHALL export `Result<T>` defaulting to that `Error`.
- **Implementation**: `Error::nym-vpn-core/crates/nym-vpn-proto/src/rpc_client.rs`
- **Implementation**: `Result::nym-vpn-core/crates/nym-vpn-proto/src/rpc_client.rs`

#### Scenario: NYM-VPN-SCE-00727 — Request conversion is attempted before sending
- **WHEN** `list_gateways` or `set_profile` is called
- **THEN** the domain argument is converted with `proto::ListGatewaysRequest::try_from` or `proto::ProfileOptions::try_from` before any RPC is issued, a conversion `Err` would be returned as `Error::InvalidRequest` without contacting the daemon, and both conversions are currently infallible so the RPC is always sent

#### Scenario: NYM-VPN-SCE-00728 — Daemon returns a non-OK status
- **WHEN** any RPC returns a non-OK `tonic::Status`
- **THEN** the call returns `Error::Rpc` whose display text is "Rpc call returned error" and whose source is the status

#### Scenario: NYM-VPN-SCE-00729 — Response conversion fails
- **WHEN** `get_tunnel_state` receives a `proto::TunnelState` whose `state` oneof is unset so that `TunnelState::try_from` fails
- **THEN** the call returns `Error::InvalidResponse` whose display text begins "Failed to parse rpc response: " followed by the `ConversionError` text

#### Scenario: NYM-VPN-SCE-01675 — No polkit authentication agent on Linux
- **WHEN** on Linux, `RpcClient::new` fails to connect and the underlying `std::io::Error` wraps a `nym_ipc::client::NoAuthenticationAgent`
- **THEN** the call returns `Error::NoAuthenticationAgent` rather than `Error::AuthenticationRequired`, even if the io error kind is `PermissionDenied`

### Requirement: NYM-VPN-REQ-00212 — Platform-specific RPCs are compiled only for their targets
The system SHALL expose split-tunnel process RPCs (`add_split_tunnel_process`, `remove_split_tunnel_process`, `clear_split_tunnel_processes`) only on Linux, split-tunnel app RPCs (`set_enable_split_tunnel`, `add_split_tunnel_app`, `remove_split_tunnel_app`, `clear_split_tunnel_apps`) only on macOS and Windows, `get_split_tunnel_excluded_processes` only on Linux and macOS, `is_split_tunnel_supported` on every target except Android and iOS, and `need_full_disk_permissions` only on macOS.
- **Implementation**: `RpcClient.is_split_tunnel_supported::nym-vpn-core/crates/nym-vpn-proto/src/rpc_client.rs`
- **Implementation**: `RpcClient.set_enable_split_tunnel::nym-vpn-core/crates/nym-vpn-proto/src/rpc_client.rs`
- **Implementation**: `RpcClient.add_split_tunnel_app::nym-vpn-core/crates/nym-vpn-proto/src/rpc_client.rs`
- **Implementation**: `RpcClient.remove_split_tunnel_app::nym-vpn-core/crates/nym-vpn-proto/src/rpc_client.rs`
- **Implementation**: `RpcClient.clear_split_tunnel_apps::nym-vpn-core/crates/nym-vpn-proto/src/rpc_client.rs`
- **Implementation**: `RpcClient.get_split_tunnel_excluded_processes::nym-vpn-core/crates/nym-vpn-proto/src/rpc_client.rs`
- **Implementation**: `RpcClient.add_split_tunnel_process::nym-vpn-core/crates/nym-vpn-proto/src/rpc_client.rs`
- **Implementation**: `RpcClient.remove_split_tunnel_process::nym-vpn-core/crates/nym-vpn-proto/src/rpc_client.rs`
- **Implementation**: `RpcClient.clear_split_tunnel_processes::nym-vpn-core/crates/nym-vpn-proto/src/rpc_client.rs`
- **Implementation**: `RpcClient.need_full_disk_permissions::nym-vpn-core/crates/nym-vpn-proto/src/rpc_client.rs`

#### Scenario: NYM-VPN-SCE-00730 — Building for Linux
- **WHEN** the crate is compiled with `target_os = "linux"`
- **THEN** the process-based split-tunnel methods are present and the app-based split-tunnel methods and `need_full_disk_permissions` are absent

#### Scenario: NYM-VPN-SCE-00731 — Building for macOS
- **WHEN** the crate is compiled with `target_os = "macos"`
- **THEN** the app-based split-tunnel methods, `get_split_tunnel_excluded_processes`, and `need_full_disk_permissions` are present and the process-based split-tunnel methods are absent

#### Scenario: NYM-VPN-SCE-01676 — Building for a mobile target
- **WHEN** the crate is compiled with `target_os = "android"` or `target_os = "ios"`
- **THEN** `is_split_tunnel_supported` is absent

### Requirement: NYM-VPN-REQ-00213 — Consumers reach RpcClient through Cargo features
The crate SHALL be depended upon with the `rpc_client` feature by `nym-vpnc`, `nym-vpn-app/src-tauri`, `nym-vpn-lib-uniffi`, `test-manager` and `test-runner`, and with only the `conversions` feature by `nym-vpnd`, and SHALL depend on `nym-vpn-lib-types` for every domain type crossing the `RpcClient` API and on `nym-ipc` for the socket transport.
- **Implementation**: `RpcClient::nym-vpn-core/crates/nym-vpn-proto/src/rpc_client.rs`

#### Scenario: NYM-VPN-SCE-00732 — CLI issues a daemon command
- **WHEN** `nym-vpnc` starts
- **THEN** `main.rs` constructs one `RpcClient` with `RpcClient::new` and every command module under `nym-vpnc/src/commands/` receives that `RpcClient` and calls its typed methods

#### Scenario: NYM-VPN-SCE-00733 — Desktop app wraps the client
- **WHEN** the Tauri application's `vpnd/client.rs` connects to the daemon
- **THEN** it holds an `RpcClient` inside its own `VpndClient` wrapper and maps `nym_vpn_proto::rpc_client::Error` into `VpndError::RpcClient`

#### Scenario: NYM-VPN-SCE-00734 — Test manager connects over a serial transport
- **WHEN** `test-manager/src/nym_daemon.rs` creates a client
- **THEN** it calls `RpcClient::new_over_serial` with its own tower service and `Some(GRPC_REQUEST_TIMEOUT)`

### Requirement: NYM-VPN-REQ-00214 — Conversions map proto messages to domain types and report failures as ConversionError
The `conversions` module SHALL provide `From` and `TryFrom` implementations in both directions between the generated `proto` messages and the `nym-vpn-lib-types` domain types across its submodules (`account`, `account_controller_state`, `diagnostic`, `gateway_directory`, `gateway_independence`, `gateway_selection_algorithm`, `network_config`, `network_stats`, `profile`, `recents`, `service`, `socket_addr`, `socks5`, `split_tunnel`, `split_tunnel_settings`, `tunnel_event`, `tunnel_state`, `vpn_api_client`, `vpnd`), SHALL re-export `ConversionError` with variants `Generic`, `NoValueSet`, `Decode`, `ConvertTime`, `ParseAddr`, `ParseInteger`, `Utf8Encoding` and `ParseUserAgent`, and SHALL expose `prost_timestamp_into_offset_datetime` and `offset_datetime_into_proto_timestamp` for `prost_types::Timestamp` interchange. Proto-to-domain conversions of messages with required `Option`/oneof fields or enum integers SHALL be `TryFrom`, failing with `NoValueSet(<field>)` when a required field is absent and `Decode(<field>, UnknownEnumValue)` when an enum integer is out of range.
- **Implementation**: `ConversionError::nym-vpn-core/crates/nym-vpn-proto/src/conversions/error.rs`
- **Implementation**: `ConversionError.generic::nym-vpn-core/crates/nym-vpn-proto/src/conversions/error.rs`
- **Implementation**: `prost_timestamp_into_offset_datetime::nym-vpn-core/crates/nym-vpn-proto/src/conversions/prost.rs`
- **Implementation**: `offset_datetime_into_proto_timestamp::nym-vpn-core/crates/nym-vpn-proto/src/conversions/prost.rs`

#### Scenario: NYM-VPN-SCE-00735 — Tunnel event without payload
- **WHEN** `TunnelEvent::try_from` receives a `proto::TunnelEvent` whose `event` oneof is `None`
- **THEN** it returns `ConversionError::NoValueSet("TunnelEvent.event")`

#### Scenario: NYM-VPN-SCE-00736 — Service config missing its entry point
- **WHEN** `VpnServiceConfig::try_from` receives a `proto::VpnServiceConfig` whose `entry_point` is `None`
- **THEN** it returns `ConversionError::NoValueSet("VpnServiceConfig.entry_point")`

#### Scenario: NYM-VPN-SCE-00737 — Unknown fronting mode integer
- **WHEN** `VpnServiceConfig::try_from` receives a `fronting_mode` integer that `proto::FrontingModes::try_from` rejects
- **THEN** it returns `ConversionError::Decode("fronting_mode", ..)` carrying the `prost::UnknownEnumValue`

#### Scenario: NYM-VPN-SCE-00738 — Error-state reason carries a message
- **WHEN** `ErrorStateReason::try_from` receives a `proto::tunnel_state::Error` with reason `Internal`
- **THEN** it returns `ErrorStateReason::Internal` holding `message.unwrap_or_default()`, and an out-of-range `reason` integer is reported as `ConversionError::NoValueSet("tunnel_state::Error::reason")`

#### Scenario: NYM-VPN-SCE-00739 — Timestamp outside the representable range
- **WHEN** `prost_timestamp_into_offset_datetime` is given a `Timestamp` whose `seconds` is outside the `OffsetDateTime` range
- **THEN** it returns a `time::Error` and otherwise returns the datetime offset by `nanos` nanoseconds

### Requirement: NYM-VPN-REQ-00215 — Account, device and credential RPCs decode optional payloads
The system SHALL expose typed wrappers for every account RPC: `store_account`, `forget_account`, `rotate_keys`, `decentralised_obtain_ticketbooks` and `deeplink_store_account` SHALL decode the reply into `AccountCommandResponse` via `try_from`; `get_account_identity`, `get_canonical_account_identity` and `get_device_identity` SHALL return the reply's optional identity string unchanged; `get_account_mode` SHALL decode into `Option<StoredAccountMode>`; `get_account_links` SHALL send a `proto::GetAccountLinksRequest { locale }` and decode into `ParsedAccountLinks`; `account_balance`, `get_account_state`, `get_available_tickets`, `get_autologin_deeplink` and `get_deeplink` SHALL decode into `AccountBalanceResponse`, `AccountControllerState`, `AvailableTickets`, `AutologinResponse` and a `String` URL respectively; `refresh_account_state(force)` SHALL send `proto::RefreshAccountStateRequest { force }`; `reset_device_identity(seed)` SHALL send `proto::ResetDeviceIdentityRequest { seed }`; and `restock_ticketbooks` and `handle_subscription_payment` SHALL return unit. Absent optional collections SHALL decode to empty vectors and an absent account summary to `None`.
- **Implementation**: `RpcClient.store_account::nym-vpn-core/crates/nym-vpn-proto/src/rpc_client.rs`
- **Implementation**: `RpcClient.is_account_stored::nym-vpn-core/crates/nym-vpn-proto/src/rpc_client.rs`
- **Implementation**: `RpcClient.forget_account::nym-vpn-core/crates/nym-vpn-proto/src/rpc_client.rs`
- **Implementation**: `RpcClient.rotate_keys::nym-vpn-core/crates/nym-vpn-proto/src/rpc_client.rs`
- **Implementation**: `RpcClient.get_account_identity::nym-vpn-core/crates/nym-vpn-proto/src/rpc_client.rs`
- **Implementation**: `RpcClient.get_canonical_account_identity::nym-vpn-core/crates/nym-vpn-proto/src/rpc_client.rs`
- **Implementation**: `RpcClient.get_account_mode::nym-vpn-core/crates/nym-vpn-proto/src/rpc_client.rs`
- **Implementation**: `RpcClient.get_account_links::nym-vpn-core/crates/nym-vpn-proto/src/rpc_client.rs`
- **Implementation**: `RpcClient.account_balance::nym-vpn-core/crates/nym-vpn-proto/src/rpc_client.rs`
- **Implementation**: `RpcClient.decentralised_obtain_ticketbooks::nym-vpn-core/crates/nym-vpn-proto/src/rpc_client.rs`
- **Implementation**: `RpcClient.get_account_state::nym-vpn-core/crates/nym-vpn-proto/src/rpc_client.rs`
- **Implementation**: `RpcClient.refresh_account_state::nym-vpn-core/crates/nym-vpn-proto/src/rpc_client.rs`
- **Implementation**: `RpcClient.get_account_usage::nym-vpn-core/crates/nym-vpn-proto/src/rpc_client.rs`
- **Implementation**: `RpcClient.reset_device_identity::nym-vpn-core/crates/nym-vpn-proto/src/rpc_client.rs`
- **Implementation**: `RpcClient.get_device_identity::nym-vpn-core/crates/nym-vpn-proto/src/rpc_client.rs`
- **Implementation**: `RpcClient.get_devices::nym-vpn-core/crates/nym-vpn-proto/src/rpc_client.rs`
- **Implementation**: `RpcClient.get_active_devices::nym-vpn-core/crates/nym-vpn-proto/src/rpc_client.rs`
- **Implementation**: `RpcClient.get_available_tickets::nym-vpn-core/crates/nym-vpn-proto/src/rpc_client.rs`
- **Implementation**: `RpcClient.restock_ticketbooks::nym-vpn-core/crates/nym-vpn-proto/src/rpc_client.rs`
- **Implementation**: `RpcClient.get_account_summary::nym-vpn-core/crates/nym-vpn-proto/src/rpc_client.rs`
- **Implementation**: `RpcClient.handle_subscription_payment::nym-vpn-core/crates/nym-vpn-proto/src/rpc_client.rs`
- **Implementation**: `RpcClient.get_autologin_deeplink::nym-vpn-core/crates/nym-vpn-proto/src/rpc_client.rs`
- **Implementation**: `RpcClient.get_deeplink::nym-vpn-core/crates/nym-vpn-proto/src/rpc_client.rs`
- **Implementation**: `RpcClient.deeplink_store_account::nym-vpn-core/crates/nym-vpn-proto/src/rpc_client.rs`

#### Scenario: NYM-VPN-SCE-00740 — No devices registered
- **WHEN** `get_devices` or `get_active_devices` receives a response whose `devices` field is `None`
- **THEN** the call returns `Ok(vec![])` rather than an error

#### Scenario: NYM-VPN-SCE-00741 — No account usage recorded
- **WHEN** `get_account_usage` receives a response whose `account_usages` field is `None`
- **THEN** the call returns `Ok(vec![])`

#### Scenario: NYM-VPN-SCE-00742 — Account summary absent
- **WHEN** `get_account_summary` receives a response whose `account_summary` is `None`
- **THEN** the call returns `Ok(None)`, and when present the summary is decoded with `VpnAccountSummary::try_from` and a failure is returned as `Error::InvalidResponse`

#### Scenario: NYM-VPN-SCE-00743 — Account stored check
- **WHEN** `is_account_stored` is called and the daemon replies with a boolean
- **THEN** the boolean is returned unchanged

### Requirement: NYM-VPN-REQ-00216 — Gateway listing RPCs decode every gateway or fail
The system SHALL convert `ListGatewaysOptions` into a `proto::ListGatewaysRequest` for `list_gateways` and `LookupGatewayFilters` into a `proto::LookupGatewayFilters` for `list_filtered_gateways`, SHALL decode each returned `proto::GatewayResponse` with `Gateway::try_from` into a `Vec<Gateway>`, failing the whole call with `Error::InvalidResponse` on the first undecodable gateway, and SHALL decode `get_tentative_gateways` into `TentativeGateways` and `get_recent_gateways` (sent as `proto::GetRecentGatewaysParams`) into `RecentGateways`.
- **Implementation**: `RpcClient.list_gateways::nym-vpn-core/crates/nym-vpn-proto/src/rpc_client.rs`
- **Implementation**: `RpcClient.list_filtered_gateways::nym-vpn-core/crates/nym-vpn-proto/src/rpc_client.rs`
- **Implementation**: `RpcClient.get_tentative_gateways::nym-vpn-core/crates/nym-vpn-proto/src/rpc_client.rs`
- **Implementation**: `RpcClient.get_recent_gateways::nym-vpn-core/crates/nym-vpn-proto/src/rpc_client.rs`

#### Scenario: NYM-VPN-SCE-00744 — All gateways decode
- **WHEN** `list_gateways` receives N well-formed `GatewayResponse` entries
- **THEN** the call returns `Ok` with N `Gateway` values in daemon order

#### Scenario: NYM-VPN-SCE-00745 — One gateway is malformed
- **WHEN** `list_filtered_gateways` receives a list in which one `GatewayResponse` fails `Gateway::try_from`
- **THEN** the call returns `Error::InvalidResponse` for that gateway and no partial vector

### Requirement: NYM-VPN-REQ-00217 — Auxiliary daemon services are driven through typed request builders
The system SHALL build a `proto::EnableSocks5Request` for `enable_socks5` from `Socks5Settings`, `HttpRpcSettings` and an `ExitPoint`, rendering an absent `listen_address` as an empty string; SHALL decode `get_socks5_status` into `Socks5Status`; SHALL send `set_geo_exclusion_listen_port` as a `proto::GeoExclusionListenPortRequest` with the `u16` widened to `u32` and `set_geo_exclusion_excluded_countries` as a `proto::StringList`; SHALL send `network_stats_reset_seed` as a `proto::NetworkStatsResetSeedRequest { seed }` and decode `network_stats_get_seed` into `NetworkStatisticsIdentity` and `get_privy_derivation_message` into `PrivyDerivationMessage`; SHALL return `get_log_path` as `Option<LogPath>` and `is_sentry_enabled` as a bare boolean, with `enable_sentry`, `disable_sentry`, `delete_log_file` and `disable_socks5` returning unit; SHALL convert `DiagnosticRunParams` into `proto::DiagnosticRunParams` for `run_diagnostic` (decoded into `DiagnosticReport`) and for `run_diagnostic_raw` (returning the reply's `json` string undecoded), and `DiagnosticRegisterParams` for `register_diagnostic` (decoded into `RegistrationReport`); SHALL convert `MixnetTrafficConfig` into `proto::MixnetTrafficConfig` for `set_mixnet_traffic_config`; and SHALL convert `ProfileOptions` via `proto::ProfileOptions::try_from` for `set_profile`, mapping a conversion failure to `Error::InvalidRequest`.
- **Implementation**: `RpcClient.enable_socks5::nym-vpn-core/crates/nym-vpn-proto/src/rpc_client.rs`
- **Implementation**: `RpcClient.disable_socks5::nym-vpn-core/crates/nym-vpn-proto/src/rpc_client.rs`
- **Implementation**: `RpcClient.get_socks5_status::nym-vpn-core/crates/nym-vpn-proto/src/rpc_client.rs`
- **Implementation**: `RpcClient.set_geo_exclusion_listen_port::nym-vpn-core/crates/nym-vpn-proto/src/rpc_client.rs`
- **Implementation**: `RpcClient.set_geo_exclusion_excluded_countries::nym-vpn-core/crates/nym-vpn-proto/src/rpc_client.rs`
- **Implementation**: `RpcClient.network_stats_reset_seed::nym-vpn-core/crates/nym-vpn-proto/src/rpc_client.rs`
- **Implementation**: `RpcClient.network_stats_get_seed::nym-vpn-core/crates/nym-vpn-proto/src/rpc_client.rs`
- **Implementation**: `RpcClient.get_privy_derivation_message::nym-vpn-core/crates/nym-vpn-proto/src/rpc_client.rs`
- **Implementation**: `RpcClient.get_log_path::nym-vpn-core/crates/nym-vpn-proto/src/rpc_client.rs`
- **Implementation**: `RpcClient.delete_log_file::nym-vpn-core/crates/nym-vpn-proto/src/rpc_client.rs`
- **Implementation**: `RpcClient.is_sentry_enabled::nym-vpn-core/crates/nym-vpn-proto/src/rpc_client.rs`
- **Implementation**: `RpcClient.enable_sentry::nym-vpn-core/crates/nym-vpn-proto/src/rpc_client.rs`
- **Implementation**: `RpcClient.disable_sentry::nym-vpn-core/crates/nym-vpn-proto/src/rpc_client.rs`
- **Implementation**: `RpcClient.run_diagnostic::nym-vpn-core/crates/nym-vpn-proto/src/rpc_client.rs`
- **Implementation**: `RpcClient.run_diagnostic_raw::nym-vpn-core/crates/nym-vpn-proto/src/rpc_client.rs`
- **Implementation**: `RpcClient.register_diagnostic::nym-vpn-core/crates/nym-vpn-proto/src/rpc_client.rs`
- **Implementation**: `RpcClient.set_mixnet_traffic_config::nym-vpn-core/crates/nym-vpn-proto/src/rpc_client.rs`
- **Implementation**: `RpcClient.set_profile::nym-vpn-core/crates/nym-vpn-proto/src/rpc_client.rs`

#### Scenario: NYM-VPN-SCE-00746 — SOCKS5 enabled without explicit listen addresses
- **WHEN** `enable_socks5` is called with `Socks5Settings` and `HttpRpcSettings` whose `listen_address` fields are `None`
- **THEN** the request carries `proto::Socks5Settings { listen_address: "" }` and `proto::HttpRpcSettings { listen_address: "" }` together with `exit: Some(proto::ExitNode::from(exit_point))`

#### Scenario: NYM-VPN-SCE-00747 — Geo-exclusion port widened
- **WHEN** `set_geo_exclusion_listen_port(1080)` is called
- **THEN** the RPC request is `proto::GeoExclusionListenPortRequest { listen_port: 1080u32 }`

#### Scenario: NYM-VPN-SCE-00748 — Raw diagnostic bypasses decoding
- **WHEN** `run_diagnostic_raw` receives a `proto::DiagnosticReport` reply
- **THEN** the call returns `Ok(response.json)` as a `String` without attempting `DiagnosticReport::try_from`, whereas `run_diagnostic` with the same reply returns `Error::InvalidResponse` if that conversion fails

#### Scenario: NYM-VPN-SCE-00749 — Log path not configured
- **WHEN** `get_log_path` receives a response whose `log_path` field is `None`
- **THEN** the call returns `Ok(None)`
