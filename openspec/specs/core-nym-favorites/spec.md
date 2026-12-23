# nym-favorites

## Purpose

The `nym-gateway-selectors` crate (formerly `nym-favorites`) persists user gateway preferences for the Nym VPN client. This spec covers two of them: an explicit list of favourite entry and exit gateway selectors, and an automatically maintained list of recently used gateways per tunnel type. Both are stored as JSON files in a caller-supplied directory and mirrored in an in-memory cache so reads never touch disk. It is consumed by the daemon service layer, the desktop Tauri commands, the `nym-vpnc` CLI, and the UniFFI bindings.

## Requirements

### Requirement: NYM-VPN-REQ-00063 — Favorites are loaded from disk or initialised empty
The system SHALL construct a favorites `GatewaySelectorsManager` by reading `favorites.json` from the supplied directory and, when the file is missing or undecodable, SHALL start with empty entry and exit lists and attempt to write that empty state to disk without treating a write failure as fatal.
- **Implementation**: `GatewaySelectorsManager::nym-vpn-core/crates/nym-gateway-selectors/src/lib.rs`
- **Implementation**: `GatewaySelectorsManager.new_favorites::nym-vpn-core/crates/nym-gateway-selectors/src/favorites.rs`

#### Scenario: NYM-VPN-SCE-00201 — Existing favorites file is present
- **WHEN** the manager is created with a directory containing a valid `favorites.json`
- **THEN** the in-memory cache reflects the entry and exit selectors from that file

#### Scenario: NYM-VPN-SCE-00202 — Favorites file is missing or corrupt
- **WHEN** the manager is created and `favorites.json` cannot be read or parsed
- **THEN** the manager starts with empty entry and exit lists, a warning is logged, and an empty file is written if possible

### Requirement: NYM-VPN-REQ-00064 — Favorite selectors are added and removed idempotently
The system SHALL add a selector to the entry or exit favourites list only if an equal selector is not already present, SHALL remove a selector by equality when present (by swapping the last element into its position, so relative order of the remaining favourites is not preserved), and SHALL persist the updated list to disk before updating the in-memory cache.
- **Implementation**: `add::nym-vpn-core/crates/nym-gateway-selectors/src/lib.rs`
- **Implementation**: `remove::nym-vpn-core/crates/nym-gateway-selectors/src/lib.rs`
- **Implementation**: `GatewaySelectorsManager.add_and_flush::nym-vpn-core/crates/nym-gateway-selectors/src/favorites.rs`
- **Implementation**: `GatewaySelectorsManager.remove_and_flush::nym-vpn-core/crates/nym-gateway-selectors/src/favorites.rs`
- **Implementation**: `save_to_file::nym-vpn-core/crates/nym-gateway-selectors/src/io.rs`

#### Scenario: NYM-VPN-SCE-00203 — Adding a selector that already exists
- **WHEN** a favourite entry or exit selector equal to one already in the list is added
- **THEN** the list is unchanged and no duplicate is stored

#### Scenario: NYM-VPN-SCE-00204 — Removing a selector that is not present
- **WHEN** a selector that does not appear in the list is removed
- **THEN** the list is unchanged and the operation succeeds

#### Scenario: NYM-VPN-SCE-00205 — Persisting a mutation fails
- **WHEN** writing the updated favourites to disk fails
- **THEN** the operation returns a `GatewaySelectorsError` and the in-memory cache retains its previous contents

### Requirement: NYM-VPN-REQ-00065 — Favorites are read from the in-memory cache
The system SHALL return the current favourite entry and exit selectors from the in-memory cache without performing any disk I/O.
- **Implementation**: `GatewaySelectorsManager.get_cache::nym-vpn-core/crates/nym-gateway-selectors/src/lib.rs`

#### Scenario: NYM-VPN-SCE-00206 — Reading favorites after a mutation
- **WHEN** favourites are read after a successful add or remove
- **THEN** the returned selectors include the effect of that mutation

### Requirement: NYM-VPN-REQ-00066 — Recent gateways are loaded from disk and bounded
The system SHALL construct a `RecentsManager` by reading `recents.json` from the supplied directory, SHALL truncate each stored queue to at most 20 identities, and SHALL start from an empty structure when the file is missing or undecodable.
- **Implementation**: `RecentsManager::nym-vpn-core/crates/nym-gateway-selectors/src/recents.rs`
- **Implementation**: `RecentsManager.new::nym-vpn-core/crates/nym-gateway-selectors/src/recents.rs`
- **Implementation**: `parse_from_file::nym-vpn-core/crates/nym-gateway-selectors/src/io.rs`

#### Scenario: NYM-VPN-SCE-00207 — Stored recents exceed the current maximum
- **WHEN** `recents.json` contains more than 20 entry or exit identities for a tunnel type
- **THEN** each in-memory queue is truncated to its first 20 identities on load; the on-disk file is left untouched until the next recorded connection rewrites it

