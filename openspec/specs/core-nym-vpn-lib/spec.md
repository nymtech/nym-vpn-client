# nym-vpn-lib

## Purpose

The `nym-vpn-lib` domain covers the crate-root support modules of the core Nym VPN library: platform-specific path resolution and directory hardening for the daemon, tracing subscriber and log-file lifecycle setup, Sentry crash reporting, the on-disk account and device-key storage facade, refreshing gateway and topology caches when the network environment changes, the WireGuard bandwidth monitor that keeps gateway allowances topped up, the metadata-path health signal shared with connectivity probes, the DNS filter decision types used by the ad-blocker, and the Privy account derivation message. These modules are consumed by the `nym-vpnd` service layer, the tunnel state machine, the UniFFI bindings for mobile, and the desktop Tauri app.

## Requirements

### Requirement: NYM-VPN-REQ-00191 — Daemon paths are resolved from environment variables with platform defaults and hardened on creation
The system SHALL resolve the data, config, and log directories from `NYM_VPND_DATA_DIR`, `NYM_VPND_CONFIG_DIR`, and `NYM_VPND_LOG_DIR`, falling back to `/var/lib/nym-vpnd`, `/etc/nym`, and `/var/log/nym-vpnd` on non-Windows platforms and to `%ProgramData%\nym-vpnd\{data,config,log}` on Windows, and SHALL create each directory with restrictive permissions, granting read access to other users only on the log directory.
- **Implementation**: `Paths::nym-vpn-core/crates/nym-vpn-lib/src/paths.rs`
- **Implementation**: `Paths.new::nym-vpn-core/crates/nym-vpn-lib/src/paths.rs`
- **Implementation**: `Paths.create_directories::nym-vpn-core/crates/nym-vpn-lib/src/paths.rs`
- **Implementation**: `NymConfigPaths.create_directories::nym-vpn-core/crates/nym-vpn-lib/src/paths.rs`
- **Implementation**: `PathsSetupError::nym-vpn-core/crates/nym-vpn-lib/src/paths.rs`

#### Scenario: NYM-VPN-SCE-00655 — Environment variable overrides a default directory
- **WHEN** `Paths::new()` is called with `NYM_VPND_DATA_DIR=/tmp/nymdata` set
- **THEN** `data_dir` is `/tmp/nymdata`, the other directories keep their defaults, and `log_path` is `None`

#### Scenario: NYM-VPN-SCE-00656 — No environment overrides on a Unix platform
- **WHEN** `Paths::new()` is called with none of the three variables set on Linux or macOS
- **THEN** `data_dir` is `/var/lib/nym-vpnd`, `config_dir` is `/etc/nym`, and `log_dir` is `/var/log/nym-vpnd`

#### Scenario: NYM-VPN-SCE-00657 — Directories are created with platform permissions
- **WHEN** `create_directories` succeeds on a Unix platform
- **THEN** the data and config directories have mode `0o700`, the log directory has mode `0o755`, and `NymConfigPaths::create_directories` creates only `network_data_dir` with mode `0o700`

#### Scenario: NYM-VPN-SCE-00658 — Directory creation or permission setting fails
- **WHEN** `create_dir_all` fails or setting permissions fails for a directory
- **THEN** the call returns `PathsSetupError::CreateDirectory { dir, .. }` or `PathsSetupError::SetPermissions { dir, .. }` naming that directory and stops processing further directories

### Requirement: NYM-VPN-REQ-00192 — The tracing subscriber is assembled from logging options
The system SHALL build a `tracing` subscriber from `Options`, SHALL use `RUST_LOG` when it is set and non-empty and otherwise a default directive set of the requested verbosity plus fixed `info` and `warn` overrides for noisy third-party targets, SHALL add a non-rotating file layer (renaming any pre-existing log file once at startup) only when `log_dir` is provided, SHALL add a console layer only when `enable_stdout_log` is true, SHALL format events as JSON with `timestamp`, `level`, `target`, and `fields` when `enable_json_log` is true, and SHALL forward `WARN` and `ERROR` events to Sentry while dropping `TRACE` and recording other levels as breadcrumbs when `sentry` is true.
- **Implementation**: `Options::nym-vpn-core/crates/nym-vpn-lib/src/logging.rs`
- **Implementation**: `setup_logging::nym-vpn-core/crates/nym-vpn-lib/src/logging.rs`
- **Implementation**: `FileAppender::nym-vpn-core/crates/nym-vpn-lib/src/logging.rs`
- **Implementation**: `FileAppender.new::nym-vpn-core/crates/nym-vpn-lib/src/logging.rs`
- **Implementation**: `LoggingSetup::nym-vpn-core/crates/nym-vpn-lib/src/logging.rs`
- **Implementation**: `LoggingSetup.new::nym-vpn-core/crates/nym-vpn-lib/src/logging.rs`

