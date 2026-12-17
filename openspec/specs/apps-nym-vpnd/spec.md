# nym-vpnd

## Purpose

The `nym-vpnd` crate is the Nym VPN daemon binary. It parses command-line arguments, selects between standalone and system-service execution modes (plus Windows service install/uninstall/start commands), reads the global configuration, initialises logging and optional Sentry monitoring, sets up the network environment through `nym-vpn-network-config`, installs OS signal handlers bound to a shared cancellation token, and then spawns the `NymVpnService` from `nym-vpn-lib` alongside the client command interface. It is the process that desktop clients and the `nym-vpnc` CLI connect to.

## Requirements

### Requirement: NYM-VPN-REQ-00240 — Command-line arguments control verbosity, user agent, output format and run mode
The daemon SHALL parse its arguments into `CliArgs` with a repeatable `-v`/`--verbose` counter, an optional `--user-agent` override parsed through `UserAgent::from_str`, a `--json-output` flag, and an optional subcommand; when no subcommand is given the daemon SHALL default to `Command::RunStandalone`.
- **Implementation**: `CliArgs::nym-vpn-core/crates/nym-vpnd/src/cli.rs`
- **Implementation**: `Command::nym-vpn-core/crates/nym-vpnd/src/cli.rs`

#### Scenario: NYM-VPN-SCE-00836 — No subcommand is supplied
- **WHEN** the daemon is started with no subcommand
- **THEN** the effective command is `RunStandalone` and the daemon runs the VPN service with default `RunArgs`

#### Scenario: NYM-VPN-SCE-00837 — Invalid user agent string
- **WHEN** `--user-agent` is given a value that `UserAgent::from_str` rejects
- **THEN** argument parsing fails with the parse error message and the daemon does not start

#### Scenario: NYM-VPN-SCE-00838 — Long version is requested
- **WHEN** the long version flag is passed
- **THEN** the output is the pretty-printed build information produced by `nym_bin_common::bin_info_local_vergen!`, computed once and cached

### Requirement: NYM-VPN-REQ-00241 — Verbosity count maps to a tracing level
The daemon SHALL map the `--verbose` count to a `tracing::Level` as follows: zero occurrences yield `INFO`, exactly one yields `DEBUG`, and two or more yield `TRACE`.
- **Implementation**: `CliArgs.verbosity_level::nym-vpn-core/crates/nym-vpnd/src/cli.rs`

#### Scenario: NYM-VPN-SCE-00839 — Default verbosity
- **WHEN** no `-v` flag is passed
- **THEN** `verbosity_level()` returns `tracing::Level::INFO`

#### Scenario: NYM-VPN-SCE-00840 — Single verbose flag
- **WHEN** `-v` is passed once
- **THEN** `verbosity_level()` returns `tracing::Level::DEBUG`

#### Scenario: NYM-VPN-SCE-00841 — Multiple verbose flags
- **WHEN** `-vv` or more is passed
- **THEN** `verbosity_level()` returns `tracing::Level::TRACE`

### Requirement: NYM-VPN-REQ-00242 — Service mode is detected from the subcommand and changes log routing
The daemon SHALL report `is_run_as_service()` as true only when the `RunAsService` subcommand is used, and in that mode SHALL disable stdout logging and write log files to the platform log directory; in every other run mode it SHALL log to stdout and SHALL NOT configure a log directory.
- **Implementation**: `CliArgs.is_run_as_service::nym-vpn-core/crates/nym-vpnd/src/cli.rs`

#### Scenario: NYM-VPN-SCE-00842 — Running as a service
- **WHEN** the daemon is started with the `run-as-service` subcommand
- **THEN** logging options have `enable_stdout_log` false and `log_dir` set to `Paths::log_dir`

#### Scenario: NYM-VPN-SCE-00843 — Running standalone or with args
- **WHEN** the daemon is started with no subcommand or with `run-with-args`
- **THEN** logging options have `enable_stdout_log` true and `log_dir` unset

