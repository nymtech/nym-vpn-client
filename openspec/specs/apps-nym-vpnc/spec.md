# nym-vpnc

## Purpose

The `nym-vpnc` crate is the command-line client for the Nym VPN daemon (`nym-vpnd`). It parses a `clap`-derived argument tree into a top-level `Command`, decides whether the command needs a gRPC `RpcClient` connection to the daemon, and dispatches to either the built-in tunnel operations (`connect`, `reconnect`, `disconnect`, `status`, `info`, hidden `get-config`) or to the per-feature subcommand modules under `commands/`. It also owns small shared helpers used by those subcommand modules: an `on`/`off` style `BooleanOption` value parser, a `display_on_off` formatter, a global `--table-style` option backed by `tabled`, an `or_not_set` formatter for optional fields, and a platform-specific `app_data_dir` resolver used by the offline `favorites` subcommand.

## Requirements

### Requirement: NYM-VPN-REQ-00230 — Program arguments are parsed into one subcommand, with the table style taken from the environment
The system SHALL parse the process arguments into a `ProgramArgs` value consisting of exactly one `Command` subcommand, and SHALL expose `clap`'s `version` and `about` output derived from the crate metadata.
The system SHALL NOT accept a global `--table-style` option; instead it SHALL select the `TableStyle` from the `TABLE_STYLE` environment variable (matched case-insensitively against the `TableStyle` value names), falling back to `Psql` when the variable is unset or invalid.
The system SHALL append a description of the `TABLE_STYLE` environment variable, including its default and possible values, to the long help output.
- **Implementation**: `ProgramArgs::nym-vpn-core/crates/nym-vpnc/src/main.rs`
- **Implementation**: `Command::nym-vpn-core/crates/nym-vpnc/src/main.rs`
- **Implementation**: `TableStyle::nym-vpn-core/crates/nym-vpnc/src/table_style.rs`

#### Scenario: NYM-VPN-SCE-00797 — No table style is given
- **WHEN** the CLI is invoked with the `TABLE_STYLE` environment variable unset or set to an invalid value
- **THEN** `TableStyle::from_env()` returns `TableStyle::Psql`

#### Scenario: NYM-VPN-SCE-00798 — A subcommand alias is used
- **WHEN** the CLI is invoked with `connect-v2`, `exit`, or `adblock`
- **THEN** the argument tree resolves to `Command::Connect`, `Command::ExitSession`, or `Command::AdBlock` respectively

#### Scenario: NYM-VPN-SCE-00800 — Split tunnel is requested on an unsupported platform
- **WHEN** the binary is built for a target other than Linux, macOS, or Windows
- **THEN** the `split-tunnel` subcommand is not part of the argument tree

#### Scenario: NYM-VPN-SCE-01641 — Long help describes the table style environment variable
- **WHEN** the CLI is invoked with `--help`
- **THEN** the output ends with a section describing `TABLE_STYLE`, its default `psql`, and its possible values

### Requirement: NYM-VPN-REQ-00231 — Commands are dispatched with or without a daemon RPC client
The system SHALL create an `RpcClient` before executing any command other than `favorites`, SHALL fail with the context message `Failed to create RPC client` when that connection cannot be established, and SHALL execute the `favorites` subcommand without contacting the daemon.
- **Implementation**: `Command.needs_rpc_client::nym-vpn-core/crates/nym-vpnc/src/main.rs`
- **Implementation**: `Command.execute::nym-vpn-core/crates/nym-vpnc/src/main.rs`
- **Implementation**: `Command.execute_no_rpc_client::nym-vpn-core/crates/nym-vpnc/src/main.rs`

#### Scenario: NYM-VPN-SCE-00801 — Favorites subcommand runs offline
- **WHEN** `Command::Favorites` is parsed
- **THEN** `needs_rpc_client` returns `false` and the subcommand is executed through `execute_no_rpc_client` with no `RpcClient` created

#### Scenario: NYM-VPN-SCE-00802 — Any other command needs the daemon
- **WHEN** a command other than `Command::Favorites` is parsed
- **THEN** `needs_rpc_client` returns `true` and an `RpcClient` is created before `execute` is called with it

#### Scenario: NYM-VPN-SCE-00803 — Daemon is unreachable
- **WHEN** `RpcClient::new()` returns an error for a command that needs the daemon
- **THEN** the process exits with an error whose context is `Failed to create RPC client`

#### Scenario: NYM-VPN-SCE-00804 — A daemon-backed command reaches the offline path
- **WHEN** `execute_no_rpc_client` is called with any variant other than `Command::Favorites`
- **THEN** it returns the error `internal: command needs rpc client`

