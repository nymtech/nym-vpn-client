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
secure nameserver set it configures, that the internal resolver keeps that set whatever
the user's DNS option, that internal API access is routed through the shared hardened HTTP client, and
how internal DNS and API endpoints are permitted through the firewall during
connection setup.

## Requirements

### Requirement: NYM-VPN-REQ-00497 — Default internal DNS uses DoH/DoT over Cloudflare, adds Quad9 where it is available, IPv4 only
The system SHALL provide a default internal DNS server set consisting of Cloudflare
(`1.1.1.1`, `1.0.0.1`) over both DNS-over-TLS and DNS-over-HTTPS, SHALL add Quad9
(`9.9.9.9`, `149.112.112.112`) over both transports only while Quad9 is available (the
`enable_quad9` default DNS setting is on, and neither the last known user country nor
the exit gateway country is France), and SHALL exclude IPv6 nameserver addresses from
this default set because hosts without working IPv6 select IPv6 nameservers and fail
lookups at a significantly higher rate.
- **Implementation**: `DefaultDnsServers::nym-vpn-core/crates/nym-vpn-lib/src/default_dns_servers.rs`
- **Implementation**: `DefaultDnsServers.update::nym-vpn-core/crates/nym-vpn-lib/src/default_dns_servers.rs`

#### Scenario: NYM-VPN-SCE-01614 — Default set is built from Quad9 and Cloudflare over DoT and DoH while Quad9 is available
- **WHEN** the default internal DNS configuration is constructed while Quad9 is available
- **THEN** it contains Quad9 and Cloudflare nameservers with both TLS and HTTPS entries

#### Scenario: NYM-VPN-SCE-01683 — Quad9 is left out when the user or the exit gateway is in France
- **WHEN** `enable_quad9` is on and the last known user country or the exit gateway country is `FR`
- **THEN** the default set contains only the Cloudflare TLS and HTTPS entries

#### Scenario: NYM-VPN-SCE-01684 — Quad9 is left out when the setting is off
- **WHEN** the `enable_quad9` default DNS setting is off
- **THEN** the default set contains only the Cloudflare TLS and HTTPS entries

#### Scenario: NYM-VPN-SCE-01615 — IPv6 nameservers are excluded
- **WHEN** the default internal DNS configuration is filtered
- **THEN** only IPv4 nameserver addresses remain

### Requirement: NYM-VPN-REQ-00498 — The internal resolver uses the default set whatever the DNS option
The system SHALL configure the shared internal resolver (`HickoryDnsResolver` from
`nym-http-api-client`) with the default internal DNS server set when the tunnel state
machine starts and again each time that set changes, and SHALL NOT configure it with
the user's custom DNS servers: a `DnsOptions::Custom` list sets only the DNS for
tunnelled traffic (the local DNS forwarder, or on Android the tunnel's DNS servers; see
`core-nym-dns`).
- **Implementation**: `SharedState.apply_default_dns_servers::nym-vpn-core/crates/nym-vpn-lib/src/tunnel_state_machine/mod.rs`
- **Implementation**: `SharedState.update_default_dns_servers::nym-vpn-core/crates/nym-vpn-lib/src/tunnel_state_machine/mod.rs`
- **Implementation**: `DnsOptions::nym-vpn-core/crates/nym-vpn-lib/src/tunnel_state_machine/mod.rs`

#### Scenario: NYM-VPN-SCE-01616 — Default option uses the secure default set
- **WHEN** the DNS option is `DnsOptions::Default`
- **THEN** the internal resolver is configured with the default secure set

#### Scenario: NYM-VPN-SCE-01685 — Custom DNS servers do not reach the internal resolver
- **WHEN** the DNS option is `DnsOptions::Custom` holding one or more servers
- **THEN** the internal resolver keeps the default secure set, and the custom servers are used only for the DNS of tunnelled traffic

#### Scenario: NYM-VPN-SCE-01686 — A new default set is applied to the internal resolver
- **WHEN** a new user country or exit gateway country changes whether Quad9 is available
- **THEN** the internal resolver is configured with the new default set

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
- **Implementation**: `DnsOptionsResolver.allowed_default_dns_endpoints::nym-vpn-core/crates/nym-vpn-lib/src/tunnel_state_machine/dns_options_resolver.rs`
- **Implementation**: `resolved_api_endpoints::nym-vpn-core/crates/nym-vpn-lib/src/tunnel_state_machine/states/connecting_state.rs`

#### Scenario: NYM-VPN-SCE-01621 — Default DNS endpoints are allowed while connecting
- **WHEN** the connecting-state firewall policy is assembled
- **THEN** the default DNS server endpoints are included in the allowed set

#### Scenario: NYM-VPN-SCE-01622 — Resolved API endpoints are allowed while connecting
- **WHEN** the internal API domains have been resolved during connection setup
- **THEN** their socket addresses are recorded and included in the connecting-state firewall exceptions
