// Copyright 2026 - Nym Technologies SA <contact@nymtech.net>
// SPDX-License-Identifier: GPL-3.0-only

use std::collections::VecDeque;

use nym_gateway_directory::{Location, NodeIdentity};
use nym_vpn_lib_types::TentativeGateways;
use nym_vpn_store::keys::wireguard::WireguardKeysDb;
use tokio::sync::{mpsc, oneshot};
use tokio_util::sync::CancellationToken;

use crate::{
    GatewayProviderError,
    tunnel_state_machine::tunnel::gateway_provider::{
        GatewayProviderEventSender, GatewayProviderSettings, SelectionResult,
        gateway_cache::GatewayCache,
        geo_ip::{GeoIpProvider, TIMEOUT_INITIAL_LOCATION},
        selector::{ExcludedGatewaySelectors, select_gateways},
    },
};

pub enum AlgorithmRequest {
    Peek {
        response: oneshot::Sender<TentativeGateways>,
    },
    NextSelection {
        response: oneshot::Sender<SelectionResult>,
    },
    SetSettings {
        settings: GatewayProviderSettings,
        /// Whether the entry gateway must support bridges; owned by the connecting state.
        use_bridges: bool,
        response: oneshot::Sender<()>,
    },
    SetEventSender {
        event_sender: GatewayProviderEventSender,
        response: oneshot::Sender<()>,
    },
    Restricted {
        identity: NodeIdentity,
        response: oneshot::Sender<()>,
    },
    /// Discard the pre-computed selections, e.g. after the excluded selectors changed.
    Reset { response: oneshot::Sender<()> },
}

#[derive(Clone)]
pub struct AlgorithmHandler {
    req_tx: mpsc::UnboundedSender<AlgorithmRequest>,
}

impl From<mpsc::UnboundedSender<AlgorithmRequest>> for AlgorithmHandler {
    fn from(req_tx: mpsc::UnboundedSender<AlgorithmRequest>) -> Self {
        Self { req_tx }
    }
}

impl AlgorithmHandler {
    pub async fn peek_algorithm_next_selection(&self) -> Option<TentativeGateways> {
        let (response, rx) = oneshot::channel();
        self.req_tx.send(AlgorithmRequest::Peek { response }).ok()?;
        rx.await.ok()
    }

    pub async fn get_algorithm_next_selection(&self) -> Option<SelectionResult> {
        let (response, rx) = oneshot::channel();
        self.req_tx
            .send(AlgorithmRequest::NextSelection { response })
            .ok()?;
        rx.await.ok()
    }

    pub async fn set_new_settings(
        &self,
        settings: GatewayProviderSettings,
        use_bridges: bool,
    ) -> Result<(), GatewayProviderError> {
        let (response, rx) = oneshot::channel();
        self.req_tx
            .send(AlgorithmRequest::SetSettings {
                settings,
                use_bridges,
                response,
            })
            .map_err(|_| GatewayProviderError::AlgorithmShutDown)?;
        rx.await
            .map_err(|_| GatewayProviderError::AlgorithmInternal)
    }

    pub async fn set_new_event_sender(
        &self,
        event_sender: GatewayProviderEventSender,
    ) -> Result<(), GatewayProviderError> {
        let (response, rx) = oneshot::channel();
        self.req_tx
            .send(AlgorithmRequest::SetEventSender {
                event_sender,
                response,
            })
            .map_err(|_| GatewayProviderError::AlgorithmShutDown)?;
        rx.await
            .map_err(|_| GatewayProviderError::AlgorithmInternal)
    }

    pub async fn restrict(&self, identity: NodeIdentity) -> Result<(), GatewayProviderError> {
        let (response, rx) = oneshot::channel();
        self.req_tx
            .send(AlgorithmRequest::Restricted { identity, response })
            .map_err(|_| GatewayProviderError::AlgorithmShutDown)?;
        rx.await
            .map_err(|_| GatewayProviderError::AlgorithmInternal)
    }

    pub async fn reset(&self) -> Result<(), GatewayProviderError> {
        let (response, rx) = oneshot::channel();
        self.req_tx
            .send(AlgorithmRequest::Reset { response })
            .map_err(|_| GatewayProviderError::AlgorithmShutDown)?;
        rx.await
            .map_err(|_| GatewayProviderError::AlgorithmInternal)
    }
}

const CACHE_SIZE: usize = 10;

fn result_to_tentative(val: &SelectionResult) -> TentativeGateways {
    match val {
        Ok(selected_gateways) => TentativeGateways::Selected {
            entry: Box::new(selected_gateways.entry_gateway().clone().into()),
            exit: Box::new(selected_gateways.exit_gateway().clone().into()),
        },
        Err(GatewayProviderError::NeedsRelaxedIndependenceCriteria) => {
            TentativeGateways::NeedsRelaxedIndependenceCriteria
        }
        Err(_) => TentativeGateways::NoGatewaysAvailable,
    }
}

struct SelectionCache<Cache> {
    tx: mpsc::Sender<SelectionResult>,
    rx: mpsc::Receiver<SelectionResult>,
    peeked_head: Option<SelectionResult>,
    // number of ok values in the cache, so that we know to return one of those instead of one of
    // multiple errors that might have accumulated in the cache
    oks_in_cache: usize,
    // queue up cache consumers when the cache is empty, so that pushed values get consumed
    // immediately instead of being pushed to the cache
    next_response_queue: VecDeque<oneshot::Sender<SelectionResult>>,
    peek_response_queue: VecDeque<oneshot::Sender<TentativeGateways>>,

