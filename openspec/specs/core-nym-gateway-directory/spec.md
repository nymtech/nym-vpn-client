# nym-gateway-directory

## Purpose

The `nym-gateway-directory` crate is the Nym VPN client's source of truth for which gateways exist and how to reach them. It validates directory configuration (nyxd, nym-api and nym-vpn-api URLs plus minimum performance thresholds), resolves those hosts to socket addresses for firewall and resolver overrides, fetches gateway lists from nym-vpn-api with a nym-api fallback, and runs a background `GatewayCache` actor that seeds from an on-disk gzip cache or a builtin mainnet snapshot, refreshes stale lists when connectivity is available, and persists fresh results. It also provides the in-memory `BlacklistedGateways` set with a 20-minute TTL used by the tunnel state machine and gateway selector to exclude failing gateways. Direct consumers are `nym-vpn-lib` (tunnel state machine, cache refresh, SOCKS5 proxy), `nym-vpn-lib-types`, `nym-wg-metadata-client`, `nym-favorites`, `nym-diagnostic` and the UniFFI bindings (`nym-vpn-lib-uniffi`).

## Requirements

### Requirement: NYM-VPN-REQ-00082 — Directory configuration is validated on construction
The system SHALL construct a `Config` from a nyxd URL, a list of nym-api URLs, a list of nym-vpn-api URLs and an optional `GatewayMinPerformance`, and SHALL reject construction with `Error::InvalidConfiguration` when either URL list is empty.
- **Implementation**: `Config::nym-vpn-core/crates/nym-gateway-directory/src/gateway_client.rs`
- **Implementation**: `Config.new::nym-vpn-core/crates/nym-gateway-directory/src/gateway_client.rs`
- **Implementation**: `Config.with_min_gateway_performance::nym-vpn-core/crates/nym-gateway-directory/src/gateway_client.rs`
- **Implementation**: `Config.nym_api_urls::nym-vpn-core/crates/nym-gateway-directory/src/gateway_client.rs`
- **Implementation**: `Config.nym_vpn_api_urls::nym-vpn-core/crates/nym-gateway-directory/src/gateway_client.rs`
- **Implementation**: `Config.min_gateway_performance::nym-vpn-core/crates/nym-gateway-directory/src/gateway_client.rs`

#### Scenario: NYM-VPN-SCE-00270 — Empty nym-api URL list
- **WHEN** a `Config` is created with an empty `nym_api_urls` list
- **THEN** construction fails with `Error::InvalidConfiguration("NYM API URLs cannot be empty")`

#### Scenario: NYM-VPN-SCE-00271 — Empty nym-vpn-api URL list
- **WHEN** a `Config` is created with an empty `nym_vpn_api_urls` list
- **THEN** construction fails with `Error::InvalidConfiguration("NYM VPN API URLs cannot be empty")`

#### Scenario: NYM-VPN-SCE-00272 — Minimum performance is attached after construction
- **WHEN** `with_min_gateway_performance` is called on a valid `Config`
- **THEN** `min_gateway_performance()` returns that threshold and the URLs are unchanged

### Requirement: NYM-VPN-REQ-00083 — Configured hosts are resolved into socket addresses and resolver overrides
The system SHALL produce a `ResolvedConfig` from a `Config` by resolving the nyxd URL to socket addresses and building `ResolverOverrides` for the nym-api and nym-vpn-api URL lists, SHALL expose the union of all resolved socket addresses, and SHALL expose a hostname-to-IP map that includes the nyxd host.
- **Implementation**: `ResolvedConfig::nym-vpn-core/crates/nym-gateway-directory/src/gateway_client.rs`
- **Implementation**: `ResolvedConfig.from_config::nym-vpn-core/crates/nym-gateway-directory/src/gateway_client.rs`
- **Implementation**: `ResolvedConfig.has_resolver_overrides::nym-vpn-core/crates/nym-gateway-directory/src/gateway_client.rs`
- **Implementation**: `ResolvedConfig.addr_map::nym-vpn-core/crates/nym-gateway-directory/src/gateway_client.rs`
- **Implementation**: `ResolvedConfig.all_socket_addrs::nym-vpn-core/crates/nym-gateway-directory/src/gateway_client.rs`
- **Implementation**: `resolve_config::nym-vpn-core/crates/nym-gateway-directory/src/helpers.rs`
- **Implementation**: `split_ips::nym-vpn-core/crates/nym-gateway-directory/src/helpers.rs`

#### Scenario: NYM-VPN-SCE-00273 — Resolving a valid configuration
- **WHEN** `resolve_config` is called with a `Config` whose hosts resolve
- **THEN** the result contains the nyxd URL, its socket addresses, and resolver overrides for both API URL lists

#### Scenario: NYM-VPN-SCE-00274 — Building the address map
- **WHEN** `addr_map()` is called on a `ResolvedConfig`
- **THEN** the map contains the nym-vpn-api and nym-api override entries plus one entry keyed by the nyxd hostname whose value is the nyxd IP addresses

#### Scenario: NYM-VPN-SCE-00275 — No overrides configured
- **WHEN** both resolver override sets are empty
- **THEN** `has_resolver_overrides()` returns `false`

#### Scenario: NYM-VPN-SCE-00276 — Splitting mixed IP addresses
- **WHEN** `split_ips` is given a list containing both IPv4 and IPv6 addresses
- **THEN** it returns the IPv4 addresses and IPv6 addresses as two separate lists preserving their relative order

