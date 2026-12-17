# nym-routing

## Purpose

The `nym-routing` crate provides the platform-neutral vocabulary for describing network routes in the Nym VPN client and re-exports a platform-specific route manager behind a single `RouteManagerHandle`/`Error` surface. It defines `Node`, `NetNode`, `Route` and `RequiredRoute` value types with builder-style constructors and human-readable `Display` output, macOS-only `MacAddress`/`Gateway` link-layer types, and (on Windows and macOS) a `BurstGuard` debouncer that coalesces bursts of triggers into a single callback invocation. It is consumed by the tunnel state machine in `nym-vpn-lib` (`route_handler.rs`, `tunnel/wireguard/connected_tunnel.rs`), by `nym-offline-monitor` on Linux, macOS and Windows, by `nym-split-tunnel` on macOS (`tun.rs`, `default.rs`, which also uses `MacAddress`) and Windows, by `nym-socks5-proxy`'s default-interface watchers on macOS and Windows, and by `nym-dns` (Linux and macOS resolvers via `RouteManagerHandle`; the macOS resolver via `debounce::BurstGuard`).

## Requirements

### Requirement: NYM-VPN-REQ-00095 — Platform-specific route manager is exposed behind a common surface
The crate SHALL select a platform implementation module at compile time (`windows/mod.rs` on Windows, `unix/mod.rs` elsewhere) and SHALL unconditionally re-export that implementation's `Error` and `RouteManagerHandle` types, so callers depend only on `nym_routing::{Error, RouteManagerHandle}` regardless of target OS.
- **Implementation**: `RouteManagerHandle::nym-vpn-core/crates/nym-routing/src/unix/mod.rs`
- **Implementation**: `Error::nym-vpn-core/crates/nym-routing/src/unix/mod.rs`
- **Implementation**: `RouteManagerHandle::nym-vpn-core/crates/nym-routing/src/windows/mod.rs`
- **Implementation**: `Error::nym-vpn-core/crates/nym-routing/src/windows/mod.rs`

#### Scenario: NYM-VPN-SCE-00327 — Windows target exposes callback and default-route helpers
- **WHEN** the crate is compiled for Windows
- **THEN** `Callback`, `CallbackHandle`, `EventType`, `InterfaceAndGateway` and `get_best_default_route` are additionally re-exported from the crate root

#### Scenario: NYM-VPN-SCE-00328 — macOS target exposes route event types
- **WHEN** the crate is compiled for macOS
- **THEN** `DefaultRouteEvent`, `InterfaceEvent`, `PlatformError` and `RouteError` are additionally re-exported from the crate root

#### Scenario: NYM-VPN-SCE-00329 — Debounce module availability
- **WHEN** the crate is compiled for Windows or macOS
- **THEN** the public `debounce` module containing `BurstGuard` is available; on every other target (Linux, Android, iOS) it is not compiled

### Requirement: NYM-VPN-REQ-00096 — RouteManagerHandle offers a common lifecycle and route-application API on every platform
On every supported target the `RouteManagerHandle` SHALL provide an async `spawn` constructor (taking `fwmark: u32` and `table_id: u32` on Linux and no arguments on macOS and Windows), an async `stop(&self)`, an async `add_routes(&self, HashSet<RequiredRoute>) -> Result<(), Error>`, and a synchronous `clear_routes(&self) -> Result<(), Error>`, and the platform `Error` type SHALL expose `is_recoverable(&self) -> bool`. Linux and Windows additionally SHALL provide `get_mtu_for_route(&self, IpAddr) -> Result<u16, Error>`.
- **Implementation**: `RouteManagerHandle.spawn::nym-vpn-core/crates/nym-routing/src/unix/mod.rs`
- **Implementation**: `RouteManagerHandle.stop::nym-vpn-core/crates/nym-routing/src/unix/mod.rs`
- **Implementation**: `RouteManagerHandle.add_routes::nym-vpn-core/crates/nym-routing/src/unix/mod.rs`
- **Implementation**: `RouteManagerHandle.clear_routes::nym-vpn-core/crates/nym-routing/src/unix/mod.rs`
- **Implementation**: `Error.is_recoverable::nym-vpn-core/crates/nym-routing/src/unix/mod.rs`
- **Implementation**: `RouteManagerHandle.spawn::nym-vpn-core/crates/nym-routing/src/windows/mod.rs`
- **Implementation**: `RouteManagerHandle.add_routes::nym-vpn-core/crates/nym-routing/src/windows/mod.rs`
- **Implementation**: `RouteManagerHandle.clear_routes::nym-vpn-core/crates/nym-routing/src/windows/mod.rs`
- **Implementation**: `RouteManagerHandle.get_mtu_for_route::nym-vpn-core/crates/nym-routing/src/windows/mod.rs`

