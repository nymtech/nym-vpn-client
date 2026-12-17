# nym-dns

## Purpose

The `nym-dns` crate sets and enforces system DNS resolver settings while a Nym VPN tunnel is up. It exposes a single platform-agnostic `DnsMonitor` facade whose `set`, `reset`, and `reset_before_interface_removal` operations are dispatched to a compile-time selected backend: a SystemConfiguration dynamic-store monitor on macOS, `linux/` and `windows/` backends on those platforms, and a no-op stub shared by Android and iOS where the mobile OS owns DNS. The macOS backend backs up every network service's DNS settings, applies the desired servers to all of them, watches the system for changes and re-applies them after a debounce, and restores the backup on reset. The crate is consumed by the `nym-vpn-lib` tunnel state machine (`tunnel_state_machine/dns_handler.rs`) and depends on `nym-routing` for its `BurstGuard` debounce and, on Linux, for a `RouteManagerHandle`.

## Requirements

### Requirement: NYM-VPN-REQ-00052 — DNS configuration names server addresses and a port
The system SHALL represent a desired DNS configuration as a `DnsConfig` holding a list of `IpAddr` server addresses and a single `u16` port that applies to all of them, and SHALL treat two configurations as equal only when both the address list and the port match.
- **Implementation**: `DnsConfig::nym-vpn-core/crates/nym-dns/src/lib.rs`

#### Scenario: NYM-VPN-SCE-00162 — Standard-port configuration
- **WHEN** a `DnsConfig` is built with addresses `[10.64.0.1]` and port `53`
- **THEN** the configuration carries one address and the standard port, and cloning it yields an equal value

#### Scenario: NYM-VPN-SCE-00163 — Non-standard port configuration
- **WHEN** a `DnsConfig` is built with port `5353`
- **THEN** the configuration is not equal to an otherwise identical configuration using port `53`

### Requirement: NYM-VPN-REQ-00053 — The monitor facade dispatches to a platform backend selected at compile time
The system SHALL expose a `DnsMonitor` facade whose constructor wraps the backend chosen by target OS (`macos.rs` on macOS, `linux/mod.rs` on Linux, `windows/mod.rs` on Windows, `android.rs` on Android and iOS), SHALL re-export that backend's `Error` type at the crate root, SHALL require a `RouteManagerHandle` argument to `new` only on Linux, and SHALL log an info-level message naming the interface and configuration before delegating `set`, and an info-level "Resetting DNS" message before delegating either reset operation.
- **Implementation**: `DnsMonitor::nym-vpn-core/crates/nym-dns/src/lib.rs`
- **Implementation**: `DnsMonitor.set::nym-vpn-core/crates/nym-dns/src/lib.rs`
- **Implementation**: `DnsMonitor.reset::nym-vpn-core/crates/nym-dns/src/lib.rs`

#### Scenario: NYM-VPN-SCE-00164 — Facade construction propagates backend failure
- **WHEN** the platform backend's constructor returns an error
- **THEN** `DnsMonitor::new` returns that same `Error` and no facade is produced

#### Scenario: NYM-VPN-SCE-00165 — Setting DNS through the facade
- **WHEN** `set("utun3", config)` is called on the facade
- **THEN** an info log records the interface name and the debug form of the config, and the backend's `set` is invoked with the same arguments and its result returned unchanged

#### Scenario: NYM-VPN-SCE-00166 — Windows-only cache flush export
- **WHEN** the crate is compiled for Windows
- **THEN** `flush_resolver_cache` is re-exported at the crate root; on other targets it is not present

### Requirement: NYM-VPN-REQ-00054 — Resetting before interface removal defaults to a full reset
The system SHALL provide `reset_before_interface_removal` on the facade and SHALL, for any backend that does not override it, perform exactly the same behaviour as `reset`, so that callers may invoke it immediately before destroying the tunnel interface.
- **Implementation**: `DnsMonitor.reset_before_interface_removal::nym-vpn-core/crates/nym-dns/src/lib.rs`
- **Implementation**: `DnsMonitorT.reset_before_interface_removal::nym-vpn-core/crates/nym-dns/src/lib.rs`

