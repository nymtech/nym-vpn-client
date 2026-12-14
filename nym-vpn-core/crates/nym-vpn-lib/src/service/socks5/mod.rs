// Copyright 2025 - Nym Technologies SA <contact@nymtech.net>
// SPDX-License-Identifier: GPL-3.0-only

//! Lazy SOCKS5 proxy service that routes traffic through the Nym mixnet
//!
//! This module implements a lazy-initialized mixnet, triggered by the first SOCKS5 connection
//! - Listens on a public SOCKS5 port, or HTTP RPC port
//! - Initializes the Nym mixnet on first connection
//! - Proxies SOCKS5 traffic to internal Nym SDK SOCKS5 server
//! - Proxies HTTP RPC traffic to SOCKS5
//! - Shuts down mixnet after idle timeout

mod config;
mod http_rpc;
mod lazy_socks5;
mod util;

use futures::FutureExt;
use http_rpc::HttpRpc;
use lazy_socks5::{LazySocks5, LazySocks5Config, LazySocks5Error, LazySocks5Handle};
use nym_bandwidth_controller::requests::BandwidthControllerRequestSender;
use nym_gateway_directory::GatewayCacheHandle;
use nym_network_defaults::v2::NymNetworkDetails;
use nym_vpn_lib_types::TunnelState;
use std::{
    net::{Ipv4Addr, SocketAddr, SocketAddrV4},
    path::PathBuf,
    time::Duration,
};
use tokio::{
    sync::{mpsc, oneshot, watch},
    task::JoinHandle,
};
use tokio_util::sync::CancellationToken;

pub use config::{socks5_idle_timeout, socks5_request_timeout};
pub use nym_vpn_lib_types::{HttpRpcSettings, Socks5Settings, Socks5State, Socks5Status};

/// Configuration for enabling SOCKS5 service
pub struct Socks5EnableConfig {
    pub data_dir: PathBuf,
    pub socks5_listen_address: Option<SocketAddr>,
    pub http_rpc_proxy_listen_address: Option<SocketAddr>,
    pub network_requester_address: Option<String>,
    pub network_requester_rotation_interval: Option<Duration>,
    pub gateway_cache_handle: GatewayCacheHandle,
    pub request_timeout: Duration,
    pub idle_timeout: Duration,
    pub network_details: Option<NymNetworkDetails>,
    /// Bandwidth controller handle, used as the mixnet client's ticket provider.
    pub bandwidth_command_tx: BandwidthControllerRequestSender,
}

/// SOCKS5 service errors
#[derive(Debug, thiserror::Error)]
pub enum Socks5Error {
    #[error("Invalid configuration: {0}")]
    InvalidConfig(String),