    gateway_cache: Cache,
    excluded_gateway_selectors: ExcludedGatewaySelectors,
    wg_keys_db: WireguardKeysDb,
}

impl<Cache> SelectionCache<Cache> {
    fn new(
        gateway_cache: Cache,
        excluded_gateway_selectors: ExcludedGatewaySelectors,
        wg_keys_db: WireguardKeysDb,
    ) -> Self {
        let (tx, rx) = mpsc::channel(CACHE_SIZE);
        Self {
            tx,
            rx,
            peeked_head: None,
            oks_in_cache: 0,
            next_response_queue: VecDeque::new(),
            peek_response_queue: VecDeque::new(),
            gateway_cache,
            excluded_gateway_selectors,
            wg_keys_db,
        }
    }

    fn reset(&mut self) {
        let (tx, rx) = mpsc::channel(CACHE_SIZE);
        self.tx = tx;
        self.rx = rx;
        self.peeked_head = None;
        self.oks_in_cache = 0;
    }

    fn remove_any<F>(&mut self, reason: F)
    where
        F: Fn(&SelectionResult) -> bool,
    {
        self.clear_head_of_errors();
        let mut buff = Vec::with_capacity(self.rx.len() + 1);
        while let Ok(val) = self.try_recv() {
            if !reason(&val) {
                // values we still keep
                buff.push(val);
            } else {
                //values we remove
                if val.is_ok() {
                    // update the counter, in case we remove an Ok value
                    self.oks_in_cache = self.oks_in_cache.saturating_sub(1);
                }
            }
        }
        // if only errors are left, we reset the entire buffer and hope for a better
        // (non-error) result next
        if self.oks_in_cache == 0 {
            // only outdated errors are left
            return;
        }
        let mut buff = buff.into_iter();
        // the head doesn't take a slot of the channel, so everything fits back
        self.peeked_head = buff.next();
        for val in buff {
            let _ = self.tx.try_send(val);
        }
    }

    fn try_recv(&mut self) -> Result<SelectionResult, mpsc::error::TryRecvError> {
        if let Some(val) = self.peeked_head.take() {
            Ok(val)
        } else {
            self.rx.try_recv()
        }
    }

    fn peek(&mut self) -> Result<TentativeGateways, mpsc::error::TryRecvError> {
        match self.peeked_head {
            Some(ref val) => Ok(result_to_tentative(val)),
            None => {
                let val = self.rx.try_recv()?;
                let peeked = result_to_tentative(&val);
                self.peeked_head = Some(val);
                Ok(peeked)
            }
        }
    }

    fn clear_head_of_errors(&mut self) {
        while self.oks_in_cache != 0
            && let Ok(val) = self.peek()
            && !matches!(val, TentativeGateways::Selected { .. })
        {
            let _ = self.try_recv();
        }
    }

    fn push_peek_response(&mut self, response: oneshot::Sender<TentativeGateways>) {
        self.clear_head_of_errors();
        match self.peek() {
            Err(mpsc::error::TryRecvError::Disconnected) => {
                tracing::error!("sender can't be dropped as it's also living in SelectionCache")
            }
            Err(mpsc::error::TryRecvError::Empty) => self.peek_response_queue.push_back(response),
            Ok(val) => {
                let _ = response.send(val);
            }
        }
    }

    fn push_next_response(&mut self, response: oneshot::Sender<SelectionResult>) {
        self.clear_head_of_errors();
        match self.try_recv() {
            Err(mpsc::error::TryRecvError::Disconnected) => {
                tracing::error!("sender can't be dropped as it's also living in SelectionCache")
            }
            Err(mpsc::error::TryRecvError::Empty) => self.next_response_queue.push_back(response),
            Ok(val) => {
                if val.is_ok() {
                    self.oks_in_cache = self.oks_in_cache.saturating_sub(1);
                }
                let _ = response.send(val);
            }
        }
    }

    async fn push_val(&mut self, val: SelectionResult) {
        for response in self.peek_response_queue.drain(..) {
            // if there are waiting peek responses, send the value directly to them
            let _ = response.send(result_to_tentative(&val));
        }
        if let Some(response) = self.next_response_queue.pop_front() {
            // if there is a waiting response, send the value directly to it instead of pushing it to the internal cache
            let _ = response.send(val);
        } else {
            let val_is_ok = val.is_ok();
            // fill the internal cache with the value, so that it can be used by future requests
            let _ = self.tx.send(val).await;
            if val_is_ok {
                self.oks_in_cache += 1;
            }
        }
    }
}

impl<C: GatewayCache> SelectionCache<C> {
    async fn continuous_select(
        &mut self,
        settings: &GatewayProviderSettings,
        use_bridges: bool,
        gateway_provider_event_sender: &Option<GatewayProviderEventSender>,
        device_location: Option<Location>,
    ) {
        loop {
            let selection = select_gateways(
                self.gateway_cache.clone(),
                &self.excluded_gateway_selectors,
                settings,
                use_bridges,
                gateway_provider_event_sender.clone(),
                device_location.clone(),
                &self.wg_keys_db,
            )
            .await;
            self.push_val(selection).await;
        }
    }
}

pub struct SelectionAlgorithmConfig {
    pub excluded_gateway_selectors: ExcludedGatewaySelectors,
    pub wg_keys_db: WireguardKeysDb,
    pub settings: GatewayProviderSettings,
}

