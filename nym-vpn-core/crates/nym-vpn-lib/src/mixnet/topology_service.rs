// Copyright 2025 - Nym Technologies SA <contact@nymtech.net>
// SPDX-License-Identifier: GPL-3.0-only

use std::{sync::Arc, time::Duration};

use async_trait::async_trait;
use nym_client_core::{NymTopology, client::topology_control::nym_api_provider::Config};
use nym_common::trace_err_chain;
use nym_http_api_client::Client;
use nym_network_defaults::v2::NymNetworkDetails;
use nym_sdk::{NymApiTopologyProvider, TopologyProvider};
use nym_vpn_api_client::{api_urls_to_urls, fronted_http_client};
use tokio::{
    sync::{
        Mutex,
        mpsc::{self, UnboundedReceiver, UnboundedSender},
        oneshot::{self, Sender},
    },
    task::JoinHandle,
    time::Instant,
};
use tokio_util::sync::CancellationToken;

use crate::mixnet::{DEFAULT_MIN_GATEWAY_PERFORMANCE, DEFAULT_MIN_MIXNODE_PERFORMANCE};

#[derive(Debug, Clone)]
pub struct VpnTopologyServiceHandle {
    tx: UnboundedSender<Command>,
    nym_api_client: Arc<Mutex<Client>>,
}

impl VpnTopologyServiceHandle {
    fn new(tx: UnboundedSender<Command>, nym_api_client: Arc<Mutex<Client>>) -> Self {
        Self { tx, nym_api_client }
    }

    /// The nym-api client every consumer shares, so what one learns about dead addresses is known to all.
    pub async fn nym_api_client(&self) -> Client {
        self.nym_api_client.lock().await.clone()
    }

    pub(crate) async fn update_network(
        &self,
        network: &NymNetworkDetails,
        user_agent: &crate::UserAgent,
    ) {
        let client = api_urls_to_urls(&network.nym_api_urls())
            .and_then(|urls| fronted_http_client(urls, Some(user_agent.clone()), None));
        let mut current = self.nym_api_client.lock().await;
        match client {
            // Same addresses: keep the client, so what it learned about dead ones is not lost.
            Ok(client) if client.base_urls() == current.base_urls() => {}
            Ok(client) => *current = client,
            Err(err) => tracing::warn!("Failed to rebuild the nym-api client: {err}"),
        }
    }

    pub async fn fetch(&self) -> Option<NymTopology> {
        let (completion_tx, completion_rx) = oneshot::channel();
        if self.tx.send(Command::Fetch { completion_tx }).is_ok() {
            completion_rx.await.ok().flatten()
        } else {
            None
        }
    }

    /// Does not wait for an in-flight fetch. The queue is ordered, so every later fetch sees the new
    /// config, and the returned receiver resolves once the earlier commands are done.
    pub fn update_config(
        &self,
        min_mixnode_performance: u8,
        min_gateway_performance: u8,
    ) -> oneshot::Receiver<()> {
        let (completion_tx, completion_rx) = oneshot::channel();
        let _ = self.tx.send(Command::UpdateConfig {
            min_mixnode_performance,
            min_gateway_performance,
            completion_tx,
        });
        completion_rx
    }

    pub fn make_topology_provider(&self) -> VpnTopologyProvider {
        VpnTopologyProvider::new(self.tx.clone())
    }

    /// Clear the cached topology when the network environment changes. Does not wait for an
    /// in-flight fetch: the queue is ordered, so every later fetch sees the cleared cache.
    pub fn clear_cache(&self) {
        let (completion_tx, _) = oneshot::channel();
        let _ = self.tx.send(Command::ClearCache { completion_tx });
    }
}

const DEFAULT_CONFIG: Config = Config {
    min_mixnode_performance: DEFAULT_MIN_MIXNODE_PERFORMANCE,
    min_gateway_performance: DEFAULT_MIN_GATEWAY_PERFORMANCE,
    use_extended_topology: false,
    ignore_egress_epoch_role: true,
};

const TOPOLOGY_EXPIRY: Duration = Duration::from_secs(60 * 5);

#[derive(Debug)]
pub struct VpnTopologyService {
    rx: UnboundedReceiver<Command>,
    latest_topology: Option<CachedTopology>,
    nym_api_client: Arc<Mutex<Client>>,
    config: Config,
    shutdown_token: CancellationToken,
}