    #[error("Lazy SOCKS5 error: {0}")]
    LazySocks5Error(#[from] LazySocks5Error),

    #[error("SOCKS5 service is not running")]
    ServiceStopped,
}

/// Internal SOCKS5 address (where Nym SDK will bind)
const INTERNAL_SOCKS5_ADDRESS: SocketAddr =
    SocketAddr::V4(SocketAddrV4::new(Ipv4Addr::LOCALHOST, 1081));

/// Running lazy SOCKS5 wrapper and HTTP RPC proxy
struct RunningProxy {
    /// Cancellation token for the wrapper and HTTP proxy
    cancel_token: CancellationToken,
    /// Status of the running lazy SOCKS5 wrapper
    lazy_socks5: LazySocks5Handle,
    /// Lazy SOCKS5 task handle
    lazy_socks5_task: JoinHandle<()>,
    /// HTTP RPC proxy task handle
    http_rpc_proxy_handle: Option<JoinHandle<()>>,
}

impl RunningProxy {
    /// Start the lazy SOCKS5 wrapper and the optional HTTP RPC proxy in front of it
    async fn start(
        config: Socks5EnableConfig,
        socks5_listen_address: SocketAddr,
        tunnel_state: watch::Receiver<TunnelState>,
    ) -> Result<Self, Socks5Error> {
        let Socks5EnableConfig {
            data_dir,
            socks5_listen_address: _,
            http_rpc_proxy_listen_address,
            network_requester_address,
            network_requester_rotation_interval,
            gateway_cache_handle,
            request_timeout,
            idle_timeout,
            network_details,
            bandwidth_command_tx,
        } = config;

        tracing::info!(
            "Enabling lazy SOCKS5 service: network_requester={:?}, socks5_listen={}, http_rpc_listen={:?}, idle_timeout={}s, rotation_interval={:?}",
            network_requester_address,
            socks5_listen_address,
            http_rpc_proxy_listen_address,
            idle_timeout.as_secs(),
            network_requester_rotation_interval
        );

        // Create an independent cancellation token for this enable operation.
        // Both the wrapper and HTTP proxy share this token to ensure synchronized lifecycles.
        let cancel_token = CancellationToken::new();

        // Create lazy SOCKS5 wrapper
        let config = LazySocks5Config {
            mixnet_data_path: data_dir,
            listen_address: socks5_listen_address,
            internal_listen_address: INTERNAL_SOCKS5_ADDRESS,
            request_timeout,
            idle_timeout,
            network_requester_address,
            network_requester_rotation_interval,
            gateway_cache_handle: Some(gateway_cache_handle),
            network_details,
            bandwidth_command_tx,
        };
        let (lazy_socks5, lazy_socks5_task) =
            LazySocks5::spawn(config, tunnel_state, cancel_token.clone()).await?;

        tracing::info!("Lazy SOCKS5 service enabled successfully");
        tracing::info!(
            "Listening on {} (mixnet will initialize on first connection)",
            socks5_listen_address
        );

        // Optionally start HTTP RPC proxy
        let http_rpc_proxy_handle = http_rpc_proxy_listen_address.map(|http_rpc_address| {
            tracing::info!("Starting HTTP RPC proxy on {}", http_rpc_address);

            // Use the same service_cancel_token to ensure HTTP proxy and wrapper
            // have synchronized lifecycles
            let mut http_proxy =
                HttpRpc::new(http_rpc_address, request_timeout, cancel_token.clone());

            let handle = tokio::spawn(async move {
                if let Err(e) = http_proxy.start(socks5_listen_address).await {
                    tracing::error!("HTTP RPC proxy error: {}", e);
                }
            });

            tracing::info!("HTTP RPC proxy enabled successfully");
            handle
        });

        Ok(Self {
            cancel_token,
            lazy_socks5,
            lazy_socks5_task,
            http_rpc_proxy_handle,
        })
    }

    async fn stop(self) {
        // Cancel all operations via the shared token
        tracing::debug!("Cancelling SOCKS5 service token");
        self.cancel_token.cancel();

        // Wait for the HTTP RPC proxy task to stop
        if let Some(handle) = self.http_rpc_proxy_handle {
            tracing::debug!("Stopping HTTP RPC proxy task");
            if let Err(e) = handle.await {
                tracing::error!("HTTP RPC proxy task error: {:?}", e);
            }
        }

        // Wait for the lazy SOCKS5 task to stop, which shuts down the mixnet client
        tracing::debug!("Stopping lazy SOCKS5 wrapper task");
        if let Err(e) = self.lazy_socks5_task.await {
            tracing::error!("Lazy SOCKS5 wrapper task error: {:?}", e);
        }
    }
}

enum ServiceState {
    Disabled,
    Enabled(RunningProxy),
}

impl ServiceState {
    fn socks5_state(&self) -> Socks5State {
        match self {
            Self::Disabled => Socks5State::Disabled,
            Self::Enabled(proxy) => {
                if proxy.lazy_socks5.is_mixnet_running() {
                    Socks5State::Connected
                } else {
                    Socks5State::Idle
                }
            }
        }
    }
}

/// Listener addresses of the last successfully enabled proxy
struct ListenerSettings {
    socks5_listen_address: SocketAddr,
    http_rpc_proxy_listen_address: Option<SocketAddr>,
}

/// Lazy SOCKS5 service
pub struct Socks5Service {
    /// Current state
    state: ServiceState,
    /// Listener settings kept after disabling, so clients can re-enable with the same addresses
    listener_settings: Option<ListenerSettings>,
    /// Tunnel state shared with the lazy SOCKS5 tasks
    tunnel_state_tx: watch::Sender<TunnelState>,
}

impl Socks5Service {
    /// Spawn the lazy SOCKS5 service (starts in disabled state)
    ///
    /// Commands are handled in the order they were sent. The service disables itself when the
    /// tunnel becomes disconnected or enters an error state. It stops and cleans up once the
    /// returned handle is dropped.
    pub fn spawn(initial_tunnel_state: TunnelState) -> (Socks5ServiceHandle, JoinHandle<()>) {
        let (command_tx, command_rx) = mpsc::unbounded_channel();
        let join_handle = tokio::spawn(Self::new(initial_tunnel_state).run(command_rx));
        (Socks5ServiceHandle { command_tx }, join_handle)
    }