#### Scenario: NYM-VPN-SCE-00805 — Session commands
- **WHEN** `start-session` or `exit-session` is run
- **THEN** an `RpcClient` is created for both; `start-session` delegates to `commands::session::execute`, and `exit-session` performs no RPC call and returns success immediately

### Requirement: NYM-VPN-REQ-00232 — Connect and reconnect drive the tunnel through the daemon
The system SHALL issue `connect_tunnel` to the daemon for `connect`, and SHALL issue `reconnect_tunnel` for `reconnect`, failing with `Reconnect was rejected because the tunnel is not set to connect` when the daemon does not accept the reconnect request.
When `--wait` is given to `connect` or `reconnect`, the system SHALL subscribe to tunnel events before sending the request.
For `connect --wait`, when the connect request is not accepted the system SHALL fetch and print the current tunnel state and SHALL return success immediately if that state is connected; otherwise it SHALL print `Waiting for the tunnel to connect...` and wait. For `reconnect --wait`, the system SHALL print the current tunnel state, print `Waiting for the tunnel to reconnect...`, and wait.
While waiting, the system SHALL print each new `TunnelState`, stop when the tunnel is connected, fail when the tunnel enters a terminal failure, and fail with `Event stream ended before the tunnel connected` if the event stream ends first.
- **Implementation**: `Command.execute::nym-vpn-core/crates/nym-vpnc/src/main.rs`
- **Implementation**: `Command.connect::nym-vpn-core/crates/nym-vpnc/src/main.rs`
- **Implementation**: `Command.reconnect::nym-vpn-core/crates/nym-vpnc/src/main.rs`
- **Implementation**: `Command.wait_until_connected::nym-vpn-core/crates/nym-vpnc/src/main.rs`

#### Scenario: NYM-VPN-SCE-00806 — Connect without waiting
- **WHEN** `connect` is run without `--wait`
- **THEN** `connect_tunnel` is called once and the command returns success immediately

#### Scenario: NYM-VPN-SCE-00807 — Connect with wait reaches connected
- **WHEN** `connect --wait` is run, the connect request is accepted, and the event stream yields `TunnelState::Connected`
- **THEN** `Waiting for the tunnel to connect...` is printed, each intermediate state is printed, and the command returns success on the connected state

#### Scenario: NYM-VPN-SCE-00808 — Connect with wait sees an offline device
- **WHEN** the event stream yields `TunnelState::Offline { reconnect }`
- **THEN** with `reconnect == true` the message `Offline, waiting for network connectivity...` is printed and waiting continues, and with `reconnect == false` the command fails with `Device is offline`

#### Scenario: NYM-VPN-SCE-00809 — Connect with wait sees an error state
- **WHEN** the event stream yields `TunnelState::Error(reason)`
- **THEN** the command fails with an error containing `Tunnel entered error state` and the reason

#### Scenario: NYM-VPN-SCE-01642 — Connect with wait when the tunnel is already connected
- **WHEN** `connect --wait` is run, the connect request is not accepted, and the current tunnel state is connected
- **THEN** the current state is printed and the command returns success without waiting for events

#### Scenario: NYM-VPN-SCE-01643 — Reconnect rejected by the daemon
- **WHEN** `reconnect` is run and `reconnect_tunnel` returns false
- **THEN** the command fails with `Reconnect was rejected because the tunnel is not set to connect`

#### Scenario: NYM-VPN-SCE-01644 — Reconnect with wait
- **WHEN** `reconnect --wait` is run and the reconnect request is accepted
- **THEN** the current state is printed, `Waiting for the tunnel to reconnect...` is printed, and the command waits until the tunnel is connected or fails

#### Scenario: NYM-VPN-SCE-01645 — Event stream ends before connecting
- **WHEN** the command is waiting and the event stream ends before a connected state is seen
- **THEN** the command fails with `Event stream ended before the tunnel connected`

### Requirement: NYM-VPN-REQ-00233 — Disconnect optionally waits for the tunnel to settle
The system SHALL issue `disconnect_tunnel` to the daemon, and when `--wait` is given SHALL subscribe to tunnel events before disconnecting, print `Waiting until disconnected` and the current state, return immediately if the tunnel is already `Disconnected` or `Offline`, and otherwise print each new state until a `Disconnected` or `Offline` state arrives.
- **Implementation**: `Command.execute::nym-vpn-core/crates/nym-vpnc/src/main.rs`
- **Implementation**: `Command.disconnect::nym-vpn-core/crates/nym-vpnc/src/main.rs`

#### Scenario: NYM-VPN-SCE-00810 — Disconnect without waiting
- **WHEN** `disconnect` is run without `--wait`
- **THEN** `disconnect_tunnel` is called once and the command returns success

