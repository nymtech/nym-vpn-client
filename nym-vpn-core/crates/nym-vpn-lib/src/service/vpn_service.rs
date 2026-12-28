// Copyright 2024 - Nym Technologies SA <contact@nymtech.net>
// SPDX-License-Identifier: GPL-3.0-only

use std::{
    pin::{Pin, pin},
    sync::Arc,
};

#[cfg(target_os = "linux")]
use std::path::PathBuf;

use futures::{
    FutureExt, StreamExt,
    future::{Fuse, FusedFuture},
};
use nym_bandwidth_controller::{
    AvailableTicketbooks, BandwidthController, error::BandwidthControllerError,
    requests::BandwidthControllerRequestSender,
};
use nym_diagnostic::DiagnosticHandler;
use nym_sdk::mixnet::StoragePaths;
use nym_vpn_store::master_key::StorageKeys;
use time::{OffsetDateTime, format_description::well_known::Rfc3339};
use tokio::{
    sync::{broadcast, mpsc, oneshot, watch},
    task::JoinHandle,
    time::{Duration, Instant},
};
use tokio_stream::wrappers::WatchStream;
use tokio_util::sync::CancellationToken;

#[cfg(target_os = "macos")]
use nym_authorization_service::AuthorizationService;
use nym_authorization_service::Client;
use nym_common::trace_err_chain;
use nym_gateway_directory::{GatewayFilter, GatewayFilters, GatewayList};
use nym_gateway_selectors::{
    GatewaySelectorsError, GatewaySelectorsManager, RecentsManager,
    exclusion::SharedExcludedGatewaySelectors,
};
use nym_statistics::{
    StatisticsCommandsSender, StatisticsController, StatisticsControllerError, StatisticsSender,
};
use nym_vpn_account_controller::{
    AccountCommandSender, AccountController, AccountControllerChannels, AccountControllerClients,
    AccountControllerConfig, AccountStateReceiver, NyxdClient,
};
use nym_vpn_api_client::{VpnApiClientProvider, api_urls_to_urls, fronted_http_client};
#[cfg(any(target_os = "macos", target_os = "windows"))]
use nym_vpn_lib_types::ErrorStateReason;
#[cfg(target_os = "linux")]
use nym_vpn_lib_types::PolkitMode;
#[cfg(any(target_os = "macos", target_os = "windows"))]
use nym_vpn_lib_types::SplitApp;
#[cfg(target_os = "linux")]
use nym_vpn_lib_types::SplitTunnelExcludedProcess;
#[cfg(any(target_os = "linux", target_os = "macos"))]
use nym_vpn_lib_types::SplitTunnelExcludedProcessList;
use nym_vpn_lib_types::{
    AccountBalanceResponse, AccountControllerError, AccountControllerState, AppCompatibility,
    AutologinResponse, DeeplinkClient, DeeplinkKind, DiagnosticRegisterParams, DiagnosticReport,
    DiagnosticRunParams, DnsServer, EnableSocks5Request, EntryPoint, ExcludedGatewaySelectors,
    ExitPoint, FeatureFlags, Gateway, GatewaySelector, GetDeeplinkParams, ListGatewaysOptions,
    LogPath, LookupGatewayFilters, MixnetTrafficConfig, NetworkStatisticsIdentity,
    NymNetworkDetails, NymVpnDevice, NymVpnNetwork, NymVpnUsage, ParsedAccountLinks, Profile,
    QrPairingConfirmation, QrUrl, RecentGateways, RegistrationReport, StorableAccount,
    StoreAccountRequest, StoredAccountMode, SystemMessage, TargetState, TentativeGateways,
    TunnelEvent, TunnelState, TunnelType, VpnAccountSummary, VpnServiceConfig, VpnServiceInfo,
};
#[cfg(any(target_os = "android", target_os = "ios"))]
use nym_vpn_lib_types::{RegisterAccountRequest, RegisterAccountResponse};
use nym_vpn_network_config::{DiscoveryRefresher, Network, NetworkCache};

use super::{
    Socks5Error, Socks5Service, Socks5Status, api_route,
    config::{NetworkEnvironments, VpnServiceConfigManager},
    error::{
        AccountLinksError, Error, GeoExclusionConfigError, GlobalConfigError, ListGatewaysError,
        Result, SetCustomDnsError, SetNetworkError, SetTransportPreferenceError,
    },
    socks5::Socks5EnableConfig,
    socks5_idle_timeout, socks5_request_timeout,
};
#[cfg(target_os = "android")]
use crate::tunnel_provider::AndroidTunProvider;
#[cfg(target_os = "ios")]
use crate::tunnel_provider::OSTunProvider;
#[cfg(target_os = "linux")]
use crate::tunnel_state_machine::LinuxSplitTunnelConfiguration;
use crate::{
    NodeIdentity, UserAgent, VpnTopologyService, VpnTopologyServiceHandle,
    config::GlobalConfig,
    default_dns_servers::DefaultDnsServers,
    gateway_directory::{
        self, GatewayCache, GatewayCacheHandle, GatewayClient, GatewayMinPerformance,
    },
    logging::LogFileRemoverHandle,
    paths::{NymConfigPaths, Paths},
    storage::{StorageConfig, VpnClientOnDiskStorage},
    tunnel_state_machine::{
        GatewayPerformanceOptions, NymConfig, TunnelCommand, TunnelConstants, TunnelStateMachine,
        TunnelStateMachineArguments, dns_servers_from_hickory_config,
        tunnel::gateway_provider::{GatewayProvider, GatewayProviderSettings},
    },
};

// Seed used to generate device identity keys
type Seed = [u8; 32];

type Locale = String;

/// Parameters of a command sent on behalf of a client of the service.
///
/// On macOS, commands that require user presence only succeed for the client that authorized the
/// service.
#[derive(Debug)]
pub struct ClientRequest<T> {
    pub client: Option<Client>,
    pub params: T,
}

impl<T> ClientRequest<T> {
    pub fn new(client: Option<Client>, params: T) -> Self {
        Self { client, params }
    }
}

#[allow(clippy::large_enum_variant)]
#[derive(Debug, strum::Display)]
pub enum VpnServiceCommand {
    Info(oneshot::Sender<VpnServiceInfo>, ()),
    GetConfig(oneshot::Sender<VpnServiceConfig>, ()),
    SetEntryPoint(oneshot::Sender<()>, EntryPoint),
    SetExitPoint(oneshot::Sender<()>, ExitPoint),
    SetDisableIPv6(oneshot::Sender<()>, bool),
    SetEnableTwoHop(oneshot::Sender<()>, bool),
    SetAllowLan(oneshot::Sender<()>, bool),
    SetBridgeMode(oneshot::Sender<()>, nym_vpn_lib_types::BridgeMode),
    SetEnableAdBlocking(oneshot::Sender<()>, bool),
    SetEnableConflictDetection(oneshot::Sender<()>, bool),
    SetFrontingMode(oneshot::Sender<()>, nym_vpn_lib_types::FrontingMode),
    SetTransportPreference(
        oneshot::Sender<Result<(), SetTransportPreferenceError>>,
        Option<nym_vpn_lib_types::BridgeTransport>,
    ),
    SetResidentialExit(oneshot::Sender<()>, bool),
    SetAutoConnect(oneshot::Sender<()>, bool),
    SetEnableCustomDns(oneshot::Sender<()>, bool),
    SetEnableQuad9(oneshot::Sender<()>, bool),
    SetCustomDns(
        oneshot::Sender<Result<(), SetCustomDnsError>>,
        Vec<DnsServer>,
    ),
    SetMixnetTrafficConfig(oneshot::Sender<Result<(), String>>, MixnetTrafficConfig),
    SetEnableGeoLocation(oneshot::Sender<Result<(), String>>, bool),
    SetEnableGatewayIndependence(oneshot::Sender<()>, bool),
    SetGatewayIndependenceNotifications(oneshot::Sender<()>, bool),
    SetNetwork(oneshot::Sender<Result<(), SetNetworkError>>, String),
    GetSystemMessages(oneshot::Sender<Vec<SystemMessage>>, ()),
    GetAppCompatibility(oneshot::Sender<Option<AppCompatibility>>, ()),
    GetFeatureFlags(oneshot::Sender<Option<FeatureFlags>>, ()),
    GetDefaultDns(oneshot::Sender<Vec<DnsServer>>, ()),
    ListGateways(
        oneshot::Sender<Result<Vec<Gateway>, ListGatewaysError>>,
        ListGatewaysOptions,
    ),
    ListFilteredGateways(
        oneshot::Sender<Result<Vec<Gateway>, ListGatewaysError>>,
        LookupGatewayFilters,
    ),
    SetGeoExclusionEnabled(oneshot::Sender<()>, bool),
    SetGeoExclusionListenPort(oneshot::Sender<Result<(), GeoExclusionConfigError>>, u16),
    SetGeoExclusionExcludedCountries(
        oneshot::Sender<Result<(), GeoExclusionConfigError>>,
        Vec<String>,
    ),
    EnableSocks5(
        oneshot::Sender<Result<(), Socks5Error>>,
        EnableSocks5Request,
    ),
    DisableSocks5(oneshot::Sender<Result<(), Socks5Error>>, ()),
    GetSocks5Status(oneshot::Sender<Result<Socks5Status, Socks5Error>>, ()),
    SetTargetState(oneshot::Sender<bool>, TargetState),
    Reconnect(oneshot::Sender<bool>, ()),
    GetTunnelState(oneshot::Sender<TunnelState>, ()),
    #[cfg(any(target_os = "android", target_os = "ios"))]
    RegisterAccount(
        oneshot::Sender<Result<RegisterAccountResponse, AccountControllerError>>,
        RegisterAccountRequest,
    ),
    CreateAccount(
        oneshot::Sender<Result<(), AccountControllerError>>,
        ClientRequest<Option<String>>,
    ),
    StoreAccount(
        oneshot::Sender<Result<(), AccountControllerError>>,
        ClientRequest<StoreAccountRequest>,
    ),
    GetStoredMnemonic(
        oneshot::Sender<Result<String, AccountControllerError>>,
        ClientRequest<()>,
    ),
    DecentralisedBalance(oneshot::Sender<AccountBalanceResponse>, ()),
    DecentralisedObtainTicketbooks(oneshot::Sender<Result<(), AccountControllerError>>, ()),
    IsAccountStored(oneshot::Sender<bool>, ()),
    ForgetAccount(
        oneshot::Sender<Result<(), AccountControllerError>>,
        ClientRequest<()>,
    ),
    DeleteAccount(
        oneshot::Sender<Result<(), AccountControllerError>>,
        ClientRequest<()>,
    ),
    RotateKeys(oneshot::Sender<Result<(), AccountControllerError>>, ()),
    GetAccountIdentity(
        oneshot::Sender<Result<Option<String>, AccountControllerError>>,
        (),
    ),
    GetCanonicalAccountIdentity(
        oneshot::Sender<Result<Option<String>, AccountControllerError>>,
        (),
    ),
    GetAccountMode(oneshot::Sender<Option<StoredAccountMode>>, ()),
    GetAccountLinks(
        oneshot::Sender<Result<ParsedAccountLinks, AccountLinksError>>,
        Locale,
    ),
    GetAccountState(oneshot::Sender<AccountControllerState>, ()),
    RefreshAccountState(oneshot::Sender<()>, bool),
    GetAccountUsage(
        oneshot::Sender<Result<Vec<NymVpnUsage>, AccountControllerError>>,
        (),
    ),
    ResetDeviceIdentity(
        oneshot::Sender<Result<(), AccountControllerError>>,
        ClientRequest<Option<Seed>>,
    ),
    RegisterDevice(oneshot::Sender<Result<(), AccountControllerError>>, ()),
    GetDeviceIdentity(
        oneshot::Sender<Result<Option<String>, AccountControllerError>>,
        (),
    ),
    GetDevices(
        oneshot::Sender<Result<Vec<NymVpnDevice>, AccountControllerError>>,
        ClientRequest<()>,
    ),
    GetActiveDevices(
        oneshot::Sender<Result<Vec<NymVpnDevice>, AccountControllerError>>,
        ClientRequest<()>,
    ),
    GetAvailableTickets(
        oneshot::Sender<Result<AvailableTicketbooks, BandwidthControllerError>>,
        (),
    ),
    RestockTicketbooks(oneshot::Sender<Result<(), BandwidthControllerError>>, ()),
    GetAccountSummary(
        oneshot::Sender<Result<Option<VpnAccountSummary>, AccountControllerError>>,
        (),
    ),
    HandleSubscriptionPayment(oneshot::Sender<Result<(), AccountControllerError>>, ()),
    IsTrialEligible(oneshot::Sender<Result<bool, AccountControllerError>>, ()),
    RedeemFreepass(oneshot::Sender<Result<(), AccountControllerError>>, String),
    GetDeeplink(
        oneshot::Sender<Result<String, AccountControllerError>>,
        GetDeeplinkParams,
    ),
    GetAutologinDeeplink(
        oneshot::Sender<Result<AutologinResponse, AccountControllerError>>,
        ClientRequest<GetDeeplinkParams>,
    ),
    DeeplinkStoreAccount(
        oneshot::Sender<Result<(), AccountControllerError>>,
        ClientRequest<String>,
    ),
    StartPairing(
        oneshot::Sender<Result<QrUrl, AccountControllerError>>,
        ClientRequest<()>,
    ),
    ScannedKey(
        oneshot::Sender<Result<QrPairingConfirmation, AccountControllerError>>,
        String,
    ),
    VerifiedPairingPin(
        oneshot::Sender<Result<(), AccountControllerError>>,
        ClientRequest<u32>,
    ),
    CancelPairingProcess(oneshot::Sender<Result<(), AccountControllerError>>, ()),
    GetLogPath(oneshot::Sender<Option<LogPath>>, ()),
    DeleteLogFile(oneshot::Sender<()>, ()),
    IsSentryEnabled(oneshot::Sender<bool>, ()),
    ToggleSentry(oneshot::Sender<Result<(), GlobalConfigError>>, bool),
    #[cfg(target_os = "linux")]
    SetPolkitMode(oneshot::Sender<Result<(), GlobalConfigError>>, PolkitMode),
    AllowDisconnectedNetStats(oneshot::Sender<()>, bool),
    EnableNetStats(oneshot::Sender<()>, bool),
    ResetNetStatsSeed(
        oneshot::Sender<Result<(), StatisticsControllerError>>,
        Option<String>,
    ),
    GetNetStatsSeed(
        oneshot::Sender<Result<NetworkStatisticsIdentity, StatisticsControllerError>>,
        (),
    ),
    RunDiagnostic(oneshot::Sender<DiagnosticReport>, DiagnosticRunParams),
    RegisterDiagnostic(
        oneshot::Sender<RegistrationReport>,
        DiagnosticRegisterParams,
    ),
    GetTentativeGateways(oneshot::Sender<TentativeGateways>, ()),
    #[cfg(target_os = "android")]
    UnlockKeychain(
        oneshot::Sender<Result<(), nym_secure_enclave::SecureEnclaveError>>,
        String,
    ),
    #[cfg(target_os = "android")]
    LockKeychain(
        oneshot::Sender<Result<(), nym_secure_enclave::SecureEnclaveError>>,
        (),
    ),
    GetRecentGateways(
        oneshot::Sender<Result<RecentGateways, ListGatewaysError>>,
        TunnelType,
    ),
    /// Authorize the client with the token obtained in the user's session
    #[cfg(target_os = "macos")]
    Authorize(
        oneshot::Sender<Result<(), nym_authorization_service::Error>>,
        (Vec<u8>, Client),
    ),
    #[cfg(target_os = "macos")]
    Deauthorize(oneshot::Sender<()>, Client),
    #[cfg(any(target_os = "linux", target_os = "macos", target_os = "windows"))]
    IsSplitTunnelSupported(oneshot::Sender<bool>, ()),
    #[cfg(any(target_os = "macos", target_os = "windows"))]
    SetEnableSplitTunnel(oneshot::Sender<()>, bool),
    #[cfg(any(target_os = "macos", target_os = "windows"))]
    AddSplitTunnelApp(oneshot::Sender<()>, SplitApp),
    #[cfg(any(target_os = "macos", target_os = "windows"))]
    RemoveSplitTunnelApp(oneshot::Sender<()>, SplitApp),
    #[cfg(any(target_os = "macos", target_os = "windows"))]
    ClearSplitTunnelApps(oneshot::Sender<()>, ()),
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    GetSplitTunnelExcludedProcesses(oneshot::Sender<SplitTunnelExcludedProcessList>, ()),
    #[cfg(target_os = "linux")]
    AddSplitTunnelProcess(oneshot::Sender<()>, i32),
    #[cfg(target_os = "linux")]
    RemoveSplitTunnelProcess(oneshot::Sender<()>, i32),
    #[cfg(target_os = "linux")]
    ClearSplitTunnelProcesses(oneshot::Sender<()>, ()),
    #[cfg(target_os = "macos")]
    NeedFullDiskPermissions(oneshot::Sender<bool>, ()),
    SetProfile(oneshot::Sender<()>, Profile),
    AddExcludedGatewaySelector(
        oneshot::Sender<Result<(), GatewaySelectorsError>>,
        GatewaySelector,
    ),
    RemoveExcludedGatewaySelector(
        oneshot::Sender<Result<(), GatewaySelectorsError>>,
        GatewaySelector,
    ),
    GetExcludedGatewaySelectors(oneshot::Sender<ExcludedGatewaySelectors>, ()),
}