pub struct SelectionAlgorithm<C: GatewayCache> {
    req_rx: mpsc::UnboundedReceiver<AlgorithmRequest>,
    gateway_provider_event_sender: Option<GatewayProviderEventSender>,
    selection_cache: SelectionCache<C>,
    geo_ip_provider: GeoIpProvider,
    latest_location: Option<Location>,
    settings: GatewayProviderSettings,
    use_bridges: bool,
    shutdown_token: CancellationToken,
}

impl<C: GatewayCache> SelectionAlgorithm<C> {
    pub fn new(
        config: SelectionAlgorithmConfig,
        req_rx: mpsc::UnboundedReceiver<AlgorithmRequest>,
        gateway_cache: C,
        geo_ip_provider: GeoIpProvider,
        shutdown_token: CancellationToken,
    ) -> Self {
        let selection_cache = SelectionCache::new(
            gateway_cache,
            config.excluded_gateway_selectors,
            config.wg_keys_db,
        );
        Self {
            req_rx,
            gateway_provider_event_sender: None,
            selection_cache,
            geo_ip_provider,
            latest_location: None,
            use_bridges: false,
            settings: config.settings,
            shutdown_token,
        }
    }

    fn handle(&mut self, req: AlgorithmRequest) {
        match req {
            AlgorithmRequest::Peek { response } => {
                self.selection_cache.push_peek_response(response)
            }
            AlgorithmRequest::NextSelection { response } => {
                self.selection_cache.push_next_response(response);
            }
            AlgorithmRequest::SetSettings {
                settings,
                use_bridges,
                response,
            } => {
                self.settings = settings;
                self.use_bridges = use_bridges;
                self.selection_cache.reset();
                let _ = response.send(());
            }
            AlgorithmRequest::SetEventSender {
                event_sender,
                response,
            } => {
                self.gateway_provider_event_sender = Some(event_sender);
                let _ = response.send(());
            }
            AlgorithmRequest::Restricted { identity, response } => {
                self.selection_cache.remove_any(|res| {
                    res.as_ref()
                        .map(|selection| {
                            selection.entry_gateway().identity() == identity
                                || selection.exit_gateway().identity() == identity
                        })
                        .unwrap_or_default()
                });
                let _ = response.send(());
            }
            AlgorithmRequest::Reset { response } => {
                self.selection_cache.reset();
                let _ = response.send(());
            }
        }
    }

    fn geo_location_enabled(&self) -> bool {
        self.settings
            .gateway_selection_algorithm_config
            .enable_geo_location
    }

    /// Hold selection back until the first geo lookup answers, so the first selections can use
    /// the location. Requests are served meanwhile, and a settings update that disables
    /// geo-location ends the wait.
    async fn wait_for_initial_location(&mut self) {
        let deadline = tokio::time::sleep(TIMEOUT_INITIAL_LOCATION);
        tokio::pin!(deadline);
        while self.geo_location_enabled() {
            tokio::select! {
                _ = self.shutdown_token.cancelled() => return,
                _ = &mut deadline => {
                    tracing::warn!(
                        "No location for {} seconds, considering random location",
                        TIMEOUT_INITIAL_LOCATION.as_secs()
                    );
                    return;
                }
                location = self.geo_ip_provider.initial_location() => {
                    self.latest_location = location;
                    return;
                }
                Some(req) = self.req_rx.recv() => self.handle(req),
            }
        }
    }

    pub async fn run(mut self) {
        self.wait_for_initial_location().await;
        loop {
            tokio::select! {
                _ = self.shutdown_token.cancelled() => {
                    tracing::info!("SelectionAlgorithm shut down");
                    break;
                }
                Some(req) = self.req_rx.recv() => {
                    self.handle(req);
                }
                Some(new_location) = self.geo_ip_provider.new_location() => {
                    self.selection_cache.reset();
                    self.latest_location = new_location;
                }
                _ = self.selection_cache.continuous_select(
                        &self.settings,
                        self.use_bridges,
                        &self.gateway_provider_event_sender,
                        self.latest_location.clone(),
                    ) => {},
            }
        }
        let wg_keys_db = self.selection_cache.wg_keys_db.clone();
        drop(self);
        wg_keys_db.close().await;
    }
}

#[cfg(test)]
mod tests {
    use std::{assert_matches, sync::Arc, time::Duration};

    use nym_gateway_directory::{BlacklistedGateways, Gateway};
    use nym_gateway_selectors::{
        GatewaySelectorsManager, exclusion::SharedExcludedGatewaySelectors,
    };
    use nym_sdk::mixnet::x25519::KeyPair;
    use nym_vpn_lib_types::{EntryPoint, ExitPoint, GatewaySelector};
    use tempfile::TempDir;
    use tokio::{
        sync::{RwLock, watch},
        task::JoinHandle,
    };

    use crate::tunnel_state_machine::tunnel::{
        SelectedGateways,
        gateway_provider::{
            gateway_cache::tests::MockGatewayCache,
            selector::GatewayWithKeys,
            tests::{default_tunnel_settings, gateway_id_to_gateway, gw_identity},
        },
    };

    use super::*;

    const GATEWAY_IDS: [&str; 2] = [
        "2zHiExNRKiCXVKS35SNKtK4apGfZELMpA1jJ2gVevJoz",
        "38zcSsvjXsAX7C28ko2H3Lt55X4TYxfZYkPADxKXZHUj",
    ];