#### Scenario: NYM-VPN-SCE-00659 — Log directory is provided
- **WHEN** `setup_logging` is called with `log_dir: Some(dir)`
- **THEN** on desktop an existing `nym-vpnd.log` in `dir` is renamed to `nym-vpnd.old.log` (on Android and iOS the log file is `libnymvpn.log` and the backup name is identical, so no backup is produced), a non-blocking file writer is installed, and `Some(LoggingSetup)` is returned whose `log_path` points at `dir/<DEFAULT_LOG_FILE>`

#### Scenario: NYM-VPN-SCE-00660 — Log directory is absent
- **WHEN** `setup_logging` is called with `log_dir: None`
- **THEN** no file layer is created and the function returns `None` after initialising the subscriber and panic logging

#### Scenario: NYM-VPN-SCE-00661 — RUST_LOG is not set
- **WHEN** `setup_logging` runs with `RUST_LOG` unset or blank and `verbosity_level: Level::DEBUG`
- **THEN** the filter is built from `debug` followed by `<target>=info` for the 16 noisy targets (such as `hyper` and `hickory_resolver`) and `<target>=warn` for `hickory_server`, `quinn::connection`, and `zbus`

#### Scenario: NYM-VPN-SCE-00662 — JSON output with Sentry forwarding
- **WHEN** `enable_json_log` and `sentry` are both true
- **THEN** each event is written as a JSON object that includes `trace_id` and `span_id` when an OpenTelemetry span is active, and the Sentry layer emits events for `WARN`/`ERROR`, ignores `TRACE`, and records other levels as breadcrumbs

#### Scenario: NYM-VPN-SCE-00663 — Platform system log layer is always installed
- **WHEN** `setup_logging` runs on Android, macOS, or iOS with any `Options`
- **THEN** an Android logcat layer tagged `libnymvpn` (Android) or an OSLog layer with subsystem `net.nymtech.vpn.agent` (macOS/iOS) is added independently of `enable_stdout_log` and `log_dir`

### Requirement: NYM-VPN-REQ-00193 — The log file can be cleared on demand while the subscriber keeps running
The system SHALL provide a `LogFileRemover` worker that, on each command received through `LogFileRemoverHandle::remove_log_file`, drops the current appender, deletes the active log file, and recreates an empty file, and SHALL exit the worker when the shutdown token is cancelled.
- **Implementation**: `LogFileRemover::nym-vpn-core/crates/nym-vpn-lib/src/logging.rs`
- **Implementation**: `LogFileRemoverHandle::nym-vpn-core/crates/nym-vpn-lib/src/logging.rs`
- **Implementation**: `LogFileRemoverHandle.remove_log_file::nym-vpn-core/crates/nym-vpn-lib/src/logging.rs`
- **Implementation**: `FileAppender.refresh::nym-vpn-core/crates/nym-vpn-lib/src/logging.rs`
- **Implementation**: `LoggingSetupWithFileRemover::nym-vpn-core/crates/nym-vpn-lib/src/logging.rs`
- **Implementation**: `setup_logging_with_file_remover::nym-vpn-core/crates/nym-vpn-lib/src/logging.rs`

#### Scenario: NYM-VPN-SCE-00664 — Removal command is received
- **WHEN** `remove_log_file` is called on the handle
- **THEN** the worker removes `<log_dir>/<log_file>` and installs a fresh appender so subsequent log lines are written to a new empty file

#### Scenario: NYM-VPN-SCE-00665 — Deleting the file fails
- **WHEN** `tokio::fs::remove_file` returns an error during refresh
- **THEN** a warning is logged and the appender is left absent, so file writes become no-ops that report zero bytes written

