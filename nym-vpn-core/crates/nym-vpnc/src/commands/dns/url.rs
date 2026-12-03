// Copyright 2025 - Nym Technologies SA <contact@nymtech.net>
// SPDX-License-Identifier: GPL-3.0-only

use std::net::{IpAddr, Ipv4Addr};

use anyhow::{Result, anyhow, bail};
use nym_vpn_lib_types::{DnsServer, PlainDnsProtocol};
use url::{Host, Url};

use super::{
    host::{ServerHost, parse_domain},
    spec::DnsServerSpec,
};

pub fn parse_url_server(input: &str) -> Result<DnsServerSpec> {
    if !input.contains("://") {
        bail!("Invalid DNS server URL '{input}', expected SCHEME://HOST, or use --udp-tcp {input}");
    }

    let url = Url::parse(input).map_err(|e| anyhow!("Invalid DNS server '{input}': {e}"))?;

    if !url.username().is_empty() || url.password().is_some() {
        bail!("DNS server URL '{input}' must not contain credentials");
    }
    if url.query().is_some() {
        bail!("DNS server URL '{input}' must not contain a query");
    }

    let host = url_host(&url).ok_or_else(|| {
        anyhow!("DNS server URL '{input}' must use an IP address or a domain name as the host")
    })?;
    let address = host.address();
    let port = url.port();

    let server = match url.scheme() {
        "udp" => {
            reject_server_name(&url, input)?;
            reject_path(&url, input)?;
            DnsServer::Plain {
                address,
                port,
                ip_proto: PlainDnsProtocol::Udp,
            }
        }
        "tcp" => {
            reject_server_name(&url, input)?;
            reject_path(&url, input)?;
            DnsServer::Plain {
                address,
                port,
                ip_proto: PlainDnsProtocol::Tcp,
            }
        }
        "udp+tcp" => {
            reject_server_name(&url, input)?;
            reject_path(&url, input)?;
            DnsServer::Plain {
                address,
                port,
                ip_proto: PlainDnsProtocol::UdpAndTcp,
            }
        }
        "tls" => {
            reject_path(&url, input)?;
            let server_name = url_server_name(&url, &host, input)?;
            DnsServer::Tls {
                address,
                port,
                server_name,
            }
        }
        "quic" => {
            reject_path(&url, input)?;
            let server_name = url_server_name(&url, &host, input)?;
            DnsServer::Quic {
                address,
                port,
                server_name,
            }
        }
        "https" => {
            let server_name = url_server_name(&url, &host, input)?;
            let query_path = url_query_path(&url, input);
            DnsServer::Https {
                address,
                port,
                server_name,
                query_path,
            }
        }
        "h3" => {
            let server_name = url_server_name(&url, &host, input)?;
            let query_path = url_query_path(&url, input);
            DnsServer::Http3 {
                address,
                port,
                server_name,
                query_path,
            }
        }
        scheme => bail!(
            "Unsupported DNS server scheme '{scheme}' in '{input}', expected one of: udp, tcp, udp+tcp, tls, https, quic, h3"
        ),
    };
    Ok(DnsServerSpec::new(host, server))
}

fn url_host(url: &Url) -> Option<ServerHost> {
    match url.host()? {
        Host::Ipv4(address) => Some(ServerHost::Ip(IpAddr::V4(address))),
        Host::Ipv6(address) => Some(ServerHost::Ip(IpAddr::V6(address))),
        // Non-special schemes (tls, quic, ...) keep hosts as opaque strings, including IPv4.
        Host::Domain(host) => match host.parse::<Ipv4Addr>() {
            Ok(address) => Some(ServerHost::Ip(IpAddr::V4(address))),
            Err(_) => parse_domain(host).map(ServerHost::Domain),
        },
    }
}

fn url_server_name(url: &Url, host: &ServerHost, input: &str) -> Result<String> {
    match (url.fragment(), host.domain()) {
        (Some(name), _) if !name.is_empty() => Ok(name.to_owned()),
        (None, Some(domain)) => Ok(domain.to_owned()),
        _ => Err(anyhow!(
            "DNS server URL '{input}' must end with the TLS server name, e.g. #dns.example.com, or use a domain name as the host"
        )),
    }
}

fn reject_server_name(url: &Url, input: &str) -> Result<()> {
    match url.fragment() {
        Some(_) => bail!("Plain DNS server URL '{input}' must not contain a server name"),
        None => Ok(()),
    }
}

fn reject_path(url: &Url, input: &str) -> Result<()> {
    match url.path() {
        "" | "/" => Ok(()),
        _ => bail!("DNS server URL '{input}' must not contain a path"),
    }
}

