# secure-dns

## Purpose

Secure internal DNS covers how the NymVPN client resolves its **own** infrastructure
domains — the API and RPC endpoints it must reach to establish a tunnel — over
encrypted transports (DNS-over-HTTPS and DNS-over-TLS) so that plaintext DNS
injection cannot prevent connection. This is distinct from the system DNS applied to
the user's tunnelled traffic (see `core-nym-dns`): here the concern is resolving
Nym's own domains, and allowing those addresses through the firewall while the tunnel
is still being built.

The resolver mechanism itself (`HickoryDnsResolver`, the static fallback table, the
overall timeout, the system-resolver swap) lives in the upstream `nym-http-api-client`
crate. This spec captures the behaviour that is owned by `nym-vpn-client`: the default
secure nameserver set it configures, how it chooses between default and user-provided
DNS, that internal API access is routed through the shared hardened HTTP client, and
how internal DNS and API endpoints are permitted through the firewall during
connection setup.

## Requirements

### Requirement: NYM-VPN-REQ-00497 — Default internal DNS uses DoH/DoT over Cloudflare and Quad9, IPv4 only
The system SHALL provide a default internal DNS server set consisting of Cloudflare
(`1.1.1.1`, `1.0.0.1`) and Quad9 (`9.9.9.9`, `149.112.112.112`), each reachable over
both DNS-over-TLS and DNS-over-HTTPS, and SHALL exclude IPv6 nameserver addresses from
this default set because hosts without working IPv6 select IPv6 nameservers and fail
lookups at a significantly higher rate.
- **Implementation**: `DEFAULT_DNS_SERVERS_CONFIG::nym-vpn-core/crates/nym-vpn-lib/src/lib.rs`

#### Scenario: NYM-VPN-SCE-01614 — Default set is built from Quad9 and Cloudflare over DoT and DoH
- **WHEN** the default internal DNS configuration is constructed
- **THEN** it contains Quad9 and Cloudflare nameservers with both TLS and HTTPS entries

#### Scenario: NYM-VPN-SCE-01615 — IPv6 nameservers are excluded
- **WHEN** the default internal DNS configuration is filtered
- **THEN** only IPv4 nameserver addresses remain

### Requirement: NYM-VPN-REQ-00498 — Resolver configuration selects default or user-provided DNS servers
The system SHALL derive the internal resolver's nameserver list from a `DnsOptions`
value: `Default` yields the default secure set; `Custom` with a non-empty list yields
those user-provided servers (over UDP and TCP); `Custom` with an empty list falls back
to the default set. The system SHALL retain IPv6 nameservers in the result only when
IPv6 is enabled.
- **Implementation**: `TunnelSettings.resolver_config::nym-vpn-core/crates/nym-vpn-lib/src/tunnel_state_machine/mod.rs`
- **Implementation**: `DnsOptions::nym-vpn-core/crates/nym-vpn-lib/src/tunnel_state_machine/mod.rs`

#### Scenario: NYM-VPN-SCE-01616 — Default option uses the secure default set
- **WHEN** `resolver_config` is evaluated with `DnsOptions::Default`
- **THEN** the resolver is configured with the default Cloudflare/Quad9 DoT/DoH set

#### Scenario: NYM-VPN-SCE-01617 — Custom option with servers uses them
- **WHEN** `resolver_config` is evaluated with `DnsOptions::Custom` holding one or more addresses
- **THEN** the resolver is configured with those addresses over UDP and TCP

#### Scenario: NYM-VPN-SCE-01618 — Empty custom option falls back to defaults
- **WHEN** `resolver_config` is evaluated with `DnsOptions::Custom` holding no addresses
- **THEN** the resolver falls back to the default secure set

#### Scenario: NYM-VPN-SCE-01619 — IPv6 nameservers require IPv6 enabled
- **WHEN** the configured servers include an IPv6 address and IPv6 is disabled
- **THEN** that address is removed from the resolver configuration

### Requirement: NYM-VPN-REQ-00499 — Internal API access uses the shared hardened HTTP client
The system SHALL build its Nym API clients through the `nym-http-api-client` client
(which carries the secure internal resolver) rather than issuing internal API requests
with a bare HTTP client, so that internal lookups are not diverted to the plaintext
system resolver.
- **Implementation**: `fronted_http_client::nym-vpn-core/crates/nym-vpn-api-client/src/fronted_http_client.rs`

#### Scenario: NYM-VPN-SCE-01620 — VPN API client is constructed from the hardened client builder
- **WHEN** a VPN API client is created for a set of API URLs
- **THEN** it is built via the `nym-http-api-client` `ClientBuilder`, carrying the secure resolver, rather than a directly constructed bare HTTP client

### Requirement: NYM-VPN-REQ-00500 — Internal DNS and resolved API endpoints are permitted through the firewall during connection setup
The system SHALL, while establishing a tunnel, add the default DNS server endpoints and
the resolved API endpoint addresses to the connecting-state firewall exceptions, so that
internal DNS lookups and API requests can complete before the tunnel carries traffic.
- **Implementation**: `TunnelSettings.allowed_default_dns_endpoints::nym-vpn-core/crates/nym-vpn-lib/src/tunnel_state_machine/mod.rs`
- **Implementation**: `resolved_api_endpoints::nym-vpn-core/crates/nym-vpn-lib/src/tunnel_state_machine/states/connecting_state.rs`

#### Scenario: NYM-VPN-SCE-01621 — Default DNS endpoints are allowed while connecting
- **WHEN** the connecting-state firewall policy is assembled
- **THEN** the default DNS server endpoints are included in the allowed set

#### Scenario: NYM-VPN-SCE-01622 — Resolved API endpoints are allowed while connecting
- **WHEN** the internal API domains have been resolved during connection setup
- **THEN** their socket addresses are recorded and included in the connecting-state firewall exceptions