#### Scenario: NYM-VPN-SCE-00666 — Handle used after the worker has stopped
- **WHEN** `remove_log_file` is called after the worker's receiver has been dropped
- **THEN** a warning is logged that the channel is closed and no panic occurs

#### Scenario: NYM-VPN-SCE-00667 — Shutdown token is cancelled
- **WHEN** the cancellation token passed at spawn time is cancelled
- **THEN** the worker loop logs that it is exiting and its join handle completes

### Requirement: NYM-VPN-REQ-00194 — Sentry is initialised only when a DSN is configured and filters noisy connectivity errors
The system SHALL read the DSN from `SENTRY_DSN` on desktop platforms and `VPNLIB_SENTRY_DSN` on Android and iOS, checking the process environment first and a compile-time value second, SHALL return `None` and print a diagnostic when no DSN is present, and otherwise SHALL initialise Sentry with PII sending disabled, an anonymised user id derived from system metadata, OS version tags, and a `before_send` hook that downgrades warning and error events whose message contains a known transient connectivity phrase to `Debug`.
- **Implementation**: `init_sentry::nym-vpn-core/crates/nym-vpn-lib/src/sentry.rs`
- **Implementation**: `sentry_dsn::nym-vpn-core/crates/nym-vpn-lib/src/sentry.rs`

#### Scenario: NYM-VPN-SCE-00668 — No DSN available
- **WHEN** neither the environment variable nor the compile-time DSN is set
- **THEN** `init_sentry` prints `failed to init sentry: SENTRY_DSN is not set` to stderr and returns `None`

#### Scenario: NYM-VPN-SCE-00669 — DSN available
- **WHEN** a DSN is resolved
- **THEN** `init_sentry` returns `Some(ClientInitGuard)`, sets `send_default_pii` to false, sets the `os_version` tag, and sets the Sentry user id to the anonymised system hash with no IP address

#### Scenario: NYM-VPN-SCE-00670 — Transient connectivity error is reported
- **WHEN** an `Error` or `Warning` event's message contains `offline`, `client is not authenticated`, `connection reset`, `connection refused`, `connection closed`, or `connection timed out` (case-insensitive)
- **THEN** the event is still sent but with its level changed to `Debug`

#### Scenario: NYM-VPN-SCE-00671 — Mobile DSN variable
- **WHEN** the library is built for Android or iOS
- **THEN** `sentry_dsn` reads `VPNLIB_SENTRY_DSN` rather than `SENTRY_DSN`

### Requirement: NYM-VPN-REQ-00195 — On-disk client storage composes device keys, mnemonic, and account summary stores
The system SHALL construct `VpnClientOnDiskStorage` from a base data directory, placing device keys via `DeviceKeysPaths`, the mnemonic in `mnemonic.json`, and the account summary in `account_summary.json` under that directory, and SHALL implement `DeviceKeyStore`, `AccountInformationStorage`, and `AccountSummaryStorage` by delegating each operation to the corresponding `nym-vpn-store` on-disk backend.
- **Implementation**: `VpnClientOnDiskStorage::nym-vpn-core/crates/nym-vpn-lib/src/storage.rs`

#### Scenario: NYM-VPN-SCE-00672 — Storage is constructed
- **WHEN** `VpnClientOnDiskStorage::new("/var/lib/nym-vpnd")` is called
- **THEN** account data is read from and written to `/var/lib/nym-vpnd/mnemonic.json` and the summary to `/var/lib/nym-vpnd/account_summary.json`

#### Scenario: NYM-VPN-SCE-00673 — A storage trait method is invoked
- **WHEN** `load_keys`, `store_account`, or `remove_summary` is called
- **THEN** the call is forwarded unchanged to the underlying on-disk store and its error type (`OnDiskKeysError`, `OnDiskMnemonicStorageError`, or `OnDiskAccountSummaryStorageError`) is returned as-is