    fn new(tunnel_state: TunnelState) -> Self {
        let (tunnel_state_tx, _) = watch::channel(tunnel_state);
        Self {
            state: ServiceState::Disabled,
            listener_settings: None,
            tunnel_state_tx,
        }
    }

    async fn get_status(&self) -> Socks5Status {
        let active_connections = match &self.state {
            ServiceState::Disabled => 0,
            ServiceState::Enabled(proxy) => proxy.lazy_socks5.active_connections(),
        };
        let (socks5_listen_address, http_rpc_proxy_listen_address) = match &self.listener_settings {
            Some(settings) => (
                Some(settings.socks5_listen_address),
                settings.http_rpc_proxy_listen_address,
            ),
            None => (None, None),
        };

        Socks5Status {
            state: self.state.socks5_state(),
            socks5_settings: Socks5Settings {
                listen_address: socks5_listen_address,
            },
            http_rpc_settings: HttpRpcSettings {
                listen_address: http_rpc_proxy_listen_address,
            },
            active_connections,
            error_message: None,
        }
    }

    async fn enable(&mut self, config: Socks5EnableConfig) -> Result<(), Socks5Error> {
        // Prevent concurrent enable calls
        if let ServiceState::Enabled(proxy) = &self.state {
            // Already enabled - check if handle is still alive
            if !proxy.lazy_socks5_task.is_finished() {
                tracing::debug!(
                    "SOCKS5 service already enabled with active wrapper, ignoring duplicate request"
                );
                return Ok(());
            }
            // Handle finished, need to clean up and re-enable
            tracing::info!("SOCKS5 wrapper handle finished, cleaning up before re-enabling");
            self.cleanup().await;
        }

        let Some(socks5_listen_address) = config.socks5_listen_address else {
            return Err(Socks5Error::InvalidConfig(
                "SOCKS5 listen address must be specified".to_string(),
            ));
        };

        if socks5_listen_address == INTERNAL_SOCKS5_ADDRESS {
            return Err(Socks5Error::InvalidConfig(format!(
                "SOCKS5 listen address cannot be the same as internal Nym SDK address ({INTERNAL_SOCKS5_ADDRESS})"
            )));
        }

        let http_rpc_proxy_listen_address = config.http_rpc_proxy_listen_address;
        let proxy = RunningProxy::start(
            config,
            socks5_listen_address,
            self.tunnel_state_tx.subscribe(),
        )
        .await?;
        self.state = ServiceState::Enabled(proxy);
        self.listener_settings = Some(ListenerSettings {
            socks5_listen_address,
            http_rpc_proxy_listen_address,
        });

        Ok(())
    }

    async fn handle_tunnel_state_change(&mut self, tunnel_state: TunnelState) {
        let is_down = matches!(
            tunnel_state,
            TunnelState::Disconnected | TunnelState::Error(_)
        );
        self.tunnel_state_tx.send_replace(tunnel_state);

        let is_enabled = !matches!(self.state, ServiceState::Disabled);

        if is_enabled && is_down {
            tracing::info!("VPN disconnected, auto-disabling SOCKS5 proxy");
            self.disable().await;
        }
    }