    /// Long enough that a request sent right after a reset always finds an empty cache.
    const SLOW_LOOKUP: Duration = Duration::from_millis(200);

    /// Enough gateways that two random selections are unlikely to be the same.
    const MANY_GATEWAY_IDS: [&str; 5] = [
        "2zHiExNRKiCXVKS35SNKtK4apGfZELMpA1jJ2gVevJoz",
        "38zcSsvjXsAX7C28ko2H3Lt55X4TYxfZYkPADxKXZHUj",
        "5XjrYTRu5j5npwtMenq5vanVtDBREu3iX5yymS8qxnu9",
        "5ZWdDN9pQ18vYkYYs5ZERh4P4JLtMiijscZ6FvwSfVxR",
        "4X7zJBWts5VmB3bFbK7RUo37w2U2AqLKn7Z3fDaWHoy4",
    ];

    struct TestAlgo {
        handler: AlgorithmHandler,
        gateways: Arc<RwLock<Option<Vec<Gateway>>>>,
        shutdown_token: CancellationToken,
        handle: JoinHandle<()>,
        /// Shares its exclusion list with the running algorithm.
        excluded_gateway_selectors_manager: GatewaySelectorsManager<SharedExcludedGatewaySelectors>,
        // keep the location channel open so the geo ip provider doesn't end
        _location_tx: watch::Sender<Option<Location>>,
        // keep the exclusion file's folder, so that exclusions can be added
        _excluded_gateway_selectors_dir: TempDir,
    }

    impl TestAlgo {
        async fn spawn(gateways: Option<Vec<Gateway>>) -> Self {
            Self::spawn_with_lookup_delay(gateways, Duration::ZERO).await
        }

        async fn spawn_with_lookup_delay(
            gateways: Option<Vec<Gateway>>,
            lookup_delay: Duration,
        ) -> Self {
            let (req_tx, req_rx) = mpsc::unbounded_channel();
            let (location_tx, location_rx) = watch::channel(None);
            let dir = tempfile::tempdir().unwrap();
            // Answer the initial lookup (as failed), so selection starts right away.
            location_tx.send_replace(None);
            let shutdown_token = CancellationToken::new();
            let gateways = Arc::new(RwLock::new(gateways));
            let excluded_gateway_selectors_manager =
                GatewaySelectorsManager::new_excluded(dir.path()).await;

            let config = SelectionAlgorithmConfig {
                excluded_gateway_selectors: ExcludedGatewaySelectors {
                    blacklisted_gateways: BlacklistedGateways::new(),
                    excluded_gateway_selectors_manager: excluded_gateway_selectors_manager.clone(),
                },
                wg_keys_db: WireguardKeysDb::Ephemeral(Default::default()),
                settings: default_tunnel_settings(),
            };
            let algo = SelectionAlgorithm::new(
                config,
                req_rx,
                MockGatewayCache::new_with_lookup_delay(gateways.clone(), lookup_delay),
                GeoIpProvider::new(location_rx),
                shutdown_token.clone(),
            );
            let handle = tokio::spawn(algo.run());

            Self {
                handler: AlgorithmHandler::from(req_tx),
                gateways,
                shutdown_token,
                handle,
                excluded_gateway_selectors_manager,
                _location_tx: location_tx,
                _excluded_gateway_selectors_dir: dir,
            }
        }

        /// Discards everything in the cache, errors included. Setting the settings is the only
        /// request that does that; `restrict` only drops the selections using a given gateway.
        async fn reset(&self) {
            self.handler
                .set_new_settings(default_tunnel_settings(), false)
                .await
                .unwrap();
        }

        /// Replaces the available gateways and resets the algorithm, so that selections
        /// pre-computed with the previous gateways are discarded.
        async fn set_gateways(&self, gateways: Vec<Gateway>) {
            *self.gateways.write().await = Some(gateways);
            self.reset().await;
        }

        async fn next(&self) -> SelectionResult {
            tokio::time::timeout(
                Duration::from_secs(5),
                self.handler.get_algorithm_next_selection(),
            )
            .await
            .expect("selection timed out")
            .expect("selection algorithm is down")
        }

        async fn peek(&self) -> TentativeGateways {
            tokio::time::timeout(
                Duration::from_secs(5),
                self.handler.peek_algorithm_next_selection(),
            )
            .await
            .expect("peek timed out")
            .expect("selection algorithm is down")
        }

        async fn shutdown(self) {
            self.shutdown_token.cancel();
            self.handle.await.unwrap();
        }
    }

    fn selection(entry: &str, exit: &str) -> SelectedGateways {
        let with_keys = |id| {
            Box::new(GatewayWithKeys {
                gateway: gateway_id_to_gateway(id),
                keys: Arc::new(KeyPair::new(&mut rand::rng())),
            })
        };
        SelectedGateways {
            entry: with_keys(entry),
            exit: with_keys(exit),
        }
    }

    /// An algorithm that isn't running, so that the content of its cache is fully controlled by
    /// the test.
    async fn idle_algo() -> SelectionAlgorithm<MockGatewayCache> {
        let (_req_tx, req_rx) = mpsc::unbounded_channel();
        let (_location_tx, location_rx) = watch::channel(None);
        let dir = tempfile::tempdir().unwrap();

        SelectionAlgorithm::new(
            SelectionAlgorithmConfig {
                excluded_gateway_selectors: ExcludedGatewaySelectors {
                    blacklisted_gateways: BlacklistedGateways::new(),
                    excluded_gateway_selectors_manager: GatewaySelectorsManager::new_excluded(
                        dir.path(),
                    )
                    .await,
                },
                wg_keys_db: WireguardKeysDb::Ephemeral(Default::default()),
                settings: default_tunnel_settings(),
            },
            req_rx,
            MockGatewayCache::new(Arc::new(RwLock::new(None))),
            GeoIpProvider::new(location_rx),
            CancellationToken::new(),
        )
    }

