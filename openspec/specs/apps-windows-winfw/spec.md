# winfw

## Purpose

`winfw` is the Windows Filtering Platform (WFP) firewall engine for the Nym VPN client on Windows. It compiles to a native DLL (`winfw.dll`) that exposes a small, stable `extern "C"` `__stdcall` API (declared in `winfw.h`, exported via `winfw.def`) for installing, transitioning between, and tearing down the WFP providers, sublayers, and filters that implement the client's network policies — connecting, connected, and blocked. Internally it composes named `IFirewallRule` implementations into a ruleset, installs them transactionally through a `SessionController`, and tracks enough state to revert to a known checkpoint or fully purge its objects. The API is consumed by the `nym-firewall` Rust crate's Windows FFI bindings and by a standalone CLI test harness under `src/extras/cli`.

## Requirements

### Requirement: NYM-VPN-REQ-00352 — FwContext is constructed exactly once per process and rejects re-initialization
The system SHALL construct exactly one `FwContext` per process when `WinFw_Initialize` (base configuration only) or `WinFw_InitializeBlocked` (base configuration plus an immediately-applied blocked policy) is called, SHALL convert the caller-supplied timeout from seconds to milliseconds before opening the underlying standard WFP session, and SHALL fail the call without disturbing the existing instance if a `FwContext` is already active.
- **Implementation**: `FwContext::nym-vpn-windows/winfw/src/winfw/fwcontext.h`

#### Scenario: NYM-VPN-SCE-01207 — First initialization succeeds
- **WHEN** `WinFw_Initialize` is called while no `FwContext` exists
- **THEN** a new `FwContext` is constructed over a standard WFP session, the base provider and baseline/DNS sublayers are installed, and the call returns `true`

#### Scenario: NYM-VPN-SCE-01208 — Double initialization is rejected
- **WHEN** `WinFw_Initialize` or `WinFw_InitializeBlocked` is called while a `FwContext` already exists
- **THEN** the call throws "Cannot initialize WINFW twice", the exception is caught and logged through the caller's log sink, and the function returns `false` without replacing the existing `FwContext`

#### Scenario: NYM-VPN-SCE-01209 — InitializeBlocked applies the blocked policy atomically
- **WHEN** `WinFw_InitializeBlocked` is called with a non-null `WinFwSettings` pointer
- **THEN** `FwContext`'s blocked-policy constructor installs the base configuration and the composed blocked ruleset within the same session-opening transaction, closing the window in which traffic could otherwise leak before the first policy is applied

### Requirement: NYM-VPN-REQ-00353 — The "connecting" policy composes net-blocking, settings, relay, and tunnel-interface rules
The system SHALL compose the "connecting" ruleset from, in order: net-blocked rules (`baseline::BlockAll` + `baseline::PermitLoopback`), settings-derived rules (DHCP/NDP/LAN/DNS-lift rules per `WinFwSettings`), one `multi::PermitVpnRelay` endpoint per relay, optional `baseline::PermitEndpoint` rules for caller-supplied allowed endpoints, and `baseline::PermitVpnTunnel`/`PermitVpnTunnelService` rules for whichever of the entry/exit tunnel interface aliases were supplied, restricted according to that side's `WinFwAllowedTunnelTrafficType` (`None`/`All`/`One`/`Two`).
- **Implementation**: `PermitVpnTunnel::nym-vpn-windows/winfw/src/winfw/rules/baseline/permitvpntunnel.h`
- **Implementation**: `PermitVpnTunnelService::nym-vpn-windows/winfw/src/winfw/rules/baseline/permitvpntunnelservice.h`
- **Implementation**: `PermitVpnRelay::nym-vpn-windows/winfw/src/winfw/rules/multi/permitvpnrelay.h`

#### Scenario: NYM-VPN-SCE-01210 — Full tunnel traffic (`All`)
- **WHEN** `allowedEntryTunnelTraffic.type` is `All` and an entry tunnel interface alias is supplied
- **THEN** `PermitVpnTunnel` and `PermitVpnTunnelService` are added for `InterfaceType::Entry` with no endpoint restriction (`std::nullopt`)