#### Scenario: NYM-VPN-SCE-00330 — Spawning on Linux
- **WHEN** `RouteManagerHandle::spawn(fwmark, table_id)` is awaited on Linux
- **THEN** the manager is started with that firewall mark and routing table id and a handle is returned

#### Scenario: NYM-VPN-SCE-00331 — Spawning on macOS or Windows
- **WHEN** `RouteManagerHandle::spawn()` is awaited on macOS or Windows
- **THEN** no fwmark or table id is accepted and a handle is returned or an `Error` is surfaced

#### Scenario: NYM-VPN-SCE-00332 — Applying required routes
- **WHEN** `add_routes` is awaited with a `HashSet<RequiredRoute>`
- **THEN** the call resolves to `Ok(())` once the platform manager has applied them, or to an `Error` otherwise

### Requirement: NYM-VPN-REQ-00097 — A Node identifies a real network hop by address, interface, or both
The system SHALL construct a `Node` from an IP address and interface name together, from an IP address alone, or from an interface name alone, SHALL expose the stored address and interface name through optional accessors, and SHALL render the node as `<ip>`, `dev <iface>`, or `<ip> dev <iface>` depending on which parts are present.
- **Implementation**: `Node::nym-vpn-core/crates/nym-routing/src/lib.rs`
- **Implementation**: `Node.new::nym-vpn-core/crates/nym-routing/src/lib.rs`
- **Implementation**: `Node.address::nym-vpn-core/crates/nym-routing/src/lib.rs`
- **Implementation**: `Node.device::nym-vpn-core/crates/nym-routing/src/lib.rs`
- **Implementation**: `Node.get_address::nym-vpn-core/crates/nym-routing/src/lib.rs`
- **Implementation**: `Node.get_device::nym-vpn-core/crates/nym-routing/src/lib.rs`

#### Scenario: NYM-VPN-SCE-00333 — Node built from address and interface
- **WHEN** `Node::new(10.0.0.1, "utun3")` is constructed
- **THEN** `get_address()` returns `Some(10.0.0.1)`, `get_device()` returns `Some("utun3")`, and `Display` yields `10.0.0.1 dev utun3`

#### Scenario: NYM-VPN-SCE-00334 — Node built from address only
- **WHEN** `Node::address(192.168.1.1)` is constructed
- **THEN** `get_device()` returns `None` and `Display` yields `192.168.1.1`

#### Scenario: NYM-VPN-SCE-00335 — Node built from interface only
- **WHEN** `Node::device("eth0")` is constructed
- **THEN** `get_address()` returns `None` and `Display` yields `dev eth0` with no leading space

### Requirement: NYM-VPN-REQ-00098 — NetNode distinguishes real nodes from the symbolic default route
The system SHALL model a route target as a `NetNode` that is either a `RealNode` wrapping a concrete `Node` or, on non-Linux targets, a symbolic `DefaultNode` that resolves to whichever node the current most-preferable default route uses, and SHALL convert any `Node` into `NetNode::RealNode` via `From`.
- **Implementation**: `NetNode::nym-vpn-core/crates/nym-routing/src/lib.rs`

#### Scenario: NYM-VPN-SCE-00336 — Node converted into NetNode
- **WHEN** a `Node` is passed where `impl Into<NetNode>` is accepted
- **THEN** it becomes `NetNode::RealNode(node)`