    async fn disable(&mut self) {
        if matches!(self.state, ServiceState::Disabled) {
            return;
        }

        tracing::info!("Disabling lazy SOCKS5 service");
        self.cleanup().await;
    }

    async fn cleanup(&mut self) {
        match std::mem::replace(&mut self.state, ServiceState::Disabled) {
            ServiceState::Disabled => {}
            ServiceState::Enabled(proxy) => proxy.stop().await,
        }
        tracing::debug!("SOCKS5 service cleanup complete");
    }
}

enum Socks5Command {
    TunnelStateChanged(Box<TunnelState>),
    Enable(
        Box<Socks5EnableConfig>,
        oneshot::Sender<Result<(), Socks5Error>>,
    ),
    Disable(oneshot::Sender<()>),
    GetStatus(oneshot::Sender<Socks5Status>),
}

impl Socks5Service {
    /// Handles commands in the order they were sent until all senders are dropped
    async fn run(mut self, mut command_rx: mpsc::UnboundedReceiver<Socks5Command>) {
        while let Some(command) = command_rx.recv().await {
            match command {
                Socks5Command::TunnelStateChanged(tunnel_state) => {
                    self.handle_tunnel_state_change(*tunnel_state).await;
                }
                Socks5Command::Enable(config, reply_tx) => {
                    _ = reply_tx.send(self.enable(*config).await);
                }
                Socks5Command::Disable(reply_tx) => {
                    self.disable().await;
                    _ = reply_tx.send(());
                }
                Socks5Command::GetStatus(reply_tx) => {
                    _ = reply_tx.send(self.get_status().await);
                }
            }
        }

        self.cleanup().await;
    }
}

/// Handle to the lazy SOCKS5 service
///
/// Commands are enqueued as soon as a method is called, the returned futures only wait for the
/// reply. Dropping the handle stops the service.
pub struct Socks5ServiceHandle {
    command_tx: mpsc::UnboundedSender<Socks5Command>,
}

impl Socks5ServiceHandle {
    /// Report a tunnel state change
    pub fn tunnel_state_changed(&self, tunnel_state: TunnelState) {
        _ = self
            .command_tx
            .send(Socks5Command::TunnelStateChanged(Box::new(tunnel_state)));
    }

    /// Enable the lazy SOCKS5 proxy with optional HTTP RPC proxy
    pub fn enable(
        &self,
        config: Socks5EnableConfig,
    ) -> impl Future<Output = Result<(), Socks5Error>> + Send + 'static {
        self.request(|reply_tx| Socks5Command::Enable(Box::new(config), reply_tx))
            .map(Result::flatten)
    }

    /// Disable the lazy SOCKS5 proxy
    pub fn disable(&self) -> impl Future<Output = Result<(), Socks5Error>> + Send + 'static {
        self.request(Socks5Command::Disable)
    }

    /// Get the current status
    pub fn get_status(
        &self,
    ) -> impl Future<Output = Result<Socks5Status, Socks5Error>> + Send + 'static {
        self.request(Socks5Command::GetStatus)
    }

    fn request<T: Send + 'static>(
        &self,
        make_command: impl FnOnce(oneshot::Sender<T>) -> Socks5Command,
    ) -> impl Future<Output = Result<T, Socks5Error>> + Send + 'static {
        let (reply_tx, reply_rx) = oneshot::channel();
        let sent = self
            .command_tx
            .send(make_command(reply_tx))
            .map_err(|_| Socks5Error::ServiceStopped);
        async move {
            sent?;
            reply_rx.await.map_err(|_| Socks5Error::ServiceStopped)
        }
    }
}

#[cfg(test)]
mod tests {
    use nym_vpn_lib_types::ErrorStateReason;

    use super::*;