#### Scenario: NYM-VPN-SCE-01211 — Restricted to one or two endpoints
- **WHEN** `allowedEntryTunnelTraffic.type` is `One` or `Two`
- **THEN** `PermitVpnTunnel`/`PermitVpnTunnelService` are constructed with an `Endpoints` value built from `endpoint1` (and `endpoint2` only when the type is `Two`), restricting in-tunnel destinations to those endpoints

#### Scenario: NYM-VPN-SCE-01212 — No tunnel interface supplied
- **WHEN** `entryTunnelIfaceAlias` (or `exitTunnelIfaceAlias`) is `std::nullopt`
- **THEN** no `PermitVpnTunnel`/`PermitVpnTunnelService` rule is added for that interface, regardless of that side's `allowedTunnelTraffic.type`

#### Scenario: NYM-VPN-SCE-01213 — A relay on the DNS port switches sublayers
- **WHEN** a relay endpoint's port equals `DNS_SERVER_PORT` (53)
- **THEN** `AppendRelayRules` assigns that endpoint's `PermitVpnRelay::Sublayer` to `Dns` instead of `Baseline`, so its filter installs alongside the DNS-blocking rules rather than the baseline rules

### Requirement: NYM-VPN-REQ-00354 — The "connected" policy composes DNS resolver, relay, and tunnel-interface rules
The system SHALL compose the "connected" ruleset from the same net-blocked, settings, and relay rules as "connecting" (one `multi::PermitVpnRelay` endpoint per relay via `AppendRelayRules`), plus `dns::PermitTunnel` for a non-empty `tunnelDnsServers` list and `dns::PermitNonTunnel` for a non-empty `nonTunnelDnsServers` list (both scoped to the exit tunnel interface alias), and unrestricted `baseline::PermitVpnTunnel`/`PermitVpnTunnelService` rules for whichever of the entry/exit tunnel aliases were supplied.
- **Implementation**: `PermitTunnel::nym-vpn-windows/winfw/src/winfw/rules/dns/permittunnel.h`
- **Implementation**: `PermitNonTunnel::nym-vpn-windows/winfw/src/winfw/rules/dns/permitnontunnel.h`
- **Implementation**: `PermitVpnRelay::nym-vpn-windows/winfw/src/winfw/rules/multi/permitvpnrelay.h`

#### Scenario: NYM-VPN-SCE-01214 — DNS resolvers inside and outside the tunnel
- **WHEN** `tunnelDnsServers` and `nonTunnelDnsServers` are both non-empty
- **THEN** a `dns::PermitTunnel` rule scoped to the exit interface and the tunnel DNS servers is added, and a `dns::PermitNonTunnel` rule scoped to the exit interface and the non-tunnel DNS servers is added

#### Scenario: NYM-VPN-SCE-01215 — No DNS servers supplied for a category
- **WHEN** `tunnelDnsServers` is empty
- **THEN** no `dns::PermitTunnel` rule is added, while `PermitVpnTunnel`/`PermitVpnTunnelService` for the exit interface are still added when an exit alias is present

#### Scenario: NYM-VPN-SCE-01216 — Relays remain reachable while connected
- **WHEN** `WinFw_ApplyPolicyConnected` is called with a non-empty `relays` list
- **THEN** `FwContext::applyPolicyConnected` calls `AppendRelayRules`, adding one `multi::PermitVpnRelay` endpoint per relay to the "connected" ruleset, identically to how "connecting" handles relays

### Requirement: NYM-VPN-REQ-00355 — The "blocked" policy composes net-blocking, settings, and allowed-endpoint rules only
The system SHALL compose the "blocked" ruleset (`FwContext::composePolicyBlocked`) from net-blocked rules, settings rules, and — only when supplied — `baseline::PermitEndpoint` rules for the caller's allowed endpoints, omitting any relay or tunnel-interface rules, and SHALL return `WINFW_POLICY_STATUS_GENERAL_FAILURE` from any `ApplyPolicy*`/`Reset` call made before `WinFw_Initialize`.
- **Implementation**: `PermitEndpoint::nym-vpn-windows/winfw/src/winfw/rules/baseline/permitendpoint.h`

#### Scenario: NYM-VPN-SCE-01217 — Blocked with allowed endpoints
- **WHEN** `WinFw_ApplyPolicyBlocked` is called with a non-empty `allowedEndpoints` list
- **THEN** the resulting ruleset blocks all traffic except loopback, the settings-permitted DHCP/LAN traffic, and the explicitly allowed endpoints

