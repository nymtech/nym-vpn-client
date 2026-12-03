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
use tracing::{debug, error, info, warn};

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
    #[error("Server does not support SOCKS5 network requester")]
    GatewayNotSupported,

    #[error("Invalid configuration: {0}")]
    InvalidConfig(String),

    #[error("Lazy SOCKS5 error: {0}")]
    LazySocks5Error(#[from] LazySocks5Error),
}

/// Internal SOCKS5 address (where Nym SDK will bind)
const INTERNAL_SOCKS5_ADDRESS: SocketAddr =
    SocketAddr::V4(SocketAddrV4::new(Ipv4Addr::LOCALHOST, 1081));

/// Running lazy SOCKS5 wrapper and HTTP RPC proxy
struct RunningProxy {
    /// SOCKS5 listen address
    socks5_listen_address: SocketAddr,
    /// HTTP RPC listen address
    http_rpc_proxy_listen_address: Option<SocketAddr>,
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

        info!(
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

        info!("Lazy SOCKS5 service enabled successfully");
        info!(
            "Listening on {} (mixnet will initialize on first connection)",
            socks5_listen_address
        );

        // Optionally start HTTP RPC proxy
        let http_rpc_proxy_handle = http_rpc_proxy_listen_address.map(|http_rpc_address| {
            info!("Starting HTTP RPC proxy on {}", http_rpc_address);

            // Use the same service_cancel_token to ensure HTTP proxy and wrapper
            // have synchronized lifecycles
            let mut http_proxy =
                HttpRpc::new(http_rpc_address, request_timeout, cancel_token.clone());

            let handle = tokio::spawn(async move {
                if let Err(e) = http_proxy.start(socks5_listen_address).await {
                    error!("HTTP RPC proxy error: {}", e);
                }
            });

            info!("HTTP RPC proxy enabled successfully");
            handle
        });

        Ok(Self {
            socks5_listen_address,
            http_rpc_proxy_listen_address,
            cancel_token,
            lazy_socks5,
            lazy_socks5_task,
            http_rpc_proxy_handle,
        })
    }

