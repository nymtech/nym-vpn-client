// Copyright 2026 - Nym Technologies SA <contact@nymtech.net>
// SPDX-License-Identifier: GPL-3.0-only

use std::sync::Arc;

use nym_vpn_api_client::{VpnApiClient, VpnApiClientProvider};
use nym_vpn_lib_types::UserAgent;

use crate::{environment::NymEnvironment, error::VpnError};

/// The VPN API client of one environment, shared by the account, the account storage and the
/// gateway cache so each learns which address answered.
#[derive(uniffi::Object)]
pub struct NymVpnApiClient {
    pub(crate) provider: VpnApiClientProvider,
}

#[uniffi::export(async_runtime = "tokio")]
impl NymVpnApiClient {
    #[uniffi::constructor]
    pub async fn from_environment(
        environment: Arc<NymEnvironment>,
        user_agent: UserAgent,
    ) -> Result<Self, VpnError> {
        let client = VpnApiClient::from_network(
            environment.inner().nym_network_details(),
            Some(user_agent.into()),
        )
        .await
        .map_err(VpnError::internal)?;
        Ok(Self {
            provider: VpnApiClientProvider::new(client),
        })
    }
}