#### Scenario: NYM-VPN-SCE-00844 — JSON output requested
- **WHEN** `--json-output` is passed in any run mode
- **THEN** logging options have `enable_json_log` true

### Requirement: NYM-VPN-REQ-00243 — Client verification can be disabled only through run arguments
The `RunArgs` accepted by `run-as-service` and `run-with-args` SHALL expose a `--disable-client-verification` flag defaulting to false, and the daemon SHALL forward its value to the command interface so that client source checks are skipped only when the flag is explicitly set.
- **Implementation**: `RunArgs::nym-vpn-core/crates/nym-vpnd/src/cli.rs`

#### Scenario: NYM-VPN-SCE-00845 — Flag omitted
- **WHEN** the daemon runs standalone or a run subcommand is given without `--disable-client-verification`
- **THEN** the command interface is started with client verification enabled

#### Scenario: NYM-VPN-SCE-00846 — Flag supplied
- **WHEN** `run-with-args --disable-client-verification` is given
- **THEN** the command interface is started with client verification disabled

### Requirement: NYM-VPN-REQ-00244 — Windows service lifecycle subcommands manage the daemon and split tunnel driver services
On Windows the daemon SHALL provide `install-service`, `uninstall-service` and `start-service` subcommands; `install-service` MUST install the Windows service and then the split tunnel driver service, `uninstall-service` MUST execute both the split tunnel driver service uninstall and the Windows service uninstall and MUST fail only when both fail, and `start-service` MUST print a status line naming the service and then start it.
- **Implementation**: `Command::nym-vpn-core/crates/nym-vpnd/src/cli.rs`
- **Implementation**: `main::nym-vpn-core/crates/nym-vpnd/src/main.rs`
- **Implementation**: `install_service::nym-vpn-core/crates/nym-vpnd/src/windows_service/installation.rs`
- **Implementation**: `uninstall_service::nym-vpn-core/crates/nym-vpnd/src/windows_service/installation.rs`
- **Implementation**: `start_service::nym-vpn-core/crates/nym-vpnd/src/windows_service/installation.rs`

#### Scenario: NYM-VPN-SCE-00847 — Installing the service
- **WHEN** `install-service` is run on Windows
- **THEN** the Windows service is installed, then the split tunnel driver service is installed, and any failure is returned with a descriptive context message

#### Scenario: NYM-VPN-SCE-00848 — Uninstalling the service
- **WHEN** `uninstall-service` is run on Windows
- **THEN** the split tunnel driver service uninstall and the Windows service uninstall are both executed; the command succeeds if the driver uninstall succeeded, otherwise it returns the Windows service uninstall result with context "Failed to uninstall Windows service"

#### Scenario: NYM-VPN-SCE-00849 — Subcommands on non-Windows platforms
- **WHEN** the daemon is built for a non-Windows target
- **THEN** the service install, uninstall and start subcommands are not available

### Requirement: NYM-VPN-REQ-00245 — Global configuration and Sentry initialisation happen before logging
The daemon SHALL read `GlobalConfig` from the platform config directory and fall back to its default on failure, SHALL initialise Sentry only when `sentry_monitoring` is enabled in that configuration, and SHALL pass the resulting Sentry state into both the logging options and the service parameters.
- **Implementation**: `run_vpn_service::nym-vpn-core/crates/nym-vpnd/src/main.rs`

#### Scenario: NYM-VPN-SCE-00850 — Config file is missing or invalid
- **WHEN** `GlobalConfig::read_from_config_dir` fails
- **THEN** the daemon proceeds with `GlobalConfig::default()`

#### Scenario: NYM-VPN-SCE-00851 — Sentry monitoring enabled
- **WHEN** the global configuration has `sentry_monitoring` true and Sentry initialises
- **THEN** the guard is held for the daemon's lifetime, `sentry_enabled` is true in logging options and service parameters, and an info line "Sentry monitoring enabled" is logged

