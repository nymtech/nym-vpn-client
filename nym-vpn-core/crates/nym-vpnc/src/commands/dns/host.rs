// Copyright 2025 - Nym Technologies SA <contact@nymtech.net>
// SPDX-License-Identifier: GPL-3.0-only

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};

use anyhow::{Result, anyhow};
use url::Host;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ServerHost {
    Ip(IpAddr),
    Domain(String),
}

impl ServerHost {
    pub fn address(&self) -> IpAddr {
        match self {
            ServerHost::Ip(address) => *address,
            ServerHost::Domain(_) => IpAddr::V4(Ipv4Addr::UNSPECIFIED),
        }
    }

    pub fn domain(&self) -> Option<&str> {
        match self {
            ServerHost::Ip(_) => None,
            ServerHost::Domain(domain) => Some(domain),
        }
    }
}

fn parse_ip_port(input: &str) -> Option<(IpAddr, Option<u16>)> {
    let bracketed_ipv6 = input
        .strip_prefix('[')
        .and_then(|rest| rest.strip_suffix(']'))
        .and_then(|inner| inner.parse::<Ipv6Addr>().ok())
        .map(IpAddr::V6);
    match bracketed_ipv6.or_else(|| input.parse::<IpAddr>().ok()) {
        Some(address) => Some((address, None)),
        None => input
            .parse::<SocketAddr>()
            .ok()
            .map(|addr| (addr.ip(), Some(addr.port()))),
    }
}

pub fn parse_domain(input: &str) -> Option<String> {
    match Host::parse(input) {
        Ok(Host::Domain(domain)) => Some(domain),
        _ => None,
    }
}

pub fn parse_host_port(input: &str) -> Result<(ServerHost, Option<u16>)> {
    if let Some((address, port)) = parse_ip_port(input) {
        return Ok((ServerHost::Ip(address), port));
    }
    let invalid = || {
        anyhow!(
            "Invalid address '{input}', expected IP[:PORT] or DOMAIN[:PORT] with IPv6 in brackets when a port is given"
        )
    };
    let (host, port) = match input.rsplit_once(':') {
        Some((host, port)) => (host, Some(port.parse::<u16>().map_err(|_| invalid())?)),
        None => (input, None),
    };
    let domain = parse_domain(host).ok_or_else(invalid)?;
    Ok((ServerHost::Domain(domain), port))
}

pub fn format_server_host_port(host: &ServerHost, port: Option<u16>) -> String {
    match host {
        ServerHost::Ip(address) => format_host_port(*address, port),
        ServerHost::Domain(domain) => match port {
            Some(port) => format!("{domain}:{port}"),
            None => domain.clone(),
        },
    }
}

fn format_host_port(address: IpAddr, port: Option<u16>) -> String {
    let host = match address {
        IpAddr::V4(address) => address.to_string(),
        IpAddr::V6(address) => format!("[{address}]"),
    };
    match port {
        Some(port) => format!("{host}:{port}"),
        None => host,
    }
}