#### Scenario: NYM-VPN-SCE-01218 — No FwContext yet
- **WHEN** `WinFw_ApplyPolicyBlocked`, `WinFw_ApplyPolicyConnecting`, or `WinFw_ApplyPolicyConnected` is called before `WinFw_Initialize` has succeeded
- **THEN** the call returns `WINFW_POLICY_STATUS_GENERAL_FAILURE` without dereferencing a null `FwContext`

### Requirement: NYM-VPN-REQ-00356 — Policy changes are applied atomically with typed status codes
The system SHALL apply each composed ruleset inside a single WFP transaction that first reverts to the base checkpoint (`m_baseline`) and then installs every rule of the new ruleset in order, aborting the whole application if any rule fails to install, and SHALL translate a WFP transaction-lock timeout (`FWP_E_TIMEOUT`) into `WINFW_POLICY_STATUS_LOCK_TIMEOUT` while other failures map to `WINFW_POLICY_STATUS_GENERAL_FAILURE`.
- **Implementation**: `FwContext::nym-vpn-windows/winfw/src/winfw/fwcontext.h`
- **Implementation**: `SessionController::nym-vpn-windows/winfw/src/winfw/sessioncontroller.h`

#### Scenario: NYM-VPN-SCE-01219 — Successful policy swap
- **WHEN** `FwContext::applyRuleset` is invoked with a newly composed ruleset
- **THEN** the transaction reverts to `m_baseline`, applies the new rules directly, commits, and `FwContext`'s active policy (`Connecting`/`Connected`/`Blocked`) is updated only if the transaction succeeded

#### Scenario: NYM-VPN-SCE-01220 — Lock timeout while applying a policy
- **WHEN** the WFP call underlying a filter/sublayer/provider install throws a `WindowsException` carrying `FWP_E_TIMEOUT`
- **THEN** the exported function's exception handler logs the error and returns `WINFW_POLICY_STATUS_LOCK_TIMEOUT` instead of `WINFW_POLICY_STATUS_GENERAL_FAILURE`

### Requirement: NYM-VPN-REQ-00357 — Deinitialization either resets the firewall or installs a persistent blocking policy
The system SHALL, on `WinFw_Deinitialize`, destroy the current `FwContext` and then either (a) reset the firewall via `WinFw_Reset` when `cleanupPolicy` is `WINFW_CLEANUP_POLICY_RESET_FIREWALL` or the active policy was not `Blocked`, or (b) when `cleanupPolicy` is `WINFW_CLEANUP_POLICY_CONTINUE_BLOCKING` and the active policy was `Blocked`, open a fresh WFP session, purge non-persistent objects, and install `rules::persistent::BlockAll` so blocking survives after the process exits and before BFE re-establishes the standard session.
- **Implementation**: `BlockAll::nym-vpn-windows/winfw/src/winfw/rules/persistent/blockall.h`
- **Implementation**: `ObjectPurger::nym-vpn-windows/winfw/src/winfw/objectpurger.h`

#### Scenario: NYM-VPN-SCE-01221 — Deinitialize while blocked, continue blocking
- **WHEN** `WinFw_Deinitialize(WINFW_CLEANUP_POLICY_CONTINUE_BLOCKING)` is called and the active policy at the time was `Blocked`
- **THEN** a new `SessionController` is created, non-persistent objects are purged, the persistent provider and sublayer are (re)installed, and `rules::persistent::BlockAll` installs boot-time and persistent block-all filters for inbound and outbound, IPv4 and IPv6

#### Scenario: NYM-VPN-SCE-01222 — Deinitialize with reset requested
- **WHEN** `WinFw_Deinitialize(WINFW_CLEANUP_POLICY_RESET_FIREWALL)` is called
- **THEN** the firewall is reset via `WinFw_Reset` regardless of the active policy, removing every WFP object this provider owns

#### Scenario: NYM-VPN-SCE-01223 — WinFw_Reset with no active FwContext
- **WHEN** `WinFw_Reset` is called and no `FwContext` currently exists (already deinitialized)
- **THEN** `ObjectPurger::Execute(ObjectPurger::GetRemoveAllFunctor())` runs inside its own standalone WFP session to remove all providers, sublayers, and filters this module owns