#### Scenario: NYM-VPN-SCE-00337 — Default node on Linux
- **WHEN** the crate is compiled for Linux
- **THEN** the `NetNode::DefaultNode` variant does not exist and only real nodes can be routed

### Requirement: NYM-VPN-REQ-00099 — Route captures a concrete installed route with platform-specific defaults
The system SHALL construct a `Route` from a `Node` and an `IpNetwork` prefix with no metric, SHALL default the Linux routing table to `RT_TABLE_MAIN` and the Linux/macOS MTU to unset, SHALL expose the node through `get_node`, and SHALL render the route as `<prefix> via <node>` followed by ` metric <n>` when a metric is set and, on Linux only, ` table <id>` and ` mtu <mtu>` when applicable.
- **Implementation**: `Route::nym-vpn-core/crates/nym-routing/src/lib.rs`
- **Implementation**: `Route.new::nym-vpn-core/crates/nym-routing/src/lib.rs`
- **Implementation**: `Route.get_node::nym-vpn-core/crates/nym-routing/src/lib.rs`

#### Scenario: NYM-VPN-SCE-00338 — Route constructed on Linux
- **WHEN** `Route::new(node, 0.0.0.0/0)` is constructed on Linux
- **THEN** the route has no metric, no MTU, and its table id equals `RT_TABLE_MAIN`

#### Scenario: NYM-VPN-SCE-00339 — Route displayed on Linux without metric
- **WHEN** a Linux `Route` with prefix `10.0.0.0/8` via `Node::device("wg0")` and no metric is displayed
- **THEN** the output is `10.0.0.0/8 via dev wg0 table 254`

#### Scenario: NYM-VPN-SCE-00340 — Route displayed on macOS
- **WHEN** a macOS `Route` is displayed
- **THEN** the output contains `<prefix> via <node>` and an optional ` metric <n>` but no table or MTU suffix

### Requirement: NYM-VPN-REQ-00100 — RequiredRoute describes a route the manager must apply, with builder options
The system SHALL construct a `RequiredRoute` from an `IpNetwork` prefix and anything convertible into a `NetNode`, SHALL expose the prefix as the public field `prefix`, SHALL default `main_table` to `true` on Linux and MTU to unset on Linux and macOS, and SHALL provide consuming builder methods `use_main_table(bool)` (Linux) and `mtu(u16)` (Linux and macOS) that return the modified route.
- **Implementation**: `RequiredRoute::nym-vpn-core/crates/nym-routing/src/lib.rs`
- **Implementation**: `RequiredRoute.new::nym-vpn-core/crates/nym-routing/src/lib.rs`
- **Implementation**: `RequiredRoute.use_main_table::nym-vpn-core/crates/nym-routing/src/lib.rs`
- **Implementation**: `RequiredRoute.mtu::nym-vpn-core/crates/nym-routing/src/lib.rs`

#### Scenario: NYM-VPN-SCE-00341 — Required route with default settings
- **WHEN** `RequiredRoute::new(0.0.0.0/0, Node::device("nymtun0"))` is constructed on Linux
- **THEN** the route targets `NetNode::RealNode`, is flagged for the main table, and has no MTU

#### Scenario: NYM-VPN-SCE-00342 — Opting out of the main table
- **WHEN** `.use_main_table(false)` is chained on a Linux `RequiredRoute`
- **THEN** the returned route is not flagged for the main routing table

#### Scenario: NYM-VPN-SCE-00343 — Setting an MTU
- **WHEN** `.mtu(1280)` is chained on a Linux or macOS `RequiredRoute`
- **THEN** the returned route carries MTU `Some(1280)`

#### Scenario: NYM-VPN-SCE-00344 — Routing through the symbolic default node
- **WHEN** `RequiredRoute::new(prefix, NetNode::DefaultNode)` is constructed on macOS or Windows
- **THEN** the constructed route's node is `NetNode::DefaultNode`; resolving it to the live default route (and re-applying it when that route changes) is performed by the platform route manager, not by `RequiredRoute`