#### Scenario: NYM-VPN-SCE-00167 — Backend without an override
- **WHEN** `reset_before_interface_removal` is called on a macOS or Android/iOS monitor
- **THEN** the backend's `reset` runs and its result is returned

#### Scenario: NYM-VPN-SCE-00168 — Backend with an override
- **WHEN** `reset_before_interface_removal` is called on a Windows monitor
- **THEN** the Windows backend's own `reset_before_interface_removal` runs, dispatching to the selected DNS module, instead of the trait-default `reset`

### Requirement: NYM-VPN-REQ-00055 — Android and iOS use a no-op backend
On Android and iOS the system SHALL construct a `DnsMonitor` that holds no state, SHALL accept any `set` call and return success without changing any system setting, SHALL return success from `reset`, and SHALL expose a unit `Error` struct whose display text is `unknown Android DNS error`.
- **Implementation**: `DnsMonitor::nym-vpn-core/crates/nym-dns/src/android.rs`
- **Implementation**: `Error::nym-vpn-core/crates/nym-dns/src/android.rs`

#### Scenario: NYM-VPN-SCE-00169 — Setting DNS on a mobile platform
- **WHEN** `set` is called with any interface name and any `DnsConfig` on Android or iOS
- **THEN** the call returns `Ok(())` and the OS-managed DNS configuration is untouched

#### Scenario: NYM-VPN-SCE-00170 — Resetting DNS on a mobile platform
- **WHEN** `reset` is called on Android or iOS without any prior `set`
- **THEN** the call returns `Ok(())`

### Requirement: NYM-VPN-REQ-00056 — The macOS monitor starts a background dynamic-store watcher on construction
On macOS the system SHALL, during `DnsMonitor::new`, spawn a dedicated thread that creates an `SCDynamicStore` named `nym-dns-monitor` registered for notifications on the patterns `State:/Network/Service/.*/DNS` and `Setup:/Network/Service/.*/DNS` and then runs the CoreFoundation run loop, SHALL block `new` until that thread reports whether store creation succeeded, SHALL create a second `SCDynamicStore` named `nym-dns` for the monitor's own reads and writes, and SHALL fail with `Error::DynamicStoreInitError` if either store cannot be built or notification registration fails.
- **Implementation**: `DnsMonitor::nym-vpn-core/crates/nym-dns/src/macos.rs`
- **Implementation**: `Error::nym-vpn-core/crates/nym-dns/src/macos.rs`

#### Scenario: NYM-VPN-SCE-00171 — Successful construction
- **WHEN** both dynamic stores are created and notification keys are registered
- **THEN** `new` returns a monitor with empty state (no desired settings, empty backup) and the watcher thread is running the run loop

#### Scenario: NYM-VPN-SCE-00172 — Watcher store cannot be created
- **WHEN** building the `nym-dns-monitor` store or calling `set_notification_keys` fails on the background thread
- **THEN** the thread reports the failure and `new` returns `Error::DynamicStoreInitError`

#### Scenario: NYM-VPN-SCE-00173 — Run loop exits unexpectedly
- **WHEN** the CoreFoundation run loop on the watcher thread returns
- **THEN** an error-level log states the main loop exited; the monitor is not otherwise notified

