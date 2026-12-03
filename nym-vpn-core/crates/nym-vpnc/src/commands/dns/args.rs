// Copyright 2025 - Nym Technologies SA <contact@nymtech.net>
// SPDX-License-Identifier: GPL-3.0-only

use anyhow::{Result, bail};
use clap::{Arg, ArgAction, ArgMatches};
use nym_vpn_lib_types::{DnsServer, PlainDnsProtocol};

use super::{
    host::{ServerHost, format_server_host_port, parse_host_port},
    spec::DnsServerSpec,
    url::parse_url_server,
};

const URL_ARG: &str = "url";
const HOSTNAME_ARG: &str = "hostname";
const QUERY_ARG: &str = "query";

#[derive(Debug, Clone, Copy, PartialEq, Eq, enum_iterator::Sequence)]
enum Transport {
    UdpAndTcp,
    Udp,
    Tcp,
    Tls,
    Https,
    Quic,
    H3,
}

impl Transport {
    fn flag(self) -> &'static str {
        match self {
            Transport::UdpAndTcp => "udp-tcp",
            Transport::Udp => "udp",
            Transport::Tcp => "tcp",
            Transport::Tls => "tls",
            Transport::Https => "https",
            Transport::Quic => "quic",
            Transport::H3 => "h3",
        }
    }

    fn aliases(self) -> &'static [&'static str] {
        match self {
            Transport::UdpAndTcp => &["plain"],
            _ => &[],
        }
    }

    fn help(self) -> &'static str {
        match self {
            Transport::UdpAndTcp => "Plain DNS server over UDP and TCP",
            Transport::Udp => "Plain DNS server over UDP",
            Transport::Tcp => "Plain DNS server over TCP",
            Transport::Tls => "DNS over TLS server, optionally followed by --hostname",
            Transport::Https => {
                "DNS over HTTPS server, optionally followed by --hostname and --query"
            }
            Transport::Quic => "DNS over QUIC server, optionally followed by --hostname",
            Transport::H3 => {
                "DNS over HTTP/3 server, optionally followed by --hostname and --query"
            }
        }
    }

    fn has_hostname(self) -> bool {
        matches!(
            self,
            Transport::Tls | Transport::Https | Transport::Quic | Transport::H3
        )
    }

    fn has_query(self) -> bool {
        matches!(self, Transport::Https | Transport::H3)
    }
}

/// DNS servers for `dns set`, from --url and transport options in command line order.
#[derive(Debug, Clone)]
pub struct DnsServerArgs {
    pub dns_servers: Vec<DnsServerSpec>,
}

impl DnsServerArgs {
    pub async fn resolve(self) -> Result<Vec<DnsServer>> {
        let mut dns_servers = Vec::with_capacity(self.dns_servers.len());
        for spec in self.dns_servers {
            dns_servers.push(spec.resolve().await?);
        }
        Ok(dns_servers)
    }
}

impl clap::Args for DnsServerArgs {
    fn augment_args(cmd: clap::Command) -> clap::Command {
        let cmd = cmd.arg(
            Arg::new(URL_ARG)
                .long(URL_ARG)
                .value_name("URL")
                .help("DNS server URL, e.g. https://dns.quad9.net/dns-query")
                .action(ArgAction::Append)
                .value_parser(parse_url_server),
        );
        enum_iterator::all::<Transport>()
            .fold(cmd, |cmd, transport| {
                cmd.arg(
                    Arg::new(transport.flag())
                        .long(transport.flag())
                        .aliases(transport.aliases())
                        .value_name("HOST[:PORT]")
                        .help(transport.help())
                        .action(ArgAction::Append)
                        .value_parser(parse_host_port),
                )
            })
            .arg(
                Arg::new(HOSTNAME_ARG)
                    .long(HOSTNAME_ARG)
                    .value_name("HOSTNAME")
                    .help(
                        "TLS server name for the preceding --tls, --https, --quic or --h3 (default: its HOST when that is a domain name)",
                    )
                    .action(ArgAction::Append),
            )
            .arg(
                Arg::new(QUERY_ARG)
                    .long(QUERY_ARG)
                    .value_name("PATH")
                    .help("Query path for the preceding --https or --h3 (default: /dns-query)")
                    .action(ArgAction::Append),
            )
    }