### Requirement: NYM-VPN-REQ-00101 — macOS link-layer gateway types
On macOS the system SHALL represent a link-layer address as a `MacAddress` wrapping six bytes, constructible from `[u8; 6]` and consumable back into its bytes, SHALL format it as twelve uppercase hexadecimal characters with no separators, and SHALL pair it with an `IpAddr` in a `Gateway` value.
- **Implementation**: `MacAddress::nym-vpn-core/crates/nym-routing/src/lib.rs`
- **Implementation**: `MacAddress.into_bytes::nym-vpn-core/crates/nym-routing/src/lib.rs`
- **Implementation**: `Gateway::nym-vpn-core/crates/nym-routing/src/lib.rs`

#### Scenario: NYM-VPN-SCE-00345 — Round-tripping bytes
- **WHEN** `MacAddress::from([0xAA, 0xBB, 0xCC, 0x11, 0x22, 0x33])` is created and `into_bytes()` is called
- **THEN** the original six-byte array is returned

#### Scenario: NYM-VPN-SCE-00346 — Displaying a MAC address
- **WHEN** the `MacAddress` `[0xAA, 0xBB, 0xCC, 0x11, 0x22, 0x33]` is displayed
- **THEN** the output is `AABBCC112233`

#### Scenario: NYM-VPN-SCE-00347 — Gateway equality
- **WHEN** two `Gateway` values have the same `ip_address` and `mac_address`
- **THEN** they compare equal

### Requirement: NYM-VPN-REQ-00102 — BurstGuard coalesces bursts of triggers into one callback
The system SHALL create a `BurstGuard` via `new(buffer_period, longest_buffer_period, callback)` where `callback: Fn() + Send + 'static`, spawning a dedicated worker thread on construction; the worker, on receiving a trigger, waits `buffer_period` for further triggers; each subsequent trigger MUST restart the wait using that trigger's period, and the callback SHALL be invoked exactly once per burst either when no trigger arrives within the current period or when a trigger arrives after at least `max(longest_buffer_period, period)` has elapsed since the burst began. `trigger()` SHALL use the configured `buffer_period` and record a flood-detection sample; `trigger_with_period` SHALL allow the caller to override the period for that trigger. If the worker thread has already exited, `trigger()`/`trigger_with_period` MUST panic rather than silently drop the trigger.
- **Implementation**: `BurstGuard::nym-vpn-core/crates/nym-routing/src/debounce.rs`
- **Implementation**: `BurstGuard.trigger::nym-vpn-core/crates/nym-routing/src/debounce.rs`
- **Implementation**: `BurstGuard.trigger_with_period::nym-vpn-core/crates/nym-routing/src/debounce.rs`
- **Implementation**: `BurstGuard.new::nym-vpn-core/crates/nym-routing/src/debounce.rs`

#### Scenario: NYM-VPN-SCE-00348 — Single trigger
- **WHEN** `trigger()` is called once and no further trigger arrives within `buffer_period`
- **THEN** the wrapped callback is invoked once after approximately `buffer_period`

#### Scenario: NYM-VPN-SCE-00349 — Rapid burst of triggers
- **WHEN** `trigger()` is called repeatedly with gaps shorter than `buffer_period`
- **THEN** the callback is not invoked until either a full period passes with no trigger, or a trigger arrives at least `max(longest_buffer_period, period)` after the first trigger; in both cases it is invoked exactly once

#### Scenario: NYM-VPN-SCE-00350 — Burst exceeds the longest buffer period
- **WHEN** triggers keep arriving and a trigger is received after at least `max(longest_buffer_period, period)` has passed since the burst started
- **THEN** the callback is invoked immediately on that trigger and the burst ends

#### Scenario: NYM-VPN-SCE-00351 — Caller-supplied period
- **WHEN** `trigger_with_period(Duration::from_secs(5))` is called
- **THEN** the worker waits 5 seconds for further triggers instead of the configured `buffer_period`