#### Scenario: NYM-VPN-SCE-00811 — Disconnect with wait when already disconnected
- **WHEN** `disconnect --wait` is run and `get_tunnel_state` reports `Disconnected` or `Offline`
- **THEN** `disconnect_tunnel` is still called and the command returns success without consuming the event stream

#### Scenario: NYM-VPN-SCE-00812 — Disconnect with wait from a connected tunnel
- **WHEN** `disconnect --wait` is run from a non-terminal state
- **THEN** the command prints each subsequent state and returns success on the first `Disconnected` or `Offline` event

#### Scenario: NYM-VPN-SCE-00813 — Disconnect with wait sees an error state
- **WHEN** the event stream yields `TunnelState::Error(reason)` while waiting
- **THEN** the command fails with an error containing `Tunnel entered error state`

### Requirement: NYM-VPN-REQ-00234 — Status reports the tunnel state and can stream changes
The system SHALL print `State: <TunnelState>` from `get_tunnel_state`, and when `--listen` is given SHALL subscribe to tunnel events and print each `TunnelEvent::NewState` as `State: <state>` and each `TunnelEvent::ConfigChanged` as `Configuration changed:` followed by the pretty-printed JSON of the new configuration.
- **Implementation**: `Command.execute::nym-vpn-core/crates/nym-vpnc/src/main.rs`
- **Implementation**: `Command.status::nym-vpn-core/crates/nym-vpnc/src/main.rs`

#### Scenario: NYM-VPN-SCE-00814 — One-shot status
- **WHEN** `status` is run without `--listen`
- **THEN** a single `State:` line is printed and the command returns

#### Scenario: NYM-VPN-SCE-00815 — Streaming status receives a state change
- **WHEN** `status --listen` is run and a `NewState` event arrives
- **THEN** a new `State:` line is printed and listening continues

#### Scenario: NYM-VPN-SCE-00816 — Streaming status receives a config change
- **WHEN** a `ConfigChanged` event arrives
- **THEN** the configuration is serialised with `serde_json::to_string_pretty` and printed under `Configuration changed:`; a serialisation failure aborts with context `failed to convert new config to JSON`

#### Scenario: NYM-VPN-SCE-00817 — Streaming status receives a stream error
- **WHEN** `status --listen` is running and the event stream yields an `Err` item
- **THEN** the error is ignored, nothing is printed, and listening continues with the next event

### Requirement: NYM-VPN-REQ-00235 — Info and get-config expose daemon metadata
The system SHALL print the daemon's `VpnServiceInfo` as an indented, human-readable report covering the `nym-vpnd` build (version, build timestamp, triple, platform, git commit), the `nym_network` section (network name, chain denominations, validators, contracts, API URLs), and the `nym_vpn_network` API URLs, substituting `not set` via `or_not_set` only for absent validator `api_url`/`websocket_url` values and absent contract addresses; the hidden `get-config` command SHALL print the daemon configuration using Rust's pretty `Debug` format.
- **Implementation**: `Command.execute::nym-vpn-core/crates/nym-vpnc/src/main.rs`
- **Implementation**: `or_not_set::nym-vpn-core/crates/nym-vpnc/src/main.rs`
- **Implementation**: `Command.info::nym-vpn-core/crates/nym-vpnc/src/main.rs`
- **Implementation**: `Command.get_config::nym-vpn-core/crates/nym-vpnc/src/main.rs`
- **Implementation**: `Command.print_service_info::nym-vpn-core/crates/nym-vpnc/src/main.rs`

#### Scenario: NYM-VPN-SCE-00818 — Optional contract address is absent
- **WHEN** `info` is run and a contract address such as `vesting_contract_address` is `None`
- **THEN** the corresponding line reads `not set`

#### Scenario: NYM-VPN-SCE-00819 — API URL without front hosts
- **WHEN** an API URL entry has `front_hosts == None`
- **THEN** the line `fronts: (unset)` is printed beneath the URL

#### Scenario: NYM-VPN-SCE-00820 — Build timestamp is absent
- **WHEN** `service_info.build_timestamp` is `None`
- **THEN** the `build_timestamp (utc):` line is printed with an empty value

#### Scenario: NYM-VPN-SCE-00821 — Network API URL lists are absent
- **WHEN** `info` is run and `nym_network.nym_api_urls` is `None` and `nym_network.nym_vpn_api_urls` is `None`
- **THEN** no `nym_api_urls:` header is printed under `nym_network`, but the `nym_vpn_api_urls:` header is still printed with no entries beneath it

#### Scenario: NYM-VPN-SCE-00822 — Hidden get-config
- **WHEN** `get-config` is run
- **THEN** the result of `get_config` is printed with `{:#?}`