/// Type of service configuration storage used by the VPN service.
pub enum ServiceConfigStorageType {
    /// Ephemeral in-memory configuration with the given initial value.
    Ephemeral(Box<VpnServiceConfig>),

    /// Persistent configuration that reads and writes service configuration from disk.
    Persistent,
}

/// Checks whether full-disk access is granted at the time of the call.
#[cfg(target_os = "macos")]
pub trait FullDiskAccessProbe: Send + Sync {
    fn probe(&self) -> bool;
}

pub struct NymVpnServiceParameters {
    pub paths: Paths,
    pub network_cache: NetworkCache,
    pub sentry_enabled: bool,
    pub user_agent: UserAgent,
    pub service_storage_type: ServiceConfigStorageType,
    #[cfg(target_os = "ios")]
    pub tun_provider: Arc<dyn OSTunProvider>,
    #[cfg(target_os = "android")]
    pub tun_provider: Arc<dyn AndroidTunProvider>,
    #[cfg(target_os = "android")]
    pub secure_enclave_provider: Arc<dyn nym_secure_enclave::AndroidSecureEnclaveProvider>,
    #[cfg(target_os = "android")]
    pub connectivity_monitor: Box<dyn nym_offline_monitor::NativeConnectivityAdapter + 'static>,
    #[cfg(target_os = "macos")]
    pub full_disk_access_probe: Box<dyn FullDiskAccessProbe>,
}

pub struct NymVpnService {
    // Paths
    paths: NymConfigPaths,

    // Keys encrypting the on-disk databases and private keys
    storage_keys: StorageKeys,

    // The network environment
    network_tx: watch::Sender<Box<Network>>,

    // The user agent used for HTTP request
    user_agent: UserAgent,

    // Listen for commands from the command interface, like the grpc listener that listens user
    // commands.
    vpn_command_rx: mpsc::UnboundedReceiver<VpnServiceCommand>,

    // Send command to delete and recreate logging file
    log_file_remover_handle: Option<LogFileRemoverHandle>,

    // Send commands to the account controller
    account_command_tx: AccountCommandSender,

    // Receive state from account controller,
    account_state_rx: AccountStateReceiver,

    // Send commands to Bandwidth controller
    bandwidth_command_tx: BandwidthControllerRequestSender,

    // Broadcast channel for sending tunnel events to the outside world
    tunnel_event_tx: broadcast::Sender<TunnelEvent>,

    // Target state
    target_state: TargetState,

    // Last known tunnel state, observable by the services that follow the tunnel
    tunnel_state: watch::Sender<TunnelState>,

    // Timer used to throttle changes to tunnel settings
    tunnel_settings_update_timer: Pin<Box<Fuse<tokio::time::Sleep>>>,

    // Command channel for state machine
    command_sender: Arc<mpsc::UnboundedSender<TunnelCommand>>,

    // Event channel for receiving events from state machine
    event_receiver: mpsc::UnboundedReceiver<TunnelEvent>,

    // Tunnel state machine handle
    state_machine_handle: Option<JoinHandle<()>>,

    // Publishes the API route while the tunnel is connecting
    api_route_task: JoinHandle<()>,

    // Account controller handle
    account_controller_handle: JoinHandle<()>,

    // Statistics controller handle
    statistics_controller_handle: JoinHandle<()>,

    // Bandwidth controller handle
    bandwidth_controller_handle: JoinHandle<()>,

    // Topology service handle
    topology_service: VpnTopologyServiceHandle,

    // Topology service join handle
    topology_service_join_handle: JoinHandle<()>,

    vpn_api_client_provider: VpnApiClientProvider,

    // Configuration Manager
    config_manager: VpnServiceConfigManager,

    // Gateway cache join handle
    gateway_cache_join_handle: JoinHandle<()>,

    // Gateway cache handle
    gateway_cache_handle: GatewayCacheHandle,

    // Discovery refresher event receiver
    discovery_refresher_event_rx: mpsc::UnboundedReceiver<Box<Network>>,

    // Discovery refresher join handle
    discovery_refresher_join_handle: JoinHandle<()>,

    // Pairing event forwarder
    pairing_event_handler: JoinHandle<()>,

    // VPN service shutdown token.
    shutdown_token: CancellationToken,

    // Shutdown token used by state machine
    state_machine_shutdown_token: CancellationToken,

    // Shutdown token used for account and statistics controllers and other services that are safe to exit altogether.
    services_shutdown_token: CancellationToken,

    // Sentry client has been initialized and is enabled
    sentry_enabled: bool,

    // The statistics channel sender
    statistics_event_sender: StatisticsSender,

    // The stats control command channel,
    stats_control_commands_sender: StatisticsCommandsSender,

    // Lazy SOCKS5 proxy service handle
    socks5_service: Socks5Service,

    // Split-tunnel management handle
    #[cfg(any(target_os = "macos", target_os = "windows"))]
    #[cfg_attr(windows, allow(unused))]
    split_tunnel: nym_split_tunnel::SplitTunnelHandle,

    // Split-tunnel join handle
    #[cfg(any(target_os = "macos", target_os = "windows"))]
    split_tunnel_join_handle: JoinHandle<()>,

    // Gateway provider
    gateway_provider: GatewayProvider<GatewayCacheHandle>,

    // Gateway provider join handle
    gateway_provider_handle: JoinHandle<()>,

    // Manager of recent gateways
    recents_manager: RecentsManager<GatewayCacheHandle>,

    // Manager of excluded gateway selectors
    excluded_gateway_selectors_manager: GatewaySelectorsManager<SharedExcludedGatewaySelectors>,

    #[cfg(target_os = "linux")]
    split_tunnel_pid_manager: nym_split_tunnel::PidManager,

    // Secure enclave shared with storage
    #[cfg(target_os = "android")]
    secure_enclave: Arc<nym_secure_enclave::SecureEnclave>,

    // Unlocked with the authorization token obtained in the user's session
    #[cfg(target_os = "macos")]
    authorization_service: AuthorizationService,

    #[cfg(target_os = "macos")]
    full_disk_access_probe: Box<dyn FullDiskAccessProbe>,

    // List of default DNS servers that can be affected by user location or exit gateway
    default_dns_servers: DefaultDnsServers,
}

impl NymVpnService {
    pub fn spawn(
        vpn_command_rx: mpsc::UnboundedReceiver<VpnServiceCommand>,
        tunnel_event_tx: broadcast::Sender<TunnelEvent>,
        log_file_remover_handle: Option<LogFileRemoverHandle>,
        parameters: NymVpnServiceParameters,
        shutdown_token: CancellationToken,
    ) -> JoinHandle<()> {
        tracing::trace!("Starting VPN service");
        tokio::spawn(async move {
            let Ok(service) = Box::pin(NymVpnService::new(
                vpn_command_rx,
                tunnel_event_tx,
                log_file_remover_handle,
                parameters,
                shutdown_token,
            ))
            .await
            .inspect_err(|err| {
                trace_err_chain!(err, "Failed to initialize VPN service");
            }) else {
                return;
            };

            tracing::debug!("VPN service initialized successfully");

            match Box::pin(service.run()).await {
                Ok(_) => {
                    tracing::info!("VPN service has successfully exited");
                }
                Err(e) => {
                    tracing::error!("VPN service has exited with error: {e:?}");
                }
            }
        })
    }