### Requirement: NYM-VPN-REQ-00103 — BurstGuard shutdown guarantees no further callbacks
The system SHALL provide a consuming `stop()` that sends a shutdown message and blocks until the worker thread acknowledges, after which the callback MUST NOT be invoked again, and a consuming `stop_nonblocking()` that sends the shutdown message without waiting. A shutdown received while a burst is pending SHALL abort the burst without invoking the callback.
- **Implementation**: `BurstGuard.stop::nym-vpn-core/crates/nym-routing/src/debounce.rs`
- **Implementation**: `BurstGuard.stop_nonblocking::nym-vpn-core/crates/nym-routing/src/debounce.rs`

#### Scenario: NYM-VPN-SCE-00352 — Blocking stop
- **WHEN** `stop()` is called
- **THEN** the call returns only after the worker thread has exited and no callback runs afterwards

#### Scenario: NYM-VPN-SCE-00353 — Stop during a pending burst
- **WHEN** `stop()` or `stop_nonblocking()` is called while the worker is waiting out a `buffer_period`
- **THEN** the worker exits without invoking the callback for that burst

#### Scenario: NYM-VPN-SCE-00354 — Stop after the worker already exited
- **WHEN** `stop()` is called and the shutdown message cannot be delivered
- **THEN** the call returns immediately without error

### Requirement: NYM-VPN-REQ-00464 — macOS RouteManagerHandle exposes default-route and interface monitoring beyond the common surface
On macOS, in addition to the cross-platform lifecycle API, `RouteManagerHandle` SHALL provide `default_route_listener(&self)` returning a channel of `DefaultRouteEvent`s for the current non-tunnel default route, `get_default_routes(&self)` returning the current IPv4/IPv6 `DefaultRoute`s, `interface_change_listener(&self)` returning a channel of `InterfaceEvent`s, `get_default_gateway(&self)` returning the resolved `Gateway` for each address family, and a synchronous `refresh_routes(&self)` that requests an out-of-band re-evaluation of default-node routes.
- **Implementation**: `RouteManagerHandle.default_route_listener::nym-vpn-core/crates/nym-routing/src/unix/mod.rs`
- **Implementation**: `RouteManagerHandle.get_default_routes::nym-vpn-core/crates/nym-routing/src/unix/mod.rs`
- **Implementation**: `RouteManagerHandle.interface_change_listener::nym-vpn-core/crates/nym-routing/src/unix/mod.rs`
- **Implementation**: `RouteManagerHandle.get_default_gateway::nym-vpn-core/crates/nym-routing/src/unix/mod.rs`
- **Implementation**: `RouteManagerHandle.refresh_routes::nym-vpn-core/crates/nym-routing/src/unix/mod.rs`

#### Scenario: NYM-VPN-SCE-01535 — Subscribing to non-tunnel default-route changes
- **WHEN** `default_route_listener()` is awaited on macOS
- **THEN** a receiver is returned that yields a `DefaultRouteEvent` (`AddedOrChangedV4`/`V6` or `RemovedV4`/`V6`) each time the preferred non-tunnel default route for that address family changes

#### Scenario: NYM-VPN-SCE-01536 — Forcing an out-of-band refresh
- **WHEN** `refresh_routes()` is called
- **THEN** the route manager re-evaluates and, if necessary, reapplies routes that target the default node, without waiting for a routing-table change event to arrive first

### Requirement: NYM-VPN-REQ-00465 — macOS route manager restores the prior default route when routes are cleared
When `clear_routes`/`stop` tears down the routes it applied, the macOS route manager SHALL attempt to re-add the unscoped IPv4/IPv6 default route that was in effect before it started managing routes if that route is found to be missing, and SHALL retry this restoration on a bounded exponential backoff (starting at 500ms, multiplying by 5, up to 3 attempts) rather than giving up after a single failed attempt.
- **Implementation**: `RouteManagerImpl.cleanup_routes::nym-vpn-core/crates/nym-routing/src/unix/macos/mod.rs`
- **Implementation**: `RouteManagerImpl.try_restore_default_routes::nym-vpn-core/crates/nym-routing/src/unix/macos/mod.rs`
- **Implementation**: `RouteManagerImpl.restore_default_route::nym-vpn-core/crates/nym-routing/src/unix/macos/mod.rs`
- **Implementation**: `RouteManagerImpl.create_default_route_check_timer::nym-vpn-core/crates/nym-routing/src/unix/macos/mod.rs`

