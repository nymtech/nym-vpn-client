// Copyright 2026 - Nym Technologies SA <contact@nymtech.net>
// SPDX-License-Identifier: GPL-3.0-only

use std::sync::Arc;

use nym_common::ErrorExt;
use nym_gateway_selectors::GatewaySelectorsError;
#[cfg(target_os = "android")]
use nym_secure_enclave::SecureEnclaveError;
use nym_vpn_lib::service::{
    AccountLinksError, ClientRequest, GeoExclusionConfigError, ListGatewaysError,
    SetCustomDnsError, SetTransportPreferenceError, VpnServiceCommand,
};
use tokio::sync::{mpsc, oneshot};

use nym_vpn_lib_types::{
    AccountControllerError, AccountControllerState, AppCompatibility, AutologinResponse,
    BridgeMode, BridgeTransport, DiagnosticRunParams, DnsServer, EntryPoint,
    ExcludedGatewaySelectors, ExitPoint, FeatureFlags, FrontingMode, Gateway, GatewaySelector,
    GetDeeplinkParams, ListGatewaysOptions, MixnetTrafficConfig, ParsedAccountLinks, Profile,
    QrPairingConfirmation, QrUrl, RecentGateways, RegisterAccountRequest, RegisterAccountResponse,
    StoreAccountRequest, StoredAccountMode, SystemMessage, TargetState, TentativeGateways,
    TunnelState, TunnelType, VpnAccountSummary, VpnServiceConfig, VpnServiceInfo,
};

