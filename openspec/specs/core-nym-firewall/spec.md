# nym-firewall

## Purpose

The `nym-firewall` crate enforces the Nym VPN client's leak-protection policy on the host operating system. A caller (the tunnel state machine in `nym-vpn-lib`) constructs a `Firewall` from `FirewallArguments`, then applies one of three `FirewallPolicy` variants, `Connecting`, `Connected`, or `Blocked`, which describe the tunnel peers, tunnel interfaces, allowed endpoints, permitted in-tunnel traffic, DNS servers, and LAN access that must remain reachable. The crate compiles a platform backend selected by `cfg`: nftables via netlink on Linux, `pf` via `pfctl` on macOS, a Windows backend, and no-op stubs on Android and iOS. Shared network primitives (`Endpoint`, `AllowedEndpoint`, `AllowedClients`, `AllowedTunnelTraffic`, `TunnelInterface`, `TunnelMetadata`, `AllowedDns`) are re-exported from `net.rs`. Constants for LAN networks, the split-tunnel connection mark, and local-address classification come from `nym-firewall-config`; Linux split tunneling consumes a `CGroup2` from `nym-cgroup`; the macOS NAT workaround consults `nym-platform-metadata`.

## Requirements

### Requirement: NYM-VPN-REQ-00070 — A firewall is constructed from arguments and dispatched to the platform backend
The system SHALL construct a `Firewall` facade from `FirewallArguments` by delegating to the backend selected at compile time, SHALL log the policy at info level before delegating `apply_policy`, and SHALL log at info level before delegating `reset_policy`.
- **Implementation**: `Firewall::nym-vpn-core/crates/nym-firewall/src/lib.rs`
- **Implementation**: `FirewallArguments::nym-vpn-core/crates/nym-firewall/src/lib.rs`
- **Implementation**: `InitialFirewallState::nym-vpn-core/crates/nym-firewall/src/lib.rs`
- **Implementation**: `Firewall.from_args::nym-vpn-core/crates/nym-firewall/src/lib.rs`
- **Implementation**: `Firewall.apply_policy::nym-vpn-core/crates/nym-firewall/src/lib.rs`
- **Implementation**: `Firewall.reset_policy::nym-vpn-core/crates/nym-firewall/src/lib.rs`
- **Implementation**: `Firewall.from_args::nym-vpn-core/crates/nym-firewall/src/linux.rs`
- **Implementation**: `Firewall.from_args::nym-vpn-core/crates/nym-firewall/src/macos.rs`
- **Implementation**: `Firewall.new::nym-vpn-core/crates/nym-firewall/src/macos.rs`
- **Implementation**: `Firewall::nym-vpn-core/crates/nym-firewall/src/android.rs`
- **Implementation**: `Firewall::nym-vpn-core/crates/nym-firewall/src/ios.rs`

#### Scenario: NYM-VPN-SCE-00220 — Linux firewall captures split-tunnel parameters
- **WHEN** `Firewall::from_args` is called on Linux with `fwmark`, `excluded_cgroup2`, and `net_cls`
- **THEN** the backend stores those three values for later rule generation and, if the `cgroup2` feature is disabled but `excluded_cgroup2` is `Some`, logs an error without failing construction

#### Scenario: NYM-VPN-SCE-00221 — macOS firewall opens pf and reads the debug environment variable
- **WHEN** `Firewall::from_args` is called on macOS
- **THEN** the backend opens a `pfctl::PfCtl` handle, records no prior pf enabled state, and sets rule logging to `Pass`, `Drop`, `All`, or `None` according to whether `NYM_FIREWALL_DEBUG` equals `pass`, `drop`, `all`, or anything else

#### Scenario: NYM-VPN-SCE-00222 — Android and iOS stubs always succeed
- **WHEN** `from_args`, `apply_policy`, or `reset_policy` is called on Android or iOS
- **THEN** the call returns `Ok` without touching any OS firewall

#### Scenario: NYM-VPN-SCE-00223 — Applying a policy is logged
- **WHEN** `Firewall::apply_policy` is called with any policy
- **THEN** an info log `Applying firewall policy: <Display of policy>` is emitted before the backend is invoked

#### Scenario: NYM-VPN-SCE-00224 — Initial state and table id are not acted upon
- **WHEN** `Firewall::from_args` is called with `initial_state: InitialFirewallState::Blocked(..)`, any `allow_lan`, or (on Linux) any `table_id`
- **THEN** no backend reads those fields and no policy is applied until `apply_policy` is called

### Requirement: NYM-VPN-REQ-00071 — Firewall policies expose their components through uniform accessors
The system SHALL model network security as a `FirewallPolicy` enum with `Connecting`, `Connected`, and `Blocked` variants, and SHALL provide accessors that return empty or default values for variants that lack a field.
- **Implementation**: `FirewallPolicy::nym-vpn-core/crates/nym-firewall/src/lib.rs`
- **Implementation**: `FirewallPolicy.peer_endpoints::nym-vpn-core/crates/nym-firewall/src/lib.rs`
- **Implementation**: `FirewallPolicy.allowed_endpoints::nym-vpn-core/crates/nym-firewall/src/lib.rs`
- **Implementation**: `FirewallPolicy.tunnel::nym-vpn-core/crates/nym-firewall/src/lib.rs`
- **Implementation**: `FirewallPolicy.allowed_entry_tunnel_traffic::nym-vpn-core/crates/nym-firewall/src/lib.rs`
- **Implementation**: `FirewallPolicy.allowed_exit_tunnel_traffic::nym-vpn-core/crates/nym-firewall/src/lib.rs`
- **Implementation**: `FirewallPolicy.allow_lan::nym-vpn-core/crates/nym-firewall/src/lib.rs`
- **Implementation**: `FirewallPolicy.dns_config::nym-vpn-core/crates/nym-firewall/src/lib.rs`
- **Implementation**: `FirewallPolicy.redirect_interface::nym-vpn-core/crates/nym-firewall/src/lib.rs`

