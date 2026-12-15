// Copyright 2026 - Nym Technologies SA <contact@nymtech.net>
// SPDX-License-Identifier: GPL-3.0-only

use std::time::Duration;

use nym_http_api_client::Client as HttpApiClient;
use nym_network_defaults::v2::NymNetworkDetails;
use nym_sdk::UserAgent;
use nym_validator_client::nym_api::NymApiClientExt;
use nym_vpn_api_client::{VpnApiClient, api_urls_to_urls, fronted_read_only_http_client};

use crate::{Error, Result, discovery::Discovery, envs::RegisteredNetworks, signed_discovery};

const NETWORK_TIMEOUT: Duration = Duration::from_secs(10);

/// Network fetcher responsible for interaction with Nym API.
#[derive(Debug)]
pub struct Fetcher {
    api_client: HttpApiClient,
    vpn_api_client: VpnApiClient,
    user_agent: Option<UserAgent>,
    discovery: Box<Discovery>,
}

impl Fetcher {
    /// Create an instance of `Fetcher` using HTTP API endpoints from the given discovery.
    pub fn new(discovery: Discovery, user_agent: Option<UserAgent>) -> Result<Self> {
        Ok(Self {
            user_agent: user_agent.clone(),
            api_client: build_api_client(&discovery, user_agent.clone())?,
            vpn_api_client: build_vpn_api_client(&discovery, user_agent)?,
            discovery: Box::new(discovery),
        })
    }

    /// Update internal discovery used by the fetcher.
    /// This causes recreation of the underlying HTTP API clients.
    pub(crate) fn set_discovery(&mut self, new_discovery: Discovery) -> Result<()> {
        if *self.discovery == new_discovery {
            return Ok(());
        }

        self.api_client = build_api_client(&new_discovery, self.user_agent.clone())?;
        self.vpn_api_client = build_vpn_api_client(&new_discovery, self.user_agent.clone())?;
        *self.discovery = new_discovery;

        Ok(())
    }

    /// Fetch registered networks from the API.
    pub async fn fetch_registered_networks(&self) -> Result<RegisteredNetworks> {
        self.vpn_api_client
            .get_wellknown_envs()
            .await
            .map_err(Error::GetWellKnownEnvs)
            .map(RegisteredNetworks::new)
            .map(RegisteredNetworks::without_retired)
    }

    /// Fetch discovery information from the API, verified when the network has root keys.
    pub async fn fetch_discovery(&self, network_name: &str) -> Result<Discovery> {
        let roots = signed_discovery::root_keys(network_name);
        let response = if roots.is_empty() {
            self.vpn_api_client
                .get_wellknown_discovery(network_name)
                .await
                .map_err(Error::GetWellKnownDiscovery)?
        } else {
            let signed = self
                .vpn_api_client
                .get_wellknown_discovery_signed(network_name)
                .await
                .map_err(Error::GetWellKnownDiscovery)?;
            signed_discovery::verify(
                &signed,
                network_name,
                roots,
                time::OffsetDateTime::now_utc(),
            )?
        };
        Discovery::try_from(response)
    }

    /// Fetch network details from the API.
    pub async fn fetch_network_details(&self) -> Result<Box<NymNetworkDetails>> {
        self.api_client
            .get_network_details_v2()
            .await
            .map(|response| response.network)
            .map(Box::new)
            .map_err(Box::new)
            .map_err(Error::GetNetworkDetails)
    }
}

fn build_api_client(discovery: &Discovery, user_agent: Option<UserAgent>) -> Result<HttpApiClient> {
    let api_urls =
        api_urls_to_urls(&discovery.nym_api_urls()).map_err(Error::CreateVpnApiClient)?;

    fronted_read_only_http_client(api_urls, user_agent, Some(NETWORK_TIMEOUT))
        .map_err(Error::CreateVpnApiClient)
}

fn build_vpn_api_client(
    discovery: &Discovery,
    user_agent: Option<UserAgent>,
) -> Result<VpnApiClient> {
    let vpn_api_urls =
        api_urls_to_urls(&discovery.nym_vpn_api_urls()).map_err(Error::CreateVpnApiClient)?;

    VpnApiClient::new(vpn_api_urls, user_agent).map_err(Error::CreateVpnApiClient)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_discovery_fetch() {
        let network_name = "mainnet";
        let fetcher = Fetcher::new(Discovery::default_mainnet(), None).unwrap();
        let discovery = fetcher.fetch_discovery(network_name).await.unwrap();
        assert_eq!(discovery.network_name, network_name);
    }
}
