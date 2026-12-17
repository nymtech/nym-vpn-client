# ad-blocker

## Purpose

The ad-blocker performs DNS-based ad and tracker blocking: two embedded hosts/filter lists (an EasyList-format ad-server list and a hosts-format "light" list) ship compiled into the binary and are lazily written to the ad-blocker's cache directory, then refreshed periodically over HTTP using conditional (ETag) requests so unchanged lists are not re-downloaded. The lists are compiled into an in-process matching engine — the Brave `adblock` crate's network-filter engine on desktop and Android, or a SQLite domain table on iOS — that a shared `DnsFilterT` trait exposes to whichever DNS path handles lookups on that platform, deciding per-domain whether a query should pass through or be answered as blocked.

The tunnel state machine owns enabling and toggling the ad-blocker (`enable_ad_blocking` at start-up, live toggling on desktop/iOS, reconnect-gated toggling on Android) and is documented separately; this spec covers the ad-blocker's own mechanism — list sourcing and refresh, engine selection and domain matching, and how a blocking decision is turned into a DNS answer once it reaches either the desktop/iOS local filtering resolver or the Android `DnsFilterProxy`. Omitted here (see `core-tunnel-state-machine`): the `enable_ad_blocking`/`enable_ad_blocking_changed` wiring into `TunnelSettings`/`TunnelSettingsDiff`, the decision to reconnect vs. toggle in place, and the Android blocking-placeholder/NXDOMAIN summary already captured there.

## Requirements

### Requirement: NYM-VPN-REQ-00376 — Ad-blocker lifecycle transitions between Disabled, Initializing, Enabled and Updating
The system SHALL model the ad-blocker as an `ObservableState` of `Disabled`, `Initializing`, `Enabled` or `Updating`, SHALL move from `Disabled` to `Initializing` only on `enable()` and spawn a background task that writes the built-in list files if missing, loads them into the matching engine, and on success registers each list with the periodic file updater before transitioning to `Enabled`; on failure to load the freshly-initialized files it SHALL force-rewrite the built-in files once and retry loading, and SHALL remain `Disabled` if that retry also fails. `disable()` SHALL unload the engine's filters, cancel the active background task and wait for it to finish, and SHALL be a no-op when already `Disabled`. `stop()` SHALL cancel the shutdown token and then disable.
- **Implementation**: `AdBlocker::enable::nym-vpn-core/crates/nym-vpn-lib/src/adblocker/adblock.rs`
- **Implementation**: `AdBlocker::disable::nym-vpn-core/crates/nym-vpn-lib/src/adblocker/adblock.rs`
- **Implementation**: `AdBlocker::stop::nym-vpn-core/crates/nym-vpn-lib/src/adblocker/adblock.rs`
- **Implementation**: `handle_init::nym-vpn-core/crates/nym-vpn-lib/src/adblocker/adblock.rs`
- **Implementation**: `State::nym-vpn-core/crates/nym-vpn-lib/src/adblocker/state.rs`
- **Implementation**: `ObservableState::nym-vpn-core/crates/nym-vpn-lib/src/adblocker/state.rs`

#### Scenario: NYM-VPN-SCE-01284 — Enabling from Disabled initializes and loads filters
- **WHEN** `enable()` is called while the ad-blocker is `Disabled`
- **THEN** the state becomes `Initializing`, the built-in list files are written to the cache directory if absent, the matching engine loads them, each list source is registered with the file updater, and the state becomes `Enabled`

#### Scenario: NYM-VPN-SCE-01285 — Filter load fails twice during initialization
- **WHEN** the first attempt to load filters after initialization fails
- **THEN** the ad-blocker force-rewrites the built-in list files and retries the load once; if that retry also fails, the state becomes `Disabled` and no update sources are registered

#### Scenario: NYM-VPN-SCE-01286 — Disabling an enabled ad-blocker
- **WHEN** `disable()` is called while the state is `Enabled` or `Updating`
- **THEN** the engine's filters are unloaded, the background task's cancellation token is cancelled, the task is awaited to completion, and the state becomes `Disabled`

#### Scenario: NYM-VPN-SCE-01287 — Re-enabling while already enabled is a no-op
- **WHEN** `enable()` is called while the state is already `Initializing`, `Enabled` or `Updating`
- **THEN** no new background task is spawned and the state is unchanged

