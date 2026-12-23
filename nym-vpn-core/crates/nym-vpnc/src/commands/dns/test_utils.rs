// Copyright 2025 - Nym Technologies SA <contact@nymtech.net>
// SPDX-License-Identifier: GPL-3.0-only

use std::net::{IpAddr, Ipv4Addr};

use nym_vpn_lib_types::DnsServer;

use super::{args::DnsServerArgs, spec::DnsServerSpec, url::parse_url_server};

pub fn parse(input: &str) -> DnsServer {
    let spec = parse_url_server(input).unwrap();
    assert_eq!(spec.domain, None, "{input}");
    spec.server
}

pub fn plain(input: &str) -> DnsServer {
    let [server] = parse_set(&["--udp-tcp", input])
        .unwrap()
        .try_into()
        .unwrap();
    server
}

pub fn parse_domain_spec(input: &str) -> DnsServerSpec {
    parse_url_server(input).unwrap()
}

pub fn plain_spec(input: &str) -> DnsServerSpec {
    let [spec] = parse_set_specs(&["--udp-tcp", input])
        .unwrap()
        .try_into()
        .unwrap();
    spec
}

pub fn unresolved(domain: &str, server: DnsServer) -> DnsServerSpec {
    DnsServerSpec {
        domain: Some(domain.to_owned()),
        server,
    }
}

pub const UNSPECIFIED: IpAddr = IpAddr::V4(Ipv4Addr::UNSPECIFIED);

#[derive(Debug, clap::Parser)]
struct SetCli {
    #[command(flatten)]
    servers: DnsServerArgs,
}

pub fn parse_set_specs(args: &[&str]) -> Result<Vec<DnsServerSpec>, clap::Error> {
    use clap::Parser;
    SetCli::try_parse_from(std::iter::once("set").chain(args.iter().copied()))
        .map(|cli| cli.servers.dns_servers)
}

pub fn parse_set(args: &[&str]) -> Result<Vec<DnsServer>, clap::Error> {
    parse_set_specs(args).map(|specs| {
        specs
            .into_iter()
            .map(|spec| {
                assert_eq!(spec.domain, None, "{args:?}");
                spec.server
            })
            .collect()
    })
}