    pub async fn new(
        vpn_command_rx: mpsc::UnboundedReceiver<VpnServiceCommand>,
        tunnel_event_tx: broadcast::Sender<TunnelEvent>,
        log_file_remover_handle: Option<LogFileRemoverHandle>,
        parameters: NymVpnServiceParameters,
        shutdown_token: CancellationToken,
    ) -> Result<Self> {
        #[cfg(target_os = "macos")]
        AuthorizationService::register_unlock_right()
            .map_err(Error::RegisterAuthenticationServiceRights)?;

        let network_cache = parameters.network_cache;
        let network_env = network_cache
            .network()
            .map_err(|_| Error::NetworkEnvNotInitialized)?;

        let dns_resolver: nym_http_api_client::HickoryDnsResolver =
            nym_http_api_client::HickoryDnsResolver::shared();
        dns_resolver.set_fallback_addrs(
            network_env
                .dns_fallback_addr_map()
                .into_iter()
                .map(|(host, addrs)| (host, addrs.into_iter().collect()))
                .collect(),
        );

        let network_name = network_env.nym_network_details().network_name.clone();

        let paths = NymConfigPaths {
            data_dir: parameters.paths.data_dir.clone(),
            network_data_dir: parameters.paths.data_dir.join(&network_name),
            config_dir: parameters.paths.config_dir.clone(),
            log_dir: parameters.paths.log_dir.clone(),
            log_path: parameters.paths.log_path.clone(),
        };

        // Make sure the directories exist
        paths
            .create_directories()
            .await
            .map_err(Error::PathsSetup)?;

        #[cfg(any(target_os = "android", target_os = "windows", target_os = "linux"))]
        let secure_enclave = {
            let config = nym_secure_enclave::SecureEnclaveConfig::builder();
            #[cfg(target_os = "android")]
            let config = config.provider(parameters.secure_enclave_provider);
            #[cfg(windows)]
            let config = config.config_dir(&paths.network_data_dir);

            nym_secure_enclave::SecureEnclave::new(config.build())
                .map(Arc::new)
                .map_err(Error::CreateSecureEnclave)?
        };

        let storage_config = StorageConfig::builder().base_data_directory(&paths.network_data_dir);
        #[cfg(any(target_os = "ios", target_os = "macos"))]
        let storage_config = storage_config.network_name(network_name.clone());
        #[cfg(target_os = "ios")]
        // The network extension can't prompt the user, so keychain access is never interactive.
        let storage_config = storage_config.local_auth(None);
        #[cfg(any(target_os = "android", target_os = "windows", target_os = "linux"))]
        let storage_config = storage_config.secure_enclave(secure_enclave.clone());
        let storage = VpnClientOnDiskStorage::new(storage_config.build())
            .await
            .map_err(Error::LoadMasterKey)?;
        let storage_keys = storage.storage_keys().clone();
        let database_key = &storage_keys.database_key;

        let state_machine_shutdown_token = CancellationToken::new();
        let services_shutdown_token = CancellationToken::new();

        #[cfg(target_os = "linux")]
        let routing_params = crate::tunnel_state_machine::RoutingParameters::default();

        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        let route_handler = crate::tunnel_state_machine::RouteHandler::new(
            #[cfg(target_os = "linux")]
            routing_params,
        )
        .await
        .map_err(crate::tunnel_state_machine::Error::CreateRouteHandler)
        .map_err(Error::StateMachine)?;

        let tunnel_constants = TunnelConstants::default();
        let connectivity_handle = nym_offline_monitor::spawn_monitor(
            #[cfg(not(any(target_os = "android", target_os = "ios")))]
            route_handler.inner_handle(),
            #[cfg(target_os = "linux")]
            Some(tunnel_constants.fwmark),
            #[cfg(target_os = "android")]
            parameters.connectivity_monitor,
        )
        .await;

        let storage_paths = StoragePaths::new_from_dir(paths.network_data_dir.clone())
            .map_err(|e| Error::BandwidthControllerStorage(Box::new(e)))?
            .with_database_key(Some(database_key.clone()));

        // Bandwidth control
        let credential_storage = storage_paths
            .persistent_credential_storage()
            .await
            .map_err(|e| Error::BandwidthControllerStorage(Box::new(e)))?;
        let bandwidth_controller = BandwidthController::new(credential_storage);
        let bandwidth_command_tx = bandwidth_controller.get_request_sender();
        let bandwidth_controller_handle = tokio::task::spawn(
            bandwidth_controller.run(services_shutdown_token.child_token().into()),
        );

        // Account control
        let account_controller_config = AccountControllerConfig {
            data_dir: paths.network_data_dir.clone(),
            storage_paths,
            network_env: *network_env.clone(),
            database_key: database_key.clone(),
        };

        let network_details = network_env.nym_network_details();

        // Built here (rather than owned solely by `VpnApiClient`) so it can be shared with the
        // tunnel state machine's bandwidth monitor further down.
        let skew_time_provider_urls = network_env
            .nym_vpn_api_urls()
            .ok_or(Error::InvalidEnvironment("empty nym_vpn_api_urls"))?;
        let skew_time_provider = nym_vpn_api_client::VpnApiClient::health_endpoint_time_provider(
            api_urls_to_urls(&skew_time_provider_urls).map_err(Error::ConvertApiUrls)?,
            Some(parameters.user_agent.clone()),
        )
        .map_err(Error::CreateApiClient)?;
        let skew_manager = nym_vpn_api_client::SkewManager::new(skew_time_provider);

        let nym_vpn_api_client = nym_vpn_api_client::VpnApiClient::from_network(
            network_details,
            Some(parameters.user_agent.clone()),
        )
        .await
        .map_err(Error::CreateApiClient)?
        .with_skew_manager(skew_manager.clone());

        let nyxd_client = NyxdClient::new(&network_env);

        let (pairing_event_tx, mut pairing_event_rx) = mpsc::unbounded_channel();
        let tunnel_event_tx_clone = tunnel_event_tx.clone();
        let pairing_event_handler = tokio::spawn(async move {
            while let Some(pairing_event) = pairing_event_rx.recv().await {
                if let Err(err) = tunnel_event_tx_clone.send(TunnelEvent::Pairing(pairing_event)) {
                    tracing::warn!("Failed to propagate pairing event: {err}");
                }
            }
        });

        let account_controller = AccountController::new(
            AccountControllerClients::new(nym_vpn_api_client.clone(), nyxd_client),
            account_controller_config,
            storage,
            connectivity_handle.clone(),
            AccountControllerChannels::new(bandwidth_command_tx.clone(), pairing_event_tx),
            services_shutdown_token.child_token(),
        )
        .await
        .map_err(Error::CreateAccountController)?;

        // These are used to interact with the account controller
        let account_command_tx = account_controller.get_command_sender();
        let account_state_rx = account_controller.get_state_receiver();
        let wireguard_keys_db = account_controller.get_wireguard_keys_storage();
        let account_controller_handle = tokio::task::spawn(account_controller.run());

        let config_manager = match parameters.service_storage_type {
            ServiceConfigStorageType::Persistent => {
                VpnServiceConfigManager::new(&paths.config_dir, Some(tunnel_event_tx.clone()))
                    .await?
            }
            ServiceConfigStorageType::Ephemeral(initial_config) => {
                VpnServiceConfigManager::new_ephermeral(
                    initial_config,
                    Some(tunnel_event_tx.clone()),
                )
            }
        };

        // Statistics collection setup
        let statistics_controller_config = config_manager.config().network_stats;

        let statistics_api_url = network_env
            .system_configuration
            .as_ref()
            .and_then(|config| config.statistics_api.clone());

        let stats_api_client = statistics_api_url.and_then(|url| nym_statistics_api_client::StatisticsApiClient::new(url.clone(), parameters.user_agent.clone()).inspect_err(|e| tracing::error!("Failed to build Statistics API client. Statistics collection will be disabled : {e}")).ok());

        // Statistics collection can technically fail, but if it's the case, we just disable it as it is not operation critical.
        let statistics_controller = StatisticsController::new(
            statistics_controller_config,
            stats_api_client,
            paths.network_data_dir.clone(),
            database_key,
            services_shutdown_token.child_token(),
        )
        .await;

        let statistics_event_sender = statistics_controller.get_statistics_sender();
        let stats_control_commands_sender = statistics_controller.get_commands_sender();
        let statistics_controller_handle = tokio::task::spawn(statistics_controller.run());

        let tunnel_state = TunnelState::Disconnected;

        // Initialize lazy SOCKS5 service (disabled by default)
        let socks5_service = Socks5Service::new(tunnel_state.clone());

        // Channels used for interacting with the tunnel state machine
        let (command_sender, command_receiver) = mpsc::unbounded_channel();
        let command_sender = Arc::new(command_sender);
        let (event_sender, event_receiver) = mpsc::unbounded_channel();

        let tunnel_settings = config_manager.generate_tunnel_settings();
        let nyxd_url = network_env.nyxd_url();

        let nym_api_urls = network_env
            .nym_api_urls()
            .ok_or(Error::InvalidEnvironment("empty nym_api_urls"))?;
        let nym_vpn_api_urls = network_env
            .nym_vpn_api_urls()
            .ok_or(Error::InvalidEnvironment("empty nym_api_urls"))?;

        let gateway_config = gateway_directory::Config::new(
            nyxd_url,
            nym_api_urls.clone(),
            nym_vpn_api_urls,
            min_gateway_performance(tunnel_settings.gateway_performance_options),
        )
        .map_err(Error::CreateGatewayClient)?;

        let (network_tx, network_rx) = watch::channel(network_env.clone());
        let vpn_api_client_provider = VpnApiClientProvider::new(nym_vpn_api_client.clone());
        let nym_config = NymConfig {
            paths: paths.clone(),
            gateway_config: gateway_config.clone(),
            network_rx,
            vpn_api_client: vpn_api_client_provider.clone(),
        };

        let urls = api_urls_to_urls(&nym_api_urls).map_err(Error::ConvertApiUrls)?;

        let nym_api_client =
            fronted_http_client(urls.clone(), Some(parameters.user_agent.clone()), None)
                .map_err(Error::ConvertApiUrls)?;

        // Shared with the account controller and topology, so all know the addresses any has found.
        let gateway_directory_client = GatewayClient::with_vpn_api_client(
            gateway_config.clone(),
            vpn_api_client_provider.clone(),
            nym_api_client.clone(),
        );
        let (gateway_cache_handle, gateway_cache_join_handle) = GatewayCache::spawn(
            gateway_directory_client.clone(),
            connectivity_handle.clone(),
            services_shutdown_token.child_token(),
            paths.network_data_dir.join("gateway-cache"),
            network_name == "mainnet",
        );

        let (topology_service, topology_service_join_handle) =
            VpnTopologyService::spawn(nym_api_client, services_shutdown_token.child_token());

        let (discovery_refresher_event_tx, discovery_refresher_event_rx) =
            mpsc::unbounded_channel();
        let (discovery_refresher_command_tx, discovery_refresher_command_rx) =
            mpsc::unbounded_channel();
        let discovery_refresher_join_handle = DiscoveryRefresher::spawn(
            network_cache,
            discovery_refresher_command_rx,
            discovery_refresher_event_tx,
            connectivity_handle.clone(),
            services_shutdown_token.child_token(),
        );

        #[cfg(any(target_os = "macos", target_os = "windows"))]
        let st_command_sender = Arc::downgrade(&command_sender);
        #[cfg(any(target_os = "macos", target_os = "windows"))]
        let (split_tunnel, split_tunnel_join_handle) = nym_split_tunnel::SplitTunnel::spawn(
            #[cfg(any(target_os = "macos", target_os = "windows"))]
            route_handler.inner_handle(),
            services_shutdown_token.child_token(),
            move |st_error_cause| {
                tracing::info!("Split tunnel error: {st_error_cause:?}");

                let Some(st_command_sender) = st_command_sender.upgrade() else {
                    return;
                };

                let error_state_reason = match st_error_cause {
                    nym_split_tunnel::SplitTunnelErrorCause::Other => ErrorStateReason::SplitTunnel,
                    #[cfg(target_os = "macos")]
                    nym_split_tunnel::SplitTunnelErrorCause::NeedFullDiskPermissions => {
                        ErrorStateReason::NeedFullDiskPermissions
                    }
                    #[cfg(target_os = "macos")]
                    nym_split_tunnel::SplitTunnelErrorCause::IsOffline => {
                        tracing::warn!("ST should not report offline error!");
                        ErrorStateReason::SplitTunnel
                    }
                };

                let _ = st_command_sender.send(TunnelCommand::Block(error_state_reason));
            },
        )
        .await;

        #[cfg(target_os = "linux")]
        let split_tunnel_pid_manager = nym_split_tunnel::PidManager::default();
        #[cfg(target_os = "linux")]
        let split_tunnel_config = LinuxSplitTunnelConfiguration {
            excluded_cgroup2: split_tunnel_pid_manager.excluded_cgroup(),
            net_cls: split_tunnel_pid_manager.net_cls_classid(),
        };

        let recents_manager = RecentsManager::new(
            &nym_config.paths.network_data_dir,
            gateway_cache_handle.clone(),
        )
        .await;
        let excluded_gateway_selectors_manager =
            GatewaySelectorsManager::new_excluded(&nym_config.paths.network_data_dir).await;

        let (gateway_provider, gateway_provider_handle) = GatewayProvider::new(
            gateway_cache_handle.clone(),
            nym_vpn_api_client,
            GatewayProviderSettings::from(&tunnel_settings),
            wireguard_keys_db,
            excluded_gateway_selectors_manager.clone(),
            state_machine_shutdown_token.child_token(),
        );

        let (file_updater, file_updater_handle) =
            nym_file_updater::FileUpdater::new().map_err(Error::CreateFileUpdater)?;
        tokio::spawn(file_updater.run(services_shutdown_token.child_token()));

        let default_dns_servers = DefaultDnsServers::new(tunnel_settings.default_dns.enable_quad9);
        let state_machine_handle = TunnelStateMachine::spawn(TunnelStateMachineArguments {
            command_receiver,
            event_sender,
            nym_config,
            default_dns_servers: default_dns_servers.clone(),
            storage_keys: storage_keys.clone(),
            tunnel_settings,
            tunnel_constants,
            account_command_tx: account_command_tx.clone(),
            account_state_rx: account_state_rx.clone(),
            bandwidth_command_tx: bandwidth_command_tx.clone(),
            skew_manager,
            statistics_event_sender: statistics_event_sender.clone(),
            topology_service: topology_service.clone(),
            connectivity_handle,
            discovery_refresher_command_tx,
            #[cfg(any(target_os = "macos", target_os = "windows"))]
            split_tunnel: split_tunnel.clone(),
            gateway_provider: gateway_provider.clone(),
            recents_manager: recents_manager.clone(),
            #[cfg(target_os = "linux")]
            split_tunnel_config,
            #[cfg(not(any(target_os = "android", target_os = "ios")))]
            route_handler,
            #[cfg(any(target_os = "ios", target_os = "android"))]
            tun_provider: parameters.tun_provider,
            file_updater_handle,
            user_agent: parameters.user_agent.clone(),
            shutdown_token: state_machine_shutdown_token.child_token(),
        })
        .await
        .map_err(Error::StateMachine)?;

        let api_route_task = api_route::spawn_publisher(
            vpn_api_client_provider.clone(),
            topology_service.nym_api_client(),
            tunnel_event_tx.clone(),
        );

        Ok(Self {
            paths,
            storage_keys,
            network_tx,
            user_agent: parameters.user_agent,
            vpn_command_rx,
            tunnel_event_tx,
            log_file_remover_handle,
            account_command_tx,
            account_state_rx,
            bandwidth_command_tx,
            target_state: TargetState::Unsecured,
            tunnel_state: watch::Sender::new(tunnel_state),
            tunnel_settings_update_timer: Box::pin(Fuse::terminated()),
            state_machine_handle: Some(state_machine_handle),
            api_route_task,
            account_controller_handle,
            statistics_controller_handle,
            bandwidth_controller_handle,
            topology_service,
            topology_service_join_handle,
            vpn_api_client_provider,
            config_manager,
            command_sender,
            event_receiver,
            shutdown_token,
            services_shutdown_token,
            state_machine_shutdown_token,
            gateway_cache_handle,
            gateway_cache_join_handle,
            discovery_refresher_event_rx,
            discovery_refresher_join_handle,
            pairing_event_handler,
            sentry_enabled: parameters.sentry_enabled,
            statistics_event_sender,
            stats_control_commands_sender,
            socks5_service,
            #[cfg(any(target_os = "macos", target_os = "windows"))]
            split_tunnel,
            #[cfg(any(target_os = "macos", target_os = "windows"))]
            split_tunnel_join_handle,
            gateway_provider,
            gateway_provider_handle,
            recents_manager,
            excluded_gateway_selectors_manager,
            #[cfg(target_os = "linux")]
            split_tunnel_pid_manager,
            #[cfg(target_os = "android")]
            secure_enclave,
            #[cfg(target_os = "macos")]
            authorization_service: AuthorizationService::default(),
            #[cfg(target_os = "macos")]
            full_disk_access_probe: parameters.full_disk_access_probe,
            default_dns_servers,
        })
    }

    pub async fn run(mut self) -> anyhow::Result<()> {
        // Skip the initial account state value
        let mut account_state_rx = WatchStream::new(self.account_state_rx.subscribe()).skip(1);

        #[cfg(target_os = "linux")]
        let network_manager_handle = tokio::spawn(super::network_manager::run(
            self.tunnel_state.subscribe(),
            self.services_shutdown_token.child_token(),
        ));

        if !self.auto_connect().await {
            // Refresh topology only if auto-connect is disabled
            self.fetch_initial_topology();
        }

        loop {
            tokio::select! {
                Some(command) = self.vpn_command_rx.recv() => {
                    self.handle_service_command_timed(command).await;
                }
                Some(event) = self.event_receiver.recv() => {
                    self.handle_tunnel_event(event);
                }
                Some(account_state) = account_state_rx.next() => {
                    self.handle_account_state_change(account_state);
                }
                Some(event) = self.discovery_refresher_event_rx.recv() => {
                    self.handle_network_change(event).await;
                }
                _ = &mut self.tunnel_settings_update_timer => {
                    self.update_tunnel_settings();
                }
                _ = self.shutdown_token.cancelled() => {
                    tracing::info!("Received shutdown signal");
                    break;
                }
            }
        }

        // Cancel state machine first and wait for it to complete
        self.state_machine_shutdown_token.cancel();

        if let Some(state_machine_handle) = self.state_machine_handle.take() {
            // Drain tunnel events channel and wait for the tunnel state machine to quit
            let fused_state_machine_handle = state_machine_handle.fuse();
            let mut fused_state_machine_handle = pin!(fused_state_machine_handle);

            loop {
                tokio::select! {
                    result = &mut fused_state_machine_handle => {
                        if let Err(e) = result {
                            tracing::error!("Failed to join on state machine handle: {}", e);
                        }
                        // The loop will continue until `event_receiver` is fully drained
                        self.event_receiver.close();
                    }
                    event = self.event_receiver.recv() => {
                        match event {
                            Some(event) => self.handle_tunnel_event(event),
                            None => break,
                        }
                    }
                }
            }
        }

        // Cancel all other services and wait for them to complete
        self.services_shutdown_token.cancel();

        // Shutdown SOCKS5 service
        self.socks5_service.shutdown().await;

        #[cfg(target_os = "linux")]
        if let Err(e) = network_manager_handle.await {
            tracing::error!("Failed to join on NetworkManager handle: {e}");
        }

        if let Err(e) = self.account_controller_handle.await {
            tracing::error!("Failed to join on account controller handle: {e}");
        }

        if let Err(e) = self.bandwidth_controller_handle.await {
            tracing::error!("Failed to join on bandwidth controller handle: {e}");
        }

        if let Err(e) = self.statistics_controller_handle.await {
            tracing::error!("Failed to join on statistics controller handle: {e}");
        }

        self.api_route_task.abort();

        if let Err(e) = self.gateway_cache_join_handle.await {
            tracing::error!("Failed to join on gateway cache handle: {e}");
        }

        if let Err(e) = self.discovery_refresher_join_handle.await {
            tracing::error!("Failed to join on discovery refresher handle: {e}");
        }

        if let Err(e) = self.pairing_event_handler.await {
            tracing::error!("Failed to join on pairing event handle: {e}");
        }

        if let Err(e) = self.topology_service_join_handle.await {
            tracing::error!("Failed to join on statistics controller handle: {e}");
        }

        #[cfg(any(target_os = "macos", target_os = "windows"))]
        {
            if let Err(e) = self.split_tunnel_join_handle.await {
                tracing::error!("Failed to join on split tunnel handle: {e}");
            }
        }

        if let Err(e) = self.gateway_provider_handle.await {
            tracing::error!("Failed to join on gateway provider handle: {e}");
        }

        tracing::info!("Exiting vpn service run loop");

        Ok(())
    }

    /// Returns true if auto-connect is enabled and account is set.
    async fn should_auto_connect(&self) -> bool {
        if self.config_manager.config().auto_connect {
            self.account_command_tx
                .get_account_id()
                .await
                .map(|account_id| account_id.is_some())
                .unwrap_or_else(|err| {
                    tracing::error!("Failed to get account id for auto-connect: {err}");
                    false
                })
        } else {
            false
        }
    }

    /// Returns true if auto-connect was issued
    async fn auto_connect(&mut self) -> bool {
        if self.should_auto_connect().await {
            tracing::info!("Auto-connect is enabled, connecting");
            self.set_target_state(TargetState::Secured).await;
            true
        } else {
            false
        }
    }

