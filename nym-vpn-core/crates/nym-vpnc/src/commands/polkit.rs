// Copyright 2026 - Nym Technologies SA <contact@nymtech.net>
// SPDX-License-Identifier: GPL-3.0-only

use anyhow::Result;
use clap::ValueEnum;

use nym_vpn_lib_types::PolkitMode;
use nym_vpn_proto::rpc_client::RpcClient;

#[derive(Debug, Clone, clap::Subcommand)]
pub enum Command {
    /// Get how often polkit prompts for authentication
    Get,

    /// Set how often polkit prompts for authentication
    #[command(arg_required_else_help = true)]
    Set {
        #[arg(value_enum)]
        mode: PolkitMode,
    },
}

impl Command {
    pub async fn execute(self, mut rpc_client: RpcClient) -> Result<()> {
        match self {
            Command::Get => {
                let mode = rpc_client.get_polkit_mode().await?;
                if let Some(value) = mode.to_possible_value() {
                    println!("Polkit mode: {}", value.get_name());
                }
                Ok(())
            }
            Command::Set { mode } => {
                rpc_client.set_polkit_mode(mode).await?;
                Ok(())
            }
        }
    }
}