### Requirement: NYM-VPN-REQ-00057 — The macOS monitor applies the desired servers to every network service and backs up prior settings
On macOS the system SHALL, on the first `set`, record the desired settings, read the DNS dictionaries for every `State:` and `Setup:` service path, store each service's current settings (or `None` when absent) as the backup, and write the desired settings to every service whose addresses differ; on a subsequent `set` with a different address set it SHALL write the new settings to every backed-up service path and replace the desired settings; on a subsequent `set` with the same address set it SHALL make no changes. The system SHALL build each settings dictionary with `kSCPropNetDNSServerAddresses` as string addresses and SHALL include `kSCPropNetDNSServerPort` only when the port is not `53`.
- **Implementation**: `DnsMonitor::nym-vpn-core/crates/nym-dns/src/macos.rs`
- **Implementation**: `DnsSettings.from_server_addresses::nym-vpn-core/crates/nym-dns/src/macos.rs`
- **Implementation**: `DnsSettings.server_addresses::nym-vpn-core/crates/nym-dns/src/macos.rs`

#### Scenario: NYM-VPN-SCE-00174 — First set with standard port
- **WHEN** `set("utun3", DnsConfig { addresses: [10.64.0.1], port: 53 })` is called with no prior desired settings
- **THEN** every discovered service path is backed up, each service not already pointing at `10.64.0.1:53` is written with a dictionary containing only the server-addresses key, and the call returns `Ok(())`

#### Scenario: NYM-VPN-SCE-00175 — Set with a non-standard port
- **WHEN** `set` is called with port `5353`
- **THEN** the stored dictionary also carries the server-port key with value `5353`, and `server_addresses()` reports each address as a `SocketAddr` on port `5353`

#### Scenario: NYM-VPN-SCE-00176 — Repeated set with unchanged addresses
- **WHEN** `set` is called again with a configuration whose address set equals the currently desired one
- **THEN** no dynamic-store writes occur and the call returns `Ok(())`

#### Scenario: NYM-VPN-SCE-00177 — Repeated set with changed addresses fails to write
- **WHEN** `set` is called with a different address set and `SCDynamicStore::set` returns false for one backed-up service
- **THEN** the call returns `Error::SettingDnsFailed` and the desired settings are not replaced

#### Scenario: NYM-VPN-SCE-00178 — First set with a failing store write
- **WHEN** the first `set` runs and `SCDynamicStore::set` returns false for one or more services
- **THEN** each failure is logged at error level as "Failed changing DNS for <path>", the desired settings remain recorded, and the call still returns `Ok(())`

#### Scenario: NYM-VPN-SCE-00179 — Set with an empty address list
- **WHEN** `set` is called with `DnsConfig { addresses: [], port: 53 }`
- **THEN** the settings dictionary written to each service contains neither `kSCPropNetDNSServerAddresses` nor `kSCPropNetDNSServerPort`, and `server_addresses()` on it is the empty set

### Requirement: NYM-VPN-REQ-00058 — The macOS monitor re-applies desired settings after system DNS changes
On macOS the system SHALL, whenever the watched dynamic-store keys change, trigger a `BurstGuard` debounce with a 500 millisecond buffer and a 5 second longest buffer, and on firing SHALL re-read all service DNS settings, SHALL merge them into the backup so that a service already carrying the desired address set keeps its previously backed-up value while any other observed value replaces the backup entry, and SHALL write the desired settings to every service whose addresses differ, logging (not returning) any write failure.
- **Implementation**: `DnsMonitor::nym-vpn-core/crates/nym-dns/src/macos.rs`

#### Scenario: NYM-VPN-SCE-00180 — OS changes a service to the desired addresses
- **WHEN** a change notification shows service `b` now using the desired address set
- **THEN** the backup entry for `b` is left at its previous value and no write is made for `b`

#### Scenario: NYM-VPN-SCE-00181 — OS changes a service to foreign addresses
- **WHEN** a change notification shows service `c` switched to `4.3.2.1:53` while the desired set is `10.64.0.1:53`
- **THEN** the backup entry for `c` is updated to `4.3.2.1:53` and the desired settings are written back to `c`

#### Scenario: NYM-VPN-SCE-00182 — Notification arrives with no desired settings
- **WHEN** the debounce fires while no `set` is active
- **THEN** the backup is left unchanged and nothing is written