    /// Handles a restrict request for the gateway with the given id.
    fn restrict(algo: &mut SelectionAlgorithm<MockGatewayCache>, id: &str) {
        let (response, mut rx) = oneshot::channel();
        algo.handle(AlgorithmRequest::Restricted {
            identity: gateway_id_to_gateway(id).identity(),
            response,
        });
        rx.try_recv().expect("restrict request was not answered");
    }

    /// Empties the cache, returning the ids of the cached selections, or `None` for the errors.
    fn drain(
        selection_cache: &mut SelectionCache<MockGatewayCache>,
    ) -> Vec<Option<(String, String)>> {
        std::iter::from_fn(|| selection_cache.try_recv().ok())
            .map(|res| res.ok().map(|selected| selected_ids(&selected)))
            .collect()
    }

    fn ids(entry: &str, exit: &str) -> Option<(String, String)> {
        Some((entry.to_string(), exit.to_string()))
    }

    async fn peek(selection_cache: &mut SelectionCache<MockGatewayCache>) -> TentativeGateways {
        let (tx, rx) = oneshot::channel();
        selection_cache.push_peek_response(tx);
        rx.await.unwrap()
    }

    async fn next(selection_cache: &mut SelectionCache<MockGatewayCache>) -> SelectionResult {
        let (tx, rx) = oneshot::channel();
        selection_cache.push_next_response(tx);
        rx.await.unwrap()
    }

    #[tokio::test]
    async fn skip_errors_to_ok() {
        let gateways = Arc::new(RwLock::new(None));
        let dir = tempfile::tempdir().unwrap();
        let mut selection_cache = SelectionCache::new(
            MockGatewayCache::new(gateways),
            ExcludedGatewaySelectors {
                blacklisted_gateways: BlacklistedGateways::new(),
                excluded_gateway_selectors_manager: GatewaySelectorsManager::new_excluded(
                    dir.path(),
                )
                .await,
            },
            WireguardKeysDb::Ephemeral(Default::default()),
        );
        // push some errors to cache
        for _ in 0..5 {
            selection_cache
                .push_val(Err(GatewayProviderError::AlgorithmInternal))
                .await;
        }
        assert_matches!(
            peek(&mut selection_cache).await,
            TentativeGateways::NoGatewaysAvailable
        );
        assert!(next(&mut selection_cache).await.is_err());

        selection_cache
            .push_val(Ok(selection(GATEWAY_IDS[0], GATEWAY_IDS[1])))
            .await;
        assert_matches!(
            peek(&mut selection_cache).await,
            TentativeGateways::Selected { .. }
        );
        next(&mut selection_cache).await.unwrap();
    }

    fn gateway_id(gateway: &Gateway) -> String {
        gateway.identity().to_base58_string()
    }

    /// Entry and exit identities of a selection.
    fn selected_ids(selected: &SelectedGateways) -> (String, String) {
        (
            selected.entry_gateway().identity().to_string(),
            selected.exit_gateway().identity().to_string(),
        )
    }

    /// Entry and exit identities of a peeked selection.
    fn tentative_ids(tentative: &TentativeGateways) -> (String, String) {
        match tentative {
            TentativeGateways::Selected { entry, exit } => {
                (entry.identity_key.clone(), exit.identity_key.clone())
            }
            other => panic!("expected a selection, got {other:?}"),
        }
    }

    fn pinned_settings(entry: &Gateway, exit: &Gateway) -> GatewayProviderSettings {
        let mut settings = default_tunnel_settings();
        *settings.entry_point = EntryPoint::Gateway {
            identity: gw_identity(entry),
        };
        *settings.exit_point = ExitPoint::Gateway {
            identity: gw_identity(exit),
        };
        settings
    }

    #[tokio::test]
    async fn run_algo() {
        let possible_gateways = GATEWAY_IDS.map(gateway_id_to_gateway);
        let algo = TestAlgo::spawn(None).await;

        // error when no gateway available
        algo.set_gateways(vec![]).await;
        assert!(algo.next().await.is_err());

        // error when not enough gateways
        algo.set_gateways(vec![possible_gateways[0].clone()]).await;
        assert!(algo.next().await.is_err());

        // 2 gateways should be minimally functional
        algo.set_gateways(possible_gateways.to_vec()).await;
        // check that the selections never run out, as long as there are valid available choices
        for _ in 0..100 {
            let selected_gateways = algo.next().await.unwrap();
            assert!(GATEWAY_IDS.contains(&gateway_id(selected_gateways.entry_gateway()).as_str()));
            assert!(GATEWAY_IDS.contains(&gateway_id(selected_gateways.exit_gateway()).as_str()));
        }

        algo.shutdown().await;
    }

