// Copyright 2026 - Nym Technologies SA <contact@nymtech.net>
// SPDX-License-Identifier: GPL-3.0-only

use anyhow::anyhow;
use nym_gateway_selectors::GatewaySelectorsManager;
use nym_vpn_lib_types::NodeIdentity;
use nym_vpn_proto::rpc_client::RpcClient;

use crate::{display_helpers::Rows, fs::app_data_dir};

#[derive(Debug, Clone, clap::Subcommand)]
pub enum GatewaySelector {
    /// Mixnet public ID of the gateway.
    Id {
        /// Mixnet public ID of the gateway.
        #[arg(index = 1)]
        id: String,
    },

    /// Country ISO.
    Country {
        /// Country ISO.
        #[arg(index = 1)]
        country: celes::Country,
    },

    /// Region.
    Region {
        /// Region.
        #[arg(index = 1)]
        region: String,
    },
}

impl TryFrom<GatewaySelector> for nym_vpn_lib_types::GatewaySelector {
    type Error = anyhow::Error;

    fn try_from(value: GatewaySelector) -> Result<Self, Self::Error> {
        let ret = match value {
            GatewaySelector::Id { id } => Self::Gateway {
                identity: NodeIdentity::from_base58_string(id)
                    .map_err(|_| anyhow!("Failed to parse gateway id"))?,
            },
            GatewaySelector::Country { country } => Self::Country {
                two_letter_iso_country_code: country.alpha2.to_string(),
            },
            GatewaySelector::Region { region } => Self::Region { region },
        };
        Ok(ret)
    }
}

#[derive(Debug, Clone, clap::Subcommand)]
pub enum FavoriteCommand {
    /// Get favorite selectors
    Get,

    /// Add a favorite entry selector
    #[command(subcommand)]
    AddEntry(GatewaySelector),

    /// Add a favorite exit selector
    #[command(subcommand)]
    AddExit(GatewaySelector),

    /// Remove a favorite entry selector
    #[command(subcommand)]
    RemoveEntry(GatewaySelector),

    /// Remove a favorite exit selector
    #[command(subcommand)]
    RemoveExit(GatewaySelector),
}

impl FavoriteCommand {
    pub async fn execute(self) -> anyhow::Result<()> {
        let Some(data_dir) = app_data_dir().await else {
            return Err(anyhow::anyhow!("Could not get app data directory"));
        };
        let mut favorites_manager = GatewaySelectorsManager::new_favorites(&data_dir).await;
        match self {
            FavoriteCommand::Get => {
                let favorites = favorites_manager.get_cache();
                Rows::default()
                    .list("Entry", favorites.entry.iter().map(display_selector))
                    .list("Exit", favorites.exit.iter().map(display_selector))
                    .print();
                return Ok(());
            }
            FavoriteCommand::AddEntry(selector) => {
                favorites_manager
                    .add_favorite_entry(selector.try_into()?)
                    .await?
            }
            FavoriteCommand::AddExit(selector) => {
                favorites_manager
                    .add_favorite_exit(selector.try_into()?)
                    .await?
            }
            FavoriteCommand::RemoveEntry(selector) => {
                favorites_manager
                    .remove_favorite_entry(selector.try_into()?)
                    .await?
            }
            FavoriteCommand::RemoveExit(selector) => {
                favorites_manager
                    .remove_favorite_exit(selector.try_into()?)
                    .await?
            }
        }
        Ok(())
    }
}

fn display_selector(favorite: &nym_vpn_lib_types::GatewaySelector) -> String {
    match favorite {
        nym_vpn_lib_types::GatewaySelector::Gateway { identity } => format!("gateway {identity}"),
        nym_vpn_lib_types::GatewaySelector::Country {
            two_letter_iso_country_code,
        } => format!("country {two_letter_iso_country_code}"),
        nym_vpn_lib_types::GatewaySelector::Region { region } => format!("region {region}"),
    }
}

#[derive(Debug, Clone, clap::Subcommand)]
pub enum ExcludedCommand {
    /// Get excluded selectors
    Get,

    /// Add an excluded selector
    #[command(subcommand)]
    Add(GatewaySelector),

    /// Remove an excluded selector
    #[command(subcommand)]
    Remove(GatewaySelector),
}

impl ExcludedCommand {
    pub async fn execute(self, mut rpc_client: RpcClient) -> anyhow::Result<()> {
        match self {
            ExcludedCommand::Get => {
                let excluded = rpc_client.get_excluded_gateway_selectors().await?;
                Rows::default()
                    .list("Excluded", excluded.excluded.iter().map(display_selector))
                    .print();
                return Ok(());
            }
            ExcludedCommand::Add(selector) => {
                rpc_client
                    .add_excluded_gateway_selector(selector.try_into()?)
                    .await?
            }
            ExcludedCommand::Remove(selector) => {
                rpc_client
                    .remove_excluded_gateway_selector(selector.try_into()?)
                    .await?
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use clap::Parser;

    use super::*;

    const GW_ID: &str = "2zHiExNRKiCXVKS35SNKtK4apGfZELMpA1jJ2gVevJoz";

    #[derive(Parser)]
    struct Cli {
        #[command(subcommand)]
        command: ExcludedCommand,
    }

    /// Parse `nym-vpnc excluded add <args>` down to the selector sent to the daemon.
    fn parse_add(args: &[&str]) -> anyhow::Result<nym_vpn_lib_types::GatewaySelector> {
        let cli = Cli::try_parse_from(["excluded", "add"].iter().chain(args))?;
        let ExcludedCommand::Add(selector) = cli.command else {
            anyhow::bail!("expected the add subcommand");
        };
        selector.try_into()
    }

    #[test]
    fn excluded_add_parses_every_selector_kind() {
        for (args, displayed) in [
            (["id", GW_ID], format!("gateway {GW_ID}")),
            (["country", "FR"], "country FR".to_string()),
            (["region", "California"], "region California".to_string()),
        ] {
            assert_eq!(display_selector(&parse_add(&args).unwrap()), displayed);
        }
    }

    #[test]
    fn excluded_add_rejects_invalid_values() {
        assert!(parse_add(&["id", "not-a-gateway-id"]).is_err());
        assert!(parse_add(&["country", "not-a-country"]).is_err());
    }
}