    fn augment_args_for_update(cmd: clap::Command) -> clap::Command {
        Self::augment_args(cmd)
    }
}

impl clap::FromArgMatches for DnsServerArgs {
    fn from_arg_matches(matches: &ArgMatches) -> Result<Self, clap::Error> {
        let dns_servers = dns_servers_from_matches(matches).map_err(|e| {
            clap::Error::raw(clap::error::ErrorKind::ValueValidation, e.to_string())
        })?;
        Ok(Self { dns_servers })
    }

    fn update_from_arg_matches(&mut self, matches: &ArgMatches) -> Result<(), clap::Error> {
        *self = Self::from_arg_matches(matches)?;
        Ok(())
    }
}

enum DnsServerArg {
    Url(DnsServerSpec),
    Transport(Transport, (ServerHost, Option<u16>)),
    Hostname(String),
    Query(String),
}

struct PendingServer {
    transport: Transport,
    host: ServerHost,
    port: Option<u16>,
    hostname: Option<String>,
    query: Option<String>,
}

impl PendingServer {
    fn describe(&self) -> String {
        format!(
            "--{} {}",
            self.transport.flag(),
            format_server_host_port(&self.host, self.port)
        )
    }

    fn into_spec(self) -> Result<DnsServerSpec> {
        let description = self.describe();
        let Self {
            transport,
            host,
            port,
            hostname,
            query,
        } = self;
        let server_name = match hostname.or_else(|| host.domain().map(str::to_owned)) {
            Some(server_name) => server_name,
            None if transport.has_hostname() => bail!("{description} requires --hostname"),
            None => String::new(),
        };
        let query_path = query.map(|query| match query.starts_with('/') {
            true => query,
            false => format!("/{query}"),
        });
        let address = host.address();
        let server = match transport {
            Transport::UdpAndTcp => DnsServer::Plain {
                address,
                port,
                ip_proto: PlainDnsProtocol::UdpAndTcp,
            },
            Transport::Udp => DnsServer::Plain {
                address,
                port,
                ip_proto: PlainDnsProtocol::Udp,
            },
            Transport::Tcp => DnsServer::Plain {
                address,
                port,
                ip_proto: PlainDnsProtocol::Tcp,
            },
            Transport::Tls => DnsServer::Tls {
                address,
                port,
                server_name,
            },
            Transport::Quic => DnsServer::Quic {
                address,
                port,
                server_name,
            },
            Transport::Https => DnsServer::Https {
                address,
                port,
                server_name,
                query_path,
            },
            Transport::H3 => DnsServer::Http3 {
                address,
                port,
                server_name,
                query_path,
            },
        };
        Ok(DnsServerSpec::new(host, server))
    }
}

enum Entry {
    Done(DnsServerSpec),
    Pending(PendingServer),
}

fn indexed<'a, T: Clone + Send + Sync + 'static>(
    matches: &'a ArgMatches,
    id: &str,
    wrap: impl Fn(T) -> DnsServerArg + 'a,
) -> impl Iterator<Item = (usize, DnsServerArg)> + 'a {
    let indices = matches.indices_of(id).into_iter().flatten();
    let values = matches.get_many::<T>(id).into_iter().flatten().cloned();
    indices.zip(values.map(wrap))
}

fn dns_servers_from_matches(matches: &ArgMatches) -> Result<Vec<DnsServerSpec>> {
    let mut args: Vec<(usize, DnsServerArg)> =
        indexed(matches, URL_ARG, DnsServerArg::Url).collect();
    for transport in enum_iterator::all::<Transport>() {
        args.extend(indexed(matches, transport.flag(), move |value| {
            DnsServerArg::Transport(transport, value)
        }));
    }
    args.extend(indexed(matches, HOSTNAME_ARG, DnsServerArg::Hostname));
    args.extend(indexed(matches, QUERY_ARG, DnsServerArg::Query));
    args.sort_by_key(|(index, _)| *index);

    collect_dns_servers(args.into_iter().map(|(_, arg)| arg))
}