    async fn stop(self) {
        // Cancel all operations via the shared token
        debug!("Cancelling SOCKS5 service token");
        self.cancel_token.cancel();

        // Wait for the HTTP RPC proxy task to stop
        if let Some(handle) = self.http_rpc_proxy_handle {
            debug!("Stopping HTTP RPC proxy task");
            if let Err(e) = handle.await {
                error!("HTTP RPC proxy task error: {:?}", e);
            }
        }

        // Wait for the lazy SOCKS5 task to stop, which shuts down the mixnet client
        debug!("Stopping lazy SOCKS5 wrapper task");
        if let Err(e) = self.lazy_socks5_task.await {
            error!("Lazy SOCKS5 wrapper task error: {:?}", e);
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

/// Internal service state
struct Socks5ServiceState {
    /// Current state
    state: ServiceState,
    /// Tunnel state shared with the lazy SOCKS5 tasks
    tunnel_state_tx: watch::Sender<TunnelState>,
}

impl Socks5ServiceState {
    fn new(tunnel_state: TunnelState) -> Self {
        let (tunnel_state_tx, _) = watch::channel(tunnel_state);
        Self {
            state: ServiceState::Disabled,
            tunnel_state_tx,
        }
    }

    async fn get_status(&self) -> Socks5Status {
        let (socks5_listen_address, http_rpc_proxy_listen_address, active_connections) =
            match &self.state {
                ServiceState::Disabled => (None, None, 0),
                ServiceState::Enabled(proxy) => (
                    Some(proxy.socks5_listen_address),
                    proxy.http_rpc_proxy_listen_address,
                    proxy.lazy_socks5.active_connections(),
                ),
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
                debug!(
                    "SOCKS5 service already enabled with active wrapper, ignoring duplicate request"
                );
                return Ok(());
            }
            // Handle finished, need to clean up and re-enable
            info!("SOCKS5 wrapper handle finished, cleaning up before re-enabling");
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

        let proxy = RunningProxy::start(
            config,
            socks5_listen_address,
            self.tunnel_state_tx.subscribe(),
        )
        .await?;
        self.state = ServiceState::Enabled(proxy);

        Ok(())
    }

    async fn handle_tunnel_state_change(&mut self, tunnel_state: TunnelState) {
        let is_down = matches!(
            tunnel_state,
            TunnelState::Disconnected | TunnelState::Error(_)
        );
        let is_connected = matches!(tunnel_state, TunnelState::Connected { .. });
        self.tunnel_state_tx.send_replace(tunnel_state);

        let is_enabled = !matches!(self.state, ServiceState::Disabled);

        if is_enabled && is_down {
            info!("VPN disconnected, auto-disabling SOCKS5 proxy");
            self.disable().await;
        } else if is_enabled && is_connected {
            warn!(
                "VPN connected while SOCKS5 proxy was already active. SOCKS5 may be using a different gateway than VPN, which can cause connection failures. Consider disabling and re-enabling SOCKS5 to use the VPN's gateway."
            );
        }
    }

    async fn disable(&mut self) {
        if matches!(self.state, ServiceState::Disabled) {
            return;
        }

        info!("Disabling lazy SOCKS5 service");
        self.cleanup().await;
    }

    async fn cleanup(&mut self) {
        match std::mem::replace(&mut self.state, ServiceState::Disabled) {
            ServiceState::Disabled => {}
            ServiceState::Enabled(proxy) => proxy.stop().await,
        }
        debug!("SOCKS5 service cleanup complete");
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
    Shutdown(oneshot::Sender<()>),
}

impl Socks5ServiceState {
    /// Handles commands in the order they were sent until shutdown or until all senders are dropped
    async fn run(mut self, mut command_rx: mpsc::UnboundedReceiver<Socks5Command>) {
        let mut shutdown_reply_tx = None;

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
                Socks5Command::Shutdown(reply_tx) => {
                    shutdown_reply_tx = Some(reply_tx);
                    break;
                }
            }
        }

        self.cleanup().await;
        if let Some(reply_tx) = shutdown_reply_tx {
            _ = reply_tx.send(());
        }
    }
}

fn service_stopped() -> Socks5Error {
    Socks5Error::LazySocks5Error(LazySocks5Error::Internal(
        "SOCKS5 service is not running".to_owned(),
    ))
}

/// Handle to the lazy SOCKS5 service
#[derive(Clone)]
pub struct Socks5Service {
    command_tx: mpsc::UnboundedSender<Socks5Command>,
}

impl Socks5Service {
    /// Create a new lazy SOCKS5 service (starts in disabled state)
    ///
    /// The service disables itself when the tunnel becomes disconnected or enters an error state.
    /// Tunnel state changes after `initial_tunnel_state` must be reported with
    /// [`Socks5Service::tunnel_state_changed`].
    pub fn new(initial_tunnel_state: TunnelState) -> Self {
        let (command_tx, command_rx) = mpsc::unbounded_channel();
        tokio::spawn(Socks5ServiceState::new(initial_tunnel_state).run(command_rx));
        Self { command_tx }
    }

    /// Report a tunnel state change. Changes are handled in order with the other commands.
    pub fn tunnel_state_changed(&self, tunnel_state: TunnelState) {
        _ = self
            .command_tx
            .send(Socks5Command::TunnelStateChanged(Box::new(tunnel_state)));
    }

    /// Enable the lazy SOCKS5 proxy with optional HTTP RPC proxy
    pub async fn enable(&self, config: Socks5EnableConfig) -> Result<(), Socks5Error> {
        self.request(|reply_tx| Socks5Command::Enable(Box::new(config), reply_tx))
            .await?
    }

    /// Disable the lazy SOCKS5 proxy
    pub async fn disable(&self) -> Result<(), Socks5Error> {
        self.request(Socks5Command::Disable).await
    }

    /// Get the current status
    pub async fn get_status(&self) -> Result<Socks5Status, Socks5Error> {
        self.request(Socks5Command::GetStatus).await
    }

    /// Shutdown the service
    pub async fn shutdown(&self) {
        _ = self.request(Socks5Command::Shutdown).await;
    }

    async fn request<T>(
        &self,
        make_command: impl FnOnce(oneshot::Sender<T>) -> Socks5Command,
    ) -> Result<T, Socks5Error> {
        let (reply_tx, reply_rx) = oneshot::channel();
        self.command_tx
            .send(make_command(reply_tx))
            .map_err(|_| service_stopped())?;
        reply_rx.await.map_err(|_| service_stopped())
    }
}

#[cfg(test)]
mod tests {
    use nym_vpn_lib_types::ErrorStateReason;

    use super::*;

    async fn enabled_state(tunnel_state: TunnelState) -> Socks5ServiceState {
        let mut state = Socks5ServiceState::new(tunnel_state);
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
            socks5_listen_address,
            http_rpc_proxy_listen_address: None,
            cancel_token,
            lazy_socks5,
            lazy_socks5_task,
            http_rpc_proxy_handle: None,
        });
        state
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
        let service = Socks5Service { command_tx };

        service.tunnel_state_changed(TunnelState::Disconnected);
        service.tunnel_state_changed(TunnelState::Offline { reconnect: true });
        let status = service.get_status().await.unwrap();

        assert_eq!(status.state, Socks5State::Disabled);
    }
}