#### Scenario: NYM-VPN-SCE-00225 — Blocked policy has no peers, tunnel, or DNS configuration
- **WHEN** `peer_endpoints`, `tunnel`, and `dns_config` are called on a `Blocked` policy
- **THEN** they return an empty slice, `None`, and `None` respectively, while `allowed_endpoints` returns the `Blocked` variant's list

#### Scenario: NYM-VPN-SCE-00226 — Connected policy permits all in-tunnel traffic
- **WHEN** `allowed_entry_tunnel_traffic` or `allowed_exit_tunnel_traffic` is called on a `Connected` policy
- **THEN** both return `AllowedTunnelTraffic::All`, whereas a `Blocked` policy returns `AllowedTunnelTraffic::None` and a `Connecting` policy returns its own stored values

#### Scenario: NYM-VPN-SCE-00227 — Connecting policy without a tunnel interface
- **WHEN** `tunnel` is called on a `Connecting` policy whose `tunnel` field is `None`
- **THEN** `None` is returned and the `Display` output reads `Connecting to peers: ..., <Allowing|Blocking> LAN, interface: none. ...`

#### Scenario: NYM-VPN-SCE-00228 — Redirect interface is only meaningful on macOS
- **WHEN** `redirect_interface` is called on macOS
- **THEN** it returns the stored interface name for `Connecting` and `Connected` and `None` for `Blocked`

### Requirement: NYM-VPN-REQ-00072 — Network primitives are parsed, displayed, and queried consistently
The system SHALL represent endpoints as an IP socket address plus a `TransportProtocol`, SHALL parse transport protocol names case-insensitively, SHALL distinguish root-only and all-client allowances on Unix, and SHALL expose entry and exit tunnel metadata from a `TunnelInterface`.
- **Implementation**: `Endpoint::nym-vpn-core/crates/nym-firewall/src/net.rs`
- **Implementation**: `Endpoint.new::nym-vpn-core/crates/nym-firewall/src/net.rs`
- **Implementation**: `AllowedEndpoint::nym-vpn-core/crates/nym-firewall/src/net.rs`
- **Implementation**: `AllowedEndpoint.new::nym-vpn-core/crates/nym-firewall/src/net.rs`
- **Implementation**: `AllowedClients::nym-vpn-core/crates/nym-firewall/src/net.rs`
- **Implementation**: `AllowedClients.allow_all::nym-vpn-core/crates/nym-firewall/src/net.rs`
- **Implementation**: `TransportProtocol::nym-vpn-core/crates/nym-firewall/src/net.rs`
- **Implementation**: `TransportProtocolParseError::nym-vpn-core/crates/nym-firewall/src/net.rs`
- **Implementation**: `AllowedTunnelTraffic::nym-vpn-core/crates/nym-firewall/src/net.rs`
- **Implementation**: `AllowedTunnelTraffic.all::nym-vpn-core/crates/nym-firewall/src/net.rs`
- **Implementation**: `TunnelMetadata::nym-vpn-core/crates/nym-firewall/src/net.rs`
- **Implementation**: `TunnelInterface::nym-vpn-core/crates/nym-firewall/src/net.rs`
- **Implementation**: `TunnelInterface.exit_metadata::nym-vpn-core/crates/nym-firewall/src/net.rs`
- **Implementation**: `TunnelInterface.tunnel_interfaces::nym-vpn-core/crates/nym-firewall/src/net.rs`
- **Implementation**: `TunnelInterface.inner_metadatas::nym-vpn-core/crates/nym-firewall/src/net.rs`

#### Scenario: NYM-VPN-SCE-00229 — Endpoint is displayed as address slash protocol
- **WHEN** an `Endpoint` built from `Endpoint::new(1.2.3.4, 51820, TransportProtocol::Udp)` is formatted
- **THEN** the output is `1.2.3.4:51820/UDP`

#### Scenario: NYM-VPN-SCE-00230 — Transport protocol parsing
- **WHEN** `"udp"`, `"TCP"`, or `"sctp"` is parsed as a `TransportProtocol`
- **THEN** the first two yield `Udp` and `Tcp` respectively and the third fails with `TransportProtocolParseError` (`not a valid transport protocol`)

#### Scenario: NYM-VPN-SCE-00231 — Unix allowed clients
- **WHEN** `allow_all` is called on `AllowedClients::Root` and `AllowedClients::All`
- **THEN** it returns `false` and `true` respectively

#### Scenario: NYM-VPN-SCE-00232 — Two-interface tunnel exposes both interfaces
- **WHEN** a `TunnelInterface::Two { entry, exit }` is queried
- **THEN** `exit_metadata` returns `exit`, `tunnel_interfaces` returns `[entry.interface, exit.interface]`, and `inner_metadatas` returns `[entry, exit]`; for `TunnelInterface::One(m)` all three refer only to `m`

### Requirement: NYM-VPN-REQ-00073 — DNS servers are split into tunnel and non-tunnel sets
The system SHALL hold allowed DNS servers as two lists, tunnel DNS and non-tunnel DNS, and SHALL, when initialised from a single list, move every endpoint whose IP is classified as local by `nym_firewall_config::is_local_address` into the non-tunnel list.
- **Implementation**: `AllowedDns::nym-vpn-core/crates/nym-firewall/src/net.rs`
- **Implementation**: `AllowedDns.new::nym-vpn-core/crates/nym-firewall/src/net.rs`
- **Implementation**: `AllowedDns.new_with_tunnel_dns::nym-vpn-core/crates/nym-firewall/src/net.rs`
- **Implementation**: `AllowedDns.tunnel_dns::nym-vpn-core/crates/nym-firewall/src/net.rs`
- **Implementation**: `AllowedDns.non_tunnel_dns::nym-vpn-core/crates/nym-firewall/src/net.rs`