impl VpnTopologyService {
    pub fn spawn(
        nym_api_client: Client,
        shutdown_token: CancellationToken,
    ) -> (VpnTopologyServiceHandle, JoinHandle<()>) {
        let (tx, rx) = mpsc::unbounded_channel();
        let config = DEFAULT_CONFIG;
        let nym_api_client = Arc::new(Mutex::new(nym_api_client));
        let service = Self {
            rx,
            nym_api_client: nym_api_client.clone(),
            latest_topology: None,
            config,
            shutdown_token,
        };

        let join_handle = tokio::spawn(service.run());
        let service_handle = VpnTopologyServiceHandle::new(tx, nym_api_client);

        (service_handle, join_handle)
    }

    async fn run(mut self) {
        loop {
            tokio::select! {
                Some(command) = self.rx.recv() => match command {
                    Command::Fetch { completion_tx } => {
                        completion_tx.send(self.get_cached_or_fetch().await).ok();
                    }
                    Command::UpdateConfig {
                        min_mixnode_performance,
                        min_gateway_performance,
                        completion_tx,
                    } => {
                        if self.config.min_mixnode_performance != min_mixnode_performance
                            || self.config.min_gateway_performance != min_gateway_performance
                        {
                            tracing::info!(
                                "Performance thresholds have changed. Clearing topology cache"
                            );
                            self.config.min_mixnode_performance = min_mixnode_performance;
                            self.config.min_gateway_performance = min_gateway_performance;
                            self.latest_topology = None;
                        }
                        completion_tx.send(()).ok();
                    }
                    Command::ClearCache { completion_tx } => {
                        tracing::info!("Clearing topology cache");
                        self.latest_topology = None;
                        completion_tx.send(()).ok();
                    }
                },
                _ = self.shutdown_token.cancelled() => break,
            }
        }
    }

    /// Get cached topology or fetch one from network if cached topology has expired or if there is no cached topology.
    async fn get_cached_or_fetch(&mut self) -> Option<NymTopology> {
        if let Some(cached_topology) = self.latest_topology.as_ref() {
            if cached_topology.timestamp.elapsed() > TOPOLOGY_EXPIRY {
                tracing::info!("Topology cache has expired. Refreshing from network...");

                match self.fetch().await {
                    Ok(topology) => {
                        tracing::info!("Updated topology");
                        self.latest_topology.replace(CachedTopology {
                            topology: topology.clone(),
                            timestamp: Instant::now(),
                        });
                        Some(topology)
                    }
                    Err(err) => {
                        trace_err_chain!(err, "failed to fetch topology");
                        tracing::info!("Fallback to using cached topology");
                        Some(cached_topology.topology.clone())
                    }
                }
            } else {
                tracing::info!("Cached topology is still valid. Returning it");

                Some(cached_topology.topology.clone())
            }
        } else {
            tracing::info!("No topology cache found. Fetching from network...");

            match self.fetch().await {
                Ok(topology) => {
                    tracing::info!("Updated topology");
                    self.latest_topology.replace(CachedTopology {
                        topology: topology.clone(),
                        timestamp: Instant::now(),
                    });
                    Some(topology)
                }
                Err(err) => {
                    trace_err_chain!(err, "failed to fetch topology");
                    tracing::info!("No fallback topology available");
                    None
                }
            }
        }
    }

    /// Fetch new topology from the network.
    async fn fetch(&self) -> Result<NymTopology, VpnTopologyServiceError> {
        let mut topology_provider =
            NymApiTopologyProvider::new(self.config, self.nym_api_client.lock().await.clone());

        let topology = topology_provider
            .get_new_topology()
            .await
            .ok_or(VpnTopologyServiceError::NetworkError)?;

        Ok(topology)
    }
}

enum Command {
    Fetch {
        completion_tx: Sender<Option<NymTopology>>,
    },
    UpdateConfig {
        min_mixnode_performance: u8,
        min_gateway_performance: u8,
        completion_tx: Sender<()>,
    },
    ClearCache {
        completion_tx: Sender<()>,
    },
}

#[derive(Debug)]
struct CachedTopology {
    topology: NymTopology,
    timestamp: Instant,
}

#[derive(Debug, thiserror::Error)]
pub enum VpnTopologyServiceError {
    #[error("failed to fetch topology from network")]
    NetworkError,
}

#[derive(Debug, Clone)]
pub struct VpnTopologyProvider {
    tx: UnboundedSender<Command>,
}

impl VpnTopologyProvider {
    fn new(tx: UnboundedSender<Command>) -> Self {
        Self { tx }
    }
}

#[async_trait]
impl TopologyProvider for VpnTopologyProvider {
    async fn get_new_topology(&mut self) -> Option<NymTopology> {
        let (tx, rx) = oneshot::channel();

        if self.tx.send(Command::Fetch { completion_tx: tx }).is_ok() {
            rx.await.ok().flatten()
        } else {
            None
        }
    }
}