#### Scenario: NYM-VPN-SCE-00183 — A backed-up service disappears
- **WHEN** the debounce fires and a service path present in the backup is no longer returned by the dynamic-store key enumeration
- **THEN** its entry is removed from the backup, "DNS removed for <path>" is logged at debug level, and no write is attempted for it

### Requirement: NYM-VPN-REQ-00059 — The macOS monitor restores backed-up settings on reset and reports the first failure
On macOS the system SHALL, on `reset`, log that it is restoring from backup, refresh the backup from current system state, clear the desired settings, and for each backed-up service path either write the saved dictionary back or, when the saved value is `None`, remove the key from the dynamic store (treating an already-missing key as success). It SHALL continue through all services after a failure, retain each failed entry in the backup, and return the first error encountered, or `Ok(())` when all restorations succeed.
- **Implementation**: `DnsMonitor::nym-vpn-core/crates/nym-dns/src/macos.rs`

#### Scenario: NYM-VPN-SCE-00184 — All services restore cleanly
- **WHEN** `reset` runs and every backed-up write or removal succeeds
- **THEN** the backup is emptied, the desired settings are `None`, and the call returns `Ok(())`

#### Scenario: NYM-VPN-SCE-00185 — A service had no DNS before set
- **WHEN** a backed-up service path maps to `None`
- **THEN** the store key is removed, a missing key is logged at debug level, and this service counts as restored

#### Scenario: NYM-VPN-SCE-00186 — One restoration fails
- **WHEN** writing the saved settings for one service returns `SettingDnsFailed` while others succeed
- **THEN** the failing service remains in the backup, remaining services are still restored, and the call returns `SettingDnsFailed`

#### Scenario: NYM-VPN-SCE-00187 — Reset with no active desired settings
- **WHEN** `reset` is called while no `set` is active (never set, or a prior reset already cleared it)
- **THEN** the backup is not refreshed from system state, only entries still held in the backup (retained from a previously failed reset) are restored, and the call returns `Ok(())` when there are none

### Requirement: NYM-VPN-REQ-00060 — The macOS monitor reads service DNS state by pairing State and Setup paths and resolving interface names
On macOS the system SHALL enumerate all `State:/Network/Service/.*/DNS` keys, SHALL insert both each State path and its corresponding `Setup:` path into the observed state map, SHALL then add any remaining `Setup:` DNS keys, and SHALL load a service's settings by reading its DNS dictionary and resolving its interface name from the `Setup:/.../Interface` dictionary's `kSCPropNetInterfaceDeviceName`; a service whose dictionary or interface name cannot be loaded SHALL be recorded as `None`.
- **Implementation**: `InterfaceSettings.load_from_dns_key::nym-vpn-core/crates/nym-dns/src/macos.rs`
- **Implementation**: `InterfaceSettings.interface_name::nym-vpn-core/crates/nym-dns/src/macos.rs`
- **Implementation**: `Error::nym-vpn-core/crates/nym-dns/src/macos.rs`
- **Implementation**: `read_all_dns::nym-vpn-core/crates/nym-dns/src/macos.rs`
- **Implementation**: `DnsSettings.load::nym-vpn-core/crates/nym-dns/src/macos.rs`

#### Scenario: NYM-VPN-SCE-00188 — State path maps to Setup interface path
- **WHEN** interface settings are loaded for `State:/Network/Service/ABC/DNS`
- **THEN** the lookup reads `Setup:/Network/Service/ABC/Interface`

#### Scenario: NYM-VPN-SCE-00189 — Interface dictionary missing
- **WHEN** the `.../Interface` dictionary does not exist for a service
- **THEN** loading fails with `Error::LoadInterfaceConfigError` carrying the Setup-prefixed DNS path (e.g. `Setup:/Network/Service/ABC/DNS`, not the `/Interface` path), and the service is recorded as `None` in the observed state