#### Scenario: NYM-VPN-SCE-00233 — Private resolver is moved out of the tunnel set
- **WHEN** `AllowedDns::new_with_tunnel_dns` receives `[192.168.1.1:53/UDP, 1.1.1.1:53/UDP]`
- **THEN** `non_tunnel_dns()` returns `[192.168.1.1:53/UDP]` and `tunnel_dns()` returns `[1.1.1.1:53/UDP]`

#### Scenario: NYM-VPN-SCE-00234 — Explicit constructor performs no reclassification
- **WHEN** `AllowedDns::new(tunnel, non_tunnel)` is called
- **THEN** the two lists are stored exactly as given, even if a private address appears in `tunnel`

#### Scenario: NYM-VPN-SCE-00235 — Non-tunnel DNS appears in the policy display
- **WHEN** a `Connecting` or `Connected` policy with non-empty `non_tunnel_dns` is formatted
- **THEN** the display contains `Allowing non-tunnel DNS: <comma-joined endpoints>`, or `none` when the list is empty; on macOS this is followed by `. Redirect interface: <Debug of Option<String>>`

#### Scenario: NYM-VPN-SCE-00236 — DNS configuration is compiled out on Android
- **WHEN** the crate is built for Android
- **THEN** `AllowedDns`, the `dns_config` policy fields, and `FirewallPolicy::dns_config` do not exist, and the policy display prints `Allowing non-tunnel DNS: none`

### Requirement: NYM-VPN-REQ-00074 — Linux backend manages a dedicated nftables table atomically
On Linux the system SHALL apply a policy by building a single netlink batch that recreates the `inet` table named `nym` with `input`, `output`, and `forward` chains defaulting to drop plus `prerouting`, `mangle`, and `nat` chains, SHALL send the batch and process every acknowledgement, SHALL then apply kernel sysctl hardening, and SHALL verify the table exists afterwards. Resetting SHALL remove the `nym` table via an add-then-delete batch so removal succeeds even when the table is absent.
- **Implementation**: `Firewall::nym-vpn-core/crates/nym-firewall/src/linux.rs`
- **Implementation**: `Firewall.apply_policy::nym-vpn-core/crates/nym-firewall/src/linux.rs`
- **Implementation**: `Firewall.reset_policy::nym-vpn-core/crates/nym-firewall/src/linux.rs`
- **Implementation**: `Firewall.send_and_process::nym-vpn-core/crates/nym-firewall/src/linux.rs`
- **Implementation**: `Firewall.send_and_process::nym-vpn-core/crates/nym-firewall/src/lib.rs`

#### Scenario: NYM-VPN-SCE-00237 — Table is verified after applying
- **WHEN** the batch is accepted but a subsequent `get_tables` query does not list `nym`
- **THEN** an error is logged and `apply_policy` returns `Error::NetfilterTableNotSetError`

#### Scenario: NYM-VPN-SCE-00238 — Kernel hardening for Connecting and Connected policies
- **WHEN** a `Connecting` policy is applied and `NYM_FIREWALL_DONT_SET_SRC_VALID_MARK` is unset or `0`
- **THEN** `/proc/sys/net/ipv4/conf/all/src_valid_mark` is written with `1`; and for `Connecting` or `Connected`, when `NYM_FIREWALL_DONT_SET_ARP_IGNORE` is unset or `0`, `/proc/sys/net/ipv4/conf/all/arp_ignore` is raised from `0` or `1` to `2` and left alone otherwise, with failures logged as errors rather than returned

#### Scenario: NYM-VPN-SCE-00239 — Reset when no table exists
- **WHEN** `reset_policy` is called before any policy was applied
- **THEN** the batch adds and then deletes the `nym` table and the call returns `Ok`

#### Scenario: NYM-VPN-SCE-00240 — Batch helper is exposed for split tunneling
- **WHEN** another crate calls `Firewall::send_and_process` with its own `FinalizedBatch`
- **THEN** the batch is sent over a fresh netfilter netlink socket and each expected sequence number is acknowledged before returning

### Requirement: NYM-VPN-REQ-00075 — Linux rules allow only the traffic each policy names and reject everything else
On Linux the system SHALL always permit loopback, DHCP client, and IPv6 NDP traffic; SHALL permit tunnel peer endpoints only for packets carrying `fwmark` and established replies; SHALL permit allowed endpoints restricted to UID 0 unless the endpoint's clients are `All`; SHALL in `Connecting` permit non-tunnel DNS servers restricted to UID 0 and in `Connected` permit them for any UID on every interface except the exit tunnel; SHALL reject all other outbound DNS on port 53 (UDP with ICMP port-unreachable, TCP with RST) after the endpoint allowances and before any tunnel or LAN allowances; SHALL permit in-tunnel traffic according to `AllowedTunnelTraffic`; and SHALL end the `output` and `forward` chains with an ICMP port-unreachable reject.
- **Implementation**: `Firewall.apply_policy::nym-vpn-core/crates/nym-firewall/src/linux.rs`
- **Implementation**: `AllowedTunnelTraffic::nym-vpn-core/crates/nym-firewall/src/net.rs`

#### Scenario: NYM-VPN-SCE-00241 — Connecting with restricted in-tunnel traffic
- **WHEN** a `Connecting` policy with `TunnelInterface::Two` sets `allowed_entry_tunnel_traffic` to `One(ep)` and `allowed_exit_tunnel_traffic` to `Two(a, b)`
- **THEN** the entry interface accepts only traffic to and from `ep`, the exit interface accepts only traffic to and from `a` and `b`, and `None` on either side produces no interface allowance at all