    /// Initiate mixnet topology fetch in background
    fn fetch_initial_topology(&self) {
        let cloned_topology_service = self.topology_service.clone();
        tokio::spawn(async move {
            let _ = cloned_topology_service.fetch().await;
        });
    }

    async fn set_target_state(&mut self, new_state: TargetState) -> bool {
        if self.target_state != new_state || self.tunnel_state.borrow().is_error_state() {
            tracing::debug!("Set target state {} => {}", self.target_state, new_state);
            self.target_state = new_state;

            match new_state {
                TargetState::Secured => {
                    self.statistics_event_sender.report_connection_request();
                    let _ = self.command_sender.send(TunnelCommand::Connect);
                }
                TargetState::Unsecured => {
                    self.statistics_event_sender.report_disconnection_request();
                    let _ = self.command_sender.send(TunnelCommand::Disconnect);
                }
            }

            true
        } else {
            false
        }
    }

    async fn reconnect_tunnel(&mut self) -> bool {
        match self.target_state {
            TargetState::Secured => {
                // Flush any settings update that is still pending behind the
                // throttle timer so the upcoming Connect uses the latest config.
                // Otherwise a reconnect can race ahead of the throttled
                // SetTunnelSettings and re-run with stale settings
                if !self.tunnel_settings_update_timer.is_terminated() {
                    self.tunnel_settings_update_timer.set(Fuse::terminated());
                    self.update_tunnel_settings();
                }
                self.statistics_event_sender.report_connection_request();
                let _ = self.command_sender.send(TunnelCommand::Connect);
                true
            }
            TargetState::Unsecured => false,
        }
    }

    fn update_tunnel_settings(&self) {
        let tunnel_settings = self.config_manager.generate_tunnel_settings();
        self.command_sender
            .send(TunnelCommand::SetTunnelSettings(tunnel_settings))
            .ok();
    }

    fn update_tunnel_settings_with_throttle(&mut self) {
        match self.target_state {
            TargetState::Secured => {
                let timer = tokio::time::sleep(Duration::from_secs(1)).fuse();
                self.tunnel_settings_update_timer.set(timer);
            }
            TargetState::Unsecured => self.update_tunnel_settings(),
        }
    }

    fn handle_tunnel_event(&mut self, event: TunnelEvent) {
        if let TunnelEvent::NewState(ref new_state) = event {
            self.tunnel_state.send_replace(new_state.clone());
            self.socks5_service.tunnel_state_changed(new_state.clone());
        }
        if self.tunnel_event_tx.send(event).is_err() {
            tracing::error!("Failed to send tunnel event");
        }
    }

    fn handle_account_state_change(&mut self, account_state: AccountControllerState) {
        if self
            .tunnel_event_tx
            .send(TunnelEvent::AccountState(account_state))
            .is_err()
        {
            tracing::error!("Failed to send tunnel event");
        }
    }

    async fn handle_network_change(&mut self, new_network: Box<Network>) {
        if !update_active_network(&self.network_tx, &new_network) {
            tracing::debug!("Network environment unchanged, skipping cache refresh");
            return;
        }

        tracing::info!("Network environment updated");
        if let Err(err) = self
            .vpn_api_client_provider
            .update_network(new_network.nym_network_details(), &self.user_agent)
            .await
        {
            // The cache keeps the old clients, so it never mixes old and new addresses.
            tracing::warn!("Failed to rebuild the VPN API client: {err}");
            return;
        }

        // The tracker watches the client that was just replaced
        self.api_route_task.abort();
        self.api_route_task = api_route::spawn_publisher(
            self.vpn_api_client_provider.clone(),
            self.topology_service.nym_api_client(),
            self.tunnel_event_tx.clone(),
        );

        // Point the gateway client at the refreshed API endpoints
        crate::cache_refresh::update_caches_for_network(
            &new_network,
            &self.gateway_cache_handle,
            min_gateway_performance(
                self.config_manager
                    .generate_tunnel_settings()
                    .gateway_performance_options,
            ),
            &self.user_agent,
            &self.vpn_api_client_provider,
        )
        .await;
    }

    // Wrap handle_service_command in timing code to log long-running commands
    async fn handle_service_command_timed(&mut self, command: VpnServiceCommand) {
        let start = Instant::now();
        let command_str = command.to_string();
        self.handle_service_command(command).await;
        let elapsed = start.elapsed();
        if elapsed.as_millis() > 100 {
            tracing::warn!(
                skip_sentry = true,
                "{command_str} took {} ms to execute",
                elapsed.as_millis()
            );
        }
    }

    async fn handle_service_command(&mut self, command: VpnServiceCommand) {
        match command {
            VpnServiceCommand::Info(tx, ()) => {
                let result = self.handle_info().await;
                let _ = tx.send(result);
            }
            VpnServiceCommand::GetConfig(tx, ()) => {
                let result = self.handle_get_config().await;
                let _ = tx.send(result);
            }
            VpnServiceCommand::SetEntryPoint(tx, entry_point) => {
                self.handle_set_entry_point(entry_point).await;
                let _ = tx.send(());
            }
            VpnServiceCommand::SetExitPoint(tx, exit_point) => {
                self.handle_set_exit_point(exit_point).await;
                let _ = tx.send(());
            }
            VpnServiceCommand::SetDisableIPv6(tx, disable_ipv6) => {
                self.handle_set_disable_ipv6(disable_ipv6).await;
                let _ = tx.send(());
            }
            VpnServiceCommand::SetEnableTwoHop(tx, enable_two_hop) => {
                self.handle_set_enable_two_hop(enable_two_hop).await;
                let _ = tx.send(());
            }
            VpnServiceCommand::SetEnableAdBlocking(tx, enable_ad_blocking) => {
                self.handle_set_enable_ad_blocking(enable_ad_blocking).await;
                let _ = tx.send(());
            }
            VpnServiceCommand::SetEnableConflictDetection(tx, enable_conflict_detection) => {
                self.handle_set_enable_conflict_detection(enable_conflict_detection)
                    .await;
                let _ = tx.send(());
            }
            VpnServiceCommand::SetFrontingMode(tx, fronting_mode) => {
                self.handle_set_fronting_mode(fronting_mode).await;
                let _ = tx.send(());
            }
            VpnServiceCommand::SetTransportPreference(tx, transport_preference) => {
                let _ = tx.send(
                    self.handle_set_transport_preference(transport_preference)
                        .await,
                );
            }
            VpnServiceCommand::SetAllowLan(tx, allow_lan) => {
                self.handle_set_allow_lan(allow_lan).await;
                let _ = tx.send(());
            }
            VpnServiceCommand::SetBridgeMode(tx, bridge_mode) => {
                self.handle_set_bridge_mode(bridge_mode).await;
                let _ = tx.send(());
            }
            VpnServiceCommand::SetResidentialExit(tx, residential_exit) => {
                self.handle_set_residential_exit(residential_exit).await;
                let _ = tx.send(());
            }
            VpnServiceCommand::SetAutoConnect(tx, auto_connect) => {
                self.handle_set_auto_connect(auto_connect).await;
                let _ = tx.send(());
            }
            VpnServiceCommand::SetEnableCustomDns(tx, enable_custom_dns) => {
                self.handle_set_enable_custom_dns(enable_custom_dns).await;
                let _ = tx.send(());
            }
            VpnServiceCommand::SetEnableQuad9(tx, enable_quad9) => {
                self.handle_set_enable_quad9(enable_quad9).await;
                let _ = tx.send(());
            }
            VpnServiceCommand::SetCustomDns(tx, dns_servers) => {
                let _ = tx.send(self.handle_set_custom_dns(dns_servers).await);
            }
            VpnServiceCommand::SetMixnetTrafficConfig(tx, mixnet_traffic_config) => {
                let res = self
                    .handle_set_mixnet_traffic_config(mixnet_traffic_config)
                    .await;
                let _ = tx.send(res);
            }
            VpnServiceCommand::SetEnableGeoLocation(tx, enable_geo_location) => {
                let res = self
                    .handle_set_enable_geo_location(enable_geo_location)
                    .await;
                let _ = tx.send(res);
            }
            VpnServiceCommand::SetEnableGatewayIndependence(tx, enable_gateway_independence) => {
                self.handle_set_enable_gateway_independence(enable_gateway_independence)
                    .await;
                let _ = tx.send(());
            }
            VpnServiceCommand::SetGatewayIndependenceNotifications(tx, enable_notifications) => {
                self.handle_set_enable_gateway_independence_notifications(enable_notifications)
                    .await;
                let _ = tx.send(());
            }
            VpnServiceCommand::SetNetwork(tx, network) => {
                let result = self.handle_set_network(network).await;
                let _ = tx.send(result);
            }
            VpnServiceCommand::GetSystemMessages(tx, ()) => {
                let result = self.handle_get_system_messages().await;
                let _ = tx.send(result);
            }
            VpnServiceCommand::GetAppCompatibility(tx, ()) => {
                let result = self.handle_get_app_compatibility().await;
                let _ = tx.send(result);
            }
            VpnServiceCommand::GetFeatureFlags(tx, ()) => {
                let result = self.handle_get_feature_flags().await;
                let _ = tx.send(result);
            }
            VpnServiceCommand::GetDefaultDns(tx, ()) => {
                let result = self.handle_get_default_dns();
                let _ = tx.send(result);
            }
            VpnServiceCommand::ListGateways(tx, options) => {
                self.handle_list_gateways(options, tx).await;
            }
            VpnServiceCommand::ListFilteredGateways(tx, filters) => {
                self.handle_list_filtered_gateways(filters, tx).await;
            }
            VpnServiceCommand::SetTargetState(tx, target_state) => {
                let accepted = self.set_target_state(target_state).await;
                let _ = tx.send(accepted);
            }
            VpnServiceCommand::Reconnect(tx, ()) => {
                let accepted = self.reconnect_tunnel().await;
                let _ = tx.send(accepted);
            }
            VpnServiceCommand::GetTunnelState(tx, ()) => {
                let result = self.handle_get_tunnel_state().await;
                let _ = tx.send(result);
            }
            #[cfg(any(target_os = "android", target_os = "ios"))]
            VpnServiceCommand::RegisterAccount(tx, request) => {
                let _ = tx.send(self.handle_register_account(request).await);
            }
            VpnServiceCommand::CreateAccount(tx, request) => {
                let _ = tx.send(
                    self.handle_create_account(request.params, request.client)
                        .await,
                );
            }
            VpnServiceCommand::StoreAccount(tx, request) => {
                let _ = tx.send(
                    self.handle_store_account(request.params, request.client)
                        .await,
                );
            }
            VpnServiceCommand::GetStoredMnemonic(tx, request) => {
                let _ = tx.send(self.handle_get_stored_mnemonic(request.client).await);
            }
            VpnServiceCommand::DecentralisedBalance(tx, ()) => {
                let _ = tx.send(self.handle_decentralised_balance().await);
            }
            VpnServiceCommand::DecentralisedObtainTicketbooks(tx, ()) => {
                let _ = tx.send(self.handle_decentralised_obtain_ticketbooks().await);
            }
            VpnServiceCommand::IsAccountStored(tx, ()) => {
                let _ = tx.send(self.handle_is_account_stored().await);
            }
            VpnServiceCommand::GetAccountMode(tx, ()) => {
                let _ = tx.send(self.handle_get_account_mode().await);
            }
            VpnServiceCommand::ForgetAccount(tx, request) => {
                let _ = tx.send(self.handle_forget_account(request.client).await);
            }
            VpnServiceCommand::DeleteAccount(tx, request) => {
                let _ = tx.send(self.handle_delete_account(request.client).await);
            }
            VpnServiceCommand::RotateKeys(tx, ()) => {
                let _ = tx.send(self.handle_rotate_keys().await);
            }
            VpnServiceCommand::GetAccountIdentity(tx, ()) => {
                let _ = tx.send(self.handle_get_account_identity().await);
            }
            VpnServiceCommand::GetCanonicalAccountIdentity(tx, ()) => {
                let _ = tx.send(self.handle_get_canonical_account_identity().await);
            }
            VpnServiceCommand::GetAccountLinks(tx, locale) => {
                let _ = tx.send(self.handle_get_account_links(locale).await);
            }
            VpnServiceCommand::GetAccountState(tx, ()) => {
                let _ = tx.send(self.handle_get_account_state().await);
            }
            VpnServiceCommand::RefreshAccountState(tx, force) => {
                self.handle_refresh_account_state(force).await;
                let _ = tx.send(());
            }
            VpnServiceCommand::GetAccountUsage(tx, ()) => {
                let _ = tx.send(self.handle_get_usage().await);
            }
            VpnServiceCommand::ResetDeviceIdentity(tx, request) => {
                let _ = tx.send(
                    self.handle_reset_device_identity(request.params, request.client)
                        .await,
                );
            }
            VpnServiceCommand::RegisterDevice(tx, ()) => {
                let _ = tx.send(self.account_command_tx.register_device().await);
            }
            VpnServiceCommand::GetDeviceIdentity(tx, ()) => {
                let _ = tx.send(self.handle_get_device_identity().await);
            }
            VpnServiceCommand::GetDevices(tx, request) => {
                let _ = tx.send(self.handle_get_devices(request.client).await);
            }
            VpnServiceCommand::GetActiveDevices(tx, request) => {
                let _ = tx.send(self.handle_get_active_devices(request.client).await);
            }
            VpnServiceCommand::GetAvailableTickets(tx, ()) => {
                let _ = tx.send(self.handle_get_available_tickets().await);
            }
            VpnServiceCommand::RestockTicketbooks(tx, ()) => {
                let _ = tx.send(self.handle_restock_ticketbooks().await);
            }
            VpnServiceCommand::GetAccountSummary(tx, ()) => {
                let _ = tx.send(self.handle_get_account_summary().await);
            }
            VpnServiceCommand::HandleSubscriptionPayment(tx, ()) => {
                let _ = tx.send(self.handle_subscription_payment().await);
            }
            VpnServiceCommand::IsTrialEligible(tx, ()) => {
                self.handle_is_trial_eligible(tx);
            }
            VpnServiceCommand::RedeemFreepass(tx, code) => {
                self.handle_redeem_freepass(tx, code);
            }
            VpnServiceCommand::GetDeeplink(tx, params) => {
                let _ = tx.send(self.handle_get_deeplink(params).await);
            }
            VpnServiceCommand::GetAutologinDeeplink(tx, request) => {
                let _ = tx.send(
                    self.handle_get_autologin_deeplink(request.params, request.client)
                        .await,
                );
            }
            VpnServiceCommand::DeeplinkStoreAccount(tx, request) => {
                let _ = tx.send(
                    self.handle_deeplink_store_account(request.params, request.client)
                        .await,
                );
            }
            VpnServiceCommand::StartPairing(tx, request) => {
                let _ = tx.send(self.handle_start_pairing(request.client).await);
            }
            VpnServiceCommand::ScannedKey(tx, pub_key) => {
                let _ = tx.send(self.handle_scanned_key(pub_key).await);
            }
            VpnServiceCommand::VerifiedPairingPin(tx, request) => {
                let _ = tx.send(
                    self.handle_verified_pairing_pin(request.params, request.client)
                        .await,
                );
            }
            VpnServiceCommand::CancelPairingProcess(tx, ()) => {
                let _ = tx.send(self.handle_cancel_pairing_process().await);
            }
            VpnServiceCommand::GetLogPath(tx, ()) => {
                let _ = tx.send(self.paths.log_path.clone());
            }
            VpnServiceCommand::DeleteLogFile(tx, ()) => {
                self.handle_delete_log_file().await;
                let _ = tx.send(());
            }
            VpnServiceCommand::IsSentryEnabled(tx, ()) => {
                let enabled = self.handle_is_sentry_enabled().await;
                let _ = tx.send(enabled);
            }
            VpnServiceCommand::ToggleSentry(tx, enable) => {
                let result = self.handle_toggle_sentry(enable).await;
                let _ = tx.send(result);
            }
            #[cfg(target_os = "linux")]
            VpnServiceCommand::SetPolkitMode(tx, mode) => {
                let result = self.handle_set_polkit_mode(mode).await;
                let _ = tx.send(result);
            }
            VpnServiceCommand::EnableNetStats(tx, enabled) => {
                self.handle_enable_network_stats(enabled).await;
                let _ = tx.send(());
            }
            VpnServiceCommand::AllowDisconnectedNetStats(tx, allow_disconnected) => {
                self.handle_allow_disconnected_network_stats(allow_disconnected)
                    .await;
                let _ = tx.send(());
            }
            VpnServiceCommand::ResetNetStatsSeed(tx, seed) => {
                let result = self.handle_reset_network_stats_seed(seed).await;
                let _ = tx.send(result);
            }
            VpnServiceCommand::GetNetStatsSeed(tx, ()) => {
                let identity = self.handle_get_network_stats_seed().await;
                let _ = tx.send(identity);
            }
            VpnServiceCommand::EnableSocks5(tx, enable_socks5_request) => {
                let result = self.handle_enable_socks5(enable_socks5_request).await;
                let _ = tx.send(result);
            }
            VpnServiceCommand::DisableSocks5(tx, ()) => {
                let result = self.handle_disable_socks5().await;
                let _ = tx.send(result);
            }
            VpnServiceCommand::GetSocks5Status(tx, ()) => {
                let result = self.handle_get_socks5_status().await;
                let _ = tx.send(result);
            }
            VpnServiceCommand::RunDiagnostic(tx, params) => {
                self.handle_run_diagnostic(params, tx);
            }
            VpnServiceCommand::RegisterDiagnostic(tx, params) => {
                let _ = tx.send(Box::pin(self.handle_register_diagnostic(params)).await);
            }
            VpnServiceCommand::GetTentativeGateways(tx, _) => {
                let _ = tx.send(self.handle_get_tentative_gateways().await);
            }
            #[cfg(target_os = "android")]
            VpnServiceCommand::UnlockKeychain(tx, reason) => {
                self.handle_unlock_keychain(reason, tx);
            }
            #[cfg(target_os = "android")]
            VpnServiceCommand::LockKeychain(tx, ()) => {
                let _ = tx.send(self.handle_lock_keychain().await);
            }
            #[cfg(target_os = "macos")]
            VpnServiceCommand::Authorize(tx, (token, client)) => {
                let _ = tx.send(self.authorization_service.authorize(&token, client));
            }
            #[cfg(target_os = "macos")]
            VpnServiceCommand::Deauthorize(tx, client) => {
                self.authorization_service.deauthorize(&client);
                let _ = tx.send(());
            }
            #[cfg(any(target_os = "linux", target_os = "macos", target_os = "windows"))]
            VpnServiceCommand::IsSplitTunnelSupported(tx, ()) => {
                let is_available = self.handle_is_split_tunnel_supported().await;
                let _ = tx.send(is_available);
            }
            #[cfg(any(target_os = "macos", target_os = "windows"))]
            VpnServiceCommand::SetEnableSplitTunnel(tx, enabled) => {
                self.handle_set_enable_split_tunnel(enabled).await;
                let _ = tx.send(());
            }
            #[cfg(any(target_os = "macos", target_os = "windows"))]
            VpnServiceCommand::AddSplitTunnelApp(tx, app) => {
                self.handle_add_split_tunnel_app(app).await;
                let _ = tx.send(());
            }
            #[cfg(any(target_os = "macos", target_os = "windows"))]
            VpnServiceCommand::RemoveSplitTunnelApp(tx, app) => {
                self.handle_remove_split_tunnel_app(app).await;
                let _ = tx.send(());
            }
            #[cfg(any(target_os = "macos", target_os = "windows"))]
            VpnServiceCommand::ClearSplitTunnelApps(tx, ()) => {
                self.handle_clear_split_tunnel_apps().await;
                let _ = tx.send(());
            }
            #[cfg(any(target_os = "linux", target_os = "macos"))]
            VpnServiceCommand::GetSplitTunnelExcludedProcesses(tx, ()) => {
                let excluded_processes = self.handle_get_split_tunnel_excluded_processes().await;
                let _ = tx.send(excluded_processes);
            }
            #[cfg(target_os = "linux")]
            VpnServiceCommand::AddSplitTunnelProcess(tx, pid) => {
                self.handle_add_split_tunnel_process(pid);
                let _ = tx.send(());
            }
            #[cfg(target_os = "linux")]
            VpnServiceCommand::RemoveSplitTunnelProcess(tx, pid) => {
                self.handle_remove_split_tunnel_process(pid);
                let _ = tx.send(());
            }
            #[cfg(target_os = "linux")]
            VpnServiceCommand::ClearSplitTunnelProcesses(tx, ()) => {
                self.handle_clear_split_tunnel_processes();
                let _ = tx.send(());
            }
            #[cfg(target_os = "macos")]
            VpnServiceCommand::NeedFullDiskPermissions(tx, ()) => {
                let has_fda = nym_split_tunnel::has_full_disk_access();

                let granted = has_fda || self.full_disk_access_probe.probe();
                let _ = tx.send(!granted);

                // Restart, since ES clients may not get full access in a process started without it
                if !has_fda && granted {
                    tracing::info!("Full-disk access was granted, restarting the daemon");
                    self.shutdown_token.cancel();
                    // todo: lock firewall, reconnect on restart if tunnel was connected
                }
            }
            VpnServiceCommand::SetGeoExclusionEnabled(tx, enabled) => {
                self.handle_set_geo_exclusion_enabled(enabled).await;
                let _ = tx.send(());
            }
            VpnServiceCommand::SetGeoExclusionListenPort(tx, listen_port) => {
                let _ = tx.send(self.handle_set_geo_exclusion_listen_port(listen_port).await);
            }
            VpnServiceCommand::SetGeoExclusionExcludedCountries(tx, excluded_countries) => {
                let result = self
                    .handle_set_geo_exclusion_excluded_countries(excluded_countries)
                    .await;
                let _ = tx.send(result);
            }
            VpnServiceCommand::GetRecentGateways(tx, gateway_type) => {
                self.handle_get_recent_gateways(tx, gateway_type);
            }
            VpnServiceCommand::SetProfile(tx, profile) => {
                self.handle_set_profile(profile).await;
                let _ = tx.send(());
            }
            VpnServiceCommand::AddExcludedGatewaySelector(tx, selector) => {
                let _ = tx.send(self.handle_add_excluded_gateway_selector(selector).await);
            }
            VpnServiceCommand::RemoveExcludedGatewaySelector(tx, selector) => {
                let _ = tx.send(self.handle_remove_excluded_gateway_selector(selector).await);
            }
            VpnServiceCommand::GetExcludedGatewaySelectors(tx, ()) => {
                self.handle_get_excluded_gateway_selectors(tx);
            }
        }
    }