#### Scenario: NYM-VPN-SCE-00852 — Sentry monitoring disabled
- **WHEN** the global configuration has `sentry_monitoring` false
- **THEN** no Sentry guard is created and `sentry_enabled` is false

### Requirement: NYM-VPN-REQ-00246 — Network environment is established from the cached network configuration
Before spawning the service the daemon SHALL construct a `NetworkCache` for the configured `network_name` in the config directory with the daemon's user agent and SHALL export the network to environment variables, fetching the network configuration when no cached network is available; when running via `run_standalone` it SHALL first create the base directories.
The daemon SHALL pass to `NetworkCache` a VPN API URL override taken from the compile-time environment variable `NYM_VPN_API_URL_OVERRIDE`, and SHALL pass no override when that variable was not set at build time.
- **Implementation**: `setup_environment::nym-vpn-core/crates/nym-vpnd/src/environment.rs`
- **Implementation**: `run_standalone::nym-vpn-core/crates/nym-vpnd/src/main.rs`

#### Scenario: NYM-VPN-SCE-00853 — Cached network is available
- **WHEN** `NetworkCache::network()` succeeds immediately after construction
- **THEN** the network is exported to the environment without a fetch

#### Scenario: NYM-VPN-SCE-00854 — No cached network
- **WHEN** `NetworkCache::network()` fails after construction
- **THEN** `fetch_if_stale` is awaited and the fetched network is exported to the environment

#### Scenario: NYM-VPN-SCE-00855 — Fetch fails
- **WHEN** the network cannot be fetched
- **THEN** environment setup returns an error and the VPN service is not spawned

#### Scenario: NYM-VPN-SCE-00856 — Directory creation fails
- **WHEN** the daemon runs via `run_standalone` and `Paths::create_directories` fails
- **THEN** the daemon exits with an error whose context is "failed to create base directories"

#### Scenario: NYM-VPN-SCE-01646 — VPN API URL override set at build time
- **WHEN** the daemon was built with `NYM_VPN_API_URL_OVERRIDE` set
- **THEN** `NetworkCache` is constructed with that value as the VPN API URL override

#### Scenario: NYM-VPN-SCE-01647 — No VPN API URL override at build time
- **WHEN** the daemon was built without `NYM_VPN_API_URL_OVERRIDE` set
- **THEN** `NetworkCache` is constructed with no VPN API URL override

### Requirement: NYM-VPN-REQ-00247 — Signal handlers cancel the shared shutdown token
When running via `run_standalone` (every run mode except Windows `run-as-service`) the daemon SHALL install a Ctrl-C handler and, on Unix, a handler for `SIGTERM` and `SIGQUIT`, each running as a task in a `JoinSet`; on receipt of any of these signals the handler MUST log the signal and cancel the shutdown `CancellationToken`, and the daemon SHALL shut the join set down after the VPN service exits.
- **Implementation**: `install::nym-vpn-core/crates/nym-vpnd/src/shutdown_handler.rs`

#### Scenario: NYM-VPN-SCE-00857 — Ctrl-C received
- **WHEN** the process receives Ctrl-C
- **THEN** "Received Ctrl-C signal." is logged and the shutdown token is cancelled

#### Scenario: NYM-VPN-SCE-00858 — SIGTERM or SIGQUIT received on Unix
- **WHEN** the process receives `SIGTERM` or `SIGQUIT`
- **THEN** the corresponding signal name is logged and the shutdown token is cancelled

#### Scenario: NYM-VPN-SCE-00859 — Handler installation fails
- **WHEN** registering a signal handler returns an I/O error
- **THEN** the error is logged and the daemon continues running

