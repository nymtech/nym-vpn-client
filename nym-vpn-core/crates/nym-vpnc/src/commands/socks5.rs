// Copyright 2025 - Nym Technologies SA <contact@nymtech.net>
// SPDX-License-Identifier: GPL-3.0-only

use anyhow::{Result, anyhow};
use nym_vpn_lib_types::{HttpRpcSettings, Socks5Settings, Socks5State};
use nym_vpn_proto::rpc_client::RpcClient;
use std::net::SocketAddr;

use crate::display_helpers::Rows;

#[derive(Debug, Clone, clap::Subcommand)]
pub enum Command {
    /// Enable SOCKS5 proxy
    ///
    /// For example:
    ///
    /// nym-vpnc socks5 enable --socks5-address=127.0.0.1:1080 --rpc-address=127.0.0.1:8545
    Enable(Box<EnableArgs>),

    /// Disable custom DNS
    Disable,

    /// Get SOCKS5 proxy status
    Status,
}

impl Command {
    pub async fn execute(self, mut rpc_client: RpcClient) -> Result<()> {
        match self {
            Command::Enable(args) => {
                // If the SOCKS5 server is currently enabled then any new settings will
                // be ignored, so block that here
                let status = rpc_client.get_socks5_status().await?;
                if status.state != nym_vpn_lib_types::Socks5State::Disabled {
                    return Err(anyhow!(
                        "SOCKS5 proxy is already enabled; disable it before changing settings"
                    ));
                }

                let socks5_settings = Socks5Settings {
                    listen_address: Some(args.socks5_address),
                };
                let http_rpc_settings = HttpRpcSettings {
                    listen_address: args.rpc_address,
                };
                rpc_client
                    .enable_socks5(socks5_settings, http_rpc_settings)
                    .await?;
                Ok(())
            }
            Command::Disable => {
                rpc_client.disable_socks5().await?;
                Ok(())
            }
            Command::Status => {
                let status = rpc_client.get_socks5_status().await?;
                let mut rows = Rows::default();
                rows.row("State", display_socks5_state(&status.state))
                    .row(
                        "SOCKS5 address",
                        display_optional_address(status.socks5_settings.listen_address),
                    )
                    .row(
                        "HTTP RPC address",
                        display_optional_address(status.http_rpc_settings.listen_address),
                    )
                    .row("Active connections", status.active_connections);
                if let Some(error_message) = status.error_message {
                    rows.row("Error", error_message);
                }
                rows.print();
                Ok(())
            }
        }
    }
}

#[derive(Debug, Clone, clap::Args)]
pub struct EnableArgs {
    /// SOCKS5 listen address
    #[arg(long)]
    pub socks5_address: SocketAddr,

    /// HTTPS proxy address
    #[arg(long)]
    pub rpc_address: Option<SocketAddr>,
}

fn display_socks5_state(state: &Socks5State) -> &'static str {
    match state {
        Socks5State::Disabled => "disabled",
        Socks5State::Idle => "idle",
        Socks5State::Connected => "connected",
        Socks5State::Error => "error",
    }
}

fn display_optional_address(address: Option<SocketAddr>) -> String {
    address.map_or_else(|| "none".to_owned(), |address| address.to_string())
}