    async fn handle_info(&self) -> VpnServiceInfo {
        let bin_info = nym_bin_common::bin_info_local_vergen!();
        let network_env = self.network_tx.borrow();

        VpnServiceInfo {
            version: bin_info.build_version.to_string(),
            build_timestamp: OffsetDateTime::parse(bin_info.build_timestamp, &Rfc3339).ok(),
            triple: bin_info.cargo_triple.to_string(),
            platform: self.user_agent.platform.clone(),
            git_commit: bin_info.commit_sha.to_string(),
            nym_network: NymNetworkDetails::from(network_env.nym_network.clone()),
            nym_vpn_network: NymVpnNetwork::from(network_env.nym_vpn_network.clone()),
        }
    }

    async fn handle_get_config(&self) -> VpnServiceConfig {
        self.config_manager.config().clone()
    }

    async fn handle_set_entry_point(&mut self, entry_point: EntryPoint) {
        self.config_manager.set_entry_point(entry_point).await;
        self.update_tunnel_settings_with_throttle();
    }

    async fn handle_set_exit_point(&mut self, exit_point: ExitPoint) {
        self.config_manager.set_exit_point(exit_point).await;
        self.update_tunnel_settings_with_throttle();
    }

    async fn handle_set_disable_ipv6(&mut self, disable_ipv6: bool) {
        self.config_manager.set_disable_ipv6(disable_ipv6).await;
        self.update_tunnel_settings_with_throttle();
    }

    async fn handle_set_enable_two_hop(&mut self, enable_two_hop: bool) {
        self.config_manager.set_enable_two_hop(enable_two_hop).await;
        self.update_tunnel_settings_with_throttle();
    }

    async fn handle_set_allow_lan(&mut self, allow_lan: bool) {
        self.config_manager.set_allow_lan(allow_lan).await;
        self.update_tunnel_settings_with_throttle();
    }

    async fn handle_set_bridge_mode(&mut self, bridge_mode: nym_vpn_lib_types::BridgeMode) {
        self.config_manager.set_bridge_mode(bridge_mode).await;
        self.update_tunnel_settings_with_throttle();
    }

    async fn handle_set_enable_ad_blocking(&mut self, enable_ad_blocking: bool) {
        self.config_manager
            .set_enable_ad_blocking(enable_ad_blocking)
            .await;
        self.update_tunnel_settings_with_throttle();
    }

    async fn handle_set_enable_conflict_detection(&mut self, enable_conflict_detection: bool) {
        self.config_manager
            .set_enable_conflict_detection(enable_conflict_detection)
            .await;
        self.update_tunnel_settings_with_throttle();
    }

    async fn handle_set_fronting_mode(&mut self, fronting_mode: nym_vpn_lib_types::FrontingMode) {
        self.config_manager.set_fronting_mode(fronting_mode).await;
        self.update_tunnel_settings_with_throttle();
    }

    async fn handle_set_transport_preference(
        &mut self,
        transport_preference: Option<nym_vpn_lib_types::BridgeTransport>,
    ) -> Result<(), SetTransportPreferenceError> {
        let fallback_enabled = self
            .network_tx
            .borrow()
            .bridge_transports_enabled()
            .unwrap_or(false);
        validate_transport_preference(transport_preference, fallback_enabled)?;

        self.config_manager
            .set_transport_preference(transport_preference)
            .await;
        self.update_tunnel_settings_with_throttle();
        Ok(())
    }

    async fn handle_set_auto_connect(&mut self, auto_connect: bool) {
        self.config_manager.set_auto_connect(auto_connect).await;
    }

    async fn handle_set_residential_exit(&mut self, residential_exit: bool) {
        self.config_manager
            .set_residential_exit(residential_exit)
            .await;
        self.update_tunnel_settings_with_throttle();
    }

    async fn handle_set_enable_custom_dns(&mut self, enable_custom_dns: bool) {
        if self
            .config_manager
            .set_enable_custom_dns(enable_custom_dns)
            .await
        {
            let config = self.config_manager.config();
            // Ignore reconnect if custom DNS is enabled but custom DNS addresses aren't set
            if !enable_custom_dns || !config.custom_dns.dns_servers.is_empty() {
                self.update_tunnel_settings_with_throttle();
            }
        }
    }

    async fn handle_set_enable_quad9(&mut self, enable_quad9: bool) {
        if self.config_manager.set_enable_quad9(enable_quad9).await {
            self.update_tunnel_settings_with_throttle();
        }
    }

    async fn handle_set_custom_dns(
        &mut self,
        mut dns_servers: Vec<DnsServer>,
    ) -> Result<(), SetCustomDnsError> {
        const MAX_CUSTOM_DNS_SERVERS: usize = 5;

        if dns_servers.len() > MAX_CUSTOM_DNS_SERVERS {
            return Err(SetCustomDnsError::TooManyServers {
                count: dns_servers.len(),
                max: MAX_CUSTOM_DNS_SERVERS,
            });
        }

        // Ensure that server name is not set to empty string
        for dns_server in dns_servers.iter_mut() {
            if dns_server.is_empty_server_name() {
                return Err(SetCustomDnsError::EmptyServerName {
                    addr: dns_server.address(),
                });
            }
            dns_server.normalize();
        }

        if self.config_manager.set_custom_dns(dns_servers).await {
            let config = self.config_manager.config();
            // Only issue reconnect if custom DNS is enabled
            if config.custom_dns.enabled {
                self.update_tunnel_settings_with_throttle();
            }
        }

        Ok(())
    }

    async fn handle_set_mixnet_traffic_config(
        &mut self,
        mixnet_traffic_config: MixnetTrafficConfig,
    ) -> Result<(), String> {
        self.config_manager
            .set_mixnet_traffic_config(mixnet_traffic_config)
            .await
            .map_err(|err| err.to_string())?;
        self.update_tunnel_settings_with_throttle();
        Ok(())
    }

    async fn handle_set_enable_geo_location(
        &mut self,
        enable_geo_location: bool,
    ) -> Result<(), String> {
        self.config_manager
            .set_enable_geo_location(enable_geo_location)
            .await
            .map_err(|err| err.to_string())?;
        self.update_tunnel_settings_with_throttle();
        Ok(())
    }

    async fn handle_set_enable_gateway_independence(&mut self, enable_gateway_independence: bool) {
        self.config_manager
            .set_enable_gateway_independence(enable_gateway_independence)
            .await;
        self.update_tunnel_settings_with_throttle();
    }

    async fn handle_set_enable_gateway_independence_notifications(
        &mut self,
        enable_notifications: bool,
    ) {
        self.config_manager
            .set_enable_gateway_independence_notifications(enable_notifications)
            .await;
        self.update_tunnel_settings_with_throttle();
    }

    async fn handle_set_network(&self, network: String) -> Result<(), SetNetworkError> {
        let mut global_config = GlobalConfig::read_from_config_dir(&self.paths.config_dir)
            .await
            .map_err(|source| SetNetworkError::ReadConfig {
                source: source.into(),
            })?;

        let network_selected = network
            .parse::<NetworkEnvironments>()
            .map_err(|_err| SetNetworkError::NetworkNotFound(network.to_owned()))?;
        global_config.network_name = network_selected.to_string();

        global_config
            .write_to_config_dir(&self.paths.config_dir)
            .await
            .map_err(|source| SetNetworkError::WriteConfig {
                source: source.into(),
            })?;

        tracing::info!(
            "Network updated to: {} (SERVICE RESTART REQUIRED!)",
            network_selected
        );
        Ok(())
    }

    async fn handle_get_system_messages(&self) -> Vec<SystemMessage> {
        self.network_tx
            .borrow()
            .nym_vpn_network
            .system_messages
            .messages
            .iter()
            .cloned()
            .map(SystemMessage::from)
            .collect()
    }

    async fn handle_get_app_compatibility(&self) -> Option<AppCompatibility> {
        self.network_tx
            .borrow()
            .system_configuration
            .as_ref()
            .map(AppCompatibility::from)
    }

    async fn handle_get_feature_flags(&self) -> Option<FeatureFlags> {
        self.network_tx
            .borrow()
            .feature_flags
            .clone()
            .map(FeatureFlags::from)
    }

    fn handle_get_default_dns(&self) -> Vec<DnsServer> {
        self.default_dns_servers
            .get_dns_servers()
            .iter()
            .flat_map(dns_servers_from_hickory_config)
            .collect()
    }