#### Scenario: NYM-VPN-SCE-01537 — Default route missing after cleanup
- **WHEN** the route manager cleans up on shutdown and the desired unscoped default route for a family is absent or points at the wrong interface/gateway
- **THEN** it deletes any mismatched default route it finds and adds back the last known-good default route for that family

#### Scenario: NYM-VPN-SCE-01538 — Restoration does not succeed immediately
- **WHEN** `try_restore_default_routes` reports that a route still had to be added
- **THEN** the manager schedules up to 3 further restoration attempts spaced by an exponentially growing delay (500ms, 2.5s, 12.5s) before giving up

### Requirement: NYM-VPN-REQ-00466 — macOS route manager reapplies dependent routes when the OS default route changes
The macOS route manager SHALL monitor the operating system's best default route per address family, and, on a change, SHALL mark any routes previously applied against the tunnel default or the `NetNode::DefaultNode` as needing reapplication, coalescing rapid successive change notifications (routing-socket events and best-default-route updates alike) through a `BurstGuard` before recomputing and reinstalling those routes against the new gateway/interface.
- **Implementation**: `RouteManagerImpl.handle_new_best_default_route::nym-vpn-core/crates/nym-routing/src/unix/macos/mod.rs`
- **Implementation**: `RouteManagerImpl.refresh_routes::nym-vpn-core/crates/nym-routing/src/unix/macos/mod.rs`
- **Implementation**: `RouteManagerImpl.apply_tunnel_default_routes::nym-vpn-core/crates/nym-routing/src/unix/macos/mod.rs`
- **Implementation**: `RouteManagerImpl.apply_non_tunnel_routes::nym-vpn-core/crates/nym-routing/src/unix/macos/mod.rs`

#### Scenario: NYM-VPN-SCE-01539 — Best default route changes for one address family
- **WHEN** the OS reports a new (or removed) best default route for IPv4 or IPv6
- **THEN** the manager records a pending `DefaultRouteEvent` for that family, flags default-node routes as unhandled, and triggers the coalescing `BurstGuard` rather than reapplying immediately for every single notification

#### Scenario: NYM-VPN-SCE-01540 — Refresh applies the pending change
- **WHEN** the coalesced trigger fires and unhandled default-route changes are pending
- **THEN** the manager removes the ifscope default route it previously installed, reinstalls the tunnel default route(s), and updates routes using the non-tunnel default node to route via the new gateway

### Requirement: NYM-VPN-REQ-00467 — Linux RouteManagerHandle manages fwmark-based policy routing rules and destination lookups
On Linux, in addition to the cross-platform lifecycle API, `RouteManagerHandle` SHALL provide `create_routing_rules(&self, enable_ipv6: bool)` and `clear_routing_rules(&self)` to install/remove the policy-routing rules that direct traffic without the configured firewall mark to the main table while other rules suppress default-prefix lookups outside it, `change_listener(&self)` returning a channel of `CallbackMessage::NewRoute`/`DelRoute` notifications observed on the netlink socket, and `get_destination_route(&self, destination, mark)` to look up the route the kernel would currently use for a destination (optionally under a given fwmark).
- **Implementation**: `RouteManagerHandle.create_routing_rules::nym-vpn-core/crates/nym-routing/src/unix/mod.rs`
- **Implementation**: `RouteManagerHandle.clear_routing_rules::nym-vpn-core/crates/nym-routing/src/unix/mod.rs`
- **Implementation**: `RouteManagerHandle.change_listener::nym-vpn-core/crates/nym-routing/src/unix/mod.rs`
- **Implementation**: `RouteManagerHandle.get_destination_route::nym-vpn-core/crates/nym-routing/src/unix/mod.rs`