### Requirement: NYM-VPN-REQ-00084 — Gateway lists are fetched from nym-vpn-api by gateway type
The system SHALL construct a `GatewayClient` from a `Config` and `UserAgent` using fronted HTTP clients for nym-api and nym-vpn-api, SHALL fetch the raw gateway list for a `GatewayType` (`MixnetEntry`, `MixnetExit` or `Wg`) from nym-vpn-api via `lookup_gateways_raw` passing the configured minimum performance, and SHALL convert the raw response into a `GatewayList` tagged with that type, dropping individual gateways that fail to parse (logging an error for each) and dropping gateways whose `mixnet_performance` is missing or rounds to 55% or below; `lookup_all_gateways` SHALL apply only the parse filter and return an untyped list.
- **Implementation**: `GatewayClient.lookup_gateways_raw::nym-vpn-core/crates/nym-gateway-directory/src/gateway_client.rs`
- **Implementation**: `gateways_from_directory_response::nym-vpn-core/crates/nym-gateway-directory/src/entries/gateway/mod.rs`
- **Implementation**: `GatewayClient.from_network::nym-vpn-core/crates/nym-gateway-directory/src/gateway_client.rs`
- **Implementation**: `GatewayClient::nym-vpn-core/crates/nym-gateway-directory/src/gateway_client.rs`
- **Implementation**: `GatewayClient.new::nym-vpn-core/crates/nym-gateway-directory/src/gateway_client.rs`
- **Implementation**: `GatewayClient.get_config::nym-vpn-core/crates/nym-gateway-directory/src/gateway_client.rs`
- **Implementation**: `GatewayClient.lookup_gateways::nym-vpn-core/crates/nym-gateway-directory/src/gateway_client.rs`
- **Implementation**: `GatewayClient.lookup_all_gateways::nym-vpn-core/crates/nym-gateway-directory/src/gateway_client.rs`
- **Implementation**: `GatewayClient.mixnet_min_performance::nym-vpn-core/crates/nym-gateway-directory/src/gateway_client.rs`
- **Implementation**: `GatewayClient.vpn_min_performance::nym-vpn-core/crates/nym-gateway-directory/src/gateway_client.rs`

#### Scenario: NYM-VPN-SCE-00277 — Fetching exit gateways
- **WHEN** `lookup_gateways(GatewayType::MixnetExit)` is called and nym-vpn-api responds
- **THEN** the raw gateways are requested by type with the configured `min_gateway_performance` and converted into a `GatewayList` for the exit type

#### Scenario: NYM-VPN-SCE-00278 — A gateway in the response is malformed
- **WHEN** `lookup_all_gateways` receives a response where one gateway fails `Gateway::try_from`
- **THEN** that gateway is omitted, an error is logged, and the remaining gateways are returned

#### Scenario: NYM-VPN-SCE-00279 — Reading the client configuration
- **WHEN** `get_config()` is called
- **THEN** it returns a clone of the `Config` the client was built from, and `mixnet_min_performance()` / `vpn_min_performance()` return the corresponding thresholds or `None`

#### Scenario: NYM-VPN-SCE-00280 — Low mixnet performance gateway in a typed lookup
- **WHEN** `lookup_gateways(gw_type)` receives a gateway that parses but has `mixnet_performance` of `None` or 55% or lower
- **THEN** the gateway is omitted from the returned `GatewayList`

#### Scenario: NYM-VPN-SCE-00281 — Constructing from network details
- **WHEN** `GatewayClient::from_network(config, network_details, user_agent)` is called
- **THEN** the nym-api client is built from `config.nym_api_urls()` and the nym-vpn-api client from `network_details`, with the config retained for `get_config()`

### Requirement: NYM-VPN-REQ-00085 — Gateway IP addresses are looked up by identity from nym-vpn-api or nym-api
The system SHALL look up a gateway's IP address from nym-vpn-api by requesting all gateways with no minimum performance, matching the base58 identity key and calling `Gateway::lookup_ip` (the first advertised IP), SHALL return `Error::RequestedGatewayIdNotFound` when no gateway matches or the matched gateway fails to parse and `Error::FailedToLookupIp` when the matched gateway has no IP, and SHALL provide a separate nym-api variant that selects one address at random when a described node advertises several.
- **Implementation**: `GatewayClient.lookup_gateway_ip::nym-vpn-core/crates/nym-gateway-directory/src/gateway_client.rs`
- **Implementation**: `GatewayClient.lookup_gateway_ip_from_nym_api::nym-vpn-core/crates/nym-gateway-directory/src/gateway_client.rs`

#### Scenario: NYM-VPN-SCE-00282 — Identity not in the directory
- **WHEN** `lookup_gateway_ip` is called with an identity that no returned gateway carries
- **THEN** the call fails with `Error::RequestedGatewayIdNotFound(identity)`

#### Scenario: NYM-VPN-SCE-00283 — Matched gateway has no resolvable IP
- **WHEN** the gateway with the requested identity is found but `lookup_ip()` yields `None`
- **THEN** the call fails with `Error::FailedToLookupIp(identity)`

#### Scenario: NYM-VPN-SCE-00284 — Described node lists multiple IPs
- **WHEN** `lookup_gateway_ip_from_nym_api` finds the node and it declares more than one IP address
- **THEN** one of those addresses is chosen at random and returned

#### Scenario: NYM-VPN-SCE-00285 — Described node lists no IPs
- **WHEN** `lookup_gateway_ip_from_nym_api` finds the node but its IP list is empty
- **THEN** a warning is logged and the call fails with `Error::RequestedGatewayIdNotFound(identity)`