### Requirement: NYM-VPN-REQ-00196 — Gateway and topology caches are refreshed when the network environment changes
The system SHALL, on a network environment change, clear the gateway cache and the topology cache, build a new `GatewayClient` from the network's nyxd, Nym API, and VPN API URLs, and replace the gateway client held by the cache, and SHALL abort the refresh without replacing the client when no VPN API URLs are available or when config or client construction fails.
- **Implementation**: `update_caches_for_network::nym-vpn-core/crates/nym-vpn-lib/src/cache_refresh.rs`

#### Scenario: NYM-VPN-SCE-00674 — New environment has VPN API URLs
- **WHEN** `update_caches_for_network` is called with a network exposing at least one VPN API URL
- **THEN** the gateway cache is cleared, the topology cache is cleared, and the cache's gateway client is replaced with one built for the new network

#### Scenario: NYM-VPN-SCE-00675 — New environment has no VPN API URLs
- **WHEN** the network's `nym_vpn_api_urls()` is empty
- **THEN** both caches are still cleared, an error is logged, and the gateway client is not replaced

#### Scenario: NYM-VPN-SCE-00676 — Nym API URLs are missing but VPN API URLs are present
- **WHEN** `nym_api_urls()` is empty and `nym_vpn_api_urls()` is not
- **THEN** a warning is logged and the refresh continues with an empty Nym API URL list

#### Scenario: NYM-VPN-SCE-00677 — Gateway config or client construction fails
- **WHEN** `GatewayConfig::new` or `GatewayClient::new` returns an error
- **THEN** the error is logged with the network name and the function returns leaving the existing gateway client in place

#### Scenario: NYM-VPN-SCE-00678 — Cache handle operation fails
- **WHEN** `clear_cache` or `replace_gateway_client` on the `GatewayCacheHandle` returns an error
- **THEN** a warning is logged with the network name and the function continues (or returns normally) without propagating the error

### Requirement: NYM-VPN-REQ-00197 — Metadata-path health records dual-leg bandwidth success and gates probe teardown
The system SHALL keep a shared timestamp of the last successful bandwidth check on both WireGuard legs, SHALL record success only when the entry and exit queries both succeed and clear it when either fails, SHALL report the tunnel as recently healthy when that timestamp is within the supplied grace window (45 seconds by default), and SHALL allow a connectivity probe failure to be deferred only while the path is recently healthy, the tunnel uses the metadata endpoint, and fewer than 3 consecutive deferrals have occurred.
- **Implementation**: `MetadataPathHealth::nym-vpn-core/crates/nym-vpn-lib/src/tunnel_health.rs`
- **Implementation**: `MetadataPathHealth.new::nym-vpn-core/crates/nym-vpn-lib/src/tunnel_health.rs`
- **Implementation**: `MetadataPathHealth.record_success::nym-vpn-core/crates/nym-vpn-lib/src/tunnel_health.rs`
- **Implementation**: `MetadataPathHealth.clear_health::nym-vpn-core/crates/nym-vpn-lib/src/tunnel_health.rs`
- **Implementation**: `MetadataPathHealth.is_recently_healthy::nym-vpn-core/crates/nym-vpn-lib/src/tunnel_health.rs`
- **Implementation**: `update_metadata_path_health::nym-vpn-core/crates/nym-vpn-lib/src/tunnel_health.rs`
- **Implementation**: `should_defer_probe_teardown::nym-vpn-core/crates/nym-vpn-lib/src/tunnel_health.rs`
- **Implementation**: `should_treat_metadata_as_connect_viable::nym-vpn-core/crates/nym-vpn-lib/src/tunnel_health.rs`

#### Scenario: NYM-VPN-SCE-00679 — No success has been recorded
- **WHEN** `is_recently_healthy(METADATA_PATH_HEALTH_GRACE)` is called on a fresh `MetadataPathHealth`
- **THEN** it returns `false` and `should_defer_probe_teardown` returns `false`

#### Scenario: NYM-VPN-SCE-00680 — Both legs succeed
- **WHEN** `update_metadata_path_health` is called with `entry_ok: true, exit_ok: true`
- **THEN** the last-success timestamp is set to now and `is_recently_healthy` returns `true` within the grace window

#### Scenario: NYM-VPN-SCE-00681 — One leg fails
- **WHEN** `update_metadata_path_health` is called with `entry_ok: true, exit_ok: false` after a prior success
- **THEN** the timestamp is cleared and the path is no longer reported healthy