#### Scenario: NYM-VPN-SCE-00242 — Connected allows the whole tunnel and tunnel DNS
- **WHEN** a `Connected` policy is applied
- **THEN** every interface in `tunnel.inner_metadatas()` accepts inbound, outbound, and established forwarded traffic, tunnel DNS endpoints are accepted on the exit interface at port 53, and non-tunnel DNS endpoints are accepted only on interfaces other than the exit interface

#### Scenario: NYM-VPN-SCE-00243 — Root-only allowed endpoint
- **WHEN** an `AllowedEndpoint` with `AllowedClients::Root` appears in `allowed_endpoints` of a `Blocked` or `Connecting` policy
- **THEN** the accept rules match only sockets whose owner UID is `0`, while `AllowedClients::All` omits the UID check

#### Scenario: NYM-VPN-SCE-00244 — Tunnel IP is shielded when LAN is allowed
- **WHEN** `allow_lan` is `true` and the policy has a tunnel interface
- **THEN** inbound packets destined to each tunnel IP are dropped (CVE-2019-14899 mitigation) after the tunnel accept rules; `Connected` shields every interface in `tunnel.inner_metadatas()`, whereas `Connecting` shields only the exit tunnel's IPs

#### Scenario: NYM-VPN-SCE-00245 — Single-interface tunnel ignores the entry traffic setting
- **WHEN** a `Connecting` policy has `TunnelInterface::One(m)` and `allowed_entry_tunnel_traffic` differs from `allowed_exit_tunnel_traffic`
- **THEN** rules for `m.interface` are generated from `allowed_exit_tunnel_traffic` only and `allowed_entry_tunnel_traffic` has no effect

### Requirement: NYM-VPN-REQ-00076 — Linux split tunneling marks excluded traffic and routes it outside the tunnel
On Linux the system SHALL, when an excluded `CGroup2` is configured and the `cgroup2` feature is enabled, or otherwise when a `net_cls` id is configured, mark packets from those processes with `SPLIT_TUNNEL_MARK` as connection-tracking mark and `fwmark` as packet mark; SHALL bridge sockets already carrying `fwmark` via `SO_MARK` into the same connection mark; SHALL accept marked connections in all filter chains; SHALL masquerade marked traffic on non-loopback interfaces; and in the `Connected` state SHALL add a single `nat`-chain drop rule matching marked traffic whose output interface equals every tunnel interface simultaneously (effective only for `TunnelInterface::One`) and SHALL re-mark marked inbound traffic arriving on none of the tunnel interfaces.
- **Implementation**: `Firewall::nym-vpn-core/crates/nym-firewall/src/linux.rs`
- **Implementation**: `FirewallArguments::nym-vpn-core/crates/nym-firewall/src/lib.rs`

#### Scenario: NYM-VPN-SCE-00246 — No cgroup configured
- **WHEN** neither `excluded_cgroup2` nor `net_cls` is set
- **THEN** a warning `no cgroups, skipping add_split_tunneling_rules` is logged and no split-tunnel marking rules are added

#### Scenario: NYM-VPN-SCE-00247 — cgroup v2 selector
- **WHEN** `excluded_cgroup2` is `Some` and the `cgroup2` feature is enabled
- **THEN** the mangle rule matches `socket cgroupv2 level 1 == <cgroup inode>`; otherwise, when `net_cls` is `Some`, the rule matches `meta cgroup == <net_cls>`

#### Scenario: NYM-VPN-SCE-00248 — Allow-all peer endpoint doubles as a bypass
- **WHEN** a peer endpoint's clients are `AllowedClients::All`
- **THEN** outbound packets to that endpoint are given `SPLIT_TUNNEL_MARK` and `fwmark` in the mangle chain so a local non-root proxy can reach it

#### Scenario: NYM-VPN-SCE-00249 — Loopback lookup failure
- **WHEN** the interface name `lo` (or any tunnel interface name) cannot be resolved to an index
- **THEN** rule generation fails with `Error::LookupIfaceIndexError(<name>, <nix error>)` and no batch is sent

#### Scenario: NYM-VPN-SCE-00250 — Tunnel DNS is exempt from split-tunnel marking
- **WHEN** cgroup marking is active and a `Connected` policy has non-empty `dns_config.tunnel_dns()`
- **THEN** for each tunnel DNS endpoint an accept rule for port 53 on the exit interface is added to the `mangle` chain before the cgroup marking rule, so DNS from excluded processes is not marked

### Requirement: NYM-VPN-REQ-00077 — macOS backend manages a pf anchor and restores prior pf state on reset
On macOS the system SHALL, on every `apply_policy`, enable pf while remembering whether it was already enabled, set the `skip` flag on `lo0`, ensure `nym` scrub and filter anchors exist (plus a NAT anchor when the workaround is active), and replace the anchor's rule sets with a scrub rule, the generated filter rules terminated by a quick return-drop for outbound traffic followed by a quick drop-all, and either NAT rules or an empty NAT set; and on `reset_policy` SHALL flush all rule sets, remove all anchors, clear the `lo0` skip flag, and re-enable or disable pf to match the remembered state, running every step and returning the first error encountered.
- **Implementation**: `Firewall::nym-vpn-core/crates/nym-firewall/src/macos.rs`
- **Implementation**: `Firewall.apply_policy::nym-vpn-core/crates/nym-firewall/src/macos.rs`
- **Implementation**: `Firewall.reset_policy::nym-vpn-core/crates/nym-firewall/src/macos.rs`