#### Scenario: NYM-VPN-SCE-01541 — Installing routing rules
- **WHEN** `create_routing_rules(enable_ipv6)` is awaited
- **THEN** existing matching rules are cleared first, then an IPv4 (and, if `enable_ipv6`, IPv6) rule sends traffic lacking the configured fwmark to the custom table, and a suppress-prefix-length-0 rule prevents default-route lookups from matching outside the main table

#### Scenario: NYM-VPN-SCE-01542 — Listening for route changes
- **WHEN** `change_listener()` is awaited
- **THEN** a receiver is returned that yields a `CallbackMessage::NewRoute`/`DelRoute` for every route the netlink socket reports being added or removed on the system

### Requirement: NYM-VPN-REQ-00468 — Windows route manager notifies callbacks and refreshes default-node routes on default-route change
`RouteManagerHandle` SHALL provide `add_default_route_change_callback(&self, callback)` which registers a `Callback` and returns a `CallbackHandle` that deregisters it on drop. Whenever the underlying `DefaultRouteMonitor` reports a change to the best default route for an address family, every registered callback SHALL be invoked with the event and affected family, and every previously-applied route whose node is `NetNode::DefaultNode` for that family SHALL be deleted and re-created against the new interface/gateway.
- **Implementation**: `RouteManagerHandle.add_default_route_change_callback::nym-vpn-core/crates/nym-routing/src/windows/mod.rs`
- **Implementation**: `RouteManagerInternal.register_default_route_changed_callback::nym-vpn-core/crates/nym-routing/src/windows/route_manager.rs`
- **Implementation**: `RouteManagerInternal.default_route_change::nym-vpn-core/crates/nym-routing/src/windows/route_manager.rs`
- **Implementation**: `CallbackHandle::nym-vpn-core/crates/nym-routing/src/windows/route_manager.rs`

#### Scenario: NYM-VPN-SCE-01543 — Callback registered and later dropped
- **WHEN** `add_default_route_change_callback` is awaited and the returned `CallbackHandle` is later dropped
- **THEN** the callback runs on subsequent default-route change events until the handle is dropped, after which it is removed and no longer invoked

#### Scenario: NYM-VPN-SCE-01544 — Default-route-bound route follows a default-route change
- **WHEN** the monitored best default route changes for the address family of a route previously added with `NetNode::DefaultNode`
- **THEN** that route's old forwarding entry is deleted and a new one is created using the new interface LUID and gateway, in addition to any registered callbacks being invoked

### Requirement: NYM-VPN-REQ-00469 — Windows routes are installed transactionally into the native IP forwarding table and fully reverted on teardown
Adding routes on Windows SHALL create each route with `CreateIpForwardEntry2` against the resolved interface LUID and gateway, overwriting an existing conflicting entry with `SetIpForwardEntry2` when the OS reports it already exists; if any route in a batch fails to install, the routes already added earlier in that same `add_routes` call SHALL be deleted before the error is returned. When the route manager is dropped, every route it has registered SHALL be deleted from the routing table.
- **Implementation**: `RouteManagerInternal.add_routes::nym-vpn-core/crates/nym-routing/src/windows/route_manager.rs`
- **Implementation**: `RouteManagerInternal.add_into_routing_table::nym-vpn-core/crates/nym-routing/src/windows/route_manager.rs`
- **Implementation**: `RouteManagerInternal.undo_events::nym-vpn-core/crates/nym-routing/src/windows/route_manager.rs`
- **Implementation**: `RouteManagerInternal.delete_applied_routes::nym-vpn-core/crates/nym-routing/src/windows/route_manager.rs`

#### Scenario: NYM-VPN-SCE-01545 — A route in a batch fails to install
- **WHEN** `add_routes` is processing a `Vec<Route>` and one entry fails to be created in the forwarding table
- **THEN** every route successfully added earlier in that call is deleted from the forwarding table before the error propagates, leaving no partially-applied batch behind

#### Scenario: NYM-VPN-SCE-01546 — Route manager torn down
- **WHEN** `RouteManagerInternal` is dropped (the route manager is stopped)
- **THEN** every route previously registered by `add_routes` is deleted from the native IP forwarding table