fn collect_dns_servers(args: impl IntoIterator<Item = DnsServerArg>) -> Result<Vec<DnsServerSpec>> {
    let mut entries: Vec<Entry> = Vec::new();
    for arg in args {
        match arg {
            DnsServerArg::Url(server) => entries.push(Entry::Done(server)),
            DnsServerArg::Transport(transport, (host, port)) => {
                entries.push(Entry::Pending(PendingServer {
                    transport,
                    host,
                    port,
                    hostname: None,
                    query: None,
                }))
            }
            DnsServerArg::Hostname(hostname) => match entries.last_mut() {
                Some(Entry::Pending(pending)) if pending.transport.has_hostname() => {
                    if pending.hostname.is_some() {
                        bail!("--hostname is given twice for {}", pending.describe());
                    }
                    if hostname.is_empty() {
                        bail!("--hostname for {} must not be empty", pending.describe());
                    }
                    pending.hostname = Some(hostname);
                }
                _ => bail!("--hostname {hostname} must follow --tls, --https, --quic or --h3"),
            },
            DnsServerArg::Query(query) => match entries.last_mut() {
                Some(Entry::Pending(pending)) if pending.transport.has_query() => {
                    if pending.query.is_some() {
                        bail!("--query is given twice for {}", pending.describe());
                    }
                    pending.query = Some(query);
                }
                _ => bail!("--query {query} must follow --https or --h3"),
            },
        }
    }
    entries
        .into_iter()
        .map(|entry| match entry {
            Entry::Done(server) => Ok(server),
            Entry::Pending(pending) => pending.into_spec(),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::dns::test_utils::{
        UNSPECIFIED, parse, parse_set, parse_set_specs, plain, unresolved,
    };

    #[test]
    fn parses_domain_hosts_in_transport_options() {
        assert_eq!(
            parse_set_specs(&[
                "--tls",
                "dns.google",
                "--h3",
                "cloudflare-dns.com:443",
                "--hostname",
                "one.one.one.one",
                "--query",
                "/dns-query",
                "--tcp",
                "dns.quad9.net",
            ])
            .unwrap(),
            vec![
                unresolved(
                    "dns.google",
                    DnsServer::Tls {
                        address: UNSPECIFIED,
                        port: None,
                        server_name: "dns.google".to_owned(),
                    }
                ),
                unresolved(
                    "cloudflare-dns.com",
                    DnsServer::Http3 {
                        address: UNSPECIFIED,
                        port: Some(443),
                        server_name: "one.one.one.one".to_owned(),
                        query_path: Some("/dns-query".to_owned()),
                    }
                ),
                unresolved(
                    "dns.quad9.net",
                    DnsServer::Plain {
                        address: UNSPECIFIED,
                        port: None,
                        ip_proto: PlainDnsProtocol::Tcp,
                    }
                ),
            ]
        );
    }

    #[test]
    fn parses_transport_options_in_command_line_order() {
        assert_eq!(
            parse_set(&[
                "--tls",
                "1.1.1.1:853",
                "--hostname",
                "cloudflare-dns.com",
                "--udp-tcp",
                "9.9.9.9",
                "--udp",
                "[::1]:5353",
                "--https",
                "8.8.8.8",
                "--query",
                "dns-query",
                "--hostname",
                "dns.google",
                "--url",
                "quic://94.140.14.14#dns.adguard-dns.com",
                "--plain",
                "2606:4700:4700::1111",
            ])
            .unwrap(),
            vec![
                DnsServer::Tls {
                    address: "1.1.1.1".parse().unwrap(),
                    port: Some(853),
                    server_name: "cloudflare-dns.com".to_owned(),
                },
                plain("9.9.9.9"),
                DnsServer::Plain {
                    address: "::1".parse().unwrap(),
                    port: Some(5353),
                    ip_proto: PlainDnsProtocol::Udp,
                },
                DnsServer::Https {
                    address: "8.8.8.8".parse().unwrap(),
                    port: None,
                    server_name: "dns.google".to_owned(),
                    query_path: Some("/dns-query".to_owned()),
                },
                parse("quic://94.140.14.14#dns.adguard-dns.com"),
                DnsServer::Plain {
                    address: "2606:4700:4700::1111".parse().unwrap(),
                    port: None,
                    ip_proto: PlainDnsProtocol::UdpAndTcp,
                },
            ]
        );
    }

    #[test]
    fn parses_each_transport_option() {
        assert_eq!(
            parse_set(&[
                "--tcp",
                "9.9.9.9:53",
                "--quic",
                "94.140.14.14",
                "--hostname",
                "dns.adguard-dns.com",
                "--h3",
                "[2606:4700:4700::1111]:443",
                "--hostname",
                "cloudflare-dns.com",
                "--query",
                "/dns-query",
            ])
            .unwrap(),
            vec![
                parse("tcp://9.9.9.9:53"),
                parse("quic://94.140.14.14#dns.adguard-dns.com"),
                parse("h3://[2606:4700:4700::1111]:443/dns-query#cloudflare-dns.com"),
            ]
        );
    }

    #[test]
    fn accepts_plain_as_alias_for_udp_tcp() {
        assert_eq!(
            parse_set(&["--plain", "9.9.9.9"]).unwrap(),
            parse_set(&["--udp-tcp", "9.9.9.9"]).unwrap()
        );
    }

    #[test]
    fn parses_bracketed_ipv6_without_port() {
        assert_eq!(
            parse_set(&["--udp", "[::1]"]).unwrap(),
            vec![parse("udp://[::1]")]
        );
    }

    #[test]
    fn no_servers_is_empty() {
        assert_eq!(parse_set(&[]).unwrap(), vec![]);
    }

    #[test]
    fn rejects_invalid_transport_options() {
        for args in [
            &["--tls", "1.1.1.1"][..],
            &["--https", "8.8.8.8", "--query", "/dns-query"],
            &["--hostname", "dns.google", "--tls", "8.8.8.8"],
            &["--udp", "1.1.1.1", "--hostname", "one.one"],
            &["--tls", "1.1.1.1", "--hostname", "a", "--hostname", "b"],
            &["--tls", "1.1.1.1", "--hostname", ""],
            &["--tls", "1.1.1.1", "--hostname", "a", "--query", "/q"],
            &[
                "--https",
                "8.8.8.8",
                "--hostname",
                "a",
                "--query",
                "/q",
                "--query",
                "/r",
            ],
            &["--url", "tls://1.1.1.1#a", "--hostname", "b"],
            &["9.9.9.9"],
            &["--url", "9.9.9.9"],
            &["--url", "dns.google:53"],
            &["--udp-tcp", "1.1.1.1:"],
            &["--udp-tcp", "[1.1.1.1]"],
            &["--udp-tcp", "dns.google:"],
            &["--udp-tcp", "dns.google:70000"],
            &["--udp-tcp", "not a domain"],
            &["--udp-tcp", "1.1.1.1:70000"],
            &["--udp-tcp", "udp://1.1.1.1"],
            &["--tcp", "1.1.1.1:70000"],
        ] {
            assert!(parse_set(args).is_err(), "{args:?} should be rejected");
        }
    }

    #[test]
    fn parses_plain_ip() {
        assert_eq!(
            plain("1.1.1.1"),
            DnsServer::Plain {
                address: "1.1.1.1".parse().unwrap(),
                port: None,
                ip_proto: PlainDnsProtocol::UdpAndTcp,
            }
        );
        assert_eq!(
            plain("2606:4700:4700::1111"),
            DnsServer::Plain {
                address: "2606:4700:4700::1111".parse().unwrap(),
                port: None,
                ip_proto: PlainDnsProtocol::UdpAndTcp,
            }
        );
    }

    #[test]
    fn parses_plain_ip_with_port() {
        assert_eq!(
            plain("1.1.1.1:5353"),
            DnsServer::Plain {
                address: "1.1.1.1".parse().unwrap(),
                port: Some(5353),
                ip_proto: PlainDnsProtocol::UdpAndTcp,
            }
        );
        assert_eq!(
            plain("[::1]:53"),
            DnsServer::Plain {
                address: "::1".parse().unwrap(),
                port: Some(53),
                ip_proto: PlainDnsProtocol::UdpAndTcp,
            }
        );
    }
}