### Requirement: NYM-VPN-REQ-00086 — nym-api lookups attach mixnet performance and apply the minimum threshold
The system SHALL build gateway and NymNode lists from nym-api by combining described nodes with skimmed node metadata, SHALL copy each skimmed node's performance onto the matching gateway as `mixnet_performance` (warning when no match exists), SHALL retain only gateways whose `mixnet_performance` meets the configured `mixnet_min_performance` when one is set, and SHALL derive exit and WireGuard lists from the entry-role list.
- **Implementation**: `GatewayClient.lookup_all_gateways_from_nym_api::nym-vpn-core/crates/nym-gateway-directory/src/gateway_client.rs`
- **Implementation**: `GatewayClient.lookup_gateways_from_nym_api::nym-vpn-core/crates/nym-gateway-directory/src/gateway_client.rs`
- **Implementation**: `GatewayClient.lookup_all_nymnodes::nym-vpn-core/crates/nym-gateway-directory/src/gateway_client.rs`
- **Implementation**: `GatewayClient.lookup_nymnodes_for_socks5::nym-vpn-core/crates/nym-gateway-directory/src/gateway_client.rs`

#### Scenario: NYM-VPN-SCE-00286 — Minimum mixnet performance is configured
- **WHEN** `lookup_all_gateways_from_nym_api` runs with `mixnet_min_performance` set to a threshold
- **THEN** gateways whose appended `mixnet_performance` (defaulting to zero when absent) is below the threshold are removed from the result

#### Scenario: NYM-VPN-SCE-00287 — Requesting exit gateways from nym-api
- **WHEN** `lookup_gateways_from_nym_api(GatewayType::MixnetExit)` is called
- **THEN** the full entry-role gateway list is fetched and narrowed with `GatewayList::into_exit_gateways`

#### Scenario: NYM-VPN-SCE-00288 — Skimmed metadata is missing for a node
- **WHEN** a described gateway has no matching entry among the skimmed nodes
- **THEN** its `mixnet_performance` is left unset and a warning naming the identity is logged

#### Scenario: NYM-VPN-SCE-00289 — SOCKS5 node lookup joins VPN API probe data with network-requester addresses
- **WHEN** `lookup_nymnodes_for_socks5` is called
- **THEN** gateways are taken from nym-vpn-api with the configured minimum performance, and `nr_address` is filled from the described node's network requester only for identities present in that VPN gateway set

### Requirement: NYM-VPN-REQ-00087 — The gateway cache seeds itself from disk or the builtin snapshot at startup
The system SHALL spawn a `GatewayCache` actor with a `GatewayClient`, a connectivity handle, a shutdown token, a data directory and an `allow_builtin_fallback` flag, and before serving commands SHALL seed each `GatewayType` from the on-disk cache when a usable file exists, otherwise from the bundled `builtin/gateways.json.gz` snapshot only when the flag is true, storing builtin-seeded entries with no last-updated time so they are always treated as stale.
- **Implementation**: `GatewayCache::nym-vpn-core/crates/nym-gateway-directory/src/gateway_cache.rs`
- **Implementation**: `GatewayCache.spawn::nym-vpn-core/crates/nym-gateway-directory/src/gateway_cache.rs`
- **Implementation**: `GatewayCache.seed_from_disk_or_builtin::nym-vpn-core/crates/nym-gateway-directory/src/gateway_cache.rs`
- **Implementation**: `seed_all::nym-vpn-core/crates/nym-gateway-directory/src/gateway_store.rs`
- **Implementation**: `load_disk_cache::nym-vpn-core/crates/nym-gateway-directory/src/gateway_store.rs`
- **Implementation**: `SeededGateways::nym-vpn-core/crates/nym-gateway-directory/src/gateway_store.rs`
- **Implementation**: `BuiltinSnapshot::nym-vpn-core/crates/nym-gateway-directory/src/builtin.rs`
- **Implementation**: `BuiltinSnapshot.raw_gateways::nym-vpn-core/crates/nym-gateway-directory/src/builtin.rs`
- **Implementation**: `load_builtin_snapshot::nym-vpn-core/crates/nym-gateway-directory/src/builtin.rs`

#### Scenario: NYM-VPN-SCE-00290 — On-disk cache is present and non-empty
- **WHEN** `<data_dir>/exit.json.gz` exists, decompresses, parses, and yields at least one usable gateway
- **THEN** the exit list is seeded as `SeededGateways::FromDisk` with `age` equal to the time since the file was last modified, and that age is preserved as the cache entry's last-updated time, or the entry has no last-updated time (and is treated as stale) when the age cannot be subtracted from the current `Instant`

#### Scenario: NYM-VPN-SCE-00291 — No disk cache and builtin fallback allowed
- **WHEN** no cache file exists for a type and `allow_builtin_fallback` is true
- **THEN** the builtin snapshot is decoded at most once, the gateways tagged for that type are seeded as `SeededGateways::FromBuiltin`, the raw list is written to the cache file, and the entry is stored with no last-updated time so it is treated as stale

#### Scenario: NYM-VPN-SCE-00292 — No disk cache and builtin fallback disallowed
- **WHEN** no cache file exists for a type and `allow_builtin_fallback` is false
- **THEN** nothing is seeded for that type, no file is written, and a debug log records that builtin seeding is mainnet-only

#### Scenario: NYM-VPN-SCE-00293 — Disk cache parses to zero usable gateways
- **WHEN** the cache file exists but conversion yields an empty list
- **THEN** it is treated as a cache miss and the builtin fallback path is consulted

#### Scenario: NYM-VPN-SCE-00294 — Builtin snapshot fails to decode
- **WHEN** the bundled snapshot cannot be decompressed or deserialised
- **THEN** seeding for that type yields `Error::BuiltinGatewayList { gw_type, reason }` and the failure is logged at error level without aborting the actor