#### Scenario: NYM-VPN-SCE-00251 — pf was disabled before the first policy
- **WHEN** pf is disabled when the first `apply_policy` runs and `reset_policy` is later called
- **THEN** pf is enabled for the duration of the policy and disabled again on reset, and a second reset without an intervening apply leaves pf untouched

#### Scenario: NYM-VPN-SCE-00252 — NAT workaround on affected macOS versions
- **WHEN** the running macOS version satisfies `14.6 <= version < 15.1` and a `Connected` or tunnel-bearing `Connecting` policy is applied without a redirect interface
- **THEN** NAT rules are installed that exempt `lo0`, LAN and multicast nets, peer IPs, allowed endpoint IPs, and tunnel interfaces, and masquerade all remaining traffic to the exit tunnel IPs; a `Connected` policy additionally gains a quick `route-to <exit interface>` pass rule

#### Scenario: NYM-VPN-SCE-00253 — NAT workaround on unaffected versions
- **WHEN** the running macOS version is outside `[14.6, 15.1)`
- **THEN** no NAT anchor is added and the anchor's NAT and redirect rule sets are set to empty

#### Scenario: NYM-VPN-SCE-00254 — Reset step failure does not skip later steps
- **WHEN** flushing rules fails during `reset_policy`
- **THEN** anchor removal, loopback flag clearing, and pf state restoration still run and the flush error is returned

### Requirement: NYM-VPN-REQ-00078 — macOS flushes stale pf connection states after each policy change
On macOS the system SHALL, after installing rules, enumerate pf states and kill those no longer permitted by the new policy, SHALL keep states involving loopback, remote port 5353 (mDNS), configured non-tunnel DNS servers, LAN destinations when `allow_lan` is set, and allowed endpoints, SHALL kill every remaining state when the policy has no peer endpoints or no tunnel interface, SHALL keep a non-tunnel state only when every configured peer endpoint has that state's remote address and protocol, SHALL keep in-tunnel states allowed by `AllowedTunnelTraffic` unless the redirect interface changed since the previous policy, and SHALL log rather than propagate any failure to enumerate or kill states.
- **Implementation**: `Firewall.apply_policy::nym-vpn-core/crates/nym-firewall/src/macos.rs`
- **Implementation**: `AllowedTunnelTraffic.all::nym-vpn-core/crates/nym-firewall/src/net.rs`

#### Scenario: NYM-VPN-SCE-00255 — No peer endpoints
- **WHEN** the new policy has no peer endpoints and a state is not covered by any keep exception
- **THEN** the state is killed

#### Scenario: NYM-VPN-SCE-00256 — In-tunnel state under restricted traffic
- **WHEN** a state's local address belongs to the exit tunnel and the policy's exit traffic is `One(ep)`
- **THEN** the state is killed only if its remote address differs from `ep.address`; under `All` it is kept and under `None` it is killed

#### Scenario: NYM-VPN-SCE-00257 — Split tunneling toggled
- **WHEN** the new policy's `redirect_interface` differs from the previously applied policy's
- **THEN** all in-tunnel states are treated as non-tunnel traffic and killed unless destined for a peer endpoint

#### Scenario: NYM-VPN-SCE-00258 — Unparseable state
- **WHEN** a pf state's addresses or protocol cannot be read
- **THEN** the state is kept

### Requirement: NYM-VPN-REQ-00079 — macOS split tunneling redirects exit traffic to another interface
On macOS the system SHALL, when a `Connected` policy, or a `Connecting` policy that has a tunnel interface, names a `redirect_interface`, enable IPv4 and IPv6 forwarding via `sysctl`, pass inbound traffic on the exit tunnel interface without state, pass outbound traffic on the redirect interface with state, and route all remaining outbound traffic to the redirect interface, while skipping the NAT masquerade workaround.
- **Implementation**: `Firewall.apply_policy::nym-vpn-core/crates/nym-firewall/src/macos.rs`
- **Implementation**: `FirewallPolicy.redirect_interface::nym-vpn-core/crates/nym-firewall/src/lib.rs`

#### Scenario: NYM-VPN-SCE-00259 — Connecting with redirect and restricted exit traffic
- **WHEN** a `Connecting` policy has a redirect interface and `allowed_exit_tunnel_traffic` is not `All`
- **THEN** a warning `Split tunneling does not respect the 'allowed tunnel traffic' setting` is logged and the split-tunnel rules are installed regardless, with the entry tunnel still governed by `allowed_entry_tunnel_traffic`

#### Scenario: NYM-VPN-SCE-00260 — Forwarding sysctl fails
- **WHEN** `net.inet.ip.forwarding` or `net.inet6.ip6.forwarding` cannot be set
- **THEN** an error is logged and rule installation continues

#### Scenario: NYM-VPN-SCE-00261 — Redirect active suppresses NAT
- **WHEN** the NAT workaround would otherwise apply and `redirect_interface` is `Some`
- **THEN** a debug log `Skipping NAT masquerade because split tunneling is active` is emitted and the NAT rule set is empty

### Requirement: NYM-VPN-REQ-00080 — LAN access is granted only when the policy allows it
The system SHALL, when `allow_lan` is `true`, permit traffic to and from every network in `ALLOWED_LAN_NETS`, permit outbound traffic to `ALLOWED_LAN_MULTICAST_NETS`, and permit DHCPv4 server responses and requests; and SHALL install the DNS block before the LAN allowance so DNS cannot leak to LAN resolvers.
- **Implementation**: `FirewallPolicy.allow_lan::nym-vpn-core/crates/nym-firewall/src/lib.rs`
- **Implementation**: `Firewall.apply_policy::nym-vpn-core/crates/nym-firewall/src/linux.rs`
- **Implementation**: `Firewall.apply_policy::nym-vpn-core/crates/nym-firewall/src/macos.rs`