#### Scenario: NYM-VPN-SCE-00190 — Interface dictionary lacks a device name
- **WHEN** the interface dictionary exists but has no `kSCPropNetInterfaceDeviceName` string
- **THEN** loading fails with `Error::GetInterfaceNameError`

#### Scenario: NYM-VPN-SCE-00191 — DNS dictionary missing
- **WHEN** a DNS key has no dictionary value in the store
- **THEN** loading fails with `Error::LoadDnsConfigError` naming the DNS path

### Requirement: NYM-VPN-REQ-00061 — The Linux backend selects a DNS manager per set and tears it down on reset
On Linux the system SHALL construct a `DnsMonitor` holding the supplied `RouteManagerHandle` and no active manager; on every `set` it SHALL first run `reset`, then build a fresh `DnsMonitorHolder` chosen by the `NYM_DNS_MODULE` environment variable (`static-file`, `resolvconf`, `systemd`, `network-manager`) or, for any other or absent value, by trying systemd-resolved, NetworkManager, resolvconf and static `/etc/resolv.conf` in that order and failing with `Error::NoDnsMonitor` when none initialises; it SHALL apply the addresses through the chosen manager and retain it only when the address list is non-empty; and on `reset` it SHALL call the retained manager's `reset` and drop it. The Linux `Error` SHALL wrap each manager's error type via `From`.
- **Implementation**: `DnsMonitor::nym-vpn-core/crates/nym-dns/src/linux/mod.rs`
- **Implementation**: `DnsMonitorHolder.new::nym-vpn-core/crates/nym-dns/src/linux/mod.rs`
- **Implementation**: `DnsMonitorHolder.with_detected_dns_manager::nym-vpn-core/crates/nym-dns/src/linux/mod.rs`
- **Implementation**: `Error::nym-vpn-core/crates/nym-dns/src/linux/mod.rs`

#### Scenario: NYM-VPN-SCE-00192 — Module forced by environment variable
- **WHEN** `NYM_DNS_MODULE=systemd` is set and `set` is called
- **THEN** only `SystemdResolved::new` is attempted, its error is returned without trying other managers, and on success "Managing DNS via systemd-resolved" is logged at debug level

#### Scenario: NYM-VPN-SCE-00193 — Automatic detection falls through the manager list
- **WHEN** `NYM_DNS_MODULE` is unset and systemd-resolved is unavailable
- **THEN** NetworkManager, then resolvconf, then static `/etc/resolv.conf` are tried in order (a non-`NoSystemdResolved` systemd error is logged at debug level as the reason NetworkManager is used), and `Error::NoDnsMonitor` is returned if all four fail

#### Scenario: NYM-VPN-SCE-00194 — Set with an empty address list
- **WHEN** `set` is called with no addresses
- **THEN** any previously retained manager is reset and dropped, a new manager is constructed but not applied, no manager is retained, and the call returns `Ok(())`

#### Scenario: NYM-VPN-SCE-00195 — Reset with no retained manager
- **WHEN** `reset` is called while no manager is retained
- **THEN** nothing is executed and the call returns `Ok(())`