    async fn handle_list_gateways(
        &self,
        options: ListGatewaysOptions,
        completion_tx: oneshot::Sender<Result<Vec<Gateway>, ListGatewaysError>>,
    ) {
        let gateway_client = self.gateway_cache_handle.clone();
        let gw_type = options.gw_type;
        let mut filters = GatewayFilters::default();
        let blacklisted = self.gateway_provider.blacklisted_gateways();
        if !blacklisted.is_empty().unwrap_or(true) {
            filters.add(GatewayFilter::NotBlacklisted(blacklisted));
        }
        let filters = nym_gateway_directory::LookupGatewayFilters {
            gw_type: nym_gateway_directory::GatewayType::from(gw_type),
            filters,
        };

        tokio::spawn(async move {
            // todo: pass options.user_agent with request
            let result = gateway_client
                .lookup_filtered_gateways(filters)
                .await
                .map_err(|source| ListGatewaysError::GetGateways { gw_type, source })
                .map(|gateways| gateways.into_iter().map(Gateway::from).collect::<Vec<_>>());

            completion_tx.send(result).ok();
        });
    }

    async fn handle_list_filtered_gateways(
        &self,
        filters: LookupGatewayFilters,
        completion_tx: oneshot::Sender<Result<Vec<Gateway>, ListGatewaysError>>,
    ) {
        let gateway_client = self.gateway_cache_handle.clone();
        let gw_type = filters.gw_type;
        let mut filters: nym_gateway_directory::LookupGatewayFilters = filters.into();
        let blacklisted = self.gateway_provider.blacklisted_gateways();
        if !blacklisted.is_empty().unwrap_or(true) {
            filters
                .filters
                .add(GatewayFilter::NotBlacklisted(blacklisted));
        }

        tokio::spawn(async move {
            let result = gateway_client
                .lookup_filtered_gateways(filters)
                .await
                .map_err(|source| ListGatewaysError::GetFilteredGateways { gw_type, source })
                .map(|gateways| gateways.into_iter().map(Gateway::from).collect::<Vec<_>>());

            completion_tx.send(result).ok();
        });
    }

    async fn socks5_lookup(
        &self,
        exit_gateways: &GatewayList,
        exit_point: gateway_directory::ExitPoint,
    ) -> Result<NodeIdentity, Socks5Error> {
        // VPN not connected or gateway doesn't support SOCKS5 - do selection
        tracing::debug!("Selecting SOCKS5 exit node for exit point: {exit_point:?}",);

        let mut exit_filters = if self.config_manager.config().residential_exit {
            GatewayFilters::from(&[GatewayFilter::Residential, GatewayFilter::Exit])
        } else {
            GatewayFilters::default()
        };
        exit_filters =
            exit_filters.with(&self.excluded_gateway_selectors_manager.get_filters().await);

        let selected_gateway = exit_gateways
            .find_best_socks5_gateway(&exit_point, &exit_filters)
            .map_err(|e| {
                Socks5Error::InvalidConfig(format!("Failed to select SOCKS5 exit gateway: {e}"))
            })?;

        tracing::info!(
            "Selected SOCKS5 exit gateway: {}, location: {}",
            selected_gateway.identity(),
            selected_gateway
                .two_letter_iso_country_code()
                .map_or_else(|| "unknown".to_string(), |code| code.to_string()),
        );

        Ok(selected_gateway.identity())
    }

    async fn handle_socks5_location(&mut self) -> Result<Option<NodeIdentity>, Socks5Error> {
        // For location-based exit points, check if VPN is connected first
        // If connected, use VPN's actual gateway to avoid firewall routing issues
        // (but only if it supports SOCKS5 - otherwise fall back to location-based selection)
        let tunnel_state = self.tunnel_state.borrow().clone();

        let ret = if let TunnelState::Connected { connection_data } = tunnel_state {
            // VPN is connected - try to use its actual exit gateway
            let vpn_gateway_id = &connection_data.exit_gateway.id;
            tracing::info!(
                "VPN is connected to exit gateway {}, checking if it supports SOCKS5",
                vpn_gateway_id
            );

            // Validate that VPN's gateway supports SOCKS5 and has nr_address
            match NodeIdentity::from_base58_string(vpn_gateway_id) {
                Ok(vpn_gateway_identity) => {
                    // Look up the gateway directly (VPN uses Wg type, but gateway might also support MixnetExit)
                    let gateway_full = self
                        .gateway_cache_handle
                        .lookup_nymnode_by_identity(vpn_gateway_identity)
                        .await
                        .ok();

                    if let Some(gateway_full) = gateway_full {
                        // Check if gateway supports SOCKS5
                        // Prefer VPN API's socks5 data when available (more accurate),
                        // otherwise fall back to checking nr_address and can_connect
                        let supports_socks5 = gateway_full
                            .last_probe
                            .as_ref()
                            .and_then(|probe| probe.outcome.socks5.as_ref())
                            .map(|socks5| {
                                // Use VPN API's SOCKS5 data - check if it has a valid score
                                // (score being Some indicates it was probed and works)
                                socks5.score.is_some()
                            })
                            .unwrap_or_else(|| {
                                // Fallback: check nr_address and can_connect (for gateways without VPN API data yet)
                                gateway_full.nr_address.is_some()
                                    && gateway_full
                                        .last_probe
                                        .as_ref()
                                        .and_then(|probe| probe.outcome.as_exit.as_ref())
                                        .map(|exit_point| exit_point.can_connect)
                                        .unwrap_or(false)
                            });

                        if supports_socks5 {
                            // Gateway supports SOCKS5 - use it directly even if not in filtered MixnetExit list
                            // (VPN uses Wg gateways, but they may also support MixnetExit/SOCKS5)
                            tracing::info!(
                                "Using VPN's exit gateway {} for SOCKS5 (same gateway, firewall rules should allow connection)",
                                vpn_gateway_id
                            );
                            // Use VPN's gateway identity - skip selection
                            Some(vpn_gateway_identity)
                        } else {
                            tracing::debug!(
                                "VPN's exit gateway {} does not support SOCKS5 (no nr_address or cannot connect as exit), selecting different gateway",
                                vpn_gateway_id
                            );
                            None
                        }
                    } else {
                        tracing::debug!(
                            "VPN's exit gateway {} not found in cache, selecting different gateway",
                            vpn_gateway_id
                        );
                        None
                    }
                }
                Err(e) => {
                    tracing::warn!(
                        "Failed to parse VPN's exit gateway identity {}: {}. Selecting new gateway.",
                        vpn_gateway_id,
                        e
                    );
                    None
                }
            }
        } else {
            None
        };
        Ok(ret)
    }

    async fn handle_enable_socks5(
        &mut self,
        enable_socks5_request: EnableSocks5Request,
    ) -> Result<(), Socks5Error> {
        tracing::info!("Enabling SOCKS5 client: {:?}", enable_socks5_request);

        // A network refresh leaves fresh clients in the cache; install the shared ones, as a connect does.
        let network = self.network_tx.borrow().clone();
        let gateway_config = crate::cache_refresh::gateway_config_for_network(
            &network,
            min_gateway_performance(
                self.config_manager
                    .generate_tunnel_settings()
                    .gateway_performance_options,
            ),
        )
        .map_err(|e| Socks5Error::InvalidConfig(format!("Failed to build gateway config: {e}")))?;
        let gateway_client = GatewayClient::with_vpn_api_client(
            gateway_config,
            self.vpn_api_client_provider.clone(),
            self.topology_service.nym_api_client(),
        );
        self.gateway_cache_handle
            .replace_gateway_client(gateway_client)
            .ok();

        // Get gateways from VPN API with SOCKS5 probe data
        // This includes all VPN gateways (Wg type) with SOCKS5 scores, not just MixnetExit
        let exit_gateways: nym_gateway_directory::GatewayList = self
            .gateway_cache_handle
            .lookup_nymnodes_for_socks5()
            .await
            .map_err(|e| {
                Socks5Error::InvalidConfig(format!(
                    "Failed to lookup gateways with SOCKS5 data: {}",
                    e
                ))
            })?;

        // Filter for gateways that support SOCKS5 (exit-capable with probe data)
        let exit_gateways = gateway_directory::GatewayList::new(
            None, // Mixed types (Wg gateways from VPN API)
            exit_gateways
                .into_iter()
                .filter(|gateway| {
                    // Must be exit-capable and have SOCKS5 probe data
                    gateway
                        .last_probe
                        .as_ref()
                        .and_then(|probe| probe.outcome.as_exit.as_ref())
                        .map(|exit_point| exit_point.can_connect)
                        .unwrap_or(false)
                })
                .collect(),
        );

        // Get exit node's identity depending on the exit point
        let exit_point = &enable_socks5_request.exit_point;
        let gateway_identity: NodeIdentity = match exit_point {
            ExitPoint::Address { address } => NodeIdentity::from(*address.gateway().inner()),
            ExitPoint::Gateway { identity } => NodeIdentity::from(*identity.inner()),
            ExitPoint::Random | ExitPoint::Auto { .. } => {
                // Random exit point: Always do random selection, ignoring VPN's exit gateway.
                // This preserves anonymity through rotation - using VPN's exit gateway would
                // always route through the same gateway, reducing anonymity benefits.
                // Note: Entry gateway still uses VPN's entry gateway (for firewall compatibility),
                // but exit gateway (Network Requester) rotates for anonymity.
                tracing::debug!("Selecting random SOCKS5 exit gateway (for rotation/anonymity)");

                let exit_point = nym_gateway_directory::ExitPoint::Random;

                let mut exit_filters = if self.config_manager.config().residential_exit {
                    GatewayFilters::from(&[GatewayFilter::Residential, GatewayFilter::Exit])
                } else {
                    GatewayFilters::default()
                };
                exit_filters =
                    exit_filters.with(&self.excluded_gateway_selectors_manager.get_filters().await);

                let selected_gateway = exit_gateways
                    .find_best_socks5_gateway(&exit_point, &exit_filters)
                    .map_err(|e| {
                        Socks5Error::InvalidConfig(format!(
                            "Failed to select random SOCKS5 exit gateway: {e}"
                        ))
                    })?;

                tracing::info!(
                    "Selected random SOCKS5 exit gateway: {}, location: {}",
                    selected_gateway.identity(),
                    selected_gateway
                        .two_letter_iso_country_code()
                        .map_or_else(|| "unknown".to_string(), |code| code.to_string()),
                );

                selected_gateway.identity()
            }
            ExitPoint::Country {
                two_letter_iso_country_code,
            } => {
                if let Some(gateway_identity) = self.handle_socks5_location().await? {
                    gateway_identity
                } else {
                    self.socks5_lookup(
                        &exit_gateways,
                        nym_gateway_directory::ExitPoint::Country {
                            two_letter_iso_country_code: two_letter_iso_country_code.clone(),
                        },
                    )
                    .await?
                }
            }
            ExitPoint::Region { region } => {
                if let Some(gateway_identity) = self.handle_socks5_location().await? {
                    gateway_identity
                } else {
                    self.socks5_lookup(
                        &exit_gateways,
                        nym_gateway_directory::ExitPoint::Region {
                            region: region.clone(),
                        },
                    )
                    .await?
                }
            }
        };

        // Verify the selected gateway supports SOCKS5 (has Network Requester address)
        // Note: We don't use this NR address directly - we use random selection for privacy
        let gateway = self
            .gateway_cache_handle
            .lookup_nymnode_by_identity(gateway_identity)
            .await
            .map_err(|e| {
                Socks5Error::InvalidConfig(format!(
                    "Failed to lookup gateway {}: {}",
                    gateway_identity, e
                ))
            })?;

        // Verify gateway has Network Requester support (required for SOCKS5)
        if gateway.nr_address.is_none() {
            return Err(Socks5Error::GatewayNotSupported);
        }

        let request_timeout = socks5_request_timeout();
        let idle_timeout = socks5_idle_timeout();

        // Enable Network Requester rotation for privacy - rotates every 15 minutes
        // Rotation only occurs when WireGuard VPN is connected and there are no active SOCKS5 connections
        // For privacy, start with random Network Requester (None) instead of using exit gateway's NR
        // This avoids correlation between VPN traffic and SOCKS5 traffic
        let network_requester_rotation_interval = Some(Duration::from_secs(15 * 60)); // 15 minutes
        let gateway_cache_handle = Some(self.gateway_cache_handle.clone());

        // Get current VPN exit gateway identity to exclude during random selection for privacy
        let vpn_exit_gateway_identity = {
            if let TunnelState::Connected {
                ref connection_data,
            } = *self.tunnel_state.borrow()
            {
                Some(connection_data.exit_gateway.id.clone())
            } else {
                None
            }
        };

        // Get network details from current network environment to ensure SOCKS5 uses correct network
        // Clone immediately to avoid holding watch::Ref across await (not Send)
        let network_details = Some(self.network_tx.borrow().nym_network_details().clone());

        tracing::info!(
            "Starting SOCKS5 with random Network Requester selection (excluding VPN exit gateway for privacy)"
        );

        self.socks5_service
            .enable(Socks5EnableConfig {
                data_dir: self.paths.network_data_dir.clone(),
                socks5_listen_address: enable_socks5_request.socks5_settings.listen_address,
                http_rpc_proxy_listen_address: enable_socks5_request
                    .http_rpc_settings
                    .listen_address,
                network_requester_address: None, // Start with random selection for privacy
                network_requester_rotation_interval,
                gateway_cache_handle,
                request_timeout,
                idle_timeout,
                network_details,
                topology_service: Some(self.topology_service.clone()),
                vpn_exit_gateway_identity, // Exclude VPN exit gateway during random selection
                bandwidth_command_tx: self.bandwidth_command_tx.clone(),
                excluded_gateway_selectors_manager: self.excluded_gateway_selectors_manager.clone(),
                storage_keys: self.storage_keys.clone(),
            })
            .await?;

        tracing::info!("Lazy SOCKS5 proxy service enabled successfully");
        tracing::info!(
            "Mixnet will initialize on first SOCKS5 connection and shut down after {}s of inactivity",
            idle_timeout.as_secs()
        );
        Ok(())
    }

    async fn handle_disable_socks5(&mut self) -> Result<(), Socks5Error> {
        tracing::info!("Disabling lazy SOCKS5 proxy service");
        self.socks5_service.disable().await?;
        tracing::info!("Lazy SOCKS5 proxy service disabled successfully");
        Ok(())
    }

    async fn handle_get_socks5_status(&self) -> Result<Socks5Status, Socks5Error> {
        self.socks5_service.get_status().await
    }

    async fn handle_get_tunnel_state(&self) -> TunnelState {
        self.tunnel_state.borrow().clone()
    }

    #[cfg(any(target_os = "android", target_os = "ios"))]
    async fn handle_register_account(
        &self,
        request: RegisterAccountRequest,
    ) -> Result<RegisterAccountResponse, AccountControllerError> {
        let stored_account = self
            .account_command_tx
            .get_stored_account()
            .await?
            .ok_or(AccountControllerError::NoAccountStored)?;

        self.account_command_tx
            .register_account(
                stored_account,
                nym_vpn_api_client::types::Platform::from(request),
            )
            .await
    }

    /// On macOS, fails unless `client` is the client that authorized the service. Requests without
    /// a known client are rejected.
    fn ensure_authorized(&self, _client: Option<Client>) -> Result<(), AccountControllerError> {
        #[cfg(target_os = "macos")]
        {
            if _client.is_some_and(|client| self.authorization_service.is_authorized(&client)) {
                Ok(())
            } else {
                Err(AccountControllerError::UserPresenceRequired)
            }
        }

        #[cfg(not(target_os = "macos"))]
        {
            Ok(())
        }
    }