#### Scenario: NYM-VPN-SCE-00262 — Blocked with LAN allowed on macOS
- **WHEN** a `Blocked` policy with `allow_lan: true` is applied on macOS
- **THEN** the port 53 block rules are added and then the LAN allow rules; with `allow_lan: false` neither set is added because the trailing drop-all covers everything

#### Scenario: NYM-VPN-SCE-00263 — Blocked with LAN allowed on Linux
- **WHEN** a `Blocked` policy with `allow_lan: true` is applied on Linux
- **THEN** allowed endpoints are accepted, port 53 is rejected, LAN and multicast nets are accepted, DHCP server rules are added, and the chains end with the ICMP port-unreachable reject

#### Scenario: NYM-VPN-SCE-00264 — LAN disallowed
- **WHEN** any policy has `allow_lan: false`
- **THEN** no `ALLOWED_LAN_NETS` or multicast allowances are installed and LAN-destined traffic falls through to the terminal reject or drop

### Requirement: NYM-VPN-REQ-00081 — Backend errors are surfaced through the platform Error type
The system SHALL re-export the selected backend's `Error` as `nym_firewall::Error`, SHALL on Linux distinguish netlink open, send, receive, and processing failures, a missing table, and an interface lookup failure carrying the interface name, SHALL on macOS surface `pfctl::Error` directly, and SHALL define `FirewallPolicyError::Generic` (`failed to set firewall policy`) for callers reporting policy failures.
- **Implementation**: `Error::nym-vpn-core/crates/nym-firewall/src/linux.rs`
- **Implementation**: `Error::nym-vpn-core/crates/nym-firewall/src/android.rs`
- **Implementation**: `Error::nym-vpn-core/crates/nym-firewall/src/ios.rs`
- **Implementation**: `FirewallPolicyError::nym-vpn-core/crates/nym-firewall/src/lib.rs`

#### Scenario: NYM-VPN-SCE-00265 — Netlink socket cannot be opened
- **WHEN** `mnl::Socket::new(Bus::Netfilter)` fails on Linux
- **THEN** `apply_policy` or `reset_policy` returns `Error::NetlinkOpenError` wrapping the `io::Error`

#### Scenario: NYM-VPN-SCE-00266 — Netlink acknowledgement reports an error
- **WHEN** the kernel replies to a batch message with an error
- **THEN** the call returns `Error::ProcessNetlinkError` and later batch messages are not processed

#### Scenario: NYM-VPN-SCE-00267 — Stub error type on mobile
- **WHEN** the Android or iOS `Error` is displayed
- **THEN** the message is `unknown Android Firewall error` or `unknown iOS Firewall error` respectively, and no code path in those backends actually produces it

#### Scenario: NYM-VPN-SCE-00268 — Receive failure during batch processing
- **WHEN** reading acknowledgements from the netlink socket fails inside `Firewall::send_and_process`
- **THEN** the call returns `Error::NetlinkSendError`, and `Error::NetlinkRecvError` is returned only when the `get_tables` reply cannot be read during table verification

#### Scenario: NYM-VPN-SCE-00269 — Windows-only locked variant
- **WHEN** the crate is built for Windows
- **THEN** `FirewallPolicyError` additionally has `Locked(Option<BlockingApplication>)` (`an application prevented the firewall policy from being set`) and `BlockingApplication { name, pid }` is exported


### Requirement: NYM-VPN-REQ-00453 — Linux split-tunnel exclusion prefers a probed cgroup v2 controller with fallback to legacy net_cls v1
The system SHALL manage the set of PIDs excluded from the VPN tunnel on Linux through a `PidManager` that, when the `cgroup2` feature is enabled, opens or creates a cgroup v2 "nym-exclusions" child cgroup and verifies kernel/nftables support for it with a dry-run netlink batch before committing to it, and SHALL otherwise (or on failure) fall back to a legacy cgroup v1 net_cls "nym-exclusions" child cgroup assigned a fixed classid.
- **Implementation**: `PidManager::nym-vpn-core/crates/nym-split-tunnel/src/linux/mod.rs`
- **Implementation**: `PidManager.new_inner::nym-vpn-core/crates/nym-split-tunnel/src/linux/mod.rs`
- **Implementation**: `PidManager.new_cgroup2::nym-vpn-core/crates/nym-split-tunnel/src/linux/mod.rs`
- **Implementation**: `PidManager.new_cgroup1::nym-vpn-core/crates/nym-split-tunnel/src/linux/mod.rs`
- **Implementation**: `assert_nft_supports_cgroup2::nym-vpn-core/crates/nym-split-tunnel/src/linux/mod.rs`
- **Implementation**: `PidManager.remove::nym-vpn-core/crates/nym-split-tunnel/src/linux/mod.rs`
- **Implementation**: `PidManager.clear::nym-vpn-core/crates/nym-split-tunnel/src/linux/mod.rs`

#### Scenario: NYM-VPN-SCE-01508 — cgroup v2 is only used after a passing nftables capability probe
- **WHEN** `PidManager::new_inner` runs with the `cgroup2` feature enabled
- **THEN** it creates or opens the cgroup v2 "nym-exclusions" child under the root cgroup2, then calls `assert_nft_supports_cgroup2`, which builds a self-deleting nftables batch containing a `socket cgroupv2 level 1 == <cgroup inode>` rule and sends it via `nym_firewall::Firewall::send_and_process`; only if that batch is accepted does `PidManager` select the cgroup v2 backend