#### Scenario: NYM-VPN-SCE-00295 — Builtin snapshot has no usable gateways for a type
- **WHEN** the builtin snapshot decodes but conversion for a type yields an empty list
- **THEN** a warning is logged, nothing is seeded for that type and no cache file is written

### Requirement: NYM-VPN-REQ-00088 — Fetched gateway lists are persisted as gzip-compressed JSON per type
The system SHALL store the raw nym-vpn-api gateway list for each type at `entry.json.gz`, `exit.json.gz` or `wg.json.gz` under the data directory, SHALL write by creating parent directories, streaming gzip to a `.tmp` sibling and renaming it into place, SHALL wrap any failure in `Error::GatewayStore { path, reason }`, and SHALL treat a persistence failure after a successful fetch as non-fatal by logging a warning and still updating the in-memory cache.
- **Implementation**: `save::nym-vpn-core/crates/nym-gateway-directory/src/gateway_store.rs`
- **Implementation**: `write_to_path::nym-vpn-core/crates/nym-gateway-directory/src/gateway_store.rs`
- **Implementation**: `read_from_path::nym-vpn-core/crates/nym-gateway-directory/src/gateway_store.rs`
- **Implementation**: `file_name::nym-vpn-core/crates/nym-gateway-directory/src/gateway_store.rs`
- **Implementation**: `GatewayCache.store_and_cache::nym-vpn-core/crates/nym-gateway-directory/src/gateway_cache.rs`
- **Implementation**: `Error::nym-vpn-core/crates/nym-gateway-directory/src/error.rs`

#### Scenario: NYM-VPN-SCE-00296 — Persisting after a successful refresh
- **WHEN** a refresh for `GatewayType::Wg` returns raw gateways
- **THEN** the raw list is serialised, gzip-compressed, written to `wg.json.tmp` and renamed to `wg.json.gz`, and the in-memory entry for `Wg` is replaced with a fresh timestamp

#### Scenario: NYM-VPN-SCE-00297 — Data directory is not writable
- **WHEN** creating the directory, temp file, or rename fails during a save
- **THEN** the save returns `Error::GatewayStore` naming the path and a reason prefixed with the failing step, a warning is logged, and the in-memory cache is still updated

#### Scenario: NYM-VPN-SCE-00298 — Persisted data round-trips
- **WHEN** a list is saved and the actor is restarted with `allow_builtin_fallback` false
- **THEN** the same gateways are seeded from disk and reported as `FromDisk`

### Requirement: NYM-VPN-REQ-00089 — Cached gateway lookups return the freshest available data and refresh when stale
The system SHALL serve `lookup_gateways` from the in-memory cache when the entry is younger than 10 minutes, SHALL otherwise fetch from nym-vpn-api when online and persist the result, SHALL return the existing cached list even when the refresh fails or the client is offline, and SHALL return `Error::Offline` only when nothing is cached and connectivity is absent.
- **Implementation**: `GatewayCacheHandle::nym-vpn-core/crates/nym-gateway-directory/src/gateway_cache.rs`
- **Implementation**: `GatewayCacheHandle.lookup_gateways::nym-vpn-core/crates/nym-gateway-directory/src/gateway_cache.rs`
- **Implementation**: `GatewayCacheHandle.lookup_filtered_gateways::nym-vpn-core/crates/nym-gateway-directory/src/gateway_cache.rs`

#### Scenario: NYM-VPN-SCE-00299 — Cache entry is fresh
- **WHEN** `lookup_gateways(gw_type)` is called and the cached entry was updated less than 10 minutes ago
- **THEN** the cached `GatewayList` is returned without contacting the network

#### Scenario: NYM-VPN-SCE-00300 — Cache entry is stale and the client is online
- **WHEN** the entry is older than 10 minutes and connectivity reports online
- **THEN** the list is refetched, saved to disk, cached with the current time, and returned

#### Scenario: NYM-VPN-SCE-00301 — Refresh fails but a stale entry exists
- **WHEN** the refetch returns an error or the client is offline and a cached list exists
- **THEN** the stale cached list is returned and the call succeeds

#### Scenario: NYM-VPN-SCE-00302 — Nothing cached and offline
- **WHEN** no entry exists for the type and connectivity reports offline
- **THEN** the call fails with `Error::Offline`

#### Scenario: NYM-VPN-SCE-00303 — Actor has shut down
- **WHEN** the command channel or the response channel is closed
- **THEN** the handle returns `Error::Cancelled` and logs which command failed

#### Scenario: NYM-VPN-SCE-00304 — Filtered lookup
- **WHEN** `lookup_filtered_gateways(filters)` is called
- **THEN** the list for `filters.gw_type` is obtained exactly as `lookup_gateways` would and the gateways matching `filters.filters` are returned as a `Vec<Gateway>`

### Requirement: NYM-VPN-REQ-00090 — Gateway IP lookups through the cache prefer cached lists before the network
The system SHALL resolve `lookup_gateway_ip` by parsing the identity as base58, searching every cached gateway list for a node with that identity and returning its IP, and SHALL fall back to the `GatewayClient` network lookup when the identity does not parse or no cached node yields an IP.
- **Implementation**: `GatewayCacheHandle.lookup_gateway_ip::nym-vpn-core/crates/nym-gateway-directory/src/gateway_cache.rs`

#### Scenario: NYM-VPN-SCE-00305 — Identity present in a cached list
- **WHEN** a cached list contains a gateway with the requested identity and `lookup_ip()` returns an address
- **THEN** that address is returned without a network request