### Requirement: NYM-VPN-REQ-00377 — Built-in filter lists are embedded and materialized to disk on first use
The system SHALL embed two list sources at compile time — `easylist_adservers.txt.gz` parsed as a standard (EasyList) filter list, and `light.txt.gz` parsed as a hosts-format list — each with a companion built-in ETag, SHALL write both the compressed data file and its `.etag` sidecar into the ad-blocker's cache directory the first time initialization runs (or unconditionally when a forced re-initialization is requested), and SHALL leave existing files untouched otherwise.
- **Implementation**: `SOURCES::nym-vpn-core/crates/nym-vpn-lib/src/adblocker/file_manager.rs`
- **Implementation**: `Source::init::nym-vpn-core/crates/nym-vpn-lib/src/adblocker/file_manager.rs`
- **Implementation**: `init_files::nym-vpn-core/crates/nym-vpn-lib/src/adblocker/file_manager.rs`

#### Scenario: NYM-VPN-SCE-01288 — First run writes both built-in lists
- **WHEN** `init_files` runs against an empty cache directory
- **THEN** `easylist_adservers.txt.gz`/`.etag` and `light.txt.gz`/`.etag` are all written from the embedded built-in bytes

#### Scenario: NYM-VPN-SCE-01289 — Existing files are left alone
- **WHEN** `init_files(force: false)` runs and a source's data file already exists
- **THEN** that file and its ETag sidecar are not overwritten

#### Scenario: NYM-VPN-SCE-01290 — Forced re-initialization overwrites both lists
- **WHEN** `init_files(force: true)` runs
- **THEN** both source files and both ETag sidecars are rewritten from the embedded built-in bytes regardless of what is already on disk

### Requirement: NYM-VPN-REQ-00378 — Registered lists refresh periodically via conditional HTTP fetch
The system SHALL, once initial filters are loaded successfully, register each list source with the file updater using a 5-minute initial delay and an 8-hour refresh interval, SHALL treat an `Updated` outcome by reloading the matching engine's filters from disk and continuing to wait for further updates, and SHALL treat a `NotModified` outcome (an unchanged ETag) as a no-op that does not reload the engine. The wait loop SHALL race all registered sources' update channels and SHALL exit only when every channel has closed.
- **Implementation**: `wait_for_update::nym-vpn-core/crates/nym-vpn-lib/src/adblocker/adblock.rs`
- **Implementation**: `handle_filter_reload::nym-vpn-core/crates/nym-vpn-lib/src/adblocker/adblock.rs`
- **Implementation**: `recv_any_update::nym-vpn-core/crates/nym-vpn-lib/src/adblocker/adblock.rs`
- **Implementation**: `reload_filters::nym-vpn-core/crates/nym-vpn-lib/src/adblocker/adblock.rs`

#### Scenario: NYM-VPN-SCE-01291 — A source reports an update
- **WHEN** any registered source's update channel yields `UpdateOutcome::Updated`
- **THEN** the state transitions to `Updating`, the engine reloads filters from the cache directory, and on completion the state returns to `Enabled` and waiting resumes (even if the reload itself failed, the ad-blocker keeps running on the previously loaded rules)

#### Scenario: NYM-VPN-SCE-01292 — Unchanged list is a no-op
- **WHEN** a registered source's update channel yields `UpdateOutcome::NotModified`
- **THEN** the engine is not reloaded and the ad-blocker keeps waiting on all sources

#### Scenario: NYM-VPN-SCE-01293 — All update sources close
- **WHEN** every registered source's update receiver has closed (the file updater shut down or all registrations were dropped)
- **THEN** the wait loop returns without re-arming another wait task