### Requirement: NYM-VPN-REQ-00248 — Windows service mode runs under the service dispatcher
On Windows, when `run-as-service` is given the daemon SHALL store the run parameters, global configuration, log-file-remover handle and shutdown token in shared service state and start the Windows service dispatcher for `nym-vpnd` on a blocking task instead of `run_standalone`; the service entry MUST register a service control handler, report a pending start of 20 seconds, set up the network environment, spawn the VPN service with a child of the shutdown token, report running, and report stopped with `NO_ERROR` when the service task exits. A `Stop` control event MUST cancel the shutdown token (reporting a 20-second pending stop) unless already cancelled, and `Preshutdown` MUST be acknowledged without further action.
- **Implementation**: `start::nym-vpn-core/crates/nym-vpnd/src/windows_service/mod.rs`
- **Implementation**: `run_service::nym-vpn-core/crates/nym-vpnd/src/windows_service/mod.rs`
- **Implementation**: `start_service_event_processor::nym-vpn-core/crates/nym-vpnd/src/windows_service/mod.rs`

#### Scenario: NYM-VPN-SCE-00860 — Network environment setup fails in service mode
- **WHEN** `setup_environment` returns an error inside the Windows service
- **THEN** the error is logged, the service status is set to stopped with service-specific exit code 1 (`FetchNetworkEnvironment`), and the error is returned with context "Failed to fetch network environment"

#### Scenario: NYM-VPN-SCE-00861 — VPN service setup fails in service mode
- **WHEN** `spawn_vpn_service` returns an error inside the Windows service
- **THEN** the error is logged, the service status is set to stopped with service-specific exit code 2 (`SetupVpnService`), and the error is returned

#### Scenario: NYM-VPN-SCE-00862 — Service control manager sends Stop
- **WHEN** the SCM delivers a `Stop` control event and the shutdown token is not yet cancelled
- **THEN** "Received stop." and "Service is stopping" are logged, a 20-second pending stop is reported, and the shutdown token is cancelled before the handler acknowledges the event

### Requirement: NYM-VPN-REQ-00249 — The VPN service and command interface are spawned together and torn down in order
The daemon SHALL start the command interface with a broadcast tunnel-event receiver and a dedicated command cancellation token, SHALL spawn `NymVpnService` with `ServiceConfigStorageType::Persistent`, the network cache, the paths, the user agent and a child of the shutdown token, and when the service task finishes MUST cancel the command token and await the command interface before the daemon exits.
- **Implementation**: `spawn_vpn_service::nym-vpn-core/crates/nym-vpnd/src/main.rs`
- **Implementation**: `start_command_interface::nym-vpn-core/crates/nym-vpnd/src/command_interface.rs`

#### Scenario: NYM-VPN-SCE-00863 — Command interface fails to start
- **WHEN** `start_command_interface` returns an error
- **THEN** the daemon exits with an error whose context is "failed to start command interface" and the VPN service is not spawned

#### Scenario: NYM-VPN-SCE-00864 — VPN service exits
- **WHEN** the `NymVpnService` task completes
- **THEN** "Cancelling command token" is logged, the command shutdown token is cancelled, and the command interface handle is awaited

#### Scenario: NYM-VPN-SCE-00865 — Log file remover completes
- **WHEN** file logging was configured and the VPN service has exited
- **THEN** the daemon awaits the log file remover task, logging an error if the join fails, and keeps the logging worker guard until exit

### Requirement: NYM-VPN-REQ-00370 — gRPC handlers bridge to the VPN service through a single-shot command channel
The system SHALL implement `NymVpnService` for `CommandInterface` by translating every RPC into a `VpnServiceCommand` sent over an unbounded channel together with a dedicated oneshot reply channel created for that call, SHALL await exactly one reply per call, SHALL map a send failure (the `VpnServiceCommand` receiver dropped) to `tonic::Status::internal("Command channel is closed")`, and SHALL map a dropped reply sender to `tonic::Status::internal("Response channel is closed")`.
- **Implementation**: `CommandInterface::nym-vpn-core/crates/nym-vpnd/src/command_interface.rs`
- **Implementation**: `CommandInterface.send_and_wait::nym-vpn-core/crates/nym-vpnd/src/command_interface.rs`