#### Scenario: NYM-VPN-SCE-00306 — Identity is not valid base58
- **WHEN** the identity string fails `NodeIdentity::from_base58_string`
- **THEN** a warning is logged and the lookup falls back to `GatewayClient::lookup_gateway_ip`

#### Scenario: NYM-VPN-SCE-00307 — Identity absent from all cached lists
- **WHEN** no cached gateway matches the identity
- **THEN** a fallback warning is logged and the network lookup result is returned

### Requirement: NYM-VPN-REQ-00091 — Cache lifecycle reacts to connectivity, pause, environment and client changes
The system SHALL perform one initial refresh of all stale types when online and not paused, retrying on each subsequent online transition until it succeeds; SHALL hold connectivity-triggered fetches while paused via `set_paused(true)`; SHALL drop all cached gateways and nodes and reset the initial-refresh flag on `clear_cache`; and on `replace_gateway_client` SHALL invalidate the cache only when the new client's `min_gateway_performance` differs from the old one.
- **Implementation**: `GatewayCacheHandle.set_paused::nym-vpn-core/crates/nym-gateway-directory/src/gateway_cache.rs`
- **Implementation**: `GatewayCacheHandle.clear_cache::nym-vpn-core/crates/nym-gateway-directory/src/gateway_cache.rs`
- **Implementation**: `GatewayCacheHandle.replace_gateway_client::nym-vpn-core/crates/nym-gateway-directory/src/gateway_cache.rs`

#### Scenario: NYM-VPN-SCE-00308 — Startup while online
- **WHEN** the actor finishes seeding and connectivity reports online with the cache not paused
- **THEN** every type whose entry is missing or stale is refreshed concurrently and the initial refresh is marked complete if any type succeeded

#### Scenario: NYM-VPN-SCE-00309 — Connectivity returns after a failed initial refresh
- **WHEN** the initial refresh failed and a later connectivity event reports online while not paused
- **THEN** the initial refresh is attempted again

#### Scenario: NYM-VPN-SCE-00310 — Startup with every cache entry already fresh
- **WHEN** the actor comes online and no `GatewayType` entry is missing or older than 10 minutes
- **THEN** no fetch is issued, the initial refresh is not marked complete (a warning is logged), and it will be re-attempted on the next online event

#### Scenario: NYM-VPN-SCE-00311 — Paused during a connectivity event
- **WHEN** `set_paused(true)` has been called and connectivity reports online
- **THEN** no fetch is started and no log is emitted for the event; the only pause-related log is the info line `Gateway caching is Paused` emitted when the `set_paused(true)` command was processed

#### Scenario: NYM-VPN-SCE-00312 — Network environment changes
- **WHEN** `clear_cache()` is called
- **THEN** `cached_gateways` and `cached_nymnodes` are emptied and the next online event triggers a fresh initial refresh

#### Scenario: NYM-VPN-SCE-00313 — Gateway client replaced with a different performance threshold
- **WHEN** `replace_gateway_client` supplies a client whose `min_gateway_performance()` differs from the current one
- **THEN** all cached gateways and nodes are discarded; if the threshold is equal the cache is retained

### Requirement: NYM-VPN-REQ-00092 — NymNode lookups for SOCKS5 are served from a separate cache
The system SHALL cache the full NymNode list from nym-api for 10 minutes, SHALL return the stale cached list when offline rather than failing, SHALL resolve a node by identity from that cache and return `Error::RequestedGatewayIdNotFound` when a successful refresh does not contain it, and SHALL fetch SOCKS5-scored nodes from nym-vpn-api uncached on every call.
- **Implementation**: `GatewayCacheHandle.lookup_all_nymnodes::nym-vpn-core/crates/nym-gateway-directory/src/gateway_cache.rs`
- **Implementation**: `GatewayCacheHandle.lookup_nymnode_by_identity::nym-vpn-core/crates/nym-gateway-directory/src/gateway_cache.rs`
- **Implementation**: `GatewayCacheHandle.lookup_nymnodes_for_socks5::nym-vpn-core/crates/nym-gateway-directory/src/gateway_cache.rs`

#### Scenario: NYM-VPN-SCE-00314 — Node list is offline but cached
- **WHEN** `lookup_all_nymnodes` is called while offline and a node list was cached earlier
- **THEN** the stale list is returned with an info log, instead of `Error::Offline`

#### Scenario: NYM-VPN-SCE-00315 — Node identity not present after refresh
- **WHEN** `lookup_nymnode_by_identity` refreshes successfully but no node has the requested identity
- **THEN** the call fails with `Error::RequestedGatewayIdNotFound(base58 identity)`

#### Scenario: NYM-VPN-SCE-00316 — Node identity present in cache while refresh fails
- **WHEN** the refresh errors but the cached node list contains the identity
- **THEN** the cached `NymNode` is returned and the refresh error is ignored

#### Scenario: NYM-VPN-SCE-00317 — SOCKS5 probe data requested
- **WHEN** `lookup_nymnodes_for_socks5` is called
- **THEN** the actor calls `GatewayClient::lookup_nymnodes_for_socks5` directly, logs the fetch duration, and does not store the result in `cached_nymnodes`