### Requirement: NYM-VPN-REQ-00379 — Domain matching is delegated to a platform-selected ad-block engine
The system SHALL select `BraveAdblockEngine` (backed by the `adblock` crate's `Engine`, matching a synthesized `https://<domain>` request as an "other" network request) as the ad-block engine on every platform except iOS, and `SimpleAdBlockEngine` (a SQLite table of exact blocked-domain strings populated from the same parsed filter lists) on iOS. Both engines SHALL normalize the queried name by trimming whitespace and trailing `/`/`.` characters before matching, SHALL treat an empty resulting domain as never blocked, and SHALL return `DnsFilterDecision::Pass` when no filter set is currently loaded (engine disabled or between load and first successful load) rather than blocking.
- **Implementation**: `BraveAdblockEngine::should_block::nym-vpn-core/crates/nym-vpn-lib/src/adblocker/engines/brave.rs`
- **Implementation**: `SimpleAdBlockEngine::should_block::nym-vpn-core/crates/nym-vpn-lib/src/adblocker/engines/simple.rs`
- **Implementation**: `qname_to_domain_name::nym-vpn-core/crates/nym-vpn-lib/src/adblocker/engines/mod.rs`
- **Implementation**: `get_all_subdomains::nym-vpn-core/crates/nym-vpn-lib/src/adblocker/engines/simple.rs`
- **Implementation**: `AdBlockEngineWrap::nym-vpn-core/crates/nym-vpn-lib/src/adblocker/engines/mod.rs`

#### Scenario: NYM-VPN-SCE-01294 — Brave engine blocks a known ad domain
- **WHEN** `BraveAdblockEngine::should_block` is called for `ad.doubleclick.net` after filters were loaded from the built-in lists
- **THEN** it returns `DnsFilterDecision::Block(DnsFilterStrategy::Localhost)`

#### Scenario: NYM-VPN-SCE-01295 — Simple engine matches by walking subdomain components
- **WHEN** `SimpleAdBlockEngine::should_block` is called for a domain such as `ad.doubleclick.net`
- **THEN** it queries the database for every dot-separated suffix down to (but excluding) the bare top-level domain (`ad.doubleclick.net`, `doubleclick.net`) and blocks if any is a stored blocked domain

#### Scenario: NYM-VPN-SCE-01296 — No engine blocks before filters are loaded
- **WHEN** either engine's `should_block` is called before `load_filters` has ever succeeded
- **THEN** it returns `DnsFilterDecision::Pass`

#### Scenario: NYM-VPN-SCE-01297 — Empty query name is never blocked
- **WHEN** `should_block` is called with a domain that normalizes to the empty string
- **THEN** the engine returns `DnsFilterDecision::Pass` without querying the underlying engine or database

### Requirement: NYM-VPN-REQ-00380 — A blocking decision is expressed as a shared strategy and turned into a DNS answer
The system SHALL expose ad-block decisions through the `DnsFilterT` trait as a `DnsFilterDecision` of `Pass` or `Block(DnsFilterStrategy)`, where `DnsFilterStrategy::Localhost` (used by both real engines) SHALL be answered with an A record of `127.0.0.1`, an AAAA record of `::1`, or a CNAME of `localhost.` matching the query type, each with a 3-second TTL, and `DnsFilterStrategy::EmptyRecord` SHALL be answered with an empty result set. A query type other than A/AAAA/CNAME for a blocked domain SHALL be answered as an empty result.
- **Implementation**: `DnsFilterDecision::nym-vpn-core/crates/nym-vpn-lib/src/dns_filter.rs`
- **Implementation**: `DnsFilterStrategy::nym-vpn-core/crates/nym-vpn-lib/src/dns_filter.rs`
- **Implementation**: `DnsFilterT::nym-vpn-core/crates/nym-vpn-lib/src/dns_filter.rs`
- **Implementation**: `Resolver.resolve_forward::nym-vpn-core/crates/nym-vpn-lib/src/resolver/mod.rs`

#### Scenario: NYM-VPN-SCE-01298 — Localhost strategy answers an A query
- **WHEN** the filtering resolver's `resolve_forward` receives `DnsFilterDecision::Block(DnsFilterStrategy::Localhost)` for an A-type query
- **THEN** it returns a synthesized lookup containing a single A record `127.0.0.1` with a 3-second TTL instead of forwarding the query upstream

#### Scenario: NYM-VPN-SCE-01299 — Localhost strategy on an unsupported query type
- **WHEN** the same decision is returned for a query type other than A, AAAA or CNAME
- **THEN** the result is an empty lookup rather than a synthesized record

### Requirement: NYM-VPN-REQ-00381 — The desktop/iOS filtering resolver consults the ad-blocker before forwarding upstream
The system SHALL give the local filtering resolver a `DnsFilter` that defaults to a `NullDnsFilter` (always `Pass`) at spawn time, SHALL let it be replaced at runtime via `ResolverHandle::set_dns_filter` without restarting the resolver task, and, whenever the resolver is in its `Forwarding` state, SHALL call `should_block` on the query name before deciding whether to forward the lookup to the configured upstream DNS servers or to synthesize a blocked response.
As an exception, while in its `Forwarding` state the resolver SHALL answer A/CNAME queries for the conflict-detection probe domain (`nym_conflict::PROBE_DOMAIN`) directly with `nym_conflict::PROBE_ADDR`, without calling `should_block` and without forwarding upstream, whatever the filter state.
- **Implementation**: `ResolverHandle.set_dns_filter::nym-vpn-core/crates/nym-vpn-lib/src/resolver/mod.rs`
- **Implementation**: `LocalResolver.run::nym-vpn-core/crates/nym-vpn-lib/src/resolver/mod.rs`
- **Implementation**: `Resolver.resolve_forward::nym-vpn-core/crates/nym-vpn-lib/src/resolver/mod.rs`
- **Implementation**: `NullDnsFilter::nym-vpn-core/crates/nym-vpn-lib/src/dns_filter.rs`
- **Implementation**: `Resolver.is_conflict_probe_domain::nym-vpn-core/crates/nym-vpn-lib/src/resolver/mod.rs`
- **Implementation**: `Resolver.spoof_conflict_probe_response::nym-vpn-core/crates/nym-vpn-lib/src/resolver/mod.rs`

#### Scenario: NYM-VPN-SCE-01300 — Resolver starts with no filtering
- **WHEN** `LocalResolver::spawn` completes
- **THEN** the resolver's `DnsFilter` is a `NullDnsFilter` and every query passes until a real filter is attached

#### Scenario: NYM-VPN-SCE-01301 — A new filter takes effect immediately while forwarding
- **WHEN** `ResolverHandle::set_dns_filter` is called while the resolver is in its `Forwarding` state
- **THEN** the live forwarding resolver's filter is swapped in place and the next query is evaluated against the new filter, with no resolver restart

#### Scenario: NYM-VPN-SCE-01302 — A blocked domain is not forwarded upstream
- **WHEN** `resolve_forward` evaluates a query whose name yields `DnsFilterDecision::Block(_)`
- **THEN** the upstream `TokioResolver` lookup is never issued and a synthesized blocked answer is returned instead

#### Scenario: NYM-VPN-SCE-01652 — Conflict-detection probe bypasses the filter
- **WHEN** `resolve_forward` receives an A or CNAME query for `nym_conflict::PROBE_DOMAIN`
- **THEN** `should_block` is not called, no upstream lookup is issued, and the answer is an A record with `nym_conflict::PROBE_ADDR`

### Requirement: NYM-VPN-REQ-00382 — On Android, DNS packets are intercepted and blocked queries are answered with NXDOMAIN at the packet level
The system SHALL, when started, splice a `DnsFilterProxy` between the Android tun device and wireguard-go using a connected `AF_UNIX SOCK_DGRAM` pair (one end handed to wireguard-go as its tun file descriptor), SHALL parse every IPv4 or IPv6 UDP packet destined for port 53 as a DNS message, SHALL call `should_block` for each query name in the message, and SHALL, for any query that yields `DnsFilterDecision::Block(_)`, synthesize an NXDOMAIN response (clearing answers/authorities/additionals and setting `ResponseCode::NXDomain`) and write it back to the tun device instead of forwarding the original packet to wireguard-go; every other packet SHALL be forwarded to wireguard-go unmodified, and every packet arriving from wireguard-go SHALL be written back to the tun device unmodified.
- **Implementation**: `DnsFilterProxy::start::nym-vpn-core/crates/nym-vpn-lib/src/tunnel_state_machine/tunnel/wireguard/dns_filter_proxy.rs`
- **Implementation**: `run_proxy::nym-vpn-core/crates/nym-vpn-lib/src/tunnel_state_machine/tunnel/wireguard/dns_filter_proxy.rs`
- **Implementation**: `blocked_domain::nym-vpn-core/crates/nym-vpn-lib/src/tunnel_state_machine/tunnel/wireguard/dns_filter_proxy.rs`
- **Implementation**: `build_nxdomain_dns::nym-vpn-core/crates/nym-vpn-lib/src/tunnel_state_machine/tunnel/wireguard/dns_filter_proxy.rs`
- **Implementation**: `build_udp_response_v4::nym-vpn-core/crates/nym-vpn-lib/src/tunnel_state_machine/tunnel/wireguard/dns_filter_proxy.rs`
- **Implementation**: `build_udp_response_v6::nym-vpn-core/crates/nym-vpn-lib/src/tunnel_state_machine/tunnel/wireguard/dns_filter_proxy.rs`

#### Scenario: NYM-VPN-SCE-01303 — A blocked domain's UDP/53 query is answered locally
- **WHEN** a UDP packet addressed to port 53 carries a DNS query for a domain that `should_block` reports as blocked
- **THEN** the proxy builds an NXDOMAIN response reusing the original query's ID and question, wraps it in a reversed-direction IP/UDP packet, and writes it to the tun device without ever sending the original packet to wireguard-go

#### Scenario: NYM-VPN-SCE-01304 — Non-DNS or unblocked traffic passes through untouched
- **WHEN** a packet is not a UDP/53 DNS query, or is a DNS query for a domain that is not blocked
- **THEN** the original packet bytes are forwarded unchanged to wireguard-go over the Unix datagram socket

#### Scenario: NYM-VPN-SCE-01305 — Malformed DNS payload is passed through rather than blocked
- **WHEN** the UDP/53 payload fails to parse as a DNS message
- **THEN** `blocked_domain` returns `None` and the packet is forwarded to wireguard-go as ordinary traffic