#### Scenario: NYM-VPN-SCE-00208 — Recents file is missing
- **WHEN** the manager is created and `recents.json` cannot be read or parsed
- **THEN** the manager starts with empty mixnet and WireGuard recents and writes an empty file if possible

### Requirement: NYM-VPN-REQ-00067 — Recording a recent connection maintains a most-recent-first queue per tunnel type
The system SHALL record a successful connection's entry and exit gateway identities at the front of the queue for the given tunnel type, SHALL move an identity that already appears in the queue to the front instead of duplicating it, SHALL evict the oldest identity when the queue is already at 20 items, and SHALL persist the result to disk without treating a write failure as fatal.
- **Implementation**: `RecentsManager.add_recent::nym-vpn-core/crates/nym-gateway-selectors/src/recents.rs`

#### Scenario: NYM-VPN-SCE-00209 — Recording a new gateway
- **WHEN** a connection is recorded with an identity not present in the queue and the queue has fewer than 20 items
- **THEN** the identity becomes the first element and the queue grows by one

#### Scenario: NYM-VPN-SCE-00210 — Recording a gateway already in the queue
- **WHEN** a connection is recorded with an identity already present at a position other than the front
- **THEN** the identity is moved to the front and the queue length is unchanged

#### Scenario: NYM-VPN-SCE-00211 — Recording when the queue is full
- **WHEN** a connection is recorded with a new identity and the queue already holds 20 items
- **THEN** the oldest identity is dropped and the new identity becomes the first element

#### Scenario: NYM-VPN-SCE-00212 — Mixnet and WireGuard recents are independent
- **WHEN** a connection is recorded for the mixnet tunnel type
- **THEN** the WireGuard recents queues are unchanged

### Requirement: NYM-VPN-REQ-00068 — Recent gateways are resolved against the live gateway directory
The system SHALL resolve stored recent identities into gateway records by looking up the gateway list for the tunnel type through the `RecentGatewayCache` abstraction, SHALL silently drop identities that fail to parse or are no longer present in the directory, and SHALL wrap a directory lookup failure in a `GatewaySelectorsError` that names the tunnel type. The crate SHALL provide a `RecentGatewayCache` implementation for `nym_gateway_directory::GatewayCacheHandle` that delegates directly to its `lookup_gateways` method.
- **Implementation**: `RecentsManager.get_recent::nym-vpn-core/crates/nym-gateway-selectors/src/recents.rs`
- **Implementation**: `RecentGatewayCache::nym-vpn-core/crates/nym-gateway-selectors/src/gateway_cache.rs`
- **Implementation**: `GatewaySelectorsError::nym-vpn-core/crates/nym-gateway-selectors/src/error.rs`

#### Scenario: NYM-VPN-SCE-00213 — Mixnet recents are resolved
- **WHEN** recents are requested for the mixnet tunnel type
- **THEN** entry identities are resolved against mixnet entry gateways and exit identities against mixnet exit gateways

#### Scenario: NYM-VPN-SCE-00214 — WireGuard recents are resolved
- **WHEN** recents are requested for the WireGuard tunnel type
- **THEN** both entry and exit identities are resolved against the single WireGuard gateway list

#### Scenario: NYM-VPN-SCE-00215 — A recent gateway has left the directory
- **WHEN** a stored identity is not present in the looked-up gateway list
- **THEN** it is omitted from the result without error

#### Scenario: NYM-VPN-SCE-00216 — Gateway directory lookup fails
- **WHEN** the gateway cache returns an error for the requested tunnel type
- **THEN** the call returns a `GatewaySelectorsError::GetGateways` carrying the tunnel type and the underlying directory error

#### Scenario: NYM-VPN-SCE-00217 — Daemon gateway cache handle is used as the directory
- **WHEN** a `RecentsManager` is constructed with a `GatewayCacheHandle`
- **THEN** recents are resolved by calling `GatewayCacheHandle::lookup_gateways` for the requested `GatewayType`

### Requirement: NYM-VPN-REQ-00069 — Persistence uses JSON files with logged, non-panicking failures
The system SHALL serialise cached state to JSON and write it to the configured file path, SHALL log a warning on serialisation or write failure and return the error to the caller, and SHALL log a warning and return no value when a file cannot be read or decoded.
- **Implementation**: `save_to_file::nym-vpn-core/crates/nym-gateway-selectors/src/io.rs`
- **Implementation**: `parse_from_file::nym-vpn-core/crates/nym-gateway-selectors/src/io.rs`

#### Scenario: NYM-VPN-SCE-00218 — Write succeeds
- **WHEN** the serialised state is written to disk successfully
- **THEN** a debug log records the path and the call returns success

#### Scenario: NYM-VPN-SCE-00219 — File contains invalid JSON
- **WHEN** the file exists but does not decode into the expected structure
- **THEN** a warning is logged and the loader returns no value so the caller falls back to defaults