### Requirement: NYM-VPN-REQ-00358 — SessionController enforces transactional discipline and checkpoint/revert bookkeeping
The system SHALL record every provider, sublayer, and filter installed through `IObjectInstaller` as a `SessionRecord` inside `SessionController`, SHALL forbid installing objects or reverting/resetting state outside an active transaction, SHALL forbid nested or concurrent transactions, and SHALL validate every object's identifier against the `MullvadGuids` identity registry before installing it.
- **Implementation**: `SessionController::nym-vpn-windows/winfw/src/winfw/sessioncontroller.h`
- **Implementation**: `SessionRecord::nym-vpn-windows/winfw/src/winfw/sessionrecord.h`

#### Scenario: NYM-VPN-SCE-01224 — Checkpoint/revert round trip
- **WHEN** `checkpoint()` is read after a successful transaction, and a later transaction calls `revert(key)` with that key
- **THEN** every `SessionRecord` added after the record matching `key` is purged from WFP in reverse order and dropped from the record list, restoring the state that existed at the checkpoint

#### Scenario: NYM-VPN-SCE-01225 — Object not in the identity registry
- **WHEN** `addProvider`, `addSublayer`, or `addFilter` is called with a builder whose `id()` is absent from `MullvadGuids::Registry`
- **THEN** `validateObject` throws "Attempting to install non-registered WFP object" and the enclosing transaction fails

#### Scenario: NYM-VPN-SCE-01226 — Recursive transaction attempt
- **WHEN** `executeTransaction` or `executeReadOnlyTransaction` is called while a transaction is already active
- **THEN** the call throws "Recursive/concurrent transactions are not supported" instead of nesting the operation

### Requirement: NYM-VPN-REQ-00359 — MullvadGuids assigns stable identifiers that ObjectPurger uses to select the right objects
The system SHALL expose fixed GUIDs for the shared provider, the baseline/DNS/persistent sublayers, and every individual filter through `MullvadGuids`, following the naming convention `Filter_<sublayer>_<rule>_<direction>_<family>`, and SHALL classify each identifier as current, deprecated, and/or persistent via `MullvadGuids::IdentityQualifier` so that `ObjectPurger` can select `GetRemoveFiltersFunctor` (filters only), `GetRemoveAllFunctor` (filters, then sublayers, then providers, `IncludeAll`), or `GetRemoveNonPersistentFunctor` (`IncludeDeprecated` only) for the situation at hand.
- **Implementation**: `MullvadGuids::nym-vpn-windows/winfw/src/winfw/mullvadguids.h`
- **Implementation**: `ObjectPurger::nym-vpn-windows/winfw/src/winfw/objectpurger.h`

#### Scenario: NYM-VPN-SCE-01227 — Removing everything on a full reset
- **WHEN** `ObjectPurger::GetRemoveAllFunctor()` runs
- **THEN** `MullvadGuids::DetailedRegistry(IncludeAll)` is queried and every filter is deleted first, then every sublayer, then every provider, so dependents are removed before the objects they depend on

#### Scenario: NYM-VPN-SCE-01228 — Removing only non-persistent objects at deinit-continue-blocking
- **WHEN** `ObjectPurger::GetRemoveNonPersistentFunctor()` runs
- **THEN** `MullvadGuids::DetailedRegistry(IdentityQualifier::IncludeDeprecated)` is queried — which unconditionally includes every current provider, baseline/DNS sublayer, and filter identifier plus any identifiers listed in `DeprecatedIdentities()` — and all of them are removed, filters first, then sublayers, then providers, while the persistent provider, persistent sublayer, and boot-time/persistent filters (only added when `IncludePersistent` is set) are left untouched