### Requirement: NYM-VPN-REQ-00062 — The Windows backend selects a DNS module and exposes a resolver-cache flush
On Windows the system SHALL, in `DnsMonitor::new`, choose the module named by `NYM_DNS_MODULE` (`iphlpapi`, `tcpip`, `netsh`) or otherwise the `auto` module, which SHALL start with iphlpapi when `iphlpapi::DnsMonitor::is_supported()` is true and with netsh otherwise, and SHALL, when a `set`, `reset` or `reset_before_interface_removal` fails with `RPC_S_SERVER_UNAVAILABLE` from `SetInterfaceDnsSettings` or with netsh exit code 1, log a warning, replace the current module with a tcpip monitor whose flushing is disabled, and re-issue the call through it. The Windows `DnsMonitor` SHALL override `reset_before_interface_removal` to dispatch to the selected module, and the iphlpapi and netsh modules SHALL implement it as a no-op that only forgets the current interface. The crate SHALL export `flush_resolver_cache`, which SHALL call `DnsFlushResolverCache` on a spawned thread and return `Error::TooManyFlushAttempts` when five flushes are already in flight, `Error::Timeout` when no result arrives within 5 seconds, and `Error::FlushCache` when the API returns false.
- **Implementation**: `DnsMonitor::nym-vpn-core/crates/nym-dns/src/windows/mod.rs`
- **Implementation**: `Error::nym-vpn-core/crates/nym-dns/src/windows/mod.rs`
- **Implementation**: `DnsMonitor.fallback_due_to_dnscache::nym-vpn-core/crates/nym-dns/src/windows/auto.rs`
- **Implementation**: `flush_resolver_cache::nym-vpn-core/crates/nym-dns/src/windows/dnsapi.rs`

#### Scenario: NYM-VPN-SCE-00196 — Default module selection
- **WHEN** `NYM_DNS_MODULE` is unset and `DnsMonitor::new` runs
- **THEN** the `auto` module is built, starting with iphlpapi if supported and netsh otherwise, and "DNS monitor: auto (iphlpapi > netsh > tcpip)" is logged at debug level

#### Scenario: NYM-VPN-SCE-00197 — dnscache unavailable triggers tcpip fallback
- **WHEN** `set` through iphlpapi fails with a `SetInterfaceDnsSettings` error whose code equals `RPC_S_SERVER_UNAVAILABLE`
- **THEN** "dnscache is not running? Falling back on tcpip method" is logged at warn level, a tcpip monitor with flushing disabled becomes the current module, and `set` is repeated through it with the same interface and config

#### Scenario: NYM-VPN-SCE-00198 — Reset before interface removal on iphlpapi or netsh
- **WHEN** `reset_before_interface_removal` is called while the iphlpapi or netsh module is current
- **THEN** the module clears its remembered interface identifier, performs no system call, and returns `Ok(())`

#### Scenario: NYM-VPN-SCE-00199 — Too many concurrent flushes
- **WHEN** `flush_resolver_cache` is called while five flushes are already in flight
- **THEN** no thread is spawned and `Error::TooManyFlushAttempts` is returned

#### Scenario: NYM-VPN-SCE-00200 — Flush does not complete in time
- **WHEN** `DnsFlushResolverCache` has not returned within 5 seconds
- **THEN** `flush_resolver_cache` returns `Error::Timeout` while the spawned thread continues to completion

### Requirement: NYM-VPN-REQ-00449 — The local secure-DNS forwarder binds its listen socket to a randomized loopback alias
On macOS, Linux and Windows the system SHALL, when starting the local plain-DNS forwarder that relays queries to the configured (default or custom) DNS servers, attempt up to three times to assign a randomized `127.x.y.z` loopback alias (added to the loopback interface on macOS/Linux, or to the loopback interface by LUID on Windows) and bind a UDP socket with `SO_REUSEADDR` set to that address on the resolver's listen port, so the bind succeeds even when another process already listens on the wildcard address; when alias assignment is disabled, unsupported (iOS), or all three attempts fail, it SHALL fall back to binding plain `127.0.0.1` without an alias, and SHALL return `Error::UdpBind` if that also fails, unassigning any alias whose socket bind did not succeed.
- **Implementation**: `new_random_socket::nym-vpn-core/crates/nym-vpn-lib/src/resolver/udp.rs`
- **Implementation**: `RandomLoopbackAlias.assign::nym-vpn-core/crates/nym-vpn-lib/src/resolver/unix.rs`
- **Implementation**: `RandomLoopbackAlias.assign::nym-vpn-core/crates/nym-vpn-lib/src/resolver/windows.rs`