#### Scenario: NYM-VPN-SCE-01509 — Failure falls back to cgroup v1 net_cls
- **WHEN** cgroup v2 setup or the nftables capability probe fails (for example on a pre-5.13 kernel), or the `cgroup2` feature is disabled at build time
- **THEN** `PidManager` creates or opens a cgroup v1 net_cls "nym-exclusions" child cgroup and assigns it `NET_CLS_CLASSID` (`0x4d9f42`) via `set_net_cls_id`; a warning is logged that cgroups v1 is deprecated, and `PidManager::is_supported` only returns `false` if both the v2 and v1 attempts failed

#### Scenario: NYM-VPN-SCE-01510 — PIDs are removed by re-parenting, and clearing drains iteratively
- **WHEN** `PidManager::remove` is called for a PID
- **THEN** because cgroups expose no direct "remove membership" operation, the PID is instead added back to the root cgroup (v1 or v2), which implicitly detaches it from the exclusion child cgroup; `PidManager::clear` repeats list-then-remove until `list()` returns empty, since membership changes one PID at a time

### Requirement: NYM-VPN-REQ-00454 — nym-cgroup exposes directory-backed v1 and v2 cgroup primitives for exclusion membership
The system SHALL provide, via the `nym-cgroup` crate, handles for cgroup v1 net_cls and cgroup v2 directories that locate or mount the controller filesystem, create or open a named child cgroup, and manage PID membership by reading and writing that cgroup's `cgroup.procs` file.
- **Implementation**: `CGroup1::nym-vpn-core/crates/nym-cgroup/src/v1.rs`
- **Implementation**: `CGroup1.open_root::nym-vpn-core/crates/nym-cgroup/src/v1.rs`
- **Implementation**: `CGroup1.create_or_open_child::nym-vpn-core/crates/nym-cgroup/src/v1.rs`
- **Implementation**: `CGroup1.add_pid::nym-vpn-core/crates/nym-cgroup/src/v1.rs`
- **Implementation**: `CGroup1.list_pids::nym-vpn-core/crates/nym-cgroup/src/v1.rs`
- **Implementation**: `CGroup2::nym-vpn-core/crates/nym-cgroup/src/v2.rs`
- **Implementation**: `CGroup2.open::nym-vpn-core/crates/nym-cgroup/src/v2.rs`
- **Implementation**: `CGroup2.inode::nym-vpn-core/crates/nym-cgroup/src/v2.rs`
- **Implementation**: `find_net_cls_mount::nym-vpn-core/crates/nym-cgroup/src/lib.rs`

#### Scenario: NYM-VPN-SCE-01511 — v1 root is located via /proc/mounts or freshly mounted
- **WHEN** `CGroup1::open_root` runs and `find_net_cls_mount` finds no existing net_cls mount by scanning `/proc/mounts`
- **THEN** it creates (if missing) and mounts a net_cls cgroup filesystem at the path from `NYM_NET_CLS_MOUNT_DIR` or `DEFAULT_NET_CLS_DIR` before opening it; when a mount is already found, that discovered path is opened directly instead

#### Scenario: NYM-VPN-SCE-01512 — v2 handle records its own inode for nftables matching
- **WHEN** `CGroup2::open` opens a cgroup2 directory
- **THEN** it stats the directory and stores its inode number, exposed via `CGroup2::inode`, which is the same value used as the match target of `socket cgroupv2 level 1 ==` nftables rules elsewhere in the system

#### Scenario: NYM-VPN-SCE-01513 — PID membership is plain cgroup.procs file I/O
- **WHEN** `CGroup1::add_pid`/`CGroup2::add_pid` or `list_pids` are called
- **THEN** a PID is added by writing its decimal string representation to the already-open `cgroup.procs` file descriptor, and listing seeks that file back to the start and parses one PID per line, silently skipping any line that fails to parse

### Requirement: NYM-VPN-REQ-00455 — nym-exclude is a setuid launcher that joins the exclusion cgroup(s) before dropping privileges
The system SHALL provide `nym-exclude`, a setuid-root Linux binary that adds its own PID to the split-tunnel exclusion cgroup(s) before dropping root privileges to the invoking user's real UID/GID and exec'ing the requested program, so the launched program and its future children inherit both the cgroup membership and the non-root identity.
- **Implementation**: `run::nym-vpn-core/crates/nym-exclude/src/linux.rs`
- **Implementation**: `exclude::nym-vpn-core/crates/nym-exclude/src/linux.rs`
- **Implementation**: `add_to_cgroups_v1_if_exists::nym-vpn-core/crates/nym-exclude/src/linux.rs`
- **Implementation**: `main::nym-vpn-core/crates/nym-exclude/src/main.rs`

#### Scenario: NYM-VPN-SCE-01514 — cgroup2 builds join both cgroup versions best-effort
- **WHEN** `nym-exclude` is built with the `cgroup2` feature
- **THEN** `exclude` adds the current PID to the cgroup v2 "nym-exclusions" child and unconditionally also attempts to add it to the legacy cgroup v1 net_cls "nym-exclusions" child if one is mounted; the v1 attempt's failure is only reported to stderr when the cgroup v2 attempt also failed, and the overall outcome returned is the cgroup v2 result

#### Scenario: NYM-VPN-SCE-01515 — privileges are dropped only after cgroup membership is set
- **WHEN** `run` executes
- **THEN** it calls `exclude` for the current PID first, then `setuid` to the real UID and `setgid` to the real GID, and only then `execvp`s the target program, guaranteeing the excluded program never runs with root privileges while still being tunnel-excluded from the moment it starts

#### Scenario: NYM-VPN-SCE-01516 — missing program argument prints usage without touching cgroups
- **WHEN** `nym-exclude` is invoked with no `COMMAND` argument
- **THEN** `main` prints a `Usage: <program> COMMAND [ARGS]` message to stderr and exits with status 1 before any cgroup is touched