### Requirement: NYM-VPN-REQ-00360 — Firewall rules install matched IPv4/IPv6 filter pairs into the correct WFP sublayer
The system SHALL implement each network policy as an `IFirewallRule` whose `apply(IObjectInstaller&)` installs one filter per relevant address family (and direction) using a `MullvadGuids` key, the shared provider, and the sublayer appropriate to the rule — `SublayerBaseline` for `baseline::` rules, `SublayerDns` for `dns::` rules, `SublayerPersistent`/boot-time for `persistent::BlockAll` — and SHALL return `false` and stop installing further filters for that rule as soon as one `addFilter` call fails.
- **Implementation**: `BlockAll::nym-vpn-windows/winfw/src/winfw/rules/baseline/blockall.h`
- **Implementation**: `BlockAll::nym-vpn-windows/winfw/src/winfw/rules/dns/blockall.h`
- **Implementation**: `IFirewallRule::nym-vpn-windows/winfw/src/winfw/rules/ifirewallrule.h`

#### Scenario: NYM-VPN-SCE-01229 — baseline::BlockAll installs four unconditional filters
- **WHEN** `baseline::BlockAll::apply` runs
- **THEN** it installs four minimum-weight filters in `SublayerBaseline` — block outbound IPv4, block inbound IPv4, block outbound IPv6, block inbound IPv6 — each with a null condition that matches all traffic

#### Scenario: NYM-VPN-SCE-01230 — dns::BlockAll targets port 53 only
- **WHEN** `dns::BlockAll::apply` runs
- **THEN** it installs two minimum-weight filters in `SublayerDns` that block outbound connections whose remote port is `DNS_SERVER_PORT` (53), for IPv4 and IPv6, leaving other traffic in that sublayer unaffected

#### Scenario: NYM-VPN-SCE-01231 — persistent::BlockAll spans boot-time and persistent phases
- **WHEN** `rules::persistent::BlockAll::apply` runs
- **THEN** it installs four boot-time filters (`ProviderPersistent`/`SublayerPersistent`, max weight, `.boottime()`) followed by four persistent filters (`.persistent()`) covering inbound/outbound and IPv4/IPv6, so traffic is blocked both before BFE starts and for as long as the persistent objects remain installed

#### Scenario: NYM-VPN-SCE-01232 — A filter install fails partway through a rule
- **WHEN** `objectInstaller.addFilter` returns `false` for one of a rule's filters
- **THEN** `apply()` returns `false` immediately without attempting the rule's remaining filters, and the enclosing `FwContext` ruleset application fails as a whole

### Requirement: NYM-VPN-REQ-00361 — The winfw C ABI is the sole contract for Rust and CLI consumers
The system SHALL expose only the seven functions listed in `winfw.def` (`WinFw_Initialize`, `WinFw_InitializeBlocked`, `WinFw_Deinitialize`, `WinFw_ApplyPolicyConnecting`, `WinFw_ApplyPolicyConnected`, `WinFw_ApplyPolicyBlocked`, `WinFw_Reset`) as `extern "C"` `__stdcall` exports operating only on POD structs (`WinFwSettings`, `WinFwEndpoint`, `WinFwAllowedEndpoint`, `WinFwAllowedTunnelTraffic`) and a `MullvadLogSink` callback, so that consumers can drive the firewall without linking against any C++ symbol from this module.
- **Implementation**: `WinFwSettings::nym-vpn-windows/winfw/src/winfw/winfw.h`
- **Implementation**: `winfw.def::nym-vpn-windows/winfw/src/winfw/winfw.def`

#### Scenario: NYM-VPN-SCE-01233 — nym-firewall crate initializes the module
- **WHEN** the Rust `nym-firewall` crate's `Firewall::new()` runs on Windows
- **THEN** it calls `WinFw_Initialize` across the FFI boundary with a `log_sink` callback and a fixed `WINFW_TIMEOUT_SECONDS`, mapping a `false` return to `Error::Initialization`

#### Scenario: NYM-VPN-SCE-01234 — CLI test harness reuses the same entry points
- **WHEN** the `extras` CLI's "init" command handles a request
- **THEN** it calls the exported `WinFw_Initialize` function directly (not through the Rust FFI layer) with a caller-supplied timeout and its own log-sink forwarder, exercising the identical ABI surface used by `nym-firewall`

#### Scenario: NYM-VPN-SCE-01235 — Only the documented exports are callable
- **WHEN** a consumer links against `winfw.dll`
- **THEN** only the symbols listed in `winfw.def` are resolvable as exports; internal types such as `FwContext`, `SessionController`, and the `rules::*` classes are not part of the linkable surface