    #[tokio::test]
    async fn new_settings_discard_precomputed_selections() {
        let possible_gateways = GATEWAY_IDS.map(gateway_id_to_gateway);
        let algo = TestAlgo::spawn(Some(possible_gateways.to_vec())).await;

        // let the continuous selection fill the cache with random selections
        algo.next().await.unwrap();
        tokio::time::sleep(Duration::from_millis(100)).await;

        algo.handler
            .set_new_settings(
                pinned_settings(&possible_gateways[0], &possible_gateways[1]),
                false,
            )
            .await
            .unwrap();

        // every selection after the settings change must honour the new settings
        for _ in 0..20 {
            let selected_gateways = algo.next().await.unwrap();
            assert_eq!(
                gateway_id(selected_gateways.entry_gateway()),
                GATEWAY_IDS[0]
            );
            assert_eq!(gateway_id(selected_gateways.exit_gateway()), GATEWAY_IDS[1]);
        }

        algo.shutdown().await;
    }

    #[tokio::test]
    async fn reset_discards_selections_made_before_an_exclusion() {
        let possible_gateways = MANY_GATEWAY_IDS.map(gateway_id_to_gateway);
        let algo = TestAlgo::spawn(Some(possible_gateways.to_vec())).await;

        // let the continuous selection fill the cache with random selections
        algo.next().await.unwrap();
        tokio::time::sleep(Duration::from_millis(100)).await;

        let excluded = MANY_GATEWAY_IDS[0];
        algo.excluded_gateway_selectors_manager
            .add_excluded(GatewaySelector::Gateway {
                identity: excluded.parse().unwrap(),
            })
            .await
            .unwrap();
        algo.handler.reset().await.unwrap();

        // a full cache of random selections almost surely used the excluded gateway, so any
        // leftover would show up here
        for _ in 0..20 {
            let (entry, exit) = selected_ids(&algo.next().await.unwrap());
            assert_ne!(entry, excluded);
            assert_ne!(exit, excluded);
        }

        algo.shutdown().await;
    }

    #[tokio::test]
    async fn next_selection_waits_for_selection_after_reset() {
        let possible_gateways = GATEWAY_IDS.map(gateway_id_to_gateway);
        let algo =
            TestAlgo::spawn_with_lookup_delay(Some(possible_gateways.to_vec()), SLOW_LOOKUP).await;

        // a request on an empty cache is queued and answered by the next background selection
        for _ in 0..3 {
            algo.reset().await;
            algo.next().await.unwrap();
        }

        algo.shutdown().await;
    }

    #[tokio::test]
    async fn queued_next_selections_are_all_served() {
        let possible_gateways = GATEWAY_IDS.map(gateway_id_to_gateway);
        let algo =
            TestAlgo::spawn_with_lookup_delay(Some(possible_gateways.to_vec()), SLOW_LOOKUP).await;
        algo.reset().await;

        let (first, second, third) = tokio::join!(algo.next(), algo.next(), algo.next());
        first.unwrap();
        second.unwrap();
        third.unwrap();

        algo.shutdown().await;
    }

    #[tokio::test]
    async fn waiting_next_selection_gets_selection_with_new_settings() {
        let possible_gateways = GATEWAY_IDS.map(gateway_id_to_gateway);
        let algo = TestAlgo::spawn_with_lookup_delay(
            Some(possible_gateways.to_vec()),
            Duration::from_millis(300),
        )
        .await;
        algo.reset().await;

        let handler = algo.handler.clone();
        let waiting = tokio::spawn(async move { handler.get_algorithm_next_selection().await });
        tokio::time::sleep(Duration::from_millis(50)).await;

        // the settings change discards the selection in progress, but not the waiting request
        algo.handler
            .set_new_settings(
                pinned_settings(&possible_gateways[0], &possible_gateways[1]),
                false,
            )
            .await
            .unwrap();

        let selected_gateways = tokio::time::timeout(Duration::from_secs(5), waiting)
            .await
            .expect("waiting request was never answered")
            .unwrap()
            .expect("selection algorithm is down")
            .unwrap();
        assert_eq!(
            gateway_id(selected_gateways.entry_gateway()),
            GATEWAY_IDS[0]
        );
        assert_eq!(gateway_id(selected_gateways.exit_gateway()), GATEWAY_IDS[1]);

        algo.shutdown().await;
    }

    #[tokio::test]
    async fn next_selection_prefers_cached_ok_over_stale_errors() {
        let possible_gateways = GATEWAY_IDS.map(gateway_id_to_gateway);
        // no gateways yet, so the cache fills up with errors
        let algo = TestAlgo::spawn(Some(vec![])).await;
        tokio::time::sleep(Duration::from_millis(100)).await;

        // gateways become available without a reset, so the cached errors stay
        *algo.gateways.write().await = Some(possible_gateways.to_vec());
        // the cache is full of errors: this request frees a slot (and gets one of the errors)
        let _ = algo.next().await;
        // let a successful selection land behind the remaining errors
        tokio::time::sleep(Duration::from_millis(100)).await;

        assert!(
            algo.next().await.is_ok(),
            "a cached successful selection must be returned before stale errors"
        );

        algo.shutdown().await;
    }

    #[tokio::test]
    async fn peek_does_not_consume_selection() {
        let possible_gateways = GATEWAY_IDS.map(gateway_id_to_gateway);
        let algo = TestAlgo::spawn(Some(possible_gateways.to_vec())).await;
        // let the continuous selection fill the cache
        tokio::time::sleep(Duration::from_millis(100)).await;

        for _ in 0..5 {
            let peeked = tentative_ids(&algo.peek().await);
            assert_eq!(tentative_ids(&algo.peek().await), peeked);
            assert_eq!(selected_ids(&algo.next().await.unwrap()), peeked);
        }

        algo.shutdown().await;
    }

