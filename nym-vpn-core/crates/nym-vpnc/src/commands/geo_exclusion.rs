// Copyright 2026 - Nym Technologies SA <contact@nymtech.net>
// SPDX-License-Identifier: GPL-3.0-only

use anyhow::Result;
use clap::builder::ValueParserFactory;
use nym_vpn_proto::rpc_client::RpcClient;

use crate::{
    boolean_option::BooleanOption,
    display_helpers::{Rows, display_on_off},
};

#[derive(Debug, Clone, clap::Subcommand)]
pub enum Command {
    /// Get the Geo Exclusion configuration
    Get,

    /// Set Geo Exclusion configuration
    ///
    /// Example: nym-vpnc geo-exclusion set --enabled on --excluded-countries CN RU
    #[command(arg_required_else_help = true)]
    Set(SetParams),
}

#[derive(Debug, Clone, clap::Args)]
pub struct SetParams {
    /// Enable or disable Geo Exclusion
    #[arg(long, value_parser = BooleanOption::value_parser())]
    enabled: Option<BooleanOption>,

    /// Listen port for Geo Exclusion (1–65535)
    #[arg(long, value_name = "PORT")]
    listen_port: Option<u16>,

    /// Two-letter uppercase ISO 3166-1 alpha-2 country codes whose traffic bypasses the proxy,
    /// e.g. CN RU US. Passing no codes clears the list.
    #[arg(long, value_name = "COUNTRIES", num_args = 0.., value_delimiter = ',')]
    excluded_countries: Option<Vec<String>>,
}

impl Command {
    pub async fn execute(self, mut rpc_client: RpcClient) -> Result<()> {
        match self {
            Command::Get => {
                let config = rpc_client.get_config().await?;
                let geo_exclusion = &config.geo_exclusion;
                let excluded_countries = if geo_exclusion.excluded_countries.is_empty() {
                    "none".to_owned()
                } else {
                    geo_exclusion.excluded_countries.join(", ")
                };
                Rows::default()
                    .row("Geo exclusion", display_on_off(geo_exclusion.enabled))
                    .row("Listen port", geo_exclusion.listen_port)
                    .row("Excluded countries", excluded_countries)
                    .print();
                Ok(())
            }
            Command::Set(params) => params.execute(rpc_client).await,
        }
    }
}

impl SetParams {
    pub async fn execute(self, mut rpc_client: RpcClient) -> Result<()> {
        let Self {
            enabled,
            listen_port,
            excluded_countries,
        } = self;
        if let Some(port) = listen_port {
            rpc_client.set_geo_exclusion_listen_port(port).await?;
        }
        if let Some(countries) = excluded_countries {
            rpc_client
                .set_geo_exclusion_excluded_countries(countries)
                .await?;
        }
        if let Some(enabled) = enabled {
            rpc_client.set_geo_exclusion_enabled(*enabled).await?;
        }
        Ok(())
    }
}
