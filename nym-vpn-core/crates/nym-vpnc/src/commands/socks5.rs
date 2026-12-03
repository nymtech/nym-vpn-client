// Copyright 2025 - Nym Technologies SA <contact@nymtech.net>
// SPDX-License-Identifier: GPL-3.0-only

use anyhow::{Result, anyhow};
use nym_vpn_lib_types::{HttpRpcSettings, Socks5Settings};
use nym_vpn_proto::rpc_client::RpcClient;
use std::net::SocketAddr;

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
                println!("State: {:?}", status.state);
                println!(
                    "SOCKS5 Listen Address: {:?}",
                    status.socks5_settings.listen_address
                );
                println!(
                    "HTTP RPC Listen Address: {:?}",
                    status.http_rpc_settings.listen_address
                );
                println!(
                    "Error: {}",
                    status.error_message.unwrap_or_else(|| "None".to_string())
                );
                println!("Active Connections: {}", status.active_connections);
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