    #[tokio::test]
    async fn peek_waits_for_selection_after_reset() {
        let possible_gateways = GATEWAY_IDS.map(gateway_id_to_gateway);
        let algo =
            TestAlgo::spawn_with_lookup_delay(Some(possible_gateways.to_vec()), SLOW_LOOKUP).await;
        algo.reset().await;

        // the cache is empty: the peek is queued and answered by the next background selection
        let peeked = tentative_ids(&algo.peek().await);
        // the peeked selection stays at the head of the cache
        assert_eq!(selected_ids(&algo.next().await.unwrap()), peeked);

        algo.shutdown().await;
    }

    #[tokio::test]
    async fn waiting_peek_and_next_get_same_selection() {
        let possible_gateways = GATEWAY_IDS.map(gateway_id_to_gateway);
        let algo =
            TestAlgo::spawn_with_lookup_delay(Some(possible_gateways.to_vec()), SLOW_LOOKUP).await;
        algo.reset().await;

        let (peeked, selected) = tokio::join!(algo.peek(), algo.next());
        assert_eq!(tentative_ids(&peeked), selected_ids(&selected.unwrap()));

        algo.shutdown().await;
    }

    #[tokio::test]
    async fn peek_skips_stale_errors_like_next() {
        let possible_gateways = GATEWAY_IDS.map(gateway_id_to_gateway);
        // no gateways yet, so the cache fills up with errors
        let algo = TestAlgo::spawn(Some(vec![])).await;
        tokio::time::sleep(Duration::from_millis(100)).await;

        // gateways become available without a reset, so the cached errors stay
        *algo.gateways.write().await = Some(possible_gateways.to_vec());
        // the cache is full of errors: this request frees a slot (and gets one of the errors)
        let _ = algo.next().await;
        // let a successful selection land behind the remaining errors
        tokio::time::sleep(Duration::from_millis(100)).await;

        let peeked = algo.peek().await;
        assert!(
            matches!(peeked, TentativeGateways::Selected { .. }),
            "peek must skip stale errors when a successful selection is cached; got {peeked:?}"
        );
        assert_eq!(
            selected_ids(&algo.next().await.unwrap()),
            tentative_ids(&peeked)
        );

        algo.shutdown().await;
    }

    #[tokio::test]
    async fn all_waiting_peeks_get_same_selection() {
        let possible_gateways = MANY_GATEWAY_IDS.map(gateway_id_to_gateway);
        let algo =
            TestAlgo::spawn_with_lookup_delay(Some(possible_gateways.to_vec()), SLOW_LOOKUP).await;

        for _ in 0..3 {
            algo.reset().await;
            // the cache is empty, so all the peeks are queued
            let (first, second, third) = tokio::join!(algo.peek(), algo.peek(), algo.peek());
            let peeked = tentative_ids(&first);
            assert_eq!(tentative_ids(&second), peeked);
            assert_eq!(tentative_ids(&third), peeked);
            assert_eq!(selected_ids(&algo.next().await.unwrap()), peeked);
        }

        algo.shutdown().await;
    }

    /// `tentative_gateways` gives up on a peek after a timeout. A peek abandoned that way must
    /// not make a later peek report something other than the selection handed out next.
    #[tokio::test]
    async fn abandoned_peek_does_not_affect_later_peeks() {
        let possible_gateways = MANY_GATEWAY_IDS.map(gateway_id_to_gateway);
        let algo =
            TestAlgo::spawn_with_lookup_delay(Some(possible_gateways.to_vec()), SLOW_LOOKUP).await;

        for _ in 0..3 {
            algo.reset().await;
            // the cache is empty, so this peek is queued, then abandoned
            assert!(
                tokio::time::timeout(
                    Duration::from_millis(10),
                    algo.handler.peek_algorithm_next_selection()
                )
                .await
                .is_err()
            );
            let peeked = tentative_ids(&algo.peek().await);
            assert_eq!(selected_ids(&algo.next().await.unwrap()), peeked);
        }

        algo.shutdown().await;
    }

    #[tokio::test]
    async fn peek_maps_selection_errors() {
        let algo = TestAlgo::spawn(Some(vec![])).await;

        assert!(matches!(
            algo.peek().await,
            TentativeGateways::NoGatewaysAvailable
        ));

        algo.shutdown().await;
    }

    #[tokio::test]
    async fn restrict_only_removes_selections_using_the_gateway() {
        let [a, b, c, d, _] = MANY_GATEWAY_IDS;
        let mut algo = idle_algo().await;
        for (entry, exit) in [(a, b), (b, c), (c, d), (d, b), (d, a)] {
            algo.selection_cache
                .push_val(Ok(selection(entry, exit)))
                .await;
        }

        // `b` is used both as an entry and as an exit
        restrict(&mut algo, b);

        assert_eq!(algo.selection_cache.oks_in_cache, 2);
        // the others are kept, in the same order
        assert_eq!(drain(&mut algo.selection_cache), [ids(c, d), ids(d, a)]);
    }

    #[tokio::test]
    async fn restrict_unused_gateway_keeps_all_selections() {
        let [a, b, c, d, unused] = MANY_GATEWAY_IDS;
        let mut algo = idle_algo().await;
        for (entry, exit) in [(a, b), (c, d)] {
            algo.selection_cache
                .push_val(Ok(selection(entry, exit)))
                .await;
        }

        restrict(&mut algo, unused);

        assert_eq!(algo.selection_cache.oks_in_cache, 2);
        assert_eq!(drain(&mut algo.selection_cache), [ids(a, b), ids(c, d)]);
    }