#### Scenario: NYM-VPN-SCE-01265 — Command channel is closed
- **WHEN** `send_and_wait` sends a `VpnServiceCommand` but the `NymVpnService` command loop has already dropped its receiver
- **THEN** the call returns `Status::internal("Command channel is closed")` without ever waiting on the oneshot reply

#### Scenario: NYM-VPN-SCE-01266 — Response channel is closed
- **WHEN** the command is accepted but the corresponding oneshot reply sender is dropped before it replies
- **THEN** the call returns `Status::internal("Response channel is closed")`

#### Scenario: NYM-VPN-SCE-01267 — Successful round trip
- **WHEN** `info` calls `send_and_wait(VpnServiceCommand::Info, ())` and the reply arrives
- **THEN** the returned value is wrapped directly into `tonic::Response::new(proto::InfoResponse::from(info))` with no additional error path

### Requirement: NYM-VPN-REQ-00371 — Each client's event subscription is independent and ends on broadcast lag
The system SHALL implement `listen_to_events` by resubscribing to the shared tunnel-event `broadcast::Receiver` once per call, producing a fresh `BoxStream` of `proto::TunnelEvent` for that caller by mapping each item with `proto::TunnelEvent::from`, and SHALL terminate that individual gRPC stream with `tonic::Status::internal("Failed to receive tunnel event")` the moment the caller's own `BroadcastStream` yields an error (i.e. the caller lagged behind the broadcast channel), independently of every other subscriber's stream.
- **Implementation**: `CommandInterface.listen_to_events::nym-vpn-core/crates/nym-vpnd/src/command_interface.rs`

#### Scenario: NYM-VPN-SCE-01268 — Two clients subscribe concurrently
- **WHEN** two clients call `listen_to_events` at the same time
- **THEN** each receives its own `broadcast::Receiver` obtained via `resubscribe()`, and one client's slow consumption cannot cause the other client's stream to lag or error

#### Scenario: NYM-VPN-SCE-01269 — A tunnel event is broadcast to current subscribers
- **WHEN** a `TunnelEvent` is sent on the shared broadcast channel while a subscriber is caught up
- **THEN** that subscriber's stream yields `Ok(proto::TunnelEvent::from(event))`

#### Scenario: NYM-VPN-SCE-01270 — A subscriber falls behind
- **WHEN** a subscriber's `BroadcastStream` reports a lag error because it did not poll the stream quickly enough
- **THEN** that subscriber's gRPC stream ends with `Status::internal("Failed to receive tunnel event")` and the client must call `listen_to_events` again to resume receiving events

### Requirement: NYM-VPN-REQ-00372 — Tunnel lifecycle RPCs map onto target-state and reconnect commands
The system SHALL implement `connect_tunnel` and `disconnect_tunnel` by sending `VpnServiceCommand::SetTargetState` with `TargetState::Secured` and `TargetState::Unsecured` respectively, SHALL implement `reconnect_tunnel` as the distinct `VpnServiceCommand::Reconnect`, SHALL return the `NymVpnService`'s boolean acceptance value for all three unchanged, and SHALL implement `get_tunnel_state` by converting the `VpnServiceCommand::GetTunnelState` reply into `proto::TunnelState`.
- **Implementation**: `CommandInterface::nym-vpn-core/crates/nym-vpnd/src/command_interface.rs`

#### Scenario: NYM-VPN-SCE-01271 — Connect request
- **WHEN** `connect_tunnel` is called
- **THEN** `SetTargetState(TargetState::Secured)` is sent and the daemon's boolean reply is returned unchanged as the RPC result

#### Scenario: NYM-VPN-SCE-01272 — Disconnect declined
- **WHEN** `disconnect_tunnel` is called while there is nothing to disconnect and the service reports it did not act
- **THEN** the RPC still returns `Ok(false)` rather than an error