#[derive(Debug, thiserror::Error)]
enum NymVpnServiceCommandInnerError {
    Internal(&'static str),
    ListGateway(#[source] ListGatewaysError),
    Account(#[source] AccountControllerError),
    AccountLinks(#[source] AccountLinksError),
    GeoExclusionConfig(#[source] GeoExclusionConfigError),
    SetCustomDns(#[source] SetCustomDnsError),
    SetTransportPreference(#[source] SetTransportPreferenceError),
    SetExcludedGatewaySelectorsError(#[source] GatewaySelectorsError),
}

impl NymVpnServiceCommandInnerError {
    pub fn error_chain(&self) -> String {
        match self {
            Self::Internal(msg) => msg.to_string(),
            Self::ListGateway(err) => err.display_chain(),
            Self::Account(err) => err.display_chain(),
            Self::AccountLinks(err) => err.display_chain(),
            Self::GeoExclusionConfig(err) => err.display_chain(),
            Self::SetCustomDns(err) => err.display_chain(),
            Self::SetTransportPreference(err) => err.display_chain(),
            Self::SetExcludedGatewaySelectorsError(err) => err.display_chain(),
        }
    }
}

impl std::fmt::Display for NymVpnServiceCommandInnerError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Internal(msg) => f.write_str(msg),
            Self::ListGateway(err) => write!(f, "{}", err),
            Self::Account(err) => write!(f, "{}", err),
            Self::AccountLinks(err) => write!(f, "{}", err),
            Self::GeoExclusionConfig(err) => write!(f, "{}", err),
            Self::SetCustomDns(err) => write!(f, "{}", err),
            Self::SetTransportPreference(err) => write!(f, "{}", err),
            Self::SetExcludedGatewaySelectorsError(err) => write!(f, "{}", err),
        }
    }
}

#[derive(Debug, uniffi::Object)]
#[uniffi::export(Display)]
pub struct NymVpnServiceCommandError {
    inner: Box<NymVpnServiceCommandInnerError>,
}

impl NymVpnServiceCommandError {
    fn new(inner: NymVpnServiceCommandInnerError) -> Self {
        Self {
            inner: Box::new(inner),
        }
    }
}

#[uniffi::export]
impl NymVpnServiceCommandError {
    /// Returns formatted error chain
    pub fn error_chain(&self) -> String {
        self.inner.error_chain()
    }
}

impl std::fmt::Display for NymVpnServiceCommandError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.inner.to_string())
    }
}

impl From<NymVpnServiceCommandInnerError> for NymVpnServiceCommandError {
    fn from(value: NymVpnServiceCommandInnerError) -> Self {
        Self::new(value)
    }
}

pub type Result<T, E = NymVpnServiceCommandError> = std::result::Result<T, E>;

#[derive(uniffi::Object)]
pub struct NymVpnServiceCommandSender {
    vpn_command_tx: mpsc::UnboundedSender<VpnServiceCommand>,
}

impl NymVpnServiceCommandSender {
    pub fn new(vpn_command_tx: mpsc::UnboundedSender<VpnServiceCommand>) -> Self {
        Self { vpn_command_tx }
    }

    async fn send_and_wait<R, F, O>(&self, command: F, opts: O) -> Result<R>
    where
        F: FnOnce(oneshot::Sender<R>, O) -> VpnServiceCommand,
    {
        let (tx, rx) = oneshot::channel();

        self.vpn_command_tx.send(command(tx, opts)).map_err(|_| {
            NymVpnServiceCommandError::new(NymVpnServiceCommandInnerError::Internal(
                "Command channel is closed",
            ))
        })?;

        rx.await.map_err(|_| {
            NymVpnServiceCommandError::new(NymVpnServiceCommandInnerError::Internal(
                "Response channel is closed",
            ))
        })
    }
}

#[uniffi::export(async_runtime = "tokio")]
impl NymVpnServiceCommandSender {
    pub async fn get_info(&self) -> Result<VpnServiceInfo> {
        self.send_and_wait(VpnServiceCommand::Info, ()).await
    }

    pub async fn get_config(&self) -> Result<VpnServiceConfig> {
        self.send_and_wait(VpnServiceCommand::GetConfig, ()).await
    }

    pub async fn set_enable_two_hop(&self, enable_two_hop: bool) -> Result<()> {
        self.send_and_wait(VpnServiceCommand::SetEnableTwoHop, enable_two_hop)
            .await
    }

    pub async fn set_entry_point(&self, entry_point: EntryPoint) -> Result<()> {
        self.send_and_wait(VpnServiceCommand::SetEntryPoint, entry_point)
            .await
    }

    pub async fn set_exit_point(&self, exit_point: ExitPoint) -> Result<()> {
        self.send_and_wait(VpnServiceCommand::SetExitPoint, exit_point)
            .await
    }

    pub async fn set_bridge_mode(&self, bridge_mode: BridgeMode) -> Result<()> {
        self.send_and_wait(VpnServiceCommand::SetBridgeMode, bridge_mode)
            .await
    }

    pub async fn set_enable_ad_blocking(&self, enable_ad_blocking: bool) -> Result<()> {
        self.send_and_wait(VpnServiceCommand::SetEnableAdBlocking, enable_ad_blocking)
            .await
    }

    pub async fn set_residential_exit(&self, residential_exit: bool) -> Result<()> {
        self.send_and_wait(VpnServiceCommand::SetResidentialExit, residential_exit)
            .await
    }

    pub async fn set_enable_custom_dns(&self, enable_custom_dns: bool) -> Result<()> {
        self.send_and_wait(VpnServiceCommand::SetEnableCustomDns, enable_custom_dns)
            .await
    }

    pub async fn set_custom_dns(&self, dns_servers: Vec<DnsServer>) -> Result<()> {
        Ok(self
            .send_and_wait(VpnServiceCommand::SetCustomDns, dns_servers)
            .await?
            .map_err(NymVpnServiceCommandInnerError::SetCustomDns)?)
    }

    pub async fn set_enable_gateway_independence(
        &self,
        enable_gateway_independence: bool,
    ) -> Result<()> {
        self.send_and_wait(
            VpnServiceCommand::SetEnableGatewayIndependence,
            enable_gateway_independence,
        )
        .await
    }

    pub async fn set_gateway_independence_notifications(
        &self,
        enable_notifications: bool,
    ) -> Result<()> {
        self.send_and_wait(
            VpnServiceCommand::SetGatewayIndependenceNotifications,
            enable_notifications,
        )
        .await
    }

    pub async fn set_fronting_mode(&self, fronting_mode: FrontingMode) -> Result<()> {
        self.send_and_wait(VpnServiceCommand::SetFrontingMode, fronting_mode)
            .await
    }

    pub async fn set_transport_preference(
        &self,
        transport_preference: Option<BridgeTransport>,
    ) -> Result<()> {
        Ok(self
            .send_and_wait(
                VpnServiceCommand::SetTransportPreference,
                transport_preference,
            )
            .await?
            .map_err(NymVpnServiceCommandInnerError::SetTransportPreference)?)
    }

    pub async fn set_disable_ipv6(&self, disable_ipv6: bool) -> Result<()> {
        self.send_and_wait(VpnServiceCommand::SetDisableIPv6, disable_ipv6)
            .await
    }

    pub async fn set_mixnet_traffic_config(
        &self,
        mixnet_traffic_config: MixnetTrafficConfig,
    ) -> Result<()> {
        self.send_and_wait(
            VpnServiceCommand::SetMixnetTrafficConfig,
            mixnet_traffic_config,
        )
        .await?
        .map_err(|_| {
            NymVpnServiceCommandInnerError::Internal("Failed to set mixnet traffic config")
        })?;
        Ok(())
    }

    pub async fn set_enable_geo_location(&self, enable_geo_location: bool) -> Result<()> {
        self.send_and_wait(VpnServiceCommand::SetEnableGeoLocation, enable_geo_location)
            .await?
            .map_err(|_| {
                NymVpnServiceCommandInnerError::Internal("Failed to set enable geo location")
            })?;
        Ok(())
    }

    pub async fn set_network_stats_enabled(&self, enabled: bool) -> Result<()> {
        self.send_and_wait(VpnServiceCommand::EnableNetStats, enabled)
            .await
    }

    pub async fn get_system_messages(&self) -> Result<Vec<SystemMessage>> {
        self.send_and_wait(VpnServiceCommand::GetSystemMessages, ())
            .await
    }

    pub async fn get_app_compatibility(&self) -> Result<Option<AppCompatibility>> {
        self.send_and_wait(VpnServiceCommand::GetAppCompatibility, ())
            .await
    }

    pub async fn get_feature_flags(&self) -> Result<Option<Arc<FeatureFlags>>> {
        self.send_and_wait(VpnServiceCommand::GetFeatureFlags, ())
            .await
            .map(|v| v.map(Arc::new))
    }

    pub async fn get_default_dns(&self) -> Result<Vec<DnsServer>> {
        self.send_and_wait(VpnServiceCommand::GetDefaultDns, ())
            .await
    }

    pub async fn list_gateways(&self, options: ListGatewaysOptions) -> Result<Vec<Gateway>> {
        Ok(self
            .send_and_wait(VpnServiceCommand::ListGateways, options)
            .await?
            .map_err(NymVpnServiceCommandInnerError::ListGateway)?)
    }

    pub async fn set_geo_exclusion_enabled(&self, enabled: bool) -> Result<()> {
        self.send_and_wait(VpnServiceCommand::SetGeoExclusionEnabled, enabled)
            .await
    }

    pub async fn set_geo_exclusion_listen_port(&self, listen_port: u16) -> Result<()> {
        Ok(self
            .send_and_wait(VpnServiceCommand::SetGeoExclusionListenPort, listen_port)
            .await?
            .map_err(NymVpnServiceCommandInnerError::GeoExclusionConfig)?)
    }

    pub async fn set_geo_exclusion_excluded_countries(
        &self,
        excluded_countries: Vec<String>,
    ) -> Result<()> {
        Ok(self
            .send_and_wait(
                VpnServiceCommand::SetGeoExclusionExcludedCountries,
                excluded_countries,
            )
            .await?
            .map_err(NymVpnServiceCommandInnerError::GeoExclusionConfig)?)
    }

    pub async fn connect_tunnel(&self) -> Result<bool> {
        self.send_and_wait(VpnServiceCommand::SetTargetState, TargetState::Secured)
            .await
    }

    pub async fn disconnect_tunnel(&self) -> Result<bool> {
        self.send_and_wait(VpnServiceCommand::SetTargetState, TargetState::Unsecured)
            .await
    }

    pub async fn reconnect_tunnel(&self) -> Result<bool> {
        self.send_and_wait(VpnServiceCommand::Reconnect, ()).await
    }

    pub async fn get_tunnel_state(&self) -> Result<TunnelState> {
        self.send_and_wait(VpnServiceCommand::GetTunnelState, ())
            .await
    }

    pub async fn register_account(
        &self,
        request: RegisterAccountRequest,
    ) -> Result<RegisterAccountResponse> {
        Ok(self
            .send_and_wait(VpnServiceCommand::RegisterAccount, request)
            .await?
            .map_err(NymVpnServiceCommandInnerError::Account)?)
    }

    /// Creates an account, after redeeming the free pass if given.
    pub async fn create_account(&self, freepass: Option<String>) -> Result<()> {
        Ok(self
            .send_and_wait(
                VpnServiceCommand::CreateAccount,
                ClientRequest::new(None, freepass),
            )
            .await?
            .map_err(NymVpnServiceCommandInnerError::Account)?)
    }

    pub async fn store_account(&self, request: StoreAccountRequest) -> Result<()> {
        self.send_and_wait(
            VpnServiceCommand::StoreAccount,
            ClientRequest::new(None, request),
        )
        .await?
        .map_err(NymVpnServiceCommandInnerError::Account)?;
        Ok(())
    }

    pub async fn is_account_stored(&self) -> Result<bool> {
        self.send_and_wait(VpnServiceCommand::IsAccountStored, ())
            .await
    }

    pub async fn get_stored_mnemonic(&self) -> Result<String> {
        Ok(self
            .send_and_wait(
                VpnServiceCommand::GetStoredMnemonic,
                ClientRequest::new(None, ()),
            )
            .await?
            .map_err(NymVpnServiceCommandInnerError::Account)?)
    }

    pub async fn forget_account(&self) -> Result<()> {
        self.send_and_wait(
            VpnServiceCommand::ForgetAccount,
            ClientRequest::new(None, ()),
        )
        .await?
        .map_err(NymVpnServiceCommandInnerError::Account)?;
        Ok(())
    }

    pub async fn delete_account(&self) -> Result<()> {
        self.send_and_wait(
            VpnServiceCommand::DeleteAccount,
            ClientRequest::new(None, ()),
        )
        .await?
        .map_err(NymVpnServiceCommandInnerError::Account)?;
        Ok(())
    }

    pub async fn rotate_keys(&self) -> Result<()> {
        self.send_and_wait(VpnServiceCommand::RotateKeys, ())
            .await?
            .map_err(NymVpnServiceCommandInnerError::Account)?;
        Ok(())
    }

    pub async fn get_device_identity(&self) -> Result<Option<String>> {
        let value = self
            .send_and_wait(VpnServiceCommand::GetDeviceIdentity, ())
            .await?
            .map_err(NymVpnServiceCommandInnerError::Account)?;
        Ok(value)
    }

    pub async fn get_account_identity(&self) -> Result<Option<String>> {
        let value = self
            .send_and_wait(VpnServiceCommand::GetAccountIdentity, ())
            .await?
            .map_err(NymVpnServiceCommandInnerError::Account)?;
        Ok(value)
    }

    pub async fn get_canonical_account_identity(&self) -> Result<Option<String>> {
        let value = self
            .send_and_wait(VpnServiceCommand::GetCanonicalAccountIdentity, ())
            .await?
            .map_err(NymVpnServiceCommandInnerError::Account)?;
        Ok(value)
    }

    pub async fn get_account_mode(&self) -> Option<StoredAccountMode> {
        self.send_and_wait(VpnServiceCommand::GetAccountMode, ())
            .await
            .ok()
            .flatten()
    }

    pub async fn get_account_links(&self, locale: String) -> Result<ParsedAccountLinks> {
        let value = self
            .send_and_wait(VpnServiceCommand::GetAccountLinks, locale)
            .await?
            .map_err(NymVpnServiceCommandInnerError::AccountLinks)?;
        Ok(value)
    }

    pub async fn get_account_state(&self) -> Result<AccountControllerState> {
        self.send_and_wait(VpnServiceCommand::GetAccountState, ())
            .await
    }

    pub async fn refresh_account(&self, force: bool) -> Result<()> {
        self.send_and_wait(VpnServiceCommand::RefreshAccountState, force)
            .await
    }

    pub async fn get_account_summary(&self) -> Result<Option<VpnAccountSummary>> {
        Ok(self
            .send_and_wait(VpnServiceCommand::GetAccountSummary, ())
            .await?
            .map_err(NymVpnServiceCommandInnerError::Account)?)
    }

    pub async fn handle_subscription_payment(&self) -> Result<()> {
        self.send_and_wait(VpnServiceCommand::HandleSubscriptionPayment, ())
            .await?
            .map_err(NymVpnServiceCommandInnerError::Account)?;
        Ok(())
    }

    /// Whether the signed-in account may be offered a free trial. Only `true` means a trial can
    /// be offered; callers treat any error as not eligible.
    pub async fn is_trial_eligible(&self) -> Result<bool> {
        Ok(self
            .send_and_wait(VpnServiceCommand::IsTrialEligible, ())
            .await?
            .map_err(NymVpnServiceCommandInnerError::Account)?)
    }

    /// Redeems a free pass code on the signed-in account, then refreshes the account state.
    pub async fn redeem_freepass(&self, code: String) -> Result<()> {
        Ok(self
            .send_and_wait(VpnServiceCommand::RedeemFreepass, code)
            .await?
            .map_err(NymVpnServiceCommandInnerError::Account)?)
    }

    pub async fn get_deeplink(&self, params: GetDeeplinkParams) -> Result<String> {
        Ok(self
            .send_and_wait(VpnServiceCommand::GetDeeplink, params)
            .await?
            .map_err(NymVpnServiceCommandInnerError::Account)?)
    }

    pub async fn deeplink_store_account(&self, deeplink_callback_url: String) -> Result<()> {
        Ok(self
            .send_and_wait(
                VpnServiceCommand::DeeplinkStoreAccount,
                ClientRequest::new(None, deeplink_callback_url),
            )
            .await?
            .map_err(NymVpnServiceCommandInnerError::Account)?)
    }

    pub async fn start_pairing(&self) -> Result<QrUrl> {
        Ok(self
            .send_and_wait(
                VpnServiceCommand::StartPairing,
                ClientRequest::new(None, ()),
            )
            .await?
            .map_err(NymVpnServiceCommandInnerError::Account)?)
    }

    pub async fn scanned_key(&self, pub_key: String) -> Result<QrPairingConfirmation> {
        Ok(self
            .send_and_wait(VpnServiceCommand::ScannedKey, pub_key)
            .await?
            .map_err(NymVpnServiceCommandInnerError::Account)?)
    }

    pub async fn verified_pairing_pin(&self, session_id: u32) -> Result<()> {
        Ok(self
            .send_and_wait(
                VpnServiceCommand::VerifiedPairingPin,
                ClientRequest::new(None, session_id),
            )
            .await?
            .map_err(NymVpnServiceCommandInnerError::Account)?)
    }

    pub async fn cancel_pairing_process(&self) -> Result<()> {
        Ok(self
            .send_and_wait(VpnServiceCommand::CancelPairingProcess, ())
            .await?
            .map_err(NymVpnServiceCommandInnerError::Account)?)
    }

    pub async fn get_autologin_deeplink(
        &self,
        params: GetDeeplinkParams,
    ) -> Result<AutologinResponse> {
        Ok(self
            .send_and_wait(
                VpnServiceCommand::GetAutologinDeeplink,
                ClientRequest::new(None, params),
            )
            .await?
            .map_err(NymVpnServiceCommandInnerError::Account)?)
    }

    pub async fn run_diagnostic(&self, params: DiagnosticRunParams) -> Result<String> {
        Ok(serde_json::to_string_pretty(
            &self
                .send_and_wait(VpnServiceCommand::RunDiagnostic, params)
                .await?,
        )
        .map_err(|_| {
            NymVpnServiceCommandInnerError::Internal("Failed to serialize DiagnosticReport")
        })?)
    }

    pub async fn get_tentative_gateways(&self) -> Result<TentativeGateways> {
        self.send_and_wait(VpnServiceCommand::GetTentativeGateways, ())
            .await
    }

    pub async fn get_recent_gateways(&self, tunnel_type: TunnelType) -> Result<RecentGateways> {
        Ok(self
            .send_and_wait(VpnServiceCommand::GetRecentGateways, tunnel_type)
            .await?
            .map_err(NymVpnServiceCommandInnerError::ListGateway)?)
    }

    pub async fn set_profile(&self, profile: Profile) -> Result<()> {
        self.send_and_wait(VpnServiceCommand::SetProfile, profile)
            .await?;
        Ok(())
    }

    pub async fn add_excluded_gateway_selector(&self, selector: GatewaySelector) -> Result<()> {
        Ok(self
            .send_and_wait(VpnServiceCommand::AddExcludedGatewaySelector, selector)
            .await?
            .map_err(NymVpnServiceCommandInnerError::SetExcludedGatewaySelectorsError)?)
    }

    pub async fn remove_excluded_gateway_selector(&self, selector: GatewaySelector) -> Result<()> {
        Ok(self
            .send_and_wait(VpnServiceCommand::RemoveExcludedGatewaySelector, selector)
            .await?
            .map_err(NymVpnServiceCommandInnerError::SetExcludedGatewaySelectorsError)?)
    }

    pub async fn get_excluded_gateway_selectors(&self) -> Result<ExcludedGatewaySelectors> {
        let excluded_gateway_selectors = self
            .send_and_wait(VpnServiceCommand::GetExcludedGatewaySelectors, ())
            .await?;
        Ok(excluded_gateway_selectors)
    }
}

#[cfg(target_os = "android")]
#[uniffi::export(async_runtime = "tokio")]
impl NymVpnServiceCommandSender {
    /// Authenticates the user, so that keys requiring user presence can be used without
    /// prompting until `lock_keychain()` is called. `reason` is shown to the user.
    pub async fn unlock_keychain(&self, reason: String) -> Result<(), SecureEnclaveError> {
        self.send_and_wait(VpnServiceCommand::UnlockKeychain, reason)
            .await
            .map_err(|err| SecureEnclaveError::Other(err.to_string()))?
    }

    /// Revokes the authentication obtained with `unlock_keychain()`.
    pub async fn lock_keychain(&self) -> Result<(), SecureEnclaveError> {
        self.send_and_wait(VpnServiceCommand::LockKeychain, ())
            .await
            .map_err(|err| SecureEnclaveError::Other(err.to_string()))?
    }
}