#### Scenario: NYM-VPN-SCE-01502 — Randomized loopback alias is bound
- **WHEN** the forwarder starts with random-loopback binding enabled and the platform can add a loopback alias
- **THEN** a randomized `127.x.y.z` address is aliased onto the loopback interface and a UDP socket is bound to it with `SO_REUSEADDR` enabled

#### Scenario: NYM-VPN-SCE-01503 — All alias attempts fail
- **WHEN** random-loopback binding is disabled, unsupported on the platform, or three alias/bind attempts in a row fail
- **THEN** the forwarder binds plain `127.0.0.1` with no alias, and returns `Error::UdpBind` only if that bind also fails

### Requirement: NYM-VPN-REQ-00450 — The local secure-DNS forwarder rejects queries from non-loopback sources to prevent DNS leaks
The system SHALL, on every request received by the local forwarder's DNS server, refuse the query with `ResponseCode::Refused` and never invoke the configured resolver whenever the request's source address is not a loopback address, so that a query cannot escape the tunnel's local resolver to reach the forwarder from outside the host.
- **Implementation**: `ResolverImpl.handle_request::nym-vpn-core/crates/nym-vpn-lib/src/resolver/mod.rs`

#### Scenario: NYM-VPN-SCE-01504 — Stray non-loopback request is dropped
- **WHEN** the DNS server receives a request whose source IP is not loopback
- **THEN** the request is refused and no lookup is performed against the forwarding or blocking resolver

### Requirement: NYM-VPN-REQ-00451 — The local secure-DNS forwarder excludes any configured server matching its own bound address
The system SHALL, when transitioning into forwarding mode with a list of default or custom DNS servers, remove any entry whose IP address equals the address the forwarder itself is bound to, before building the upstream resolver, so that a custom DNS override (or default list) that happens to name the forwarder's own loopback address cannot create a resolution loop.
- **Implementation**: `LocalResolver.update_config::nym-vpn-core/crates/nym-vpn-lib/src/resolver/mod.rs`

#### Scenario: NYM-VPN-SCE-01505 — A configured server matches the forwarder's own address
- **WHEN** `update_config` receives a `Forwarding` config whose server list includes the IP the forwarder is bound to
- **THEN** that entry is dropped from the list before the upstream resolver is constructed, and the remaining servers are used normally

### Requirement: NYM-VPN-REQ-00452 — Applying a new resolver configuration flushes the platform's system DNS cache
The system SHALL, after successfully applying a new local-forwarder configuration (switching between blocking and forwarding, or changing which default or custom DNS servers are forwarded to), flush the host's system DNS cache on a best-effort basis: sending `SIGHUP` to `mDNSResponder` on macOS, running `resolvectl flush-caches` and `systemd-resolve --flush-caches` on Linux, and calling the `nym-dns` crate's `flush_resolver_cache` on Windows; a flush failure SHALL be logged and SHALL NOT cause the configuration update itself to fail.
- **Implementation**: `LocalResolver.run::nym-vpn-core/crates/nym-vpn-lib/src/resolver/mod.rs`
- **Implementation**: `flush_system_cache::nym-vpn-core/crates/nym-vpn-lib/src/resolver/unix.rs`
- **Implementation**: `flush_system_cache::nym-vpn-core/crates/nym-vpn-lib/src/resolver/windows.rs`

#### Scenario: NYM-VPN-SCE-01506 — Cache is flushed after switching to custom DNS servers
- **WHEN** a `SetConfig` message successfully switches the forwarder to a new set of custom DNS servers
- **THEN** the platform's DNS cache flush is invoked immediately afterward

#### Scenario: NYM-VPN-SCE-01507 — Cache flush failure does not fail the update
- **WHEN** the platform-specific cache flush call returns an error (e.g. `mDNSResponder` cannot be signalled, or Windows `flush_resolver_cache` reports `Error::Timeout`)
- **THEN** the failure is logged at warn/error level and the resolver config change is still reported as successful
