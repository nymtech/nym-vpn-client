// Copyright 2026 - Nym Technologies SA <contact@nymtech.net>
// SPDX-License-Identifier: GPL-3.0-only

mod algorithm;
mod error;
mod gateway_cache;
mod geo_ip;
mod independence;
mod selector;
#[cfg(test)]
mod tests;

use std::{sync::Arc, time::Duration};

use nym_gateway_directory::{
    BlacklistReason, BlacklistedGateways, GatewayClient, Location, NodeIdentity,
};
use nym_vpn_lib_types::{
    EntryPoint, ExitPoint, GatewayIndependence, GatewaySelectionAlgorithmConfig, TentativeGateways,
    TunnelType,
};
use nym_vpn_store::keys::wireguard::WireguardKeysDb;
use tokio::{
    sync::{RwLock, mpsc, oneshot, watch},
    task::JoinHandle,
};
use tokio_util::sync::CancellationToken;

use crate::tunnel_state_machine::{
    TunnelSettings,
    tunnel::gateway_provider::{
        algorithm::{AlgorithmHandler, SelectionAlgorithm, SelectionAlgorithmConfig},
        gateway_cache::GatewayCache,
        geo_ip::{FetcherCommand, GeoIpClient, GeoIpFetcher, GeoIpProvider, QueryControl},
    },
};

pub use error::GatewayProviderError;
pub use selector::SelectedGateways;

pub type GatewayProviderEventSender = mpsc::UnboundedSender<GatewayProviderEvent>;
pub type GatewayProviderEventReceiver = mpsc::UnboundedReceiver<GatewayProviderEvent>;

type SelectionResult = Result<SelectedGateways, GatewayProviderError>;

#[derive(Clone)]
pub struct GatewayProviderSettings {
    pub(crate) entry_point: Box<EntryPoint>,
    pub(crate) exit_point: Box<ExitPoint>,
    pub(crate) tunnel_type: TunnelType,
    pub(crate) residential_exit: bool,
    pub(crate) gateway_selection_algorithm_config: GatewaySelectionAlgorithmConfig,
    pub(crate) gateway_independence: GatewayIndependence,
}

impl From<&TunnelSettings> for GatewayProviderSettings {
    fn from(tunnel_settings: &TunnelSettings) -> Self {
        Self {
            entry_point: tunnel_settings.entry_point.clone(),
            exit_point: tunnel_settings.exit_point.clone(),
            tunnel_type: tunnel_settings.tunnel_type,
            residential_exit: tunnel_settings.residential_exit,
            gateway_selection_algorithm_config: tunnel_settings
                .gateway_selection_algorithm_config
                .clone(),
            gateway_independence: tunnel_settings.gateway_independence,
        }
    }
}

#[derive(Debug)]
pub enum GatewayProviderEvent {
    /// Falling back to random for automatic selections on entry because of lack of user location
    FallbackToRandomEntry,

    /// Falling back to random for automatic selections on exit because of lack of user and gateway location
    FallbackToRandomExit,
}

#[derive(Clone)]
pub struct GatewayProvider<C: GatewayCache> {
    gateway_cache: C,
    algo_handler: AlgorithmHandler,
    blacklisted_gateways: BlacklistedGateways,
    query_control: Arc<RwLock<QueryControl>>,
    query_control_tx: mpsc::UnboundedSender<FetcherCommand>,
    location_rx: watch::Receiver<Option<Location>>,
}

impl<C: GatewayCache> GatewayProvider<C> {
    pub fn new(
        gateway_cache: C,
        geo_ip_client: impl GeoIpClient,
        settings: GatewayProviderSettings,
        wg_keys_db: WireguardKeysDb,
        shutdown_token: CancellationToken,
    ) -> (Self, JoinHandle<()>) {
        let blacklisted_gateways = BlacklistedGateways::new();
        let (query_control_tx, query_control_rx) = mpsc::unbounded_channel();
        let (location_tx, location_rx) = watch::channel(None);

        let mut geo_ip_provider = GeoIpProvider::new(location_rx.clone());
        let geo_ip_fetcher = GeoIpFetcher::new(
            settings
                .gateway_selection_algorithm_config
                .enable_geo_location,
            Box::new(geo_ip_client),
            query_control_rx,
            location_tx,
            shutdown_token.child_token(),
        );
        let query_control = geo_ip_fetcher.query_control();
        let geo_ip_fetcher_handle = tokio::spawn(geo_ip_fetcher.run());

        let gateway_cache_clone = gateway_cache.clone();
        let blacklisted_gateways_clone = blacklisted_gateways.clone();
        let (algo_req_tx, algo_req_rx) = mpsc::unbounded_channel();
        let selection_algorithm_handle = tokio::spawn(async move {
            let latest_location = if settings
                .gateway_selection_algorithm_config
                .enable_geo_location
            {
                shutdown_token
                    .run_until_cancelled(geo_ip_provider.initial_location())
                    .await
                    .flatten()
            } else {
                None
            };
            let config = SelectionAlgorithmConfig {
                blacklisted_gateways: blacklisted_gateways_clone,
                wg_keys_db,
                latest_location,
                settings,
            };
            SelectionAlgorithm::new(
                config,
                algo_req_rx,
                gateway_cache_clone,
                geo_ip_provider,
                shutdown_token,
            )
            .run()
            .await
        });

        // unify the two local handles into one
        let gateway_provider_handle = tokio::spawn(async {
            let _ = geo_ip_fetcher_handle.await;
            let _ = selection_algorithm_handle.await;
        });
        let algo_handler = AlgorithmHandler::from(algo_req_tx);

        (
            Self {
                gateway_cache,
                algo_handler,
                blacklisted_gateways,
                query_control_tx,
                query_control,
                location_rx,
            },
            gateway_provider_handle,
        )
    }