#### Scenario: NYM-VPN-SCE-00682 — Deferral cap reached
- **WHEN** `should_defer_probe_teardown` is called with 3 consecutive deferred failures and a healthy path
- **THEN** it returns `false` while `should_treat_metadata_as_connect_viable` still returns `true`

### Requirement: NYM-VPN-REQ-00198 — The bandwidth monitor selects a metadata or legacy authenticator client per gateway
The system SHALL construct a per-gateway bandwidth client that uses the in-tunnel `MetadataClient` at `http://<WG_TUN_DEVICE_IP_ADDRESS_V4>:<WG_METADATA_PORT>` when no authenticator client is supplied, or when a metadata update version is configured and the gateway's semver version parses and is at least that version and its last probe reports `can_query_metadata_v4`, and SHALL otherwise fall back to the deprecated mixnet `AuthenticatorClient`; bandwidth queries SHALL be retried once only when the failure is a gateway timeout.
- **Implementation**: `TemporaryBandwidthClient::nym-vpn-core/crates/nym-vpn-lib/src/bandwidth_monitor.rs`
- **Implementation**: `TemporaryBandwidthClient.gateway_id::nym-vpn-core/crates/nym-vpn-lib/src/bandwidth_monitor.rs`
- **Implementation**: `TemporaryBandwidthClient.lazy_init::nym-vpn-core/crates/nym-vpn-lib/src/bandwidth_monitor.rs`
- **Implementation**: `TemporaryBandwidthClient.interface_name::nym-vpn-core/crates/nym-vpn-lib/src/bandwidth_monitor.rs`
- **Implementation**: `BandwidthMonitor.is_using_latest_client::nym-vpn-core/crates/nym-vpn-lib/src/bandwidth_monitor.rs`
- **Implementation**: `AvailableBandwidth::nym-vpn-core/crates/nym-vpn-lib/src/bandwidth_monitor.rs`

#### Scenario: NYM-VPN-SCE-00683 — Gateway supports metadata queries
- **WHEN** an authenticator client is supplied, the gateway version parses and is not below the metadata update version, and the last probe has `can_query_metadata_v4 == true`
- **THEN** the `Latest` metadata client is used and `is_using_latest_client` is true once both legs use it

#### Scenario: NYM-VPN-SCE-00684 — Gateway is too old or unprobed
- **WHEN** an authenticator client is supplied but the version check or probe flag fails
- **THEN** the `Deprecated` authenticator client is used, `interface_name` returns `None`, and `lazy_init` is a no-op

#### Scenario: NYM-VPN-SCE-00685 — No authenticator client is supplied
- **WHEN** `authenticator_client` is `None`
- **THEN** the `Latest` metadata client is used regardless of gateway version

#### Scenario: NYM-VPN-SCE-00686 — Bandwidth query times out
- **WHEN** a query on the `Deprecated` authenticator client fails with `TimeoutWaitingForConnectResponse` (mapped to `SpecificGatewayError::GatewayTimeout`)
- **THEN** it is retried once more; any other error or a success ends the retry loop immediately

### Requirement: NYM-VPN-REQ-00199 — The bandwidth check interval adapts to the observed depletion rate
The system SHALL start checking every 5 seconds, SHALL after each successful query recompute the depletion rate from bandwidth consumed over the current period, SHALL wait the minimal peer-timeout interval when nothing was consumed, SHALL, when at least 10 checks remain before depletion and at least 1000 MiB remain, return six peer-timeout periods if the estimated depletion time exceeds that, one peer-timeout period if it is below one period, and otherwise a duration whose seconds equal the number of checks remaining before depletion, SHALL otherwise request an immediate top-up, and SHALL force the interval down to the lower bound when system-wide interface traffic exceeds 8 MiB on a 1-second sample.
- **Implementation**: `DepletionRate::nym-vpn-core/crates/nym-vpn-lib/src/bandwidth_monitor.rs`
- **Implementation**: `BandwidthMonitor::nym-vpn-core/crates/nym-vpn-lib/src/bandwidth_monitor.rs`
- **Implementation**: `BandwidthMonitor.run::nym-vpn-core/crates/nym-vpn-lib/src/bandwidth_monitor.rs`