### Requirement: NYM-VPN-REQ-00456 — macOS split tunneling redirects per-process traffic itself via a captured utun, independent of the pf redirect rules
The system SHALL, on macOS, create a dedicated split-tunnel utun interface with fixed IPv4/IPv6 addresses, capture its outbound traffic with a `pktap` libpcap device that reports the owning process ID per packet, classify each packet by that process's exclusion status, and reinject it — after rewriting its IP source/destination and recalculating TCP/UDP/IP checksums — onto a raw BPF device bound to either the default interface or the VPN interface; this redirection is separate from, and independent of, the `pf` `route-to`/pass rules the firewall installs for `redirect_interface`.
- **Implementation**: `create_split_tunnel::nym-vpn-core/crates/nym-split-tunnel/src/macos/tun.rs`
- **Implementation**: `redirect_packets::nym-vpn-core/crates/nym-split-tunnel/src/macos/tun.rs`
- **Implementation**: `capture_outbound_packets::nym-vpn-core/crates/nym-split-tunnel/src/macos/tun.rs`
- **Implementation**: `run_egress_task::nym-vpn-core/crates/nym-split-tunnel/src/macos/tun.rs`
- **Implementation**: `run_ingress_task::nym-vpn-core/crates/nym-split-tunnel/src/macos/tun.rs`
- **Implementation**: `classify_and_send::nym-vpn-core/crates/nym-split-tunnel/src/macos/tun.rs`
- **Implementation**: `PktapCodec.decode::nym-vpn-core/crates/nym-split-tunnel/src/macos/tun.rs`

#### Scenario: NYM-VPN-SCE-01517 — outbound packets are classified per-process and reinjected on the chosen interface
- **WHEN** a packet leaving the split-tunnel utun is captured via the `pktap` pseudo-device, which embeds the owning process's PID in a `pktap_header`
- **THEN** `classify_and_send` resolves a routing decision (`DefaultInterface`, `VpnTunnel`, or `RouteBySourceIp` — resolved by comparing the packet's own IP source address against the VPN interface's address) and, unless the decision is `Drop`, rewrites the packet's IP source/destination and TCP/UDP/IP checksums before writing it out on the BPF device for the chosen physical interface

#### Scenario: NYM-VPN-SCE-01518 — inbound packets are filtered before being redirected back into the tunnel
- **WHEN** a packet arrives on the default interface's BPF read handle
- **THEN** it is dropped if its destination already equals the split-tunnel utun's own address or its source address falls in a LAN/multicast range; otherwise its destination is rewritten to the VPN interface's address, checksums are fixed up, and it is written into the split-tunnel utun for delivery back into the VPN interface

### Requirement: NYM-VPN-REQ-00457 — macOS split tunneling determines process exclusion via Endpoint Security fork/exec/exit tracking with responsible-process attribution
The system SHALL, on macOS, maintain per-process exclusion and hybrid-routing state by subscribing to Endpoint Security `NOTIFY_EXEC`, `NOTIFY_FORK`, and `NOTIFY_EXIT` events, matching each process's own executable path and its ES "responsible" process's path against the configured exclude/hybrid path sets, inheriting exclusion (but never hybrid status) across forks, and requiring both Full Disk Access and macOS 11.0.0 or later.
- **Implementation**: `ProcessMonitor.spawn::nym-vpn-core/crates/nym-split-tunnel/src/macos/process.rs`
- **Implementation**: `InnerProcessStates.handle_fork::nym-vpn-core/crates/nym-split-tunnel/src/macos/process.rs`
- **Implementation**: `InnerProcessStates.handle_exec::nym-vpn-core/crates/nym-split-tunnel/src/macos/process.rs`
- **Implementation**: `InnerProcessStates.handle_exit::nym-vpn-core/crates/nym-split-tunnel/src/macos/process.rs`
- **Implementation**: `ProcessInfo.is_excluded::nym-vpn-core/crates/nym-split-tunnel/src/macos/process.rs`
- **Implementation**: `ProcessInfo.is_hybrid::nym-vpn-core/crates/nym-split-tunnel/src/macos/process.rs`
- **Implementation**: `has_full_disk_access::nym-vpn-core/crates/nym-split-tunnel/src/macos/process.rs`

#### Scenario: NYM-VPN-SCE-01519 — exclusion is inherited by forked children, hybrid status is not
- **WHEN** a `NOTIFY_FORK` event arrives for a child of a tracked parent process
- **THEN** the child's process info is cloned from the parent, retaining `excluded_by_paths`, but with `hybrid_by_paths` cleared, so hybrid routing must be re-established by a subsequent exec rather than inherited across forks; an unknown parent PID is logged as an error and the child defaults to fully included

#### Scenario: NYM-VPN-SCE-01520 — matching via the responsible process catches indirectly-launched helpers
- **WHEN** a `NOTIFY_EXEC` event's own executable path is not in the configured exclude or hybrid path sets, but the path of the process ES reports as "responsible" for it is
- **THEN** the process is still marked excluded (or hybrid) via `responsible_exec_path`; a process is only ever reported as hybrid when its excluded-path set is empty, since `ProcessInfo::is_hybrid` gives exclusion precedence over hybrid routing

#### Scenario: NYM-VPN-SCE-01521 — monitor startup is gated on OS version and Full Disk Access
- **WHEN** `ProcessMonitor::spawn` runs on a macOS version older than 11.0.0, or Endpoint Security client creation fails with "not permitted"
- **THEN** it fails with `UnsupportedMacosVersion` or `NeedFullDiskPermissions` respectively, without subscribing to any ES events; `has_full_disk_access`, used to probe this ahead of time, returns `false` for the same "not permitted" condition instead of propagating an error