    /// Returns the latest user geo location, if available.
    /// Subscribe to user geo location updates. The location is `None` when the last lookup failed.
    pub fn subscribe_user_location(&self) -> watch::Receiver<Option<Location>> {
        self.location_rx.clone()
    }

    pub fn user_location(&self) -> Option<Location> {
        self.location_rx.borrow().clone()
    }

    pub async fn next_selection(&self) -> Option<SelectionResult> {
        self.algo_handler.get_algorithm_next_selection().await
    }

    pub async fn tentative_gateways(&self) -> TentativeGateways {
        // In steady state the stream always has a value buffered, so this peek
        // returns immediately. However, `set_tunnel_settings` (triggered on every
        // connect press via `set_gateway_independence`) swaps in a brand-new,
        // empty stream and asks the algorithm to recompute. When this RPC is
        // queried in that window we must wait for the first fresh selection to
        // land rather than reporting `NoGatewaysAvailable` against an empty
        // stream. The wait is still bounded: a genuinely failing selection (e.g.
        // an empty gateway pool) yields an `Err` quickly, so this only ever
        // blocks while a real selection is in flight.
        match tokio::time::timeout(
            Duration::from_millis(100),
            self.algo_handler.peek_algorithm_next_selection(),
        )
        .await
        {
            Ok(Some(res)) => res,
            Ok(None) | Err(_) => TentativeGateways::NoGatewaysAvailable,
        }
    }

    async fn start_fetching_again(&self) {
        if self.query_control_tx.send(FetcherCommand::Fetch).is_err() {
            tracing::warn!("Could send fetch control message to geo ip fetcher");
        }
    }

    async fn abort_any_fetch(&self) {
        let (done_tx, done_rx) = oneshot::channel();
        if self
            .query_control_tx
            .send(FetcherCommand::Abort(done_tx))
            .is_err()
        {
            tracing::warn!("Could send abort control message to geo ip fetcher");
        }
        if done_rx.await.is_err() {
            tracing::warn!("Geo ip fetcher did not respond to abort command");
        }
    }

    /// Set if geo-location should be used by the algorithm, based on user's
    /// preference
    async fn set_enabled_geo_location(&self, enabled: bool) {
        let do_not_query = {
            let mut query_control = self.query_control.write().await;
            query_control.set_enabled(enabled);
            query_control.do_not_query()
        };
        if do_not_query {
            self.abort_any_fetch().await;
        } else {
            self.start_fetching_again().await;
        }
    }

    /// Set the activation for geo-location based on connection status, to avoid
    /// false locations being used.
    /// Being active means we try to query the location from the API. We want to
    /// deactivate this in certain states of TSM, when the queries are proxied.
    pub async fn set_active_geo_location(&self, active: bool) {
        let do_not_query = {
            let mut query_control = self.query_control.write().await;
            query_control.set_active(active);
            query_control.do_not_query()
        };
        if do_not_query {
            self.abort_any_fetch().await;
        } else {
            self.start_fetching_again().await;
        }
    }

    pub async fn set_tunnel_settings(
        &self,
        settings: GatewayProviderSettings,
        use_bridges: bool,
    ) -> Result<(), crate::tunnel_state_machine::Error> {
        self.set_enabled_geo_location(
            settings
                .gateway_selection_algorithm_config
                .enable_geo_location,
        )
        .await;

        self.algo_handler
            .set_new_settings(settings, use_bridges)
            .await
            .map_err(|err| {
                tracing::error!("Gateway provider set tunnel settings: {err:?}");
                crate::tunnel_state_machine::Error::GatewayProviderDown
            })?;
        Ok(())
    }

    pub async fn replace_gateway_client(&self, gateway_client: GatewayClient) {
        self.gateway_cache
            .replace_gateway_client(gateway_client)
            .ok();
    }

    pub fn set_gateway_cache_paused(&self, paused: bool) {
        if let Err(e) = self.gateway_cache.set_paused(paused) {
            tracing::warn!(
                "Failed to {} the gateway cache: {e}",
                if paused { "pause" } else { "resume" }
            );
        }
    }

    pub fn blacklisted_gateways(&self) -> BlacklistedGateways {
        self.blacklisted_gateways.clone()
    }

    pub async fn add_blacklisted_gateway(
        &self,
        gateway_identifier: NodeIdentity,
        reason: BlacklistReason,
    ) {
        if let Err(e) = self.blacklisted_gateways.add(gateway_identifier, reason) {
            tracing::error!(
                "Failed to add gateway {} to blacklisted gateway list: {e}",
                gateway_identifier
            );
        } else {
            tracing::warn!(
                skip_sentry = true,
                "Blacklisted gateway {gateway_identifier} ({reason})"
            );
            // Re-create gateway selections to reflect the addition to the blacklist.
            let _ = self.algo_handler.reset().await.inspect_err(|err| {
                tracing::warn!(
                    "Could not reset gateway selections after blacklisting a gateway: {err:?}"
                )
            });
        }
    }

    pub async fn set_tunnel_monitor_event_sender(&self, sender: GatewayProviderEventSender) {
        if let Err(err) = self.algo_handler.set_new_event_sender(sender).await {
            tracing::warn!("Could not update event sender: {err:?}");
        }
    }
}
