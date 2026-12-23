// Copyright 2026 - Nym Technologies SA <contact@nymtech.net>
// SPDX-License-Identifier: GPL-3.0-only
use crate::diagnostic::build_api_client;

use nym_client_core::client::topology_control::nym_api_provider::Config;
use nym_ip_packet_client::IprClientConnect;
use nym_platform_metadata::new_user_agent;
use nym_sdk::{
    DebugConfig, NymApiTopologyProvider, NymNetworkDetails, TopologyProvider,
    mixnet::{DisconnectedMixnetClient, Ephemeral, MixnetClient, MixnetClientBuilder, Recipient},
};
use nym_topology::HardcodedTopologyProvider;
use nym_validator_client::{client::NymApiClientExt, models::described::v2::NymNodeDescriptionV2};
use nym_vpn_lib_types::{DiagnosticRegisterParams, DiagnosticResult, RegistrationReport};
use nym_vpn_network_config::Network;

use std::time::Duration;
use tokio_util::sync::CancellationToken;

pub(crate) struct FiveHopDiagnostic;

impl FiveHopDiagnostic {
    pub(crate) async fn check_mixnet_connection(
        registration_report: &mut RegistrationReport,
        network: &Network,
        parameters: &DiagnosticRegisterParams,
    ) {
        let topology_provider = match setup_topology(network).await {
            Ok(provider) => provider,
            Err(e) => {
                registration_report.mixnet_client_build = DiagnosticResult::from_err(e);
                return;
            }
        };

        tracing::info!("Starting mixnet client");

        let disconnected_mixnet_client = match Self::build_mixnet_client(
            network.nym_network_details().clone(),
            &parameters.gateway,
            Box::new(topology_provider),
        ) {
            Ok(client) => {
                registration_report.mixnet_client_build = DiagnosticResult::<()>::SUCCESS;
                client
            }
            Err(e) => {
                registration_report.mixnet_client_build = DiagnosticResult::from_err(e);
                return;
            }
        };

        let mixnet_client = match Box::pin(tokio::time::timeout(
            Duration::from_secs(10),
            disconnected_mixnet_client.connect_to_mixnet(),
        ))
        .await
        {
            Ok(Ok(client)) => {
                registration_report.mixnet_client_start = Some(DiagnosticResult::<()>::SUCCESS);
                client
            }
            Ok(Err(e)) => {
                registration_report.mixnet_client_start = Some(DiagnosticResult::from_err(e));
                return;
            }
            Err(e) => {
                registration_report.mixnet_client_start = Some(DiagnosticResult::from_err(e));
                return;
            }
        };

        tracing::info!("Mixnet client started");

        let gateway = match describe_gateway(network, &parameters.gateway).await {
            Ok(g) => g,
            Err(e) => {
                registration_report.mixnet_ipr_connect = Some(DiagnosticResult::from_err(format!(
                    "Gateway lookup failed: {e}"
                )));
                mixnet_client.disconnect().await;
                return;
            }
        };

        let mixnet_client = match lookup_ipr_address(&gateway) {
            Ok(address) => {
                tracing::info!("Connecting to IPR...");
                let (result, mixnet_client) =
                    Self::mixnet_ipr_connect(mixnet_client, address).await;
                match result {
                    Ok(()) => {
                        registration_report.mixnet_ipr_connect =
                            Some(DiagnosticResult::<()>::SUCCESS)
                    }
                    Err(e) => {
                        registration_report.mixnet_ipr_connect = Some(DiagnosticResult::from_err(
                            format!("IPR handshake failed: {e}"),
                        ))
                    }
                }
                mixnet_client
            }
            Err(e) => {
                registration_report.mixnet_ipr_connect = Some(DiagnosticResult::from_err(format!(
                    "IPR address lookup failed: {e}"
                )));
                mixnet_client
            }
        };

        mixnet_client.disconnect().await;
    }

    fn build_mixnet_client(
        network: NymNetworkDetails,
        gateway_id: &str,
        topology_provider: Box<dyn TopologyProvider + Send + Sync>,
    ) -> Result<DisconnectedMixnetClient<Ephemeral>, Box<nym_sdk::Error>> {
        let builder = MixnetClientBuilder::new_ephemeral()
            .with_user_agent(new_user_agent!())
            .request_gateway(gateway_id.into())
            .network_details(network)
            .debug_config(debug_config())
            .credentials_mode(false)
            .no_hostname(true)
            .custom_topology_provider(topology_provider);

        builder.build().map_err(Box::new)
    }

    async fn mixnet_ipr_connect(
        mixnet_client: MixnetClient,
        ipr_address: Recipient,
    ) -> (Result<(), nym_ip_packet_client::Error>, MixnetClient) {
        let mut ipr_client = IprClientConnect::new(mixnet_client, CancellationToken::new());

        let result = ipr_client.connect(ipr_address).await;

        (result.map(|_| ()), ipr_client.into_mixnet_client())
    }
}

fn debug_config() -> DebugConfig {
    let mut debug_config = DebugConfig::default();

    debug_config.traffic.average_packet_delay = Duration::ZERO;
    debug_config.traffic.disable_mix_hops = true;
    debug_config
        .traffic
        .disable_main_poisson_packet_distribution = true;
    debug_config.cover_traffic.disable_loop_cover_traffic_stream = true;
    debug_config.topology.minimum_mixnode_performance = 0;
    debug_config.topology.minimum_gateway_performance = 0;
    debug_config
}

async fn setup_topology(network: &Network) -> anyhow::Result<HardcodedTopologyProvider> {
    let api_client = build_api_client(network).await?;
    const DEFAULT_CONFIG: Config = Config {
        min_mixnode_performance: 0,
        min_gateway_performance: 0,
        use_extended_topology: true,
        ignore_egress_epoch_role: true,
    };

    let mut topology_provider = NymApiTopologyProvider::new(DEFAULT_CONFIG, api_client);

    let topology = topology_provider
        .get_new_topology()
        .await
        .ok_or(anyhow::anyhow!("Failed to get topology"))?;

    Ok(HardcodedTopologyProvider::new(topology))
}

async fn describe_gateway(
    network: &Network,
    gateway_id: &str,
) -> anyhow::Result<NymNodeDescriptionV2> {
    let api_client = build_api_client(network).await?;

    let described_nodes = api_client
        .get_all_described_nodes_v2()
        .await
        .map_err(|e| anyhow::anyhow!("Failed to fetch described nodes : {e}"))?;

    described_nodes
        .into_iter()
        .find(|g| g.ed25519_identity_key().to_base58_string() == gateway_id)
        .ok_or(anyhow::anyhow!("Gateway requested not found"))
}

fn lookup_ipr_address(gateway: &NymNodeDescriptionV2) -> anyhow::Result<Recipient> {
    gateway
        .description
        .ip_packet_router
        .as_ref()
        .and_then(|a| Recipient::try_from_base58_string(&a.address).ok())
        .ok_or(anyhow::anyhow!(
            "Failed to get IPR address for chosen gateway",
        ))
}