    async fn enabled_state(tunnel_state: TunnelState) -> Socks5Service {
        let mut state = Socks5Service::new(tunnel_state);
        let socks5_listen_address = SocketAddr::V4(SocketAddrV4::new(Ipv4Addr::LOCALHOST, 0));
        let cancel_token = CancellationToken::new();
        let config = LazySocks5Config {
            mixnet_data_path: std::env::temp_dir().join("test_mixnet"),
            listen_address: socks5_listen_address,
            internal_listen_address: INTERNAL_SOCKS5_ADDRESS,
            request_timeout: Duration::from_secs(10),
            idle_timeout: Duration::from_secs(30),
            network_requester_address: None,
            network_requester_rotation_interval: None,
            gateway_cache_handle: None,
            network_details: None,
            bandwidth_command_tx: BandwidthControllerRequestSender::new(
                mpsc::unbounded_channel().0,
            ),
        };
        let (lazy_socks5, lazy_socks5_task) = LazySocks5::spawn(
            config,
            state.tunnel_state_tx.subscribe(),
            cancel_token.clone(),
        )
        .await
        .unwrap();
        state.state = ServiceState::Enabled(RunningProxy {
            cancel_token,
            lazy_socks5,
            lazy_socks5_task,
            http_rpc_proxy_handle: None,
        });
        state.listener_settings = Some(ListenerSettings {
            socks5_listen_address,
            http_rpc_proxy_listen_address: None,
        });
        state
    }

    #[tokio::test]
    async fn reports_no_listener_settings_before_first_enable() {
        let state = Socks5Service::new(TunnelState::Disconnected);

        let status = state.get_status().await;

        assert_eq!(status.state, Socks5State::Disabled);
        assert_eq!(status.socks5_settings.listen_address, None);
        assert_eq!(status.http_rpc_settings.listen_address, None);
    }

    #[tokio::test]
    async fn keeps_listener_settings_when_disabled() {
        let mut state = enabled_state(TunnelState::Disconnected).await;
        let enabled_status = state.get_status().await;

        state.disable().await;
        let status = state.get_status().await;

        assert_eq!(status.state, Socks5State::Disabled);
        assert_eq!(
            status.socks5_settings.listen_address,
            enabled_status.socks5_settings.listen_address
        );
        assert!(status.socks5_settings.listen_address.is_some());
        assert_eq!(status.http_rpc_settings.listen_address, None);
        assert_eq!(status.active_connections, 0);
    }

    #[tokio::test]
    async fn disables_when_tunnel_goes_down() {
        let mut state = enabled_state(TunnelState::Offline { reconnect: true }).await;

        state
            .handle_tunnel_state_change(TunnelState::Error(ErrorStateReason::SetDns))
            .await;

        assert_eq!(state.state.socks5_state(), Socks5State::Disabled);
    }

    #[tokio::test]
    async fn disables_when_tunnel_goes_from_disconnected_to_error() {
        let mut state = enabled_state(TunnelState::Disconnected).await;

        state
            .handle_tunnel_state_change(TunnelState::Error(ErrorStateReason::TunnelProvider))
            .await;

        assert_eq!(state.state.socks5_state(), Socks5State::Disabled);
    }

    #[tokio::test]
    async fn stays_enabled_while_tunnel_is_up() {
        let mut state = enabled_state(TunnelState::Disconnected).await;

        state
            .handle_tunnel_state_change(TunnelState::Offline { reconnect: true })
            .await;

        assert_eq!(state.state.socks5_state(), Socks5State::Idle);
    }

    #[tokio::test]
    async fn disables_when_tunnel_goes_down_and_up_in_quick_succession() {
        let (command_tx, command_rx) = mpsc::unbounded_channel();
        tokio::spawn(
            enabled_state(TunnelState::Offline { reconnect: true })
                .await
                .run(command_rx),
        );

        let service = Socks5ServiceHandle { command_tx };

        service.tunnel_state_changed(TunnelState::Disconnected);
        service.tunnel_state_changed(TunnelState::Offline { reconnect: true });
        let status = service.get_status().await.unwrap();

        assert_eq!(status.state, Socks5State::Disabled);
    }
}