### Requirement: NYM-VPN-REQ-00236 — Boolean flags are parsed from labelled on/off values
The system SHALL provide a `BooleanOption` value parser that accepts exactly two `&'static str` labels (defaulting to `on` and `off`), SHALL map the first label to `true` and the second to `false`, SHALL dereference to `bool`, SHALL display itself using the label that matches its state, and MUST panic if the two labels are identical.
- **Implementation**: `BooleanOption::nym-vpn-core/crates/nym-vpnc/src/boolean_option.rs`
- **Implementation**: `BooleanOption.custom_parser::nym-vpn-core/crates/nym-vpnc/src/boolean_option.rs`

#### Scenario: NYM-VPN-SCE-00823 — Default labels
- **WHEN** a `BooleanOption` argument is parsed with the default parser and the input is `on`
- **THEN** the resulting value dereferences to `true` and displays as `on`

#### Scenario: NYM-VPN-SCE-00824 — Custom labels
- **WHEN** a parser is built with `custom_parser("allow", "block")` and the input is `block`
- **THEN** the resulting value dereferences to `false` and displays as `block`

#### Scenario: NYM-VPN-SCE-00825 — Unrecognised input
- **WHEN** the input is any string other than the two configured labels
- **THEN** `clap` rejects the argument listing the two possible values

#### Scenario: NYM-VPN-SCE-00826 — Identical labels
- **WHEN** `custom_parser` is called with equal `on_label` and `off_label`
- **THEN** the call panics on the label-inequality assertion

### Requirement: NYM-VPN-REQ-00237 — Boolean configuration values are displayed as on or off
The system SHALL format a `bool` as the string `on` when `true` and `off` when `false` for use in subcommand status output.
- **Implementation**: `display_on_off::nym-vpn-core/crates/nym-vpnc/src/display_helpers.rs`

#### Scenario: NYM-VPN-SCE-00827 — True value
- **WHEN** `display_on_off(true)` is called
- **THEN** it returns `on`

#### Scenario: NYM-VPN-SCE-00828 — False value
- **WHEN** `display_on_off(false)` is called
- **THEN** it returns `off`

### Requirement: NYM-VPN-REQ-00238 — Tabular output honours the selected table style
The system SHALL offer twelve `TableStyle` variants (`psql`, `ascii`, `ascii-rounded`, `modern`, `sharp`, `rounded`, `modern-rounded`, `extended`, `markdown`, `re-structured-text`, `dots`, `blank`) and SHALL apply the matching `tabled::settings::Style` to a `Table` in place when `apply_style` is called.
- **Implementation**: `TableStyle::nym-vpn-core/crates/nym-vpnc/src/table_style.rs`
- **Implementation**: `TableStyle.apply_style::nym-vpn-core/crates/nym-vpnc/src/table_style.rs`

#### Scenario: NYM-VPN-SCE-00829 — Markdown style requested
- **WHEN** `--table-style markdown` is given and a subcommand renders a table
- **THEN** `apply_style` applies `Style::markdown()` to the table

#### Scenario: NYM-VPN-SCE-00830 — Default style
- **WHEN** no style is given
- **THEN** `apply_style` applies `Style::psql()`

#### Scenario: NYM-VPN-SCE-00831 — Unknown style name
- **WHEN** `--table-style` is given a value that is not one of the twelve variants
- **THEN** `clap` rejects the argument with the list of valid values

### Requirement: NYM-VPN-REQ-00239 — Application data directory is resolved per platform and created on demand
The system SHALL resolve the application data directory as the OS user data directory joined with `net.nymtech.vpn` on macOS and `nym-vpn-app` on all other platforms, SHALL create that directory (including parents) if it does not exist, and SHALL return `None` when the OS data directory is unavailable or the directory cannot be created.
- **Implementation**: `app_data_dir::nym-vpn-core/crates/nym-vpnc/src/fs.rs`

#### Scenario: NYM-VPN-SCE-00832 — macOS
- **WHEN** `app_data_dir` is called on macOS with a resolvable user data directory
- **THEN** it returns `<data_dir>/net.nymtech.vpn` and that directory exists afterwards

#### Scenario: NYM-VPN-SCE-00833 — Linux or Windows
- **WHEN** `app_data_dir` is called on a non-macOS platform with a resolvable user data directory
- **THEN** it returns `<data_dir>/nym-vpn-app` and that directory exists afterwards

#### Scenario: NYM-VPN-SCE-00834 — Directory creation fails
- **WHEN** `create_dir_all` on the resolved path returns an error
- **THEN** `app_data_dir` returns `None`

#### Scenario: NYM-VPN-SCE-00835 — No OS data directory
- **WHEN** `dirs::data_dir()` returns `None`
- **THEN** `app_data_dir` returns `None` without attempting to create anything