/// The URL path as given, or `None` when the URL has no path. The https scheme reports `/` as
/// the path even when none is given, so the input is checked for a path instead.
fn url_query_path(url: &Url, input: &str) -> Option<String> {
    let has_path = input
        .split_once("://")
        .and_then(|(_, rest)| rest.split('#').next())
        .is_some_and(|rest| rest.contains(['/', '\\']));
    has_path.then(|| url.path().to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::dns::test_utils::{
        UNSPECIFIED, parse, parse_domain_spec, plain_spec, unresolved,
    };

    #[test]
    fn parses_domain_hosts() {
        assert_eq!(
            plain_spec("DNS.Google:5353"),
            unresolved(
                "dns.google",
                DnsServer::Plain {
                    address: UNSPECIFIED,
                    port: Some(5353),
                    ip_proto: PlainDnsProtocol::UdpAndTcp,
                }
            )
        );
        assert_eq!(
            parse_domain_spec("udp://dns.google"),
            unresolved(
                "dns.google",
                DnsServer::Plain {
                    address: UNSPECIFIED,
                    port: None,
                    ip_proto: PlainDnsProtocol::Udp,
                }
            )
        );
        assert_eq!(
            parse_domain_spec("tls://one.one.one.one:853"),
            unresolved(
                "one.one.one.one",
                DnsServer::Tls {
                    address: UNSPECIFIED,
                    port: Some(853),
                    server_name: "one.one.one.one".to_owned(),
                }
            )
        );
        assert_eq!(
            parse_domain_spec("https://dns.google/dns-query"),
            unresolved(
                "dns.google",
                DnsServer::Https {
                    address: UNSPECIFIED,
                    port: None,
                    server_name: "dns.google".to_owned(),
                    query_path: Some("/dns-query".to_owned()),
                }
            )
        );
        assert_eq!(
            parse_domain_spec("quic://dns.adguard-dns.com#unfiltered.adguard-dns.com"),
            unresolved(
                "dns.adguard-dns.com",
                DnsServer::Quic {
                    address: UNSPECIFIED,
                    port: None,
                    server_name: "unfiltered.adguard-dns.com".to_owned(),
                }
            )
        );
    }

    #[test]
    fn parses_plain_schemes() {
        assert_eq!(
            parse("tcp://9.9.9.9:5353"),
            DnsServer::Plain {
                address: "9.9.9.9".parse().unwrap(),
                port: Some(5353),
                ip_proto: PlainDnsProtocol::Tcp,
            }
        );
        assert_eq!(
            parse("udp://[::1]"),
            DnsServer::Plain {
                address: "::1".parse().unwrap(),
                port: None,
                ip_proto: PlainDnsProtocol::Udp,
            }
        );
        assert_eq!(
            parse("udp+tcp://1.1.1.1:5353"),
            DnsServer::Plain {
                address: "1.1.1.1".parse().unwrap(),
                port: Some(5353),
                ip_proto: PlainDnsProtocol::UdpAndTcp,
            }
        );
    }

    #[test]
    fn parses_encrypted_schemes() {
        assert_eq!(
            parse("tls://1.1.1.1:853#cloudflare-dns.com"),
            DnsServer::Tls {
                address: "1.1.1.1".parse().unwrap(),
                port: Some(853),
                server_name: "cloudflare-dns.com".to_owned(),
            }
        );
        assert_eq!(
            parse("https://8.8.8.8/dns-query#dns.google"),
            DnsServer::Https {
                address: "8.8.8.8".parse().unwrap(),
                port: None,
                server_name: "dns.google".to_owned(),
                query_path: Some("/dns-query".to_owned()),
            }
        );
        assert_eq!(
            parse("quic://94.140.14.14#dns.adguard-dns.com"),
            DnsServer::Quic {
                address: "94.140.14.14".parse().unwrap(),
                port: None,
                server_name: "dns.adguard-dns.com".to_owned(),
            }
        );
        assert_eq!(
            parse("h3://[2606:4700:4700::1111]:8443#cloudflare-dns.com"),
            DnsServer::Http3 {
                address: "2606:4700:4700::1111".parse().unwrap(),
                port: Some(8443),
                server_name: "cloudflare-dns.com".to_owned(),
                query_path: None,
            }
        );
    }

    #[test]
    fn keeps_url_path_as_given() {
        for (input, query_path) in [
            ("https://8.8.8.8#dns.google", None),
            ("https://8.8.8.8/#dns.google", Some("/")),
            ("h3://8.8.8.8#dns.google", None),
            ("h3://8.8.8.8/#dns.google", Some("/")),
        ] {
            let query_path = query_path.map(str::to_owned);
            let expected = if input.starts_with("h3") {
                DnsServer::Http3 {
                    address: "8.8.8.8".parse().unwrap(),
                    port: None,
                    server_name: "dns.google".to_owned(),
                    query_path,
                }
            } else {
                DnsServer::Https {
                    address: "8.8.8.8".parse().unwrap(),
                    port: None,
                    server_name: "dns.google".to_owned(),
                    query_path,
                }
            };
            assert_eq!(parse(input), expected, "{input}");
        }
        assert_eq!(
            parse("h3://1.1.1.1/resolve#cloudflare-dns.com"),
            DnsServer::Http3 {
                address: "1.1.1.1".parse().unwrap(),
                port: None,
                server_name: "cloudflare-dns.com".to_owned(),
                query_path: Some("/resolve".to_owned()),
            }
        );
    }

    #[test]
    fn rejects_invalid_urls() {
        for input in [
            "1.1.1.1",
            "dns.google:53",
            "tls://1.1.1.1",
            "tls://1.1.1.1#",
            "tls://999.1.1.1#name",
            "udp://dns.google#name",
            "udp+tcp://1.1.1.1#name",
            "udp://1.1.1.1#name",
            "tcp://1.1.1.1/path",
            "quic://1.1.1.1/path#name",
            "https://8.8.8.8/dns-query?x=1#dns.google",
            "https://user@8.8.8.8#dns.google",
            "ftp://1.1.1.1",
            "plain://1.1.1.1",
            "tls://1.1.1.1:70000#name",
        ] {
            assert!(
                parse_url_server(input).is_err(),
                "{input} should be rejected"
            );
        }
    }
}