#### Scenario: NYM-VPN-SCE-00687 — First check after start
- **WHEN** the first query returns 1 GiB with a 5-second period
- **THEN** no consumption is measured and the next interval is `DEFAULT_PEER_TIMEOUT_CHECK`

#### Scenario: NYM-VPN-SCE-00688 — Slow depletion
- **WHEN** consumption is 1 byte per second against 1 GiB remaining
- **THEN** the next interval is clamped to the upper bound of six peer-timeout periods

#### Scenario: NYM-VPN-SCE-00689 — Fast depletion or low remaining bandwidth
- **WHEN** fewer than 10 checks would fit before depletion, or remaining bandwidth is below 1000 MiB
- **THEN** no new interval is returned and the monitor proceeds to top up bandwidth immediately

#### Scenario: NYM-VPN-SCE-00690 — System traffic spike
- **WHEN** the summed received plus transmitted bytes on the watched interface (or all interfaces when none is named) strictly exceed 8 MiB and the current period is above the lower bound
- **THEN** the check interval is reset to the lower bound so a check fires on the next tick

### Requirement: NYM-VPN-REQ-00200 — Bandwidth query errors and top-up failures decide whether the tunnel is torn down
The system SHALL tolerate a single failed bandwidth query per gateway leg, SHALL cancel the tunnel shutdown token when the same leg fails on two consecutive checks after at least one earlier success, SHALL only warn when consecutive failures occur before any success, SHALL cancel the shutdown token when a bandwidth top-up fails, and SHALL classify errors so that top-up failures are marked non-retryable.
- **Implementation**: `Error::nym-vpn-core/crates/nym-vpn-lib/src/bandwidth_monitor.rs`
- **Implementation**: `Error.internal::nym-vpn-core/crates/nym-vpn-lib/src/bandwidth_monitor.rs`
- **Implementation**: `SpecificGatewayError::nym-vpn-core/crates/nym-vpn-lib/src/bandwidth_monitor.rs`
- **Implementation**: `SpecificGatewayError.is_no_retry::nym-vpn-core/crates/nym-vpn-lib/src/bandwidth_monitor.rs`
- **Implementation**: `SpecificGatewayError.from_query_bandwidth::nym-vpn-core/crates/nym-vpn-lib/src/bandwidth_monitor.rs`
- **Implementation**: `CredentialNyxdClientError::nym-vpn-core/crates/nym-vpn-lib/src/bandwidth_monitor.rs`

#### Scenario: NYM-VPN-SCE-00691 — First query failure on a leg
- **WHEN** the entry gateway query fails and the previous entry check did not fail
- **THEN** the leg is flagged, an info message notes the empty query, and the monitor continues

#### Scenario: NYM-VPN-SCE-00692 — Consecutive failures after prior success
- **WHEN** the same leg fails again on the next check and `successful_checks` is non-zero
- **THEN** an error naming the gateway is logged and the shutdown token is cancelled

#### Scenario: NYM-VPN-SCE-00693 — Consecutive failures before any success
- **WHEN** the same leg fails again but no check has ever succeeded
- **THEN** only a warning is logged and the tunnel is left running

#### Scenario: NYM-VPN-SCE-00694 — Top-up fails or credential is unavailable
- **WHEN** `top_up_bandwidth` returns `RequestCredential`, `NoCredentialAvailable`, or `TopUpWireguard`
- **THEN** the error chain is logged and the shutdown token is cancelled; `is_no_retry` is `true` for `TopUpWireguard` and `DeprecatedTopUpWireguard`