#### Scenario: NYM-VPN-SCE-01273 — Reconnect is a distinct command
- **WHEN** `reconnect_tunnel` is called
- **THEN** `VpnServiceCommand::Reconnect` is sent instead of `SetTargetState`, so a reconnect is not observable to the service as a disconnect followed by a connect

### Requirement: NYM-VPN-REQ-00373 — Requests are validated before dispatch and domain errors map to matching gRPC status codes
The system SHALL reject structurally invalid requests with `tonic::Status::invalid_argument` before sending any `VpnServiceCommand` — covering failed proto-to-domain `TryFrom` conversions, out-of-range numeric fields (e.g. `set_geo_exclusion_listen_port` requiring a non-zero `u16`-representable port), and fixed-length byte fields (e.g. `reset_device_identity` requiring a 32-byte seed) — and SHALL translate `VpnServiceCommand` reply errors into the closest matching status: `SetNetworkError::NetworkNotFound` to `not_found`, `Socks5Error::GatewayNotSupported` and `Socks5Error::InvalidConfig` to `failed_precondition`, a failed post-dispatch response conversion (e.g. `run_diagnostic`'s `DiagnosticReport` encode) to `internal`, and every other domain error to `internal`.
- **Implementation**: `CommandInterface.set_network::nym-vpn-core/crates/nym-vpnd/src/command_interface.rs`
- **Implementation**: `CommandInterface.enable_socks5::nym-vpn-core/crates/nym-vpnd/src/command_interface.rs`
- **Implementation**: `CommandInterface.set_geo_exclusion_listen_port::nym-vpn-core/crates/nym-vpnd/src/command_interface.rs`
- **Implementation**: `CommandInterface.reset_device_identity::nym-vpn-core/crates/nym-vpnd/src/command_interface.rs`
- **Implementation**: `CommandInterface.run_diagnostic::nym-vpn-core/crates/nym-vpnd/src/command_interface.rs`

#### Scenario: NYM-VPN-SCE-01274 — Malformed seed rejected before dispatch
- **WHEN** `reset_device_identity` is called with a `seed` whose byte length is not exactly 32
- **THEN** the call returns `invalid_argument("Seed must be 32 bytes long")` and no `VpnServiceCommand` is ever sent

#### Scenario: NYM-VPN-SCE-01275 — Listen port out of range
- **WHEN** `set_geo_exclusion_listen_port` is called with `listen_port` equal to 0 or greater than `u16::MAX`
- **THEN** the call returns `invalid_argument` describing the valid range without contacting the VPN service

#### Scenario: NYM-VPN-SCE-01276 — Unknown network name reaches the service before failing
- **WHEN** `set_network` is called with a network name the daemon does not recognise
- **THEN** the request is sent to the VPN service, and its `SetNetworkError::NetworkNotFound` reply is converted to `Status::not_found`, not `invalid_argument`

#### Scenario: NYM-VPN-SCE-01277 — SOCKS5 precondition failure is distinguished from an internal error
- **WHEN** `enable_socks5` is called against a gateway that does not support the SOCKS5 network requester
- **THEN** `Socks5Error::GatewayNotSupported` is converted to `Status::failed_precondition`, whereas a `Socks5Error::LazySocks5Error` on the same call is converted to `Status::internal`

### Requirement: NYM-VPN-REQ-00374 — Platform-restricted RPCs are always compiled in and refuse unsupported platforms at runtime
Because the generated `NymVpnService` trait requires an implementation of every method regardless of target, the system SHALL implement platform-restricted operations (`is_split_tunnel_supported`, `set_enable_split_tunnel`, `add_split_tunnel_app`, `remove_split_tunnel_app`, `clear_split_tunnel_apps`, `get_split_tunnel_excluded_processes`, `need_full_disk_permissions`, `add_split_tunnel_process`, `remove_split_tunnel_process`, `clear_split_tunnel_processes`) unconditionally, gating only the real dispatch to `VpnServiceCommand` behind a `target_os` `cfg` block per method, and SHALL return the same fixed `tonic::Status::internal("Unsupported platform")` on every target the method does not support — unlike the `RpcClient`, which omits these methods from its own compiled API on unsupported targets.
- **Implementation**: `CommandInterface.is_split_tunnel_supported::nym-vpn-core/crates/nym-vpnd/src/command_interface.rs`
- **Implementation**: `CommandInterface.add_split_tunnel_app::nym-vpn-core/crates/nym-vpnd/src/command_interface.rs`
- **Implementation**: `CommandInterface.add_split_tunnel_process::nym-vpn-core/crates/nym-vpnd/src/command_interface.rs`
- **Implementation**: `CommandInterface.need_full_disk_permissions::nym-vpn-core/crates/nym-vpnd/src/command_interface.rs`

#### Scenario: NYM-VPN-SCE-01278 — App-based split tunnel call on Linux
- **WHEN** `add_split_tunnel_app` is called against a daemon built for Linux
- **THEN** it returns `Status::internal("Unsupported platform")` rather than being absent from the service or failing to compile

#### Scenario: NYM-VPN-SCE-01279 — Process-based split tunnel call on macOS or Windows
- **WHEN** `add_split_tunnel_process` is called against a daemon built for macOS or Windows
- **THEN** it returns the same fixed `Status::internal("Unsupported platform")` as the Linux-only build returns for `add_split_tunnel_app`

#### Scenario: NYM-VPN-SCE-01280 — Full-disk-permission check off macOS
- **WHEN** `need_full_disk_permissions` is called on a non-macOS build
- **THEN** it returns `Status::internal("Unsupported platform")`, while on macOS it forwards `VpnServiceCommand::NeedFullDiskPermissions` and returns the service's boolean answer

### Requirement: NYM-VPN-REQ-00375 — The command interface binds a platform transport with target-specific client authentication
`start_command_interface` SHALL bind the gRPC server to `nym_ipc::server::create_incoming` at `default_socket_path()` — `/var/run/nym-vpn.sock` on Unix, `\\.\pipe\nym-vpn` on Windows — configuring `AuthenticationMaterial` from the `disable_client_verification` flag plus target-specific credentials: the `"nym-vpn"` group name on Linux, the daemon and client code-signing requirements on macOS, and the release-build certificate serial number on Windows; on Unix it SHALL additionally pass a child of the shutdown token into the authentication material. The system SHALL serve the bound incoming stream with `serve_with_incoming` on Linux, deferring shutdown to the authentication layer because it spawns an interactive authentication prompt that must be closed first, and with `serve_with_incoming_shutdown` bound directly to a child of the shutdown token on every other target.
- **Implementation**: `start_command_interface::nym-vpn-core/crates/nym-vpnd/src/command_interface.rs`
- **Implementation**: `default_socket_path::nym-vpn-core/crates/nym-vpnd/src/command_interface.rs`

#### Scenario: NYM-VPN-SCE-01281 — Linux binds a Unix socket authenticated by group membership
- **WHEN** the daemon starts on Linux
- **THEN** the socket path is `/var/run/nym-vpn.sock`, `AuthenticationMaterial` carries the `"nym-vpn"` group name and a child of the shutdown token, and the server is served with plain `serve_with_incoming` rather than an incoming-shutdown variant

#### Scenario: NYM-VPN-SCE-01282 — macOS authenticates by code-signing requirement
- **WHEN** the daemon starts on macOS
- **THEN** `AuthenticationMaterial` carries the daemon and client code-signing requirement strings, and the server is served with `serve_with_incoming_shutdown` bound to a child of the shutdown token

#### Scenario: NYM-VPN-SCE-01283 — Windows binds a named pipe authenticated by certificate serial
- **WHEN** the daemon starts on Windows
- **THEN** the socket path is `\\.\pipe\nym-vpn`, `AuthenticationMaterial` carries the release-signing certificate's serial number, and the server is served with `serve_with_incoming_shutdown`
