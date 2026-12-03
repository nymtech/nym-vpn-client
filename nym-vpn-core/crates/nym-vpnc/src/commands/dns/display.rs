// Copyright 2025 - Nym Technologies SA <contact@nymtech.net>
// SPDX-License-Identifier: GPL-3.0-only

use std::net::IpAddr;

use hickory_resolver::net::http::DEFAULT_DNS_QUERY_PATH;
use nym_vpn_lib_types::{DnsServer, PlainDnsProtocol};

/// Formats a DNS server as a URL accepted by `dns custom set --url`. HTTPS and HTTP/3 servers
/// without a query path are shown with the default path used for them.
pub fn display_dns_server(dns_server: &DnsServer) -> String {
    let (scheme, address, port, query_path, server_name) = match dns_server {
        DnsServer::Plain {
            address,
            port,
            ip_proto,
        } => {
            let scheme = match ip_proto {
                PlainDnsProtocol::Udp => "udp",
                PlainDnsProtocol::Tcp => "tcp",
                PlainDnsProtocol::UdpAndTcp => "udp+tcp",
            };
            (scheme, address, port, None, None)
        }
        DnsServer::Tls {
            address,
            port,
            server_name,
        } => ("tls", address, port, None, Some(server_name)),
        DnsServer::Https {
            address,
            port,
            server_name,
            query_path,
        } => (
            "https",
            address,
            port,
            Some(query_path.as_deref().unwrap_or(DEFAULT_DNS_QUERY_PATH)),
            Some(server_name),
        ),
        DnsServer::Quic {
            address,
            port,
            server_name,
        } => ("quic", address, port, None, Some(server_name)),
        DnsServer::Http3 {
            address,
            port,
            server_name,
            query_path,
        } => (
            "h3",
            address,
            port,
            Some(query_path.as_deref().unwrap_or(DEFAULT_DNS_QUERY_PATH)),
            Some(server_name),
        ),
    };

    let mut url = match address {
        IpAddr::V4(address) => format!("{scheme}://{address}"),
        IpAddr::V6(address) => format!("{scheme}://[{address}]"),
    };
    if let Some(port) = port {
        url.push_str(&format!(":{port}"));
    }
    if let Some(query_path) = query_path {
        url.push_str(query_path);
    }
    if let Some(server_name) = server_name {
        url.push_str(&format!("#{server_name}"));
    }
    url
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::dns::test_utils::{parse, parse_set};

    #[test]
    fn displays_servers_as_parsable_urls() {
        for url in [
            "udp://1.1.1.1",
            "tcp://1.1.1.1:5353",
            "udp+tcp://9.9.9.9",
            "tls://1.1.1.1:853#cloudflare-dns.com",
            "https://8.8.8.8/dns-query#dns.google",
            "https://8.8.8.8/#dns.google",
            "quic://[2606:4700:4700::1111]#cloudflare-dns.com",
            "h3://1.0.0.1:8443/dns-query#cloudflare-dns.com",
        ] {
            assert_eq!(display_dns_server(&parse(url)), url);
        }
    }

    #[test]
    fn displays_default_query_path() {
        assert_eq!(
            display_dns_server(&parse("https://8.8.8.8#dns.google")),
            "https://8.8.8.8/dns-query#dns.google"
        );
        assert_eq!(
            display_dns_server(&parse("h3://1.0.0.1#cloudflare-dns.com")),
            "h3://1.0.0.1/dns-query#cloudflare-dns.com"
        );
    }

    #[test]
    fn displayed_servers_parse_back_to_same_url() {
        let servers = parse_set(&[
            "--https",
            "8.8.8.8",
            "--hostname",
            "dns.google",
            "--h3",
            "1.1.1.1",
            "--hostname",
            "cloudflare-dns.com",
            "--udp-tcp",
            "9.9.9.9",
        ])
        .unwrap();
        for server in servers {
            let url = display_dns_server(&server);
            assert_eq!(display_dns_server(&parse(&url)), url);
        }
    }
}