### Requirement: NYM-VPN-REQ-00201 — Upgrade mode status from the gateway controls whether a zk-nym top-up is attempted
The system SHALL, after a successful bandwidth query that does not adjust the interval, consult the gateway's reported upgrade-mode flag and the presence of an upgrade-mode attestation from the bandwidth controller, SHALL skip top-up while the gateway reports upgrade mode enabled, SHALL request an upgrade-mode recheck from the gateway when an attestation is held but the gateway has not entered upgrade mode, SHALL clear emergency credentials when the gateway reports upgrade mode has finished, and SHALL otherwise spend an ecash ticket of type `V1WireguardEntry` or `V1WireguardExit` to top up.
- **Implementation**: `UpgradeModeRecheckError::nym-vpn-core/crates/nym-vpn-lib/src/bandwidth_monitor.rs`
- **Implementation**: `BandwidthMonitor.handle_bandwidth_query::nym-vpn-core/crates/nym-vpn-lib/src/bandwidth_monitor.rs`
- **Implementation**: `BandwidthMonitor.top_up_bandwidth::nym-vpn-core/crates/nym-vpn-lib/src/bandwidth_monitor.rs`
- **Implementation**: `BandwidthMonitor.request_upgrade_mode_recheck::nym-vpn-core/crates/nym-vpn-lib/src/bandwidth_monitor.rs`
- **Implementation**: `TemporaryBandwidthClient.request_upgrade_mode_recheck::nym-vpn-core/crates/nym-vpn-lib/src/bandwidth_monitor.rs`

#### Scenario: NYM-VPN-SCE-00695 — Gateway reports upgrade mode enabled
- **WHEN** the query returns `upgrade_mode: Some(true)`
- **THEN** no top-up is attempted and `upgrade_mode_enabled_on_last_check` is set to true

#### Scenario: NYM-VPN-SCE-00696 — Attestation held but gateway unaware
- **WHEN** the query returns `upgrade_mode: Some(false)`, an attestation token is available, and the previous check did not report upgrade mode
- **THEN** a recheck is requested from the gateway, a recheck failure is logged but not fatal, and a normal top-up follows

#### Scenario: NYM-VPN-SCE-00697 — Upgrade mode has ended
- **WHEN** the query returns `upgrade_mode: Some(false)`, an attestation is available, and the previous check reported upgrade mode
- **THEN** `clear_emergency_credentials` is sent to the bandwidth controller and a normal top-up follows

#### Scenario: NYM-VPN-SCE-00698 — Gateway predates upgrade mode
- **WHEN** the query returns `upgrade_mode: None`
- **THEN** a warning marks the gateway as outdated and a normal top-up is attempted

#### Scenario: NYM-VPN-SCE-00699 — Upgrade-mode flag is sticky and shared across legs
- **WHEN** either leg has ever returned `upgrade_mode: Some(true)` during this monitor's lifetime
- **THEN** `upgrade_mode_enabled_on_last_check` remains `true` for both legs on all subsequent checks, so each later `Some(false)` result with an attestation held sends `clear_emergency_credentials` again before topping up

### Requirement: NYM-VPN-REQ-00202 — Crate-level defaults and helpers are fixed constants
The system SHALL define a crate-private default DNS server list consisting of the IPv4 Quad9 and Cloudflare TLS and HTTPS resolvers only, SHALL provide a `NullDnsFilter` whose `should_block` always returns `DnsFilterDecision::Pass`, SHALL derive the Privy signing message as the hex encoding of `DeriveAccount:NymVPN`, and SHALL log the binary name, build version, commit SHA, and OS information at startup.
- **Implementation**: `DnsFilterStrategy::nym-vpn-core/crates/nym-vpn-lib/src/dns_filter.rs`
- **Implementation**: `DnsFilterDecision::nym-vpn-core/crates/nym-vpn-lib/src/dns_filter.rs`
- **Implementation**: `NullDnsFilter::nym-vpn-core/crates/nym-vpn-lib/src/dns_filter.rs`
- **Implementation**: `message_to_sign::nym-vpn-core/crates/nym-vpn-lib/src/privy.rs`
- **Implementation**: `log_software_and_os_version::nym-vpn-core/crates/nym-vpn-lib/src/lib.rs`
- **Implementation**: `DEFAULT_DNS_SERVERS_CONFIG::nym-vpn-core/crates/nym-vpn-lib/src/lib.rs`
- **Implementation**: `PRIVY_DERIVATION_MESSAGE::nym-vpn-core/crates/nym-vpn-lib/src/privy.rs`

#### Scenario: NYM-VPN-SCE-00700 — Default DNS servers are enumerated
- **WHEN** `DEFAULT_DNS_SERVERS_CONFIG` is first accessed
- **THEN** it contains the Quad9 and Cloudflare TLS and HTTPS name servers with every IPv6 address filtered out