    async fn handle_create_account(
        &self,
        freepass: Option<String>,
        client: Option<Client>,
    ) -> Result<(), AccountControllerError> {
        self.ensure_authorized(client)?;
        self.account_command_tx
            .create_account_command(freepass)
            .await
    }

    async fn handle_store_account(
        &mut self,
        store_request: StoreAccountRequest,
        client: Option<Client>,
    ) -> Result<(), AccountControllerError> {
        self.ensure_authorized(client)?;
        let account = StorableAccount::try_from(store_request)
            .map_err(|err| AccountControllerError::InvalidSecret(err.to_string()))?;

        self.set_account(account).await?;
        Ok(())
    }

    /// Set account, auto-connect the tunnel if enabled.
    async fn set_account(
        &mut self,
        account: StorableAccount,
    ) -> Result<(), AccountControllerError> {
        self.account_command_tx.store_account(account).await?;

        // Auto connect once user logged in
        if self.should_auto_connect().await {
            tracing::info!("Auto-connect is enabled, connecting");
            self.set_target_state(TargetState::Secured).await;
        }

        Ok(())
    }

    async fn handle_get_stored_mnemonic(
        &mut self,
        client: Option<Client>,
    ) -> Result<String, AccountControllerError> {
        self.ensure_authorized(client)?;
        let stored_account = self
            .account_command_tx
            .get_stored_account()
            .await?
            .ok_or(AccountControllerError::NoAccountStored)?;

        Ok(stored_account.mnemonic.to_string())
    }

    async fn handle_decentralised_balance(&mut self) -> AccountBalanceResponse {
        AccountBalanceResponse {
            result: self
                .account_command_tx
                .decentralised_balance()
                .await
                .map(|v| v.into_iter().map(nym_vpn_lib_types::Coin::from).collect()),
        }
    }

    async fn handle_decentralised_obtain_ticketbooks(
        &mut self,
    ) -> Result<(), AccountControllerError> {
        tracing::info!("received request to ensure enough ticketbooks of each type");

        self.account_command_tx
            .decentralised_obtain_ticketbooks()
            .await
    }

    async fn handle_is_account_stored(&self) -> bool {
        self.account_command_tx
            .get_account_id()
            .await
            .map(|id| id.is_some())
            .unwrap_or(false)
    }

    async fn handle_forget_account(
        &mut self,
        client: Option<Client>,
    ) -> Result<(), AccountControllerError> {
        self.ensure_authorized(client)?;
        if *self.tunnel_state.borrow() != TunnelState::Disconnected {
            return Err(AccountControllerError::internal(
                "Unable to forget account while connected",
            ));
        }

        tracing::info!(
            "Removing all account and device data in: {}",
            self.paths.network_data_dir.display()
        );

        let _ = self
            .stats_control_commands_sender
            .reset_seed(None)
            .await
            .inspect_err(|e| tracing::error!("Failed to reset networks stats seed: {e}"));

        self.account_command_tx.forget_account().await
    }

    async fn handle_delete_account(
        &mut self,
        client: Option<Client>,
    ) -> Result<(), AccountControllerError> {
        self.ensure_authorized(client)?;
        if *self.tunnel_state.borrow() != TunnelState::Disconnected {
            return Err(AccountControllerError::internal(
                "Unable to delete account while connected",
            ));
        }

        tracing::info!(
            "Deleting account and removing all account and device data in: {}",
            self.paths.network_data_dir.display()
        );

        self.account_command_tx.delete_account().await?;

        let _ = self
            .stats_control_commands_sender
            .reset_seed(None)
            .await
            .inspect_err(|e| tracing::error!("Failed to reset networks stats seed: {e}"));

        Ok(())
    }

    async fn handle_rotate_keys(&mut self) -> Result<(), AccountControllerError> {
        // TODO: temporary, until key rotation can be done while connected
        if *self.tunnel_state.borrow() != TunnelState::Disconnected {
            return Err(AccountControllerError::internal(
                "Unable to rotate keys while connected",
            ));
        }

        self.account_command_tx.rotate_keys().await
    }

    async fn handle_get_account_identity(&self) -> Result<Option<String>, AccountControllerError> {
        self.account_command_tx.get_account_id().await
    }

    async fn handle_get_canonical_account_identity(
        &self,
    ) -> Result<Option<String>, AccountControllerError> {
        self.account_command_tx.get_canonical_account_id().await
    }

    async fn handle_get_account_mode(&self) -> Option<StoredAccountMode> {
        self.account_command_tx
            .get_account_mode()
            .await
            .ok()
            .flatten()
    }

    async fn handle_get_account_links(
        &self,
        locale: String,
    ) -> Result<ParsedAccountLinks, AccountLinksError> {
        let account_id = self
            .handle_get_account_identity()
            .await
            .map_err(|_| AccountLinksError::FailedToParseAccountLinks)?;

        self.network_tx
            .borrow()
            .nym_vpn_network
            .account_management
            .clone()
            .ok_or(AccountLinksError::AccountManagementNotConfigured)?
            .try_into_parsed_links(&locale, account_id.as_deref())
            .map(ParsedAccountLinks::from)
            .map_err(|err| {
                tracing::error!("Failed to parse account links: {:?}", err);
                AccountLinksError::FailedToParseAccountLinks
            })
    }

    async fn handle_get_account_state(&self) -> AccountControllerState {
        self.account_state_rx.get_state()
    }

    async fn handle_refresh_account_state(&self, force: bool) {
        let _ = self.account_command_tx.refresh_account_state(force).await;
    }

    async fn handle_get_usage(&self) -> Result<Vec<NymVpnUsage>, AccountControllerError> {
        self.account_command_tx
            .get_usage()
            .await
            .map(|s| s.into_iter().map(NymVpnUsage::from).collect())
    }

    async fn handle_reset_device_identity(
        &mut self,
        seed: Option<[u8; 32]>,
        client: Option<Client>,
    ) -> Result<(), AccountControllerError> {
        self.ensure_authorized(client)?;
        if *self.tunnel_state.borrow() != TunnelState::Disconnected {
            return Err(AccountControllerError::internal(
                "Unable to reset device identity while connected",
            ));
        }

        self.account_command_tx.reset_device_identity(seed).await?;

        let _ = self
            .stats_control_commands_sender
            .reset_seed(None)
            .await
            .inspect_err(|e| tracing::error!("Failed to reset networks stats seed: {e}"));

        Ok(())
    }

    async fn handle_get_device_identity(&self) -> Result<Option<String>, AccountControllerError> {
        self.account_command_tx.get_device_identity().await
    }

    async fn handle_get_devices(
        &self,
        client: Option<Client>,
    ) -> Result<Vec<NymVpnDevice>, AccountControllerError> {
        self.ensure_authorized(client)?;
        Ok(self
            .account_command_tx
            .get_devices()
            .await?
            .into_iter()
            .map(NymVpnDevice::from)
            .collect())
    }

    async fn handle_get_active_devices(
        &self,
        client: Option<Client>,
    ) -> Result<Vec<NymVpnDevice>, AccountControllerError> {
        self.ensure_authorized(client)?;
        Ok(self
            .account_command_tx
            .get_active_devices()
            .await?
            .into_iter()
            .map(NymVpnDevice::from)
            .collect())
    }

    async fn handle_get_available_tickets(
        &self,
    ) -> Result<AvailableTicketbooks, BandwidthControllerError> {
        self.bandwidth_command_tx.get_available_ticketbooks().await
    }

    async fn handle_restock_ticketbooks(&self) -> Result<(), BandwidthControllerError> {
        tracing::info!("received request to restock ticketbooks");
        self.bandwidth_command_tx.restock_all_ticketbooks().await
    }

    async fn handle_get_account_summary(
        &self,
    ) -> Result<Option<VpnAccountSummary>, AccountControllerError> {
        self.account_command_tx.get_account_summary().await
    }

    async fn handle_subscription_payment(&self) -> Result<(), AccountControllerError> {
        if !self.handle_is_account_stored().await {
            return Err(AccountControllerError::NoAccountStored);
        }
        self.account_command_tx.refresh_account_state(true).await
    }

    fn handle_is_trial_eligible(
        &self,
        completion_tx: oneshot::Sender<Result<bool, AccountControllerError>>,
    ) {
        let account_command_tx = self.account_command_tx.clone();

        tokio::spawn(async move {
            completion_tx
                .send(account_command_tx.is_trial_eligible().await)
                .ok();
        });
    }

    fn handle_redeem_freepass(
        &self,
        completion_tx: oneshot::Sender<Result<(), AccountControllerError>>,
        code: String,
    ) {
        let account_command_tx = self.account_command_tx.clone();

        tokio::spawn(async move {
            let result = account_command_tx.apply_freepass(code).await;
            if result.is_ok() {
                // Pick up the new subscription without waiting for the next sync.
                if let Err(err) = account_command_tx.refresh_account_state(true).await {
                    tracing::warn!("Failed to refresh account after redeeming free pass: {err}");
                }
            }
            completion_tx.send(result).ok();
        });
    }

    async fn handle_get_deeplink(
        &self,
        params: GetDeeplinkParams,
    ) -> Result<String, AccountControllerError> {
        let account_management = self
            .network_tx
            .borrow()
            .nym_vpn_network
            .account_management
            .clone()
            .ok_or(AccountControllerError::DeeplinkError(
                "No account management data is available at this time".to_string(),
            ))?;

        let base_url = match params.kind {
            DeeplinkKind::Privy | DeeplinkKind::PrivyLink => {
                let url = match params.client {
                    DeeplinkClient::Mobile => account_management.privy_mobile_url(&params.locale),
                    DeeplinkClient::Desktop => account_management.privy_desktop_url(&params.locale),
                    DeeplinkClient::Web => account_management.privy_web_url(&params.locale),
                };
                url.ok_or(AccountControllerError::DeeplinkError(
                    "The privy path could not be determined".to_string(),
                ))?
            }
            DeeplinkKind::CreateAccount => account_management.pricing_url(&params.locale).ok_or(
                AccountControllerError::DeeplinkError(
                    "The create account path could not be determined".to_string(),
                ),
            )?,
            _ => {
                return Err(AccountControllerError::DeeplinkError(
                    "Invalid deeplink kind".to_string(),
                ));
            }
        };

        self.account_command_tx
            .get_deeplink(params.kind, params.name, base_url)
            .await
    }

    async fn handle_get_autologin_deeplink(
        &mut self,
        params: GetDeeplinkParams,
        client: Option<Client>,
    ) -> Result<AutologinResponse, AccountControllerError> {
        self.ensure_authorized(client)?;
        let account_management = self
            .network_tx
            .borrow()
            .nym_vpn_network
            .account_management
            .clone()
            .ok_or(AccountControllerError::DeeplinkError(
                "No account management data is available at this time".to_string(),
            ))?;

        let opt_url = match params.client {
            DeeplinkClient::Mobile => account_management.autologin_mobile_url(&params.locale),
            DeeplinkClient::Desktop => account_management.autologin_desktop_url(&params.locale),
            DeeplinkClient::Web => account_management.autologin_web_url(&params.locale),
        };

        let base_url = opt_url.ok_or(AccountControllerError::DeeplinkError(
            "The autologin path could not be determined".to_string(),
        ))?;

        self.account_command_tx
            .get_autologin_deeplink(params.kind, params.name, base_url)
            .await
    }

    async fn handle_deeplink_store_account(
        &mut self,
        deeplink_url: String,
        client: Option<Client>,
    ) -> Result<(), AccountControllerError> {
        self.ensure_authorized(client)?;
        let deeplink_mnemonic = self
            .account_command_tx
            .derive_deeplink_mnemonic(deeplink_url)
            .await?;

        let account = StorableAccount {
            mnemonic: deeplink_mnemonic.mnemonic,
            mode: StoredAccountMode::Privy,
        };

        match deeplink_mnemonic.kind {
            DeeplinkKind::Privy | DeeplinkKind::CreateAccount => self.set_account(account).await,
            DeeplinkKind::PrivyLink => self.account_command_tx.link_account(account).await,
            _ => Err(AccountControllerError::DeeplinkError(
                "Invalid deeplink kind".to_string(),
            )),
        }
    }

    async fn handle_start_pairing(
        &self,
        client: Option<Client>,
    ) -> Result<QrUrl, AccountControllerError> {
        self.ensure_authorized(client)?;
        self.account_command_tx.start_pairing().await
    }

    async fn handle_scanned_key(
        &self,
        pub_key: String,
    ) -> Result<QrPairingConfirmation, AccountControllerError> {
        self.account_command_tx.scanned_key(pub_key).await
    }

    async fn handle_verified_pairing_pin(
        &mut self,
        session_id: u32,
        client: Option<Client>,
    ) -> Result<(), AccountControllerError> {
        self.ensure_authorized(client)?;
        self.account_command_tx
            .verified_pairing_pin(session_id)
            .await
    }

    async fn handle_cancel_pairing_process(&self) -> Result<(), AccountControllerError> {
        self.account_command_tx.cancel_pairing_process().await
    }

    async fn handle_delete_log_file(&self) {
        if let Some(remove_log_file_handle) = self.log_file_remover_handle.as_ref() {
            remove_log_file_handle.remove_log_file();
        }
    }

    async fn handle_is_sentry_enabled(&self) -> bool {
        GlobalConfig::read_from_config_dir(&self.paths.config_dir)
            .await
            .inspect_err(|e| {
                tracing::error!("Failed to read global config file: {}", e);
            })
            .ok()
            .map(|c| c.sentry_monitoring)
            // if something goes wrong with the config file, fallback to the real state of Sentry client
            .unwrap_or(self.sentry_enabled)
    }

    async fn handle_toggle_sentry(&self, enable: bool) -> Result<(), GlobalConfigError> {
        let mut config = GlobalConfig::read_from_config_dir(&self.paths.config_dir)
            .await
            .map_err(|e| GlobalConfigError::ReadConfig(e.to_string()))?;
        config.sentry_monitoring = enable;
        if enable {
            tracing::info!("Sentry monitoring enabled, daemon needs to be restarted");
        } else {
            if let Some(client) = sentry::Hub::current().client() {
                client.close(Some(Duration::from_secs(1)));
                tracing::debug!("Sentry client closed");
            }
            tracing::info!("Sentry monitoring disabled, daemon needs to be restarted");
        }
        config
            .write_to_config_dir(&self.paths.config_dir)
            .await
            .map_err(|e| GlobalConfigError::WriteConfig(e.to_string()))?;
        Ok(())
    }

    #[cfg(target_os = "linux")]
    async fn handle_set_polkit_mode(&self, mode: PolkitMode) -> Result<(), GlobalConfigError> {
        let mut config = GlobalConfig::read_from_config_dir(&self.paths.config_dir)
            .await
            .map_err(|e| GlobalConfigError::ReadConfig(e.to_string()))?;
        config.polkit_mode = Some(mode).filter(|mode| *mode != PolkitMode::default());
        config
            .write_to_config_dir(&self.paths.config_dir)
            .await
            .map_err(|e| GlobalConfigError::WriteConfig(e.to_string()))
    }

    async fn handle_enable_network_stats(&mut self, enabled: bool) {
        self.config_manager.set_netstats_enabled(enabled).await;
        self.stats_control_commands_sender
            .set_enable_collection(enabled);
    }