### Requirement: NYM-VPN-REQ-00093 — Blacklisted gateways expire after 20 minutes and share state across clones
The system SHALL keep blacklisted gateways in a shared `Arc<RwLock<HashMap>>` keyed by `NodeIdentity` with a `BlacklistReason` and an expiry 20 minutes after insertion, SHALL report a gateway as blacklisted only while its expiry is in the future, SHALL prune expired entries on every `add` and `remove`, and SHALL return an error only when the lock is poisoned.
- **Implementation**: `BlacklistedGateways::nym-vpn-core/crates/nym-gateway-directory/src/blacklisted_gateways.rs`
- **Implementation**: `BlacklistReason::nym-vpn-core/crates/nym-gateway-directory/src/blacklisted_gateways.rs`
- **Implementation**: `BlacklistedGateways.new::nym-vpn-core/crates/nym-gateway-directory/src/blacklisted_gateways.rs`
- **Implementation**: `BlacklistedGateways.add::nym-vpn-core/crates/nym-gateway-directory/src/blacklisted_gateways.rs`
- **Implementation**: `BlacklistedGateways.remove::nym-vpn-core/crates/nym-gateway-directory/src/blacklisted_gateways.rs`
- **Implementation**: `BlacklistedGateways.clear::nym-vpn-core/crates/nym-gateway-directory/src/blacklisted_gateways.rs`
- **Implementation**: `BlacklistedGateways.exists::nym-vpn-core/crates/nym-gateway-directory/src/blacklisted_gateways.rs`
- **Implementation**: `BlacklistedGateways.reason::nym-vpn-core/crates/nym-gateway-directory/src/blacklisted_gateways.rs`
- **Implementation**: `BlacklistedGateways.is_empty::nym-vpn-core/crates/nym-gateway-directory/src/blacklisted_gateways.rs`

#### Scenario: NYM-VPN-SCE-00318 — Adding a gateway with a reason
- **WHEN** `add(identity, BlacklistReason::RegistrationFailed)` is called
- **THEN** `exists(&identity)` returns `true` and `reason(&identity)` returns `Some(BlacklistReason::RegistrationFailed)`

#### Scenario: NYM-VPN-SCE-00319 — Entry has expired
- **WHEN** an entry's expiry instant has passed
- **THEN** `exists` returns `false` and `reason` returns `None`, and the entry is removed from the map on the next `add` or `remove`

#### Scenario: NYM-VPN-SCE-00320 — Clone observes shared state
- **WHEN** a gateway is added through one `BlacklistedGateways` handle and removed through a clone of it
- **THEN** the original handle no longer reports the gateway as blacklisted

#### Scenario: NYM-VPN-SCE-00321 — Clearing the blacklist
- **WHEN** `clear()` is called after several gateways were added
- **THEN** `is_empty()` returns `true` and no previously added identity exists

#### Scenario: NYM-VPN-SCE-00322 — Expired entry not yet pruned
- **WHEN** the only entry has expired and no `add` or `remove` has run since
- **THEN** `exists` returns `false` but `is_empty()` returns `false` until the next `add` or `remove` prunes it

#### Scenario: NYM-VPN-SCE-00323 — Re-adding a blacklisted gateway
- **WHEN** `add` is called for an identity already present with a different reason
- **THEN** the stored reason is replaced and the expiry is reset to 20 minutes from now

### Requirement: NYM-VPN-REQ-00094 — Directory errors distinguish unmatched search criteria from identity-constrained failures
The system SHALL expose a single `Error` enum covering identity and recipient formatting, validator and VPN API client failures, missing gateway data, selection failures, offline state, cancellation, invalid configuration, builtin snapshot failures and on-disk store failures, and SHALL report `is_unmatched_non_specific_gateway()` as true only for `NoMatchingEntryGatewayForLocation`, `NoMatchingExitGatewayForLocation` and `FailedToSelectGatewayRandomly`.
- **Implementation**: `Error::nym-vpn-core/crates/nym-gateway-directory/src/error.rs`
- **Implementation**: `Error.is_unmatched_non_specific_gateway::nym-vpn-core/crates/nym-gateway-directory/src/error.rs`

#### Scenario: NYM-VPN-SCE-00324 — No gateway for a requested location
- **WHEN** the error is `NoMatchingExitGatewayForLocation { requested_location, available_countries }`
- **THEN** `is_unmatched_non_specific_gateway()` returns `true` and the message lists the available countries

#### Scenario: NYM-VPN-SCE-00325 — Specific gateway identity not found
- **WHEN** the error is `NoMatchingGateway { requested_identity }` or `GatewayFilteredOut { requested_identity }`
- **THEN** `is_unmatched_non_specific_gateway()` returns `false`

#### Scenario: NYM-VPN-SCE-00326 — Random selection fails
- **WHEN** the error is `FailedToSelectGatewayRandomly`
- **THEN** `is_unmatched_non_specific_gateway()` returns `true`

### Requirement: NYM-VPN-REQ-00458 — Parsed gateway records carry performance scores and probe outcomes from the directory response
The system SHALL, when converting a `NymDirectoryGateway` into a `Gateway`, parse `performance_v2` into a `Performance` record holding separate WireGuard (`score`), mixnet (`mixnet_score`) and `load` tiers (`ScoreValue::Offline`/`Low`/`Medium`/`High`) plus `uptime_percentage_last_24_hours`, and SHALL parse `last_probe` into a `Probe`/`ProbeOutcome` holding per-role results (`as_entry`, `as_exit`, `wg`, `socks5`, `lp`), backfilling a missing SOCKS5 score from the gateway's mixnet performance score when the probe carries none.
- **Implementation**: `Gateway.try_from::nym-vpn-core/crates/nym-gateway-directory/src/entries/gateway/mod.rs`
- **Implementation**: `Performance::nym-vpn-core/crates/nym-gateway-directory/src/entries/gateway/mod.rs`
- **Implementation**: `ScoreValue::nym-vpn-core/crates/nym-gateway-directory/src/entries/gateway/mod.rs`
- **Implementation**: `Probe::nym-vpn-core/crates/nym-gateway-directory/src/entries/gateway/mod.rs`
- **Implementation**: `ProbeOutcome::nym-vpn-core/crates/nym-gateway-directory/src/entries/gateway/mod.rs`
- **Implementation**: `Gateway.meets_score::nym-vpn-core/crates/nym-gateway-directory/src/entries/gateway/mod.rs`
- **Implementation**: `Gateway.meets_socks5_score::nym-vpn-core/crates/nym-gateway-directory/src/entries/gateway/mod.rs`