#### Scenario: NYM-VPN-SCE-00701 — Null DNS filter is queried
- **WHEN** `NullDnsFilter.should_block("ads.example.com")` is awaited on a non-Android build
- **THEN** it returns `DnsFilterDecision::Pass`

#### Scenario: NYM-VPN-SCE-00702 — Privy message is requested
- **WHEN** `message_to_sign()` is called
- **THEN** it returns the lowercase hex encoding of the bytes of `DeriveAccount:NymVPN`

#### Scenario: NYM-VPN-SCE-00703 — Version banner is logged
- **WHEN** `log_software_and_os_version()` is called
- **THEN** one info line contains `<binary_name> <build_version> (<commit_sha>)` and a second contains `OS information: ` followed by the system description

### Requirement: NYM-VPN-REQ-00476 — The bandwidth monitor wires one independent metadata client per gateway leg, bound to that gateway's own tunnel-private address
The system SHALL, when constructing a `BandwidthMonitor`, build a separate `MetadataClient` for the entry gateway and for the exit gateway, binding each to the private IPv4 address assigned to that specific gateway's `WireguardConfiguration` and gating each client's lazy initialisation on that same gateway's own `TunUp` signal receiver, so the two legs never share a bind address or readiness signal, and SHALL evaluate the configured metadata-update version independently against each gateway's own reported version and probe data when selecting that leg's client kind.
- **Implementation**: `BandwidthMonitor.create::nym-vpn-core/crates/nym-vpn-lib/src/bandwidth_monitor.rs`
- **Implementation**: `BandwidthMonitor.construct_bandwidth_client::nym-vpn-core/crates/nym-vpn-lib/src/bandwidth_monitor.rs`
- **Implementation**: `BandwidthMonitor.new::nym-vpn-core/crates/nym-vpn-lib/src/bandwidth_monitor.rs`

#### Scenario: NYM-VPN-SCE-01565 — Entry and exit clients bind to distinct tunnel addresses
- **WHEN** `BandwidthMonitor::create` is called with `entry_wireguard_config` and `exit_wireguard_config` carrying different `private_ipv4` addresses
- **THEN** the entry leg's `MetadataClient` binds to the entry gateway's private IPv4 and reads the entry `TunUp` signal channel, and the exit leg's `MetadataClient` binds to the exit gateway's private IPv4 and reads the exit `TunUp` signal channel, independently of each other

#### Scenario: NYM-VPN-SCE-01566 — Client-kind selection can diverge between legs
- **WHEN** the same `gateway_metadata_update_version` is supplied to `create`, but only one of the two gateways reports a semver version and `can_query_metadata_v4` probe result meeting it
- **THEN** that gateway's leg is constructed with the `Latest` metadata client while the other leg falls back to the `Deprecated` authenticator client, because each `construct_bandwidth_client` call checks only its own gateway's version and probe data

### Requirement: NYM-VPN-REQ-00477 — A bandwidth top-up spends exactly one ecash ticket at the skew-corrected time
The system SHALL, when topping up a gateway leg's bandwidth, request exactly `DEFAULT_TICKETS_TO_SPEND` (one) ecash ticket of that leg's ticket type from the bandwidth controller, keyed by that leg's own gateway id, and SHALL pass the skew-corrected time from the tunnel's `SkewManager` as the ticket's `spend_time` rather than the raw local clock.
- **Implementation**: `BandwidthMonitor.top_up_bandwidth::nym-vpn-core/crates/nym-vpn-lib/src/bandwidth_monitor.rs`

#### Scenario: NYM-VPN-SCE-01567 — Top-up requests a single ticket keyed to the correct leg
- **WHEN** `top_up_bandwidth(entry)` is called for either leg
- **THEN** `get_ecash_ticket` is called with that leg's `TicketType`, that leg's own `gateway_id()`, and a count of `DEFAULT_TICKETS_TO_SPEND`

#### Scenario: NYM-VPN-SCE-01568 — Spend time uses the skew-corrected clock
- **WHEN** `top_up_bandwidth` builds its ecash ticket request
- **THEN** the `spend_time` argument is `self.skew_manager.cached_skew_corrected_time()`, not an uncorrected system timestamp
