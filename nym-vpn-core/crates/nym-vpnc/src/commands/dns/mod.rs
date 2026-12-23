// Copyright 2025 - Nym Technologies SA <contact@nymtech.net>
// SPDX-License-Identifier: GPL-3.0-only

use anyhow::Result;
use clap::builder::ValueParserFactory;
use nym_vpn_proto::rpc_client::RpcClient;

use crate::{
    boolean_option::BooleanOption,
    display_helpers::{Rows, display_on_off},
};

use args::DnsServerArgs;
use display::display_dns_server;

mod args;
mod display;
mod host;
mod spec;
#[cfg(test)]
mod test_utils;
mod url;

#[derive(Debug, Clone, clap::Subcommand)]
pub enum Command {
    /// Manage custom DNS servers
    Custom {
        #[command(subcommand)]
        subcommand: CustomCommand,
    },

    /// Manage default DNS servers
    Default {
        #[command(subcommand)]
        subcommand: DefaultCommand,
    },
}

#[derive(Debug, Clone, clap::Subcommand)]
pub enum CustomCommand {
    /// Get custom DNS servers
    Get,

    /// Set custom DNS servers
    ///
    /// Servers are used in the order given. Each server is a transport option followed by
    /// HOST[:PORT], or --url with a URL:
    ///
    ///   --udp-tcp, --udp, --tcp            plain DNS over UDP and TCP, UDP only or TCP only
    ///   --tls, --https, --quic, --h3       DNS over TLS, HTTPS, QUIC or HTTP/3
    ///
    ///   udp://HOST[:PORT]                  plain DNS over UDP
    ///   tcp://HOST[:PORT]                  plain DNS over TCP
    ///   udp+tcp://HOST[:PORT]              plain DNS over UDP and TCP
    ///   tls://HOST[:PORT][#NAME]           DNS over TLS
    ///   https://HOST[:PORT][/PATH][#NAME]  DNS over HTTPS
    ///   quic://HOST[:PORT][#NAME]          DNS over QUIC
    ///   h3://HOST[:PORT][/PATH][#NAME]     DNS over HTTP/3
    ///
    /// HOST is an IP address or a domain name. A domain name is resolved to its first IPv4
    /// address, or its first IPv6 address when it has none, before the server is saved. IPv6
    /// addresses go in brackets when followed by a port or used in a URL, e.g. [::1]:5353 or
    /// tls://[2606:4700:4700::1111]#cloudflare-dns.com
    ///
    /// NAME is the TLS server name. It defaults to HOST when HOST is a domain name, e.g.
    /// tls://dns.quad9.net
    ///
    /// PATH is the DNS query path. It defaults to /dns-query when the URL has no path. A URL
    /// ending in / uses / as the path.
    ///
    /// --hostname and --query set NAME and PATH for the transport option right before them, e.g.
    ///
    ///   nym-vpnc dns custom set --tls 1.1.1.1 --hostname cloudflare-dns.com --udp-tcp 9.9.9.9
    ///   nym-vpnc dns custom set --https 9.9.9.9 --hostname dns.quad9.net --query /dns-query
    ///   nym-vpnc dns custom set --url tls://dns.quad9.net --url https://dns.quad9.net/dns-query
    #[command(verbatim_doc_comment, arg_required_else_help = true)]
    Set {
        #[command(flatten)]
        servers: DnsServerArgs,
    },

    /// Clear custom DNS servers
    Clear,

    /// Enable custom DNS
    Enable,

    /// Disable custom DNS
    Disable,
}

#[derive(Debug, Clone, clap::Subcommand)]
pub enum DefaultCommand {
    /// Get default DNS servers
    Get,

    /// Get or set whether Quad9 can be used as a default DNS server
    ///
    /// Quad9 is never used when the user or the exit gateway is in France.
    Quad9 {
        #[command(subcommand)]
        subcommand: Quad9Command,
    },
}

#[derive(Debug, Clone, clap::Subcommand)]
pub enum Quad9Command {
    /// Get whether Quad9 can be used as a default DNS server
    Get,

    /// Set whether Quad9 can be used as a default DNS server
    Set {
        /// Enable or disable Quad9
        #[arg(value_parser = BooleanOption::value_parser())]
        enabled: BooleanOption,
    },
}

impl Command {
    pub async fn execute(self, rpc_client: RpcClient) -> Result<()> {
        match self {
            Command::Custom { subcommand } => subcommand.execute(rpc_client).await,
            Command::Default { subcommand } => subcommand.execute(rpc_client).await,
        }
    }
}

impl CustomCommand {
    pub async fn execute(self, mut rpc_client: RpcClient) -> Result<()> {
        match self {
            CustomCommand::Get => {
                let config = rpc_client.get_config().await?;
                Rows::default()
                    .row("Custom DNS", display_on_off(config.custom_dns.enabled))
                    .list(
                        "Servers",
                        config.custom_dns.dns_servers.iter().map(display_dns_server),
                    )
                    .print();
                Ok(())
            }
            CustomCommand::Enable => {
                rpc_client.set_enable_custom_dns(true).await?;
                Ok(())
            }
            CustomCommand::Disable => {
                rpc_client.set_enable_custom_dns(false).await?;
                Ok(())
            }
            CustomCommand::Set { servers } => {
                let dns_servers = servers.resolve().await?;
                rpc_client.set_custom_dns(dns_servers).await?;
                Ok(())
            }
            CustomCommand::Clear => {
                rpc_client.set_custom_dns(Vec::new()).await?;
                Ok(())
            }
        }
    }
}

impl DefaultCommand {
    pub async fn execute(self, mut rpc_client: RpcClient) -> Result<()> {
        match self {
            DefaultCommand::Get => {
                let config = rpc_client.get_config().await?;
                let default_dns = rpc_client.get_default_dns().await?;
                Rows::default()
                    .row("Quad9", display_on_off(config.default_dns.enable_quad9))
                    .list("Servers", default_dns.iter().map(display_dns_server))
                    .print();
                Ok(())
            }
            DefaultCommand::Quad9 { subcommand } => subcommand.execute(rpc_client).await,
        }
    }
}

impl Quad9Command {
    pub async fn execute(self, mut rpc_client: RpcClient) -> Result<()> {
        match self {
            Quad9Command::Get => {
                let config = rpc_client.get_config().await?;
                println!("Quad9: {}", display_on_off(config.default_dns.enable_quad9));
                Ok(())
            }
            Quad9Command::Set { enabled } => {
                rpc_client.set_enable_quad9(*enabled).await?;
                Ok(())
            }
        }
    }
}