#### Scenario: NYM-VPN-SCE-01522 — SOCKS5 score is missing from the probe
- **WHEN** a parsed gateway's `last_probe.outcome.socks5` has no `score`
- **THEN** the SOCKS5 score is set from the gateway's mixnet performance score instead

#### Scenario: NYM-VPN-SCE-01523 — Score tier depends on the requested gateway type
- **WHEN** `meets_score` is called with `GatewayType::MixnetEntry` or `GatewayType::MixnetExit`
- **THEN** the gateway's `performance.mixnet_score` is compared against the minimum, whereas `GatewayType::Wg` compares `performance.score` (the WireGuard tier) instead

### Requirement: NYM-VPN-REQ-00459 — Gateway records carry node-family and staking metadata from the directory response
The system SHALL attach the `family_data` (`NodeFamily`) and `staking_data` (`NodeStaking`) fields from a `NymDirectoryGateway` response onto the corresponding `Gateway` unchanged, leaving them `None` when the response carries none.
- **Implementation**: `Gateway.try_from::nym-vpn-core/crates/nym-gateway-directory/src/entries/gateway/mod.rs`
- **Implementation**: `Gateway::nym-vpn-core/crates/nym-gateway-directory/src/entries/gateway/mod.rs`

#### Scenario: NYM-VPN-SCE-01524 — Directory response includes family and staking data
- **WHEN** a `NymDirectoryGateway` carries `family_data` and `staking_data`
- **THEN** the resulting `Gateway.family_data` and `Gateway.staking_data` hold those same values

#### Scenario: NYM-VPN-SCE-01525 — Directory response omits family and staking data
- **WHEN** a `NymDirectoryGateway` has no `family_data` or `staking_data`
- **THEN** the resulting `Gateway.family_data` and `Gateway.staking_data` are both `None`

### Requirement: NYM-VPN-REQ-00460 — Location entries carry parsed ASN classification used to identify residential gateways
The system SHALL parse each location's ASN into an `Asn` record (`asn`, `name`, a CIDR `route`, and an `AsnKind` of `Residential` or `Other`), SHALL fail `Location` conversion with `Error::AsnRouteFormattingError` when the route string does not parse as a CIDR, and SHALL report a gateway as residential only when its location's ASN kind is `Residential`.
- **Implementation**: `Asn::nym-vpn-core/crates/nym-gateway-directory/src/entries/gateway/mod.rs`
- **Implementation**: `AsnKind::nym-vpn-core/crates/nym-gateway-directory/src/entries/gateway/mod.rs`
- **Implementation**: `Gateway.is_residential_asn::nym-vpn-core/crates/nym-gateway-directory/src/entries/gateway/mod.rs`

#### Scenario: NYM-VPN-SCE-01526 — ASN is classified residential
- **WHEN** a gateway's location carries an `Asn` with `kind: AsnKind::Residential`
- **THEN** `is_residential_asn()` returns `true`

#### Scenario: NYM-VPN-SCE-01527 — ASN route fails to parse
- **WHEN** an API-supplied ASN's `route` string is not a valid CIDR network
- **THEN** `Location`'s conversion fails with `Error::AsnRouteFormattingError`

### Requirement: NYM-VPN-REQ-00461 — Gateways expose composable filters combined for selection
The system SHALL expose a `GatewayFilter` enum (`MinScore`, `MinSocks5Score`, `Country`, `Region`, `Residential`, `QuicEnabled`, `TlsEnabled`, `SshEnabled`, `Exit`, `Vpn`, `NotBlacklisted`) collected into a `GatewayFilters` set, SHALL test a gateway against all filters in the set via `matches_all_filters`, and SHALL let `GatewayList::filter` return only the gateways in a list that satisfy every filter for that list's gateway type.
The `TlsEnabled` and `SshEnabled` filters SHALL match a gateway only when its usable bridge transports include a `BridgeParameters::TlsPlain` or `BridgeParameters::SshPlain` entry, respectively.
- **Implementation**: `GatewayFilter::nym-vpn-core/crates/nym-gateway-directory/src/entries/gateway/mod.rs`
- **Implementation**: `GatewayFilters::nym-vpn-core/crates/nym-gateway-directory/src/entries/gateway/mod.rs`
- **Implementation**: `Gateway.matches_filter::nym-vpn-core/crates/nym-gateway-directory/src/entries/gateway/mod.rs`
- **Implementation**: `Gateway.matches_all_filters::nym-vpn-core/crates/nym-gateway-directory/src/entries/gateway/mod.rs`
- **Implementation**: `GatewayList.filter::nym-vpn-core/crates/nym-gateway-directory/src/entries/gateway/mod.rs`
- **Implementation**: `Gateway.has_bridge::nym-vpn-core/crates/nym-gateway-directory/src/entries/gateway/mod.rs`

#### Scenario: NYM-VPN-SCE-01528 — A gateway fails one of several filters
- **WHEN** `GatewayList::filter` is called with a `GatewayFilters` set containing `QuicEnabled` and `Country("CH")`
- **THEN** only gateways that are both QUIC-enabled and located in Switzerland are returned

