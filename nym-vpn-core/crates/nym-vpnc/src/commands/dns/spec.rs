// Copyright 2025 - Nym Technologies SA <contact@nymtech.net>
// SPDX-License-Identifier: GPL-3.0-only

use std::net::IpAddr;

use anyhow::{Result, anyhow};
use nym_vpn_lib_types::DnsServer;

use super::host::ServerHost;

/// A DNS server as given on the command line.
///
/// When `domain` is set, `server` holds an unspecified address until `resolve` replaces it with
/// the domain's first IPv4 address, or its first IPv6 address when it has no IPv4 address.
#[derive(Debug, Clone, PartialEq)]
pub struct DnsServerSpec {
    pub domain: Option<String>,
    pub server: DnsServer,
}

impl DnsServerSpec {
    pub fn new(host: ServerHost, server: DnsServer) -> Self {
        let domain = match host {
            ServerHost::Ip(_) => None,
            ServerHost::Domain(domain) => Some(domain),
        };
        Self { domain, server }
    }

    pub async fn resolve(self) -> Result<DnsServer> {
        let Self { domain, mut server } = self;
        let Some(domain) = domain else {
            return Ok(server);
        };
        let addresses: Vec<IpAddr> = tokio::net::lookup_host((domain.as_str(), 0))
            .await
            .map_err(|e| anyhow!("Failed to resolve '{domain}': {e}"))?
            .map(|addr| addr.ip())
            .collect();
        let resolved =
            preferred_address(&addresses).ok_or_else(|| anyhow!("'{domain}' has no IP address"))?;
        println!("Resolved {domain} to {resolved}");
        set_address(&mut server, resolved);
        Ok(server)
    }
}

fn preferred_address(addresses: &[IpAddr]) -> Option<IpAddr> {
    addresses
        .iter()
        .find(|address| address.is_ipv4())
        .or_else(|| addresses.first())
        .copied()
}

fn set_address(server: &mut DnsServer, new_address: IpAddr) {
    match server {
        DnsServer::Plain { address, .. }
        | DnsServer::Tls { address, .. }
        | DnsServer::Https { address, .. }
        | DnsServer::Quic { address, .. }
        | DnsServer::Http3 { address, .. } => *address = new_address,
    }
}

#[cfg(test)]
mod tests {
    use std::net::IpAddr;

    use nym_vpn_lib_types::{DnsServer, PlainDnsProtocol};

    use super::preferred_address;
    use crate::commands::dns::test_utils::{parse_domain_spec, plain, plain_spec};

    fn addresses(addresses: &[&str]) -> Vec<IpAddr> {
        addresses
            .iter()
            .map(|address| address.parse().unwrap())
            .collect()
    }

    #[test]
    fn prefers_first_ipv4_address() {
        assert_eq!(
            preferred_address(&addresses(&["::1", "10.0.0.1", "10.0.0.2"])),
            Some("10.0.0.1".parse().unwrap())
        );
    }

    #[test]
    fn falls_back_to_first_ipv6_address() {
        assert_eq!(
            preferred_address(&addresses(&["2001:db8::1", "2001:db8::2"])),
            Some("2001:db8::1".parse().unwrap())
        );
    }

    #[test]
    fn no_preferred_address_without_addresses() {
        assert_eq!(preferred_address(&[]), None);
    }

    #[tokio::test]
    async fn resolves_domain_to_first_ipv4() {
        assert_eq!(
            plain_spec("localhost:5353").resolve().await.unwrap(),
            DnsServer::Plain {
                address: "127.0.0.1".parse().unwrap(),
                port: Some(5353),
                ip_proto: PlainDnsProtocol::UdpAndTcp,
            }
        );
        assert_eq!(
            parse_domain_spec("tls://localhost")
                .resolve()
                .await
                .unwrap(),
            DnsServer::Tls {
                address: "127.0.0.1".parse().unwrap(),
                port: None,
                server_name: "localhost".to_owned(),
            }
        );
        assert_eq!(
            plain_spec("9.9.9.9").resolve().await.unwrap(),
            plain("9.9.9.9")
        );
    }

    #[tokio::test]
    async fn fails_to_resolve_unknown_domain() {
        assert!(
            plain_spec("does-not-exist.invalid")
                .resolve()
                .await
                .is_err()
        );
    }
}