    async fn handle_allow_disconnected_network_stats(&mut self, allow_disconnected: bool) {
        self.config_manager
            .set_netstats_allow_disconnected(allow_disconnected)
            .await;
        self.stats_control_commands_sender
            .set_allow_direct_sending(allow_disconnected);
    }

    async fn handle_reset_network_stats_seed(
        &mut self,
        seed: Option<String>,
    ) -> Result<(), StatisticsControllerError> {
        self.stats_control_commands_sender.reset_seed(seed).await
    }

    async fn handle_get_network_stats_seed(
        &mut self,
    ) -> Result<NetworkStatisticsIdentity, StatisticsControllerError> {
        self.stats_control_commands_sender.get_seed().await
    }

    #[cfg(target_os = "android")]
    fn handle_unlock_keychain(
        &self,
        reason: String,
        completion_tx: oneshot::Sender<Result<(), nym_secure_enclave::SecureEnclaveError>>,
    ) {
        let secure_enclave = self.secure_enclave.clone();

        // Spawned because the user may take a while to respond to the authentication prompt.
        tokio::spawn(async move {
            completion_tx
                .send(secure_enclave.unlock(&reason).await)
                .ok();
        });
    }

    #[cfg(target_os = "android")]
    async fn handle_lock_keychain(&self) -> Result<(), nym_secure_enclave::SecureEnclaveError> {
        self.secure_enclave.lock().await
    }

    fn handle_run_diagnostic(
        &self,
        params: DiagnosticRunParams,
        mut completion_tx: oneshot::Sender<DiagnosticReport>,
    ) {
        let network = *self.network_tx.borrow().clone();

        // Spawned because a diagnostic can take minutes on a blocked network, and the command loop
        // must stay free to handle a disconnect meanwhile.
        tokio::spawn(async move {
            let report = tokio::select! {
                report = DiagnosticHandler::run(network, params) => report,
                // The caller stopped waiting for the report
                _ = completion_tx.closed() => {
                    tracing::info!("Diagnostic cancelled");
                    return;
                }
            };
            match serde_json::to_string_pretty(&report) {
                Ok(report_log) => tracing::info!("{report_log}"),
                Err(e) => tracing::error!("Error serializing report :{e}"),
            }
            completion_tx.send(report).ok();
        });
    }

    async fn handle_register_diagnostic(
        &self,
        mut params: DiagnosticRegisterParams,
    ) -> RegistrationReport {
        if !(*self.tunnel_state.borrow() == TunnelState::Disconnected
            && self.account_state_rx.get_state() == AccountControllerState::ReadyToConnect)
        {
            return RegistrationReport::from_err(
                "Must be disconnected and ready to connect to run registration diagnostic",
            );
        }
        let network = *self.network_tx.borrow().clone();
        if params.storage_path.is_none() {
            params.storage_path = Some(self.paths.network_data_dir.clone());
        }
        let report = Box::pin(DiagnosticHandler::register(
            network,
            params,
            Some(self.storage_keys.database_key.clone()),
        ))
        .await;
        match serde_json::to_string_pretty(&report) {
            Ok(report_log) => tracing::info!("{report_log}"),
            Err(e) => tracing::error!("Error serializing report :{e}"),
        }
        report
    }

    async fn handle_get_tentative_gateways(&self) -> TentativeGateways {
        self.gateway_provider.tentative_gateways().await
    }

    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    async fn handle_is_split_tunnel_supported(&mut self) -> bool {
        #[cfg(target_os = "linux")]
        {
            self.split_tunnel_pid_manager.is_supported()
        }

        #[cfg(not(target_os = "linux"))]
        {
            true
        }
    }

    #[cfg(any(target_os = "macos", target_os = "windows"))]
    async fn handle_set_enable_split_tunnel(&mut self, enabled: bool) {
        self.config_manager.set_enable_split_tunnel(enabled).await;
        self.update_tunnel_settings_with_throttle();
    }

    #[cfg(any(target_os = "macos", target_os = "windows"))]
    async fn handle_add_split_tunnel_app(&mut self, app: SplitApp) {
        self.config_manager.add_split_tunnel_app(app).await;
        self.update_tunnel_settings_with_throttle();
    }

    #[cfg(any(target_os = "macos", target_os = "windows"))]
    async fn handle_remove_split_tunnel_app(&mut self, app: SplitApp) {
        self.config_manager.remove_split_tunnel_app(app).await;
        self.update_tunnel_settings_with_throttle();
    }

    #[cfg(any(target_os = "macos", target_os = "windows"))]
    async fn handle_clear_split_tunnel_apps(&mut self) {
        self.config_manager.clear_split_tunnel_apps().await;
        self.update_tunnel_settings_with_throttle();
    }

    #[cfg(target_os = "macos")]
    async fn handle_get_split_tunnel_excluded_processes(
        &mut self,
    ) -> SplitTunnelExcludedProcessList {
        let result = self.split_tunnel.get_excluded_processes().await;

        result.unwrap_or_default()
    }

    #[cfg(target_os = "linux")]
    async fn handle_get_split_tunnel_excluded_processes(
        &mut self,
    ) -> SplitTunnelExcludedProcessList {
        let processes = self
            .split_tunnel_pid_manager
            .list()
            .unwrap_or_default()
            .into_iter()
            .map(|pid| SplitTunnelExcludedProcess {
                pid,
                // disregarded fields
                exec_path: PathBuf::default(),
                responsible_exec_path: PathBuf::default(),
            })
            .collect::<Vec<_>>();
        SplitTunnelExcludedProcessList { processes }
    }

    #[cfg(target_os = "linux")]
    fn handle_add_split_tunnel_process(&mut self, pid: i32) {
        if let Err(err) = self.split_tunnel_pid_manager.add(pid) {
            trace_err_chain!(err, "failed to add process to exclusions");
        }
    }

    #[cfg(target_os = "linux")]
    fn handle_remove_split_tunnel_process(&mut self, pid: i32) {
        if let Err(err) = self.split_tunnel_pid_manager.remove(pid) {
            trace_err_chain!(err, "failed to remove process from exclusions");
        }
    }

    #[cfg(target_os = "linux")]
    fn handle_clear_split_tunnel_processes(&mut self) {
        if let Err(err) = self.split_tunnel_pid_manager.clear() {
            trace_err_chain!(err, "failed to remove all processes from exclusions");
        }
    }

    async fn handle_set_geo_exclusion_enabled(&mut self, enabled: bool) {
        self.config_manager.set_geo_exclusion_enabled(enabled).await;
        self.update_tunnel_settings_with_throttle();
    }

    async fn handle_set_geo_exclusion_listen_port(
        &mut self,
        listen_port: u16,
    ) -> Result<(), GeoExclusionConfigError> {
        self.config_manager
            .set_geo_exclusion_listen_port(listen_port)
            .await?;
        self.update_tunnel_settings_with_throttle();
        Ok(())
    }

    async fn handle_set_geo_exclusion_excluded_countries(
        &mut self,
        excluded_countries: Vec<String>,
    ) -> Result<(), GeoExclusionConfigError> {
        self.config_manager
            .set_geo_exclusion_excluded_countries(excluded_countries)
            .await?;
        self.update_tunnel_settings_with_throttle();
        Ok(())
    }

    fn handle_get_recent_gateways(
        &self,
        tx: oneshot::Sender<Result<RecentGateways, ListGatewaysError>>,
        tunnel_type: TunnelType,
    ) {
        let recents_manager = self.recents_manager.clone();
        tokio::spawn(async move {
            let res = recents_manager
                .get_recent(tunnel_type)
                .await
                .map_err(ListGatewaysError::GetRecentGateways);
            let _ = tx.send(res);
        });
    }

    async fn handle_add_excluded_gateway_selector(
        &mut self,
        selector: GatewaySelector,
    ) -> Result<(), GatewaySelectorsError> {
        self.excluded_gateway_selectors_manager
            .add_excluded(selector)
            .await?;
        // Pre-computed selections may use what was just excluded.
        self.gateway_provider.reset_selections().await;
        Ok(())
    }

    async fn handle_remove_excluded_gateway_selector(
        &mut self,
        selector: GatewaySelector,
    ) -> Result<(), GatewaySelectorsError> {
        self.excluded_gateway_selectors_manager
            .remove_excluded(selector)
            .await?;
        // Let the next selections use what is allowed again.
        self.gateway_provider.reset_selections().await;
        Ok(())
    }

    fn handle_get_excluded_gateway_selectors(&self, tx: oneshot::Sender<ExcludedGatewaySelectors>) {
        let excluded_gateway_selectors_manager = self.excluded_gateway_selectors_manager.clone();
        tokio::spawn(async move {
            let res = excluded_gateway_selectors_manager
                .get_cache()
                .read()
                .await
                .clone();
            let _ = tx.send(res);
        });
    }

    async fn handle_set_profile(&mut self, profile: Profile) {
        self.config_manager.set_profile(profile).await;
        self.update_tunnel_settings_with_throttle();
    }
}

/// A TLS or SSH pin is unusable once `bridge_candidates` drops fallback transports for
/// `!fallback_enabled`; reject it here instead of silently storing a pin nothing can dial.
fn validate_transport_preference(
    transport_preference: Option<nym_vpn_lib_types::BridgeTransport>,
    fallback_enabled: bool,
) -> Result<(), SetTransportPreferenceError> {
    let needs_fallback = matches!(
        transport_preference,
        Some(nym_vpn_lib_types::BridgeTransport::Tls)
            | Some(nym_vpn_lib_types::BridgeTransport::Ssh)
    );
    if needs_fallback && !fallback_enabled {
        return Err(SetTransportPreferenceError::FallbackTransportsDisabled);
    }
    Ok(())
}

/// The thresholds the tunnel monitor installs on connect. The gateway cache is cleared when a
/// replacement client carries different ones, so every client given to it must use these.
fn min_gateway_performance(options: GatewayPerformanceOptions) -> Option<GatewayMinPerformance> {
    GatewayMinPerformance::from_percentage_values(
        options.mixnet_min_performance.map(u64::from),
        options.vpn_min_performance.map(u64::from),
    )
    .inspect_err(|err| tracing::warn!("Ignoring invalid gateway performance options: {err}"))
    .ok()
}

/// Updates `network_tx` with `new_network` if it differs from the currently active network,
/// applying the DNS fallback update as a side effect. Publishes the new value through
/// `send_replace` exactly once. Returns whether an update was applied.
fn update_active_network(network_tx: &watch::Sender<Box<Network>>, new_network: &Network) -> bool {
    if network_tx.borrow().as_ref() == new_network {
        return false;
    }

    let addrs = new_network
        .dns_fallback_addr_map()
        .into_iter()
        .map(|(host, addrs)| (host, addrs.into_iter().collect()))
        .collect();

    let dns_resolver: nym_http_api_client::HickoryDnsResolver =
        nym_http_api_client::HickoryDnsResolver::shared();
    dns_resolver.set_fallback_addrs(addrs);

    let _ = network_tx.send_replace(Box::new(new_network.clone()));
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    };

    fn distinct_networks() -> (Network, Network) {
        let a = Network::mainnet_default().expect("bundled mainnet network");
        let mut b = a.clone();
        b.nyxd_url = "https://example.com".parse().expect("valid url");
        assert_ne!(a, b, "test networks must be distinct");
        (a, b)
    }

    /// Counts every distinct `changed()` notification observed on `network_rx`, giving the
    /// scheduler a real gap (via `sleep`) between publishes so that back-to-back sends are not
    /// coalesced into a single wakeup, the way `Receiver::has_changed()` would if checked
    /// synchronously. This mirrors the production risk: two independent call sites publishing
    /// the same network state can each wake a subscriber separately.
    async fn count_notifications(
        mut network_rx: watch::Receiver<Box<Network>>,
    ) -> Arc<AtomicUsize> {
        let count = Arc::new(AtomicUsize::new(0));
        let count_clone = count.clone();
        tokio::spawn(async move {
            while network_rx.changed().await.is_ok() {
                count_clone.fetch_add(1, Ordering::SeqCst);
            }
        });
        // Let the watcher task start and register its waker before the caller publishes.
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        count
    }

    /// Regression test: a single logical network change must publish exactly one update on
    /// `network_tx`. Before this fix, `handle_network_change` called
    /// `maybe_update_active_network_details` (which itself published via `send_replace`) and
    /// then published the *same* state again itself, so a subscriber could observe two separate
    /// notifications for one change. `update_active_network` is now the only place that
    /// publishes, so exactly one notification is delivered.
    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn network_change_publishes_update_exactly_once() {
        let (network_a, network_b) = distinct_networks();
        let (network_tx, network_rx) = watch::channel(Box::new(network_a));
        let count = count_notifications(network_rx).await;

        let updated = update_active_network(&network_tx, &network_b);
        assert!(updated, "differing network should be applied");

        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        assert_eq!(
            count.load(Ordering::SeqCst),
            1,
            "subscriber should observe exactly one notification for one network change"
        );
        assert_eq!(network_tx.borrow().as_ref(), &network_b);
    }

    /// Guards against the exact regression this test suite is named for: if a second call site
    /// were to independently `send_replace` the same state that `update_active_network` already
    /// published (as `handle_network_change` used to do), the subscriber would see two
    /// notifications instead of one. This test exercises that duplicated-publish shape directly
    /// so it fails if the duplication ever comes back.
    #[tokio::test]
    async fn duplicate_publish_of_same_state_is_detected_as_two_notifications() {
        let (network_a, network_b) = distinct_networks();
        let (network_tx, network_rx) = watch::channel(Box::new(network_a));
        let count = count_notifications(network_rx).await;

        assert!(update_active_network(&network_tx, &network_b));
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        // Simulates a second, independent call site re-publishing the same state that
        // `update_active_network` already sent (the bug this fix removes).
        let _ = network_tx.send_replace(Box::new(network_b.clone()));
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;

        assert_eq!(
            count.load(Ordering::SeqCst),
            2,
            "two independent publishes of the same state must show up as two notifications, \
             proving the network_change_publishes_update_exactly_once would fail if the \
             duplicate publish returned"
        );
    }

    #[tokio::test]
    async fn unchanged_network_does_not_publish() {
        let (network_a, _) = distinct_networks();
        let (network_tx, network_rx) = watch::channel(Box::new(network_a.clone()));
        let count = count_notifications(network_rx).await;

        let updated = update_active_network(&network_tx, &network_a);

        assert!(!updated, "identical network should not be applied");
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        assert_eq!(
            count.load(Ordering::SeqCst),
            0,
            "receiver should not observe a change when network is unchanged"
        );
    }

    #[test]
    fn tls_or_ssh_pin_rejected_when_fallback_transports_disabled() {
        use nym_vpn_lib_types::BridgeTransport;

        assert!(matches!(
            validate_transport_preference(Some(BridgeTransport::Tls), false),
            Err(SetTransportPreferenceError::FallbackTransportsDisabled)
        ));
        assert!(matches!(
            validate_transport_preference(Some(BridgeTransport::Ssh), false),
            Err(SetTransportPreferenceError::FallbackTransportsDisabled)
        ));
    }

    #[test]
    fn quic_or_no_pin_allowed_regardless_of_fallback_transports_flag() {
        use nym_vpn_lib_types::BridgeTransport;

        assert!(validate_transport_preference(Some(BridgeTransport::Quic), false).is_ok());
        assert!(validate_transport_preference(None, false).is_ok());
        assert!(validate_transport_preference(Some(BridgeTransport::Tls), true).is_ok());
        assert!(validate_transport_preference(Some(BridgeTransport::Ssh), true).is_ok());
    }
}