    #[tokio::test]
    async fn restrict_keeps_peeked_selection_not_using_the_gateway() {
        let [a, b, c, d, _] = MANY_GATEWAY_IDS;
        let mut algo = idle_algo().await;
        for (entry, exit) in [(a, b), (c, d)] {
            algo.selection_cache
                .push_val(Ok(selection(entry, exit)))
                .await;
        }
        let peeked = tentative_ids(&peek(&mut algo.selection_cache).await);

        restrict(&mut algo, c);

        assert_eq!(
            tentative_ids(&peek(&mut algo.selection_cache).await),
            peeked
        );
        assert_eq!(
            selected_ids(&next(&mut algo.selection_cache).await.unwrap()),
            peeked
        );
        assert_eq!(algo.selection_cache.oks_in_cache, 0);
    }

    #[tokio::test]
    async fn restrict_removes_peeked_selection_using_the_gateway() {
        let [a, b, c, d, _] = MANY_GATEWAY_IDS;
        let mut algo = idle_algo().await;
        for (entry, exit) in [(a, b), (c, d)] {
            algo.selection_cache
                .push_val(Ok(selection(entry, exit)))
                .await;
        }
        assert_eq!(
            Some(tentative_ids(&peek(&mut algo.selection_cache).await)),
            ids(a, b)
        );

        restrict(&mut algo, a);

        assert_eq!(
            Some(tentative_ids(&peek(&mut algo.selection_cache).await)),
            ids(c, d)
        );
        assert_eq!(algo.selection_cache.oks_in_cache, 1);
    }

    /// Peeking moves the head out of the channel, so one more value than the channel can hold
    /// may be cached.
    #[tokio::test]
    async fn restrict_keeps_ok_counter_in_sync_on_full_cache() {
        let [a, b, c, d, unused] = MANY_GATEWAY_IDS;
        let mut algo = idle_algo().await;
        for _ in 0..CACHE_SIZE {
            algo.selection_cache.push_val(Ok(selection(a, b))).await;
        }
        peek(&mut algo.selection_cache).await;
        algo.selection_cache.push_val(Ok(selection(c, d))).await;

        restrict(&mut algo, unused);

        let oks_in_cache = algo.selection_cache.oks_in_cache;
        assert_eq!(
            drain(&mut algo.selection_cache).len(),
            oks_in_cache,
            "the counter must match the number of cached selections"
        );
    }

    /// Once the last successful selection is removed, the errors left behind it are outdated: the
    /// next selection has to be a new one.
    #[tokio::test]
    async fn restrict_does_not_expose_stale_errors() {
        let [a, b, ..] = MANY_GATEWAY_IDS;
        let mut algo = idle_algo().await;
        algo.selection_cache.push_val(Ok(selection(a, b))).await;
        algo.selection_cache
            .push_val(Err(GatewayProviderError::AlgorithmInternal))
            .await;

        restrict(&mut algo, b);

        assert_eq!(
            drain(&mut algo.selection_cache),
            [],
            "stale errors must not be served after the last selection is removed"
        );
    }

    #[tokio::test]
    async fn waiting_next_selection_is_served_after_restrict() {
        let possible_gateways = MANY_GATEWAY_IDS.map(gateway_id_to_gateway);
        let algo =
            TestAlgo::spawn_with_lookup_delay(Some(possible_gateways.to_vec()), SLOW_LOOKUP).await;

        let handler = algo.handler.clone();
        let waiting = tokio::spawn(async move { handler.get_algorithm_next_selection().await });
        tokio::time::sleep(Duration::from_millis(50)).await;

        // restricting interrupts the selection in progress, but keeps the waiting request
        algo.handler
            .restrict(possible_gateways[0].identity())
            .await
            .unwrap();

        tokio::time::timeout(Duration::from_secs(5), waiting)
            .await
            .expect("waiting request was never answered")
            .unwrap()
            .expect("selection algorithm is down")
            .unwrap();

        algo.shutdown().await;
    }

    #[tokio::test]
    async fn set_event_sender() {
        let algo = TestAlgo::spawn(None).await;

        let (event_tx, _event_rx) = mpsc::unbounded_channel();
        algo.handler.set_new_event_sender(event_tx).await.unwrap();

        algo.shutdown().await;
    }

    #[tokio::test]
    async fn handler_after_shutdown() {
        let algo = TestAlgo::spawn(None).await;
        let handler = algo.handler.clone();
        algo.shutdown().await;

        assert!(handler.get_algorithm_next_selection().await.is_none());
        assert!(handler.peek_algorithm_next_selection().await.is_none());
        assert!(matches!(
            handler
                .set_new_settings(default_tunnel_settings(), false)
                .await,
            Err(GatewayProviderError::AlgorithmShutDown)
        ));
        let (event_tx, _event_rx) = mpsc::unbounded_channel();
        assert!(matches!(
            handler.set_new_event_sender(event_tx).await,
            Err(GatewayProviderError::AlgorithmShutDown)
        ));
        assert!(matches!(
            handler
                .restrict(gateway_id_to_gateway(GATEWAY_IDS[0]).identity())
                .await,
            Err(GatewayProviderError::AlgorithmShutDown)
        ));
    }
}