#### Scenario: NYM-VPN-SCE-01529 — QUIC-enabled check inspects bridge transports
- **WHEN** `matches_filter` evaluates `GatewayFilter::QuicEnabled` for a gateway whose `bridge_params` transports include a `BridgeParameters::QuicPlain` entry
- **THEN** the gateway matches the filter

#### Scenario: NYM-VPN-SCE-01664 — TLS-enabled check inspects usable bridge transports
- **WHEN** `matches_filter` evaluates `GatewayFilter::TlsEnabled` for a gateway whose usable bridge transports include a `BridgeParameters::TlsPlain` entry
- **THEN** the gateway matches the filter

#### Scenario: NYM-VPN-SCE-01665 — SSH-enabled check fails without an SSH bridge
- **WHEN** `matches_filter` evaluates `GatewayFilter::SshEnabled` for a gateway whose usable bridge transports contain no `BridgeParameters::SshPlain` entry
- **THEN** the gateway does not match the filter

### Requirement: NYM-VPN-REQ-00462 — GatewayList resolves an EntryPoint or ExitPoint to a specific gateway with score-tiered fallback
The system SHALL resolve an `EntryPoint`/`ExitPoint` (`Gateway` identity, `Address`, `Country`, `Region`, or `Random`) against a `GatewayList` by combining base filters with a location/identity filter and choosing a match (a pinned identity/address resolves directly; `Country`/`Region`/`Random` choose uniformly among matches), and SHALL provide "best" variants that retry the same resolution across descending `ScoreValue` tiers (`High`, then `Medium`, then `Low`) until a match is found, stopping early with the underlying error only when that error is not one of the location-not-found/random-selection-failed cases; a `find_best_socks5_gateway` variant SHALL tier on `MinSocks5Score` instead of `MinScore`, and both "best" variants SHALL skip score tiering entirely for a pinned `Gateway`/`Address` point since only one candidate exists.
- **Implementation**: `GatewayList.find_entry_gateway::nym-vpn-core/crates/nym-gateway-directory/src/entries/gateway/mod.rs`
- **Implementation**: `GatewayList.find_best_entry_point_gateway::nym-vpn-core/crates/nym-gateway-directory/src/entries/gateway/mod.rs`
- **Implementation**: `GatewayList.find_exit_gateway::nym-vpn-core/crates/nym-gateway-directory/src/entries/gateway/mod.rs`
- **Implementation**: `GatewayList.find_best_exit_point_gateway::nym-vpn-core/crates/nym-gateway-directory/src/entries/gateway/mod.rs`
- **Implementation**: `GatewayList.find_best_socks5_gateway::nym-vpn-core/crates/nym-gateway-directory/src/entries/gateway/mod.rs`
- **Implementation**: `EntryPoint::nym-vpn-core/crates/nym-gateway-directory/src/entries/entry_point.rs`
- **Implementation**: `ExitPoint::nym-vpn-core/crates/nym-gateway-directory/src/entries/exit_point.rs`

#### Scenario: NYM-VPN-SCE-01530 — No High-score candidate exists for a country
- **WHEN** `find_best_entry_point_gateway` is called for `EntryPoint::Country` and no gateway in that country meets the `High` score tier
- **THEN** the `Medium` tier is tried next, and so on through `Low`, before failing

#### Scenario: NYM-VPN-SCE-01531 — Exit resolved by explicit address
- **WHEN** `find_exit_gateway` is called with `ExitPoint::Address { address }`
- **THEN** the gateway matching the address's embedded gateway identity is returned with its `ipr_address` overridden to that address, without any score tiering being applied by the "best" variant

#### Scenario: NYM-VPN-SCE-01532 — SOCKS5 best-exit tiers on the SOCKS5 score
- **WHEN** `find_best_socks5_gateway` is called for a non-pinned `ExitPoint`
- **THEN** each score tier filter is `GatewayFilter::MinSocks5Score` rather than `GatewayFilter::MinScore`

### Requirement: NYM-VPN-REQ-00463 — Ordering-criteria gateway selection spreads choices across the closest few candidates
The system SHALL let a caller supply an ordering comparator (e.g. Haversine distance) to `find_best_ordering_criteria_gateway`, which retries the comparator across descending `ScoreValue` tiers and, at each tier, sorts the filtered gateways by the comparator and picks uniformly at random among the best `CLOSEST_GATEWAY_CANDIDATES` (3) of them, so that a single unreachable top-ranked gateway does not concentrate all selections in a region onto it.
- **Implementation**: `GatewayList.find_best_ordering_criteria_gateway::nym-vpn-core/crates/nym-gateway-directory/src/entries/gateway/mod.rs`
- **Implementation**: `GatewayList.filtered_random_among_min_by::nym-vpn-core/crates/nym-gateway-directory/src/entries/gateway/mod.rs`
- **Implementation**: `CLOSEST_GATEWAY_CANDIDATES::nym-vpn-core/crates/nym-gateway-directory/src/entries/gateway/mod.rs`

#### Scenario: NYM-VPN-SCE-01533 — Multiple gateways tie for closest
- **WHEN** four gateways at the same score tier sort as the four closest by the supplied comparator
- **THEN** the selection is made uniformly at random among only the closest three, never the fourth

#### Scenario: NYM-VPN-SCE-01534 — No gateway matches any tier
- **WHEN** no gateway satisfies the ordering comparator's filters at any of the `High`/`Medium`/`Low` tiers
- **THEN** `find_best_ordering_criteria_gateway` fails with `Error::FailedToSelectGatewayWithCriteria`
