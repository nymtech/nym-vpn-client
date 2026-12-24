// Copyright 2024 - Nym Technologies SA <contact@nymtech.net>
// SPDX-License-Identifier: GPL-3.0-only

use std::{
    collections::{HashMap, HashSet},
    fmt,
    net::IpAddr,
};

use crate::{error::VpnApiClientError, network_compatibility::NetworkCompatibility};
use itertools::Itertools;
use nym_contracts_common::Percent;
use nym_credential_proxy_requests::api::v1::ticketbook::models::TicketbookWalletSharesResponse;
pub use nym_credential_proxy_requests::api::v1::ticketbook::models::UpgradeModeAttestation;
use nym_validator_client::models::described::type_translation::LewesProtocolDetailsV1;
use serde::{Deserialize, Serialize};
use time::{OffsetDateTime, UtcDateTime, format_description::well_known::Iso8601};

const MAX_PROBE_RESULT_AGE_MINUTES: i64 = 60;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct NymVpnRegisterAccountResponse {
    pub created_on_utc: String,
    pub last_updated_utc: String,
    pub account_addr: String,
    pub status: NymVpnRegisterAccountStatusResponse,
    pub account_token: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum NymVpnRegisterAccountStatusResponse {
    Active,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct NymVpnAccountResponse {
    pub created_on_utc: String,
    pub last_updated_utc: String,
    pub account_addr: String,
    pub status: NymVpnAccountStatusResponse,
    pub canonical_account_addr: Option<String>,
    pub auth_methods: Vec<NymVpnAccountAuthMethodResponse>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq, strum_macros::Display)]
#[serde(rename_all = "snake_case")]
pub enum NymVpnAccountStatusResponse {
    Active,
    Inactive,
    DeleteMe,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub struct NymVpnAccountAuthMethodResponse {
    pub id: String,
    pub pubkey: String,
    pub kind: String,
    pub label: String,
    pub status: NymVpnAccountStatusResponse,
    pub created: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct NymVpnAccountSummaryResponse {
    pub account: NymVpnAccountResponse,
    pub subscription: NymVpnAccountSummarySubscription,
    pub devices: NymVpnAccountSummaryDevices,
    pub fair_usage: NymVpnAccountSummaryFairUsage,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct NymVpnAccountSummaryWithDeviceResponse {
    #[serde(flatten)]
    pub account_summary: NymVpnAccountSummaryResponse,
    pub active_device: Option<NymVpnDevice>,
}

impl NymVpnAccountSummaryWithDeviceResponse {
    pub fn account_active(&self) -> bool {
        self.account_summary.account.status == NymVpnAccountStatusResponse::Active
    }

    pub fn subscription_active(&self) -> bool {
        self.account_summary.subscription.is_active
    }

    pub fn subscription_pending(&self) -> bool {
        !self.account_summary.subscription.is_active
            && self.account_summary.subscription.pending.is_some()
    }

    pub fn bandwidth_limit(&self) -> u64 {
        self.account_summary.fair_usage.limitGB
    }

    pub fn used_bandwidth(&self) -> u64 {
        self.account_summary.fair_usage.usedGB
    }

    pub fn remaining_devices(&self) -> u64 {
        self.account_summary.devices.remaining
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct NymVpnAccountSummarySubscription {
    pub is_active: bool,
    pub active: Option<NymVpnSubscription>,
    pub pending: Option<NymVpnSubscription>,
    #[serde(default)]
    pub is_stacked: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct NymVpnAccountSummaryDevices {
    pub active: u64,
    pub max: u64,
    pub remaining: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[allow(non_snake_case)]
// These fields have the substring 'GB' in them, meaning we can't use `rename_all = "camelCase"`
// like for the other structs
pub struct NymVpnAccountSummaryFairUsage {
    pub usedGB: u64,
    pub limitGB: u64,
    pub resetsOnUtc: Option<String>,
    // Absent in older API responses - treat as false (data available) during rollout.
    #[serde(default, rename = "dataUnavailable")]
    pub data_unavailable: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct NymVpnCanonicalAccountIdentityResponse {
    pub canonical_account_addr: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct NymVpnHealthResponse {
    pub status: String,
    #[serde(with = "time::serde::rfc3339")]
    pub timestamp_utc: OffsetDateTime,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct NymVpnDevice {
    pub created_on_utc: String,
    pub last_updated_utc: String,
    pub device_identity_key: String,
    pub status: NymVpnDeviceStatus,
}

#[derive(Copy, Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum NymVpnDeviceStatus {
    Active,
    Inactive,
    DeleteMe,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct NymVpnDevicesResponse {
    pub total_items: u64,
    pub page: u64,
    pub page_size: u64,
    pub items: Vec<NymVpnDevice>,
}

impl fmt::Display for NymVpnDevicesResponse {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}",
            self.items
                .iter()
                .format_with(", ", |item, f| f(&format_args!("{item:?}")))
        )
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct NymVpnRefundsResponse {
    pub total_items: u64,
    pub page: u64,
    pub page_size: u64,
    pub items: Vec<NymVpnRefund>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct NymVpnRefund {
    pub created_on_utc: String,
    pub last_updated_utc: String,
    pub subscription_invoice: String,
    pub status: NymVpnRefundStatus,
    pub user_reason: NymVpnRefundUserReason,
    pub data: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum NymVpnRefundStatus {
    Pending,
    Complete,
    Rejected,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum NymVpnRefundUserReason {
    SubscriptionInError,
    PoorPerformance,
    Other,
}

// Legacy type, because the blinded_shares response for the POST seems to be different than the GET
// Remove once it's not needed anymore
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct NymVpnZkNymPost {
    pub created_on_utc: String,
    pub last_updated_utc: String,
    pub id: String,
    pub ticketbook_type: String,
    pub valid_until_utc: String,
    pub valid_from_utc: String,
    pub issued_bandwidth_in_gb: f64,
    pub blinded_shares: Option<Vec<Option<TicketbookWalletSharesResponse>>>,
    pub status: NymVpnZkNymStatus,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct UpgradeModeResponseData {
    pub upgrade_mode_attestation: UpgradeModeAttestation,
    pub upgrade_mode_jwt: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct NymVpnZkNym {
    pub created_on_utc: String,
    pub last_updated_utc: String,
    pub id: String,
    pub ticketbook_type: String,
    pub valid_until_utc: String,
    pub valid_from_utc: String,
    pub issued_bandwidth_in_gb: f64,
    pub blinded_shares: Option<TicketbookWalletSharesResponse>,
    pub status: NymVpnZkNymStatus,
    pub upgrade_mode: Option<UpgradeModeResponseData>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq, strum::Display)]
#[serde(rename_all = "snake_case")]
pub enum NymVpnZkNymStatus {
    Pending,
    Active,
    Revoking,
    Revoked,
    Error,
    UpgradeMode,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NymVpnZkNymResponse {
    pub total_items: u64,
    pub page: u64,
    pub page_size: u64,
    pub items: Vec<NymVpnZkNym>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct NymVpnSubscription {
    pub created_on_utc: String,
    pub last_updated_utc: String,
    pub id: String,
    pub valid_until_utc: String,
    pub valid_from_utc: String,
    pub status: NymVpnSubscriptionStatus,
    pub kind: NymVpnSubscriptionKind,
    #[serde(default, rename = "isRecurring")]
    pub is_recurring: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum NymVpnSubscriptionStatus {
    Pending,
    Complete,
    Active,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum NymVpnSubscriptionKind {
    OneMonth,
    OneYear,
    TwoYears,
    Freepass,
    SixMonths,
    #[serde(untagged)]
    Other(String),
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct NymVpnSubscriptionResponse {
    pub is_subscription_active: bool,
    pub subscription: Option<NymVpnSubscription>,
    /// The API declares this field as optional and spells it `remainingAllowanceInGB`;
    /// Populated conditionally.
    #[serde(default, alias = "remainingAllowanceInGB")]
    pub remaining_allowance_in_gb: Option<f64>,
    /// Whether the account may be offered a free trial. Only `Some(true)` means a trial can be
    /// offered; `Some(false)` and `None` (older API versions) both mean no trial.
    #[serde(default)]
    pub trial_eligible: Option<bool>,
}

/// Response of `POST account/{id}/subscription/apple/intro-offer-eligibility`.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AppleIntroOfferEligibilityResponse {
    /// Whether the account may be offered a free trial, by the same account rule as
    /// `NymVpnSubscriptionResponse::trial_eligible`.
    pub trial_eligible: bool,
    /// Present only when `trial_eligible` is `false`: an ES256 JWS with
    /// `allowIntroductoryOffer: false` for StoreKit's `introductoryOfferEligibility` purchase
    /// option. `None` for an eligible account, which leaves the decision to Apple's own rule.
    pub compact_jws: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct NymVpnSubscriptionsResponse {
    pub total_items: u64,
    pub page: u64,
    pub page_size: u64,
    pub items: Vec<NymVpnSubscription>,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct NymVpnUsagesResponse {
    pub total_items: u64,
    pub page: u64,
    pub page_size: u64,
    pub items: Vec<NymVpnUsage>,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
pub struct NymVpnUsage {
    pub created_on_utc: String,
    pub last_updated_utc: String,
    pub id: String,
    pub subscription_id: String,
    pub valid_until_utc: String,
    pub valid_from_utc: String,
    pub bandwidth_allowance_gb: f64,
    pub bandwidth_used_gb: f64,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct NymDirectoryGatewaysResponse(Vec<NymDirectoryGateway>);

impl NymDirectoryGatewaysResponse {
    pub fn into_inner(self) -> Vec<NymDirectoryGateway> {
        self.0
    }
}

impl IntoIterator for NymDirectoryGatewaysResponse {
    type Item = NymDirectoryGateway;
    type IntoIter = std::vec::IntoIter<Self::Item>;

    fn into_iter(self) -> Self::IntoIter {
        self.0.into_iter()
    }
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ScoreValue {
    Offline,
    Low,
    Medium,
    High,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct DVpnGatewayPerformance {
    pub last_updated_utc: String,
    pub score: ScoreValue,
    pub mixnet_score: ScoreValue,
    pub load: ScoreValue,
    pub uptime_percentage_last_24_hours: f32,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct NodeStaking {
    // delegations + bond
    pub total_stake: u128,
    pub total_delegations: u128,
    pub total_bond: u128,
    // number of delegations
    pub delegations: usize,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct NodeFamily {
    pub id: u32,
    pub name: String,
    pub description: String,
    // in unym
    pub family_stake: u128,
    pub members: usize,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct NymDirectoryGateway {
    pub identity_key: String,
    pub name: String,
    pub description: Option<String>,
    pub ip_packet_router: Option<IpPacketRouter>,
    pub authenticator: Option<Authenticator>,
    pub location: Location,
    pub last_probe: Option<Probe>,
    pub ip_addresses: Vec<IpAddr>,
    pub mix_port: u16,
    pub role: Role,
    pub entry: EntryInformation,
    pub bridges: Option<BridgeInformation>,
    // The performance data here originates from the nym-api, and is effectively mixnet performance
    // at the time of writing this
    pub performance: Percent,
    // Node performance information needed by the NymVPN UI / Explorer to show more information
    // about the node in a user-friendly way
    pub performance_v2: Option<DVpnGatewayPerformance>,
    pub build_information: Option<BuildInformation>,
    pub lewes_protocol_details: Option<LewesProtocolDetailsV1>,
    pub staking_data: Option<NodeStaking>,
    pub family_data: Option<NodeFamily>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct EntryInformation {
    pub hostname: Option<String>,
    pub ws_port: u16,
    pub wss_port: Option<u16>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct UxScore {
    pub max_score: u8,
    pub current_score: u8,
    pub color: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct IpPacketRouter {
    pub address: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Authenticator {
    pub address: String,
}

pub use nym_bridges_types::{
    ClientConfig as BridgeParameters, PersistedClientConfig as BridgeInformation,
    quic::ClientOptions as QuicClientOptions, ssh::ClientOptions as SshClientOptions,
    tls::ClientOptions as TlsClientOptions,
};

#[derive(Debug, Clone, Deserialize, Serialize)]
pub enum Role {
    // a properly active mixnode
    Mixnode {
        layer: u8,
    },

    #[serde(alias = "entry", alias = "gateway")]
    EntryGateway,

    #[serde(alias = "exit")]
    ExitGateway,

    // equivalent of node that's in rewarded set but not in the inactive set
    Standby,

    Inactive,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct BuildInformation {
    pub build_version: String,
    pub commit_branch: String,
    pub commit_sha: String,
}

impl NymDirectoryGateway {
    pub fn is_fully_operational_entry(&self) -> bool {
        self.last_probe
            .as_ref()
            .map(|probe| probe.is_fully_operational_entry())
            .unwrap_or(false)
    }

    pub fn is_fully_operational_exit(&self) -> bool {
        self.last_probe
            .as_ref()
            .map(|probe| probe.is_fully_operational_exit())
            .unwrap_or(false)
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum AsnKind {
    Residential,
    Other,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Asn {
    pub asn: String,
    pub name: String,
    pub route: String,
    pub kind: AsnKind,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Location {
    pub two_letter_iso_country_code: String,
    pub latitude: f64,
    pub longitude: f64,

    pub city: String,
    pub region: String,

    pub asn: Option<Asn>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Probe {
    pub last_updated_utc: String,
    pub outcome: ProbeOutcome,
}

impl Probe {
    pub fn is_fully_operational_entry(&self) -> bool {
        self.is_recently_updated() && self.outcome.is_fully_operational_entry()
    }

    pub fn is_fully_operational_exit(&self) -> bool {
        self.is_recently_updated() && self.outcome.is_fully_operational_exit()
    }

    fn is_recently_updated(&self) -> bool {
        UtcDateTime::parse(&self.last_updated_utc, &Iso8601::DEFAULT)
            .map(|last_updated| {
                let now = UtcDateTime::now();
                let duration = now - last_updated;

                duration.whole_minutes() < MAX_PROBE_RESULT_AGE_MINUTES
            })
            .unwrap_or_default()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProbeOutcome {
    pub as_entry: Entry,
    pub as_exit: Option<Exit>,
    pub wg: Option<WgProbeResults>,
    pub socks5: Option<Socks5>,
    pub lp: Option<Lp>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Socks5 {
    pub can_proxy_https: bool,
    pub score: Option<ScoreValue>,
    pub errors: Option<Vec<String>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Lp {
    pub can_connect: bool,
    pub can_handshake: bool,
    pub can_register: bool,
    pub error: Option<String>,
}

impl ProbeOutcome {
    pub fn is_fully_operational_entry(&self) -> bool {
        self.as_entry.can_connect && self.as_entry.can_route
    }

    pub fn is_fully_operational_exit(&self) -> bool {
        self.as_entry.can_connect
            && self.as_entry.can_route
            && self.as_exit.as_ref().is_some_and(|exit| {
                exit.can_connect
                    && exit.can_route_ip_v4
                    && exit.can_route_ip_external_v4
                    && exit.can_route_ip_v6
                    && exit.can_route_ip_external_v6
            })
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Entry {
    pub can_connect: bool,
    pub can_route: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Exit {
    pub can_connect: bool,
    pub can_route_ip_v4: bool,
    pub can_route_ip_external_v4: bool,
    pub can_route_ip_v6: bool,
    pub can_route_ip_external_v6: bool,
    pub socks5: Option<Socks5>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename = "wg")]
pub struct WgProbeResults {
    pub can_register: bool,
    pub can_handshake: bool,
    pub can_resolve_dns: bool,
    #[serde(default)]
    pub can_query_metadata_v4: Option<bool>,
    pub ping_hosts_performance: f32,
    pub ping_ips_performance: f32,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct NymDirectoryGatewayCountriesResponse(Vec<NymDirectoryCountry>);

impl NymDirectoryGatewayCountriesResponse {
    pub fn into_inner(self) -> Vec<NymDirectoryCountry> {
        self.0
    }
}

impl IntoIterator for NymDirectoryGatewayCountriesResponse {
    type Item = NymDirectoryCountry;
    type IntoIter = std::vec::IntoIter<Self::Item>;

    fn into_iter(self) -> Self::IntoIter {
        self.0.into_iter()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NymDirectoryCountry(String);

impl NymDirectoryCountry {
    pub fn iso_code(&self) -> &str {
        &self.0
    }

    pub fn into_string(self) -> String {
        self.0
    }
}

impl From<String> for NymDirectoryCountry {
    fn from(s: String) -> Self {
        Self(s)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct NymErrorResponse {
    pub message: String,
    pub message_id: Option<String>,
    pub code_reference_id: Option<String>,
    pub status: String,
}

impl NymErrorResponse {
    /// The request was valid, but the account was never registered with the API. Distinct from
    /// "Account is not active", which is a banned or deleted account.
    // TODO: match on `code_reference_id` once the API assigns one to this error; the message
    // string is not a stable contract.
    pub fn is_account_not_found(&self) -> bool {
        self.status == "access_denied" && self.message == "Account not found"
    }

    pub fn is_freepass_invalid(&self) -> bool {
        self.has_message_id(&[
            "nym-vpn-website.public-api.redeem-freepass.invalid",
            "nym-vpn-website.public-api.apply-freepass.invalid-code",
        ])
    }

    pub fn is_freepass_already_redeemed(&self) -> bool {
        self.has_message_id(&[
            "nym-vpn-website.public-api.redeem-freepass.already-redeemed",
            "nym-vpn-website.public-api.apply-freepass.already-redeemed",
        ])
    }

    pub fn is_recurring_subscription_active(&self) -> bool {
        self.has_message_id(&[
            "nym-vpn-website.public-api.create-subscription.subscription-already-exists",
        ])
    }

    /// The device is not registered with the account.
    pub fn is_device_not_found(&self) -> bool {
        self.message_id.as_deref() == Some("nym-vpn-website.public-api.device.not-found")
    }

    // Each error type shares one message ID; its `code_reference_id` differs per code path.
    fn has_message_id(&self, ids: &[&str]) -> bool {
        self.message_id
            .as_deref()
            .is_some_and(|message_id| ids.contains(&message_id))
    }
}

impl fmt::Display for NymErrorResponse {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let fields = [
            Some(format!("message: {}", self.message)),
            self.message_id
                .as_deref()
                .map(|x| format!("message_id: {x}")),
            self.code_reference_id
                .as_deref()
                .map(|x| format!("code_reference_id: {x}")),
            Some(format!("status: {}", self.status)),
        ]
        .iter()
        .filter_map(|x| x.clone())
        .collect::<Vec<_>>();
        write!(f, "{}", fields.join(", "))
    }
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UnexpectedError {
    pub message: String,
}

impl fmt::Display for UnexpectedError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.message)
    }
}

#[derive(Debug, Serialize, Deserialize)]
pub struct StatusOk {
    pub status: String,
}

impl fmt::Display for StatusOk {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.status)
    }
}

pub fn extract_error_response(err: &VpnApiClientError) -> Option<NymErrorResponse> {
    // Try to extract the HttpClientError and parse structured error response
    if let Some(nym_http_api_client::HttpClientError::EndpointFailure { error, .. }) =
        err.http_client_error()
    {
        // Try to parse the error string as NymErrorResponse
        if let Ok(parsed) = serde_json::from_str::<NymErrorResponse>(error) {
            return Some(parsed);
        }
    }
    None
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize, PartialEq, Eq)]
pub struct ApiUrl {
    pub url: String,
    pub fronts: Option<Vec<String>>,
}

// The response type we fetch from the discovery endpoint
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct NymWellknownDiscoveryItemResponse {
    pub network_name: String,
    pub account_management: Option<AccountManagementResponse>,
    pub feature_flags: Option<serde_json::Value>,
    pub system_messages: Option<Vec<SystemMessageResponse>>,
    pub system_configuration: Option<SystemConfigurationResponse>,
    pub networking: Option<nym_network_defaults::v2::NetworkingSpecifics>,
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize, PartialEq, Eq)]
pub struct AccountManagementResponse {
    pub url: String,
    pub paths: AccountManagementPathsResponse,
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize, PartialEq, Eq)]
pub struct AccountManagementPathsResponse {
    pub sign_up: String,
    pub sign_in: String,
    pub account: String,
    pub privy: AccountManagementPrivyPathsResponse,
    pub autologin: AccountManagementAutologinPathsResponse,
    pub pricing: String,
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize, PartialEq, Eq)]
pub struct AccountManagementAutologinPathsResponse {
    pub mobile: String,
    pub desktop: String,
    pub web: String,
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize, PartialEq, Eq)]
pub struct AccountManagementPrivyPathsResponse {
    pub mobile: String,
    pub desktop: String,
    pub web: String,
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SystemMessageResponse {
    pub name: String,
    pub display_from: String,
    pub display_until: String,
    pub message: String,
    pub properties: serde_json::Value,
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize, PartialEq, Eq)]
pub struct SystemConfigurationResponse {
    pub mix_thresholds: ScoreThresholdsResponse,
    pub wg_thresholds: ScoreThresholdsResponse,
    pub statistics_api: Option<String>,
    pub min_supported_app_versions: Option<NetworkCompatibility>,
    #[serde(default)]
    pub app_update_policy: String,
    // Per-platform overrides of `app_update_policy`, keyed by platform (android, ios, macos, tauri).
    #[serde(default)]
    pub app_update_policies: HashMap<String, String>,
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize, PartialEq, Eq)]
pub struct NetworkCompatibilityResponse {
    pub core: String,
    pub macos: String,
    pub ios: String,
    pub tauri: String,
    pub android: String,
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize, PartialEq, Eq)]
pub struct ScoreThresholdsResponse {
    pub high: u8,
    pub medium: u8,
    pub low: u8,
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct NymWellknownDiscoveryItem {
    pub network_name: String,
    pub nym_api_url: String,
    pub nym_vpn_api_url: String,
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct NymUserGeoIpLocationResponse {
    pub ip: String,
    pub location: Location,
}

pub type RegisteredNetworksResponse = HashSet<String>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nym_vpn_zk_nym_upgrade_mode_response_parsing() {
        let raw_response = r#"{"id":"dj2e1yzc9jj9s8n","status":"upgrade_mode","ticketbook_type":"v1-mixnet-entry","last_updated_utc":"2025-11-13 15:40:31.166Z","created_on_utc":"2025-11-13 15:40:30.921Z","valid_until_utc":"2025-11-13 23:00:00.000Z","valid_from_utc":"2025-11-13 15:40:30.916Z","issued_bandwidth_in_gb":25,"upgrade_mode":{"upgrade_mode_attestation":{"attester_public_key":"6sfL7xcCzmcsxA1uXtnExcpA7KWypCcsUbs7SzUADxng","authorised_jwt_issuers":["Ddfd2WDCWbW28hmrrGV24GxQxBuGmg1Ra41k3TGn3B4Z"],"signature":"3UR5cL9XzDCFVHt9WVmJ4KemcftbfpCa63TBa9wd6w5dW4uq7u4BwS5UsBfwMB49StH5wDCbSpN1borZbfMnitxn","starting_time":"2025-11-10T09:15:18.967542Z","type":"upgrade_mode"},"upgrade_mode_jwt":"eyJhbGciOiJFZERTQSIsInR5cCI6IkpXVCIsImp3ayI6IkRkZmQyV0RDV2JXMjhobXJyR1YyNEd4UXhCdUdtZzFSYTQxazNUR24zQjRaIn0.eyJpYXQiOjE3NjMwNDc5NzYsImV4cCI6MTc2MzA1MTU3NiwibmJmIjoxNzYzMDQ3OTc2LCJpc3MiOiJueW0tY3JlZGVudGlhbC1wcm94eSIsIm5vbmNlIjoiR2ZtYzJYY2c2NUdkc0JaOWJ3RFg2OGxONmNfR2V5NUwiLCJ0eXBlIjoidXBncmFkZV9tb2RlIiwic3RhcnRpbmdfdGltZSI6IjIwMjUtMTEtMTBUMDk6MTU6MTguOTY3NTQyWiIsImF0dGVzdGVyX3B1YmxpY19rZXkiOiI2c2ZMN3hjQ3ptY3N4QTF1WHRuRXhjcEE3S1d5cENjc1ViczdTelVBRHhuZyIsImF1dGhvcmlzZWRfand0X2lzc3VlcnMiOlsiRGRmZDJXRENXYlcyOGhtcnJHVjI0R3hReEJ1R21nMVJhNDFrM1RHbjNCNFoiXSwic2lnbmF0dXJlIjoiM1VSNWNMOVh6RENGVkh0OVdWbUo0S2VtY2Z0YmZwQ2E2M1RCYTl3ZDZ3NWRXNHVxN3U0QndTNVVzQmZ3TUI0OVN0SDV3RENiU3BOMWJvclpiZk1uaXR4biJ9.u66O2q-xoEMtyr-6OBEKL8BEdhoo6xLo6dHkVxDmzB3I6CZ1pFIwzgZUKNA5DT_O6bFzcLv8DyLmOuzdAe-lDw"}}"#;
        let res = serde_json::from_str::<NymVpnZkNym>(raw_response);
        assert!(res.is_ok());
    }

    // The bodies below are the exact shapes the VPN API's `subscription/active` route returns
    // (see its route tests). It never sends a remaining allowance field.

    #[test]
    fn nym_vpn_subscription_response_fresh_account() {
        let raw = r#"{"isSubscriptionActive":false,"trialEligible":true}"#;
        let res = serde_json::from_str::<NymVpnSubscriptionResponse>(raw).unwrap();
        assert!(!res.is_subscription_active);
        assert_eq!(res.subscription, None);
        assert_eq!(res.remaining_allowance_in_gb, None);
        assert_eq!(res.trial_eligible, Some(true));
    }

    #[test]
    fn nym_vpn_subscription_response_account_with_history() {
        let raw = r#"{"isSubscriptionActive":false,"trialEligible":false}"#;
        let res = serde_json::from_str::<NymVpnSubscriptionResponse>(raw).unwrap();
        assert!(!res.is_subscription_active);
        assert_eq!(res.trial_eligible, Some(false));
    }

    #[test]
    fn nym_vpn_subscription_response_active_subscription() {
        let raw = r#"{"isSubscriptionActive":true,"subscription":{"id":"sub_1","kind":"one_year","status":"complete","isRecurring":true,"isTrialing":true,"is_freepass_period":false,"valid_from_utc":"2026-10-01 00:00:00.000Z","valid_until_utc":"2027-10-01 00:00:00.000Z","created_on_utc":"2026-10-01 00:00:00.000Z","last_updated_utc":"2026-10-01 00:00:00.000Z"},"trialEligible":false}"#;
        let res = serde_json::from_str::<NymVpnSubscriptionResponse>(raw).unwrap();
        assert!(res.is_subscription_active);
        let subscription = res.subscription.unwrap();
        assert_eq!(subscription.id, "sub_1");
        assert_eq!(subscription.kind, NymVpnSubscriptionKind::OneYear);
        assert!(subscription.is_recurring);
        assert_eq!(res.trial_eligible, Some(false));
    }

    #[test]
    fn nym_vpn_subscription_response_older_api_without_trial_eligible() {
        let raw = r#"{"isSubscriptionActive":false}"#;
        let res = serde_json::from_str::<NymVpnSubscriptionResponse>(raw).unwrap();
        assert_eq!(res.trial_eligible, None);
    }

    #[test]
    fn nym_vpn_subscription_response_remaining_allowance_accepts_both_spellings() {
        let raw = r#"{"isSubscriptionActive":false,"remainingAllowanceInGB":2.5}"#;
        let res = serde_json::from_str::<NymVpnSubscriptionResponse>(raw).unwrap();
        assert_eq!(res.remaining_allowance_in_gb, Some(2.5));

        let raw = r#"{"isSubscriptionActive":false,"remainingAllowanceInGb":2.5}"#;
        let res = serde_json::from_str::<NymVpnSubscriptionResponse>(raw).unwrap();
        assert_eq!(res.remaining_allowance_in_gb, Some(2.5));
    }

    // The bodies below are the exact shapes the VPN API's
    // `subscription/apple/intro-offer-eligibility` route returns (see its route tests).

    #[test]
    fn apple_intro_offer_eligibility_response_eligible_account() {
        let raw = r#"{"trialEligible":true,"compactJws":null}"#;
        let res = serde_json::from_str::<AppleIntroOfferEligibilityResponse>(raw).unwrap();
        assert!(res.trial_eligible);
        assert_eq!(res.compact_jws, None);
    }

    #[test]
    fn apple_intro_offer_eligibility_response_ineligible_account() {
        let raw = r#"{"trialEligible":false,"compactJws":"eyJhbGciOiJFUzI1NiJ9.e30.sig"}"#;
        let res = serde_json::from_str::<AppleIntroOfferEligibilityResponse>(raw).unwrap();
        assert!(!res.trial_eligible);
        assert_eq!(
            res.compact_jws.as_deref(),
            Some("eyJhbGciOiJFUzI1NiJ9.e30.sig")
        );
    }

    #[test]
    fn nym_error_response_account_not_found() {
        let parse = |raw: &str| serde_json::from_str::<NymErrorResponse>(raw).unwrap();

        assert!(
            parse(r#"{"status":"access_denied","message":"Account not found"}"#)
                .is_account_not_found()
        );
        assert!(
            !parse(r#"{"status":"access_denied","message":"Account is not active"}"#)
                .is_account_not_found()
        );
    }

    #[test]
    fn nym_error_response_device_not_found() {
        let parse = |raw: &str| serde_json::from_str::<NymErrorResponse>(raw).unwrap();

        assert!(
            parse(
                r#"{"status":"access_denied","message":"Device not found","messageId":"nym-vpn-website.public-api.device.not-found"}"#
            )
            .is_device_not_found()
        );
        assert!(
            !parse(r#"{"status":"access_denied","message":"Device not found"}"#)
                .is_device_not_found()
        );
        assert!(
            !parse(r#"{"status":"access_denied","message":"Account not found"}"#)
                .is_device_not_found()
        );
    }

    #[test]
    fn nym_vpn_subscription_kind_parsing() {
        let parse = |raw: &str| {
            serde_json::from_str::<NymVpnSubscriptionKind>(&format!("\"{raw}\"")).unwrap()
        };
        assert_eq!(parse("one_month"), NymVpnSubscriptionKind::OneMonth);
        assert_eq!(parse("six_months"), NymVpnSubscriptionKind::SixMonths);
        assert_eq!(parse("two_years"), NymVpnSubscriptionKind::TwoYears);
        assert_eq!(parse("freepass"), NymVpnSubscriptionKind::Freepass);
        assert_eq!(
            parse("nine_months"),
            NymVpnSubscriptionKind::Other("nine_months".to_string())
        );
        assert_eq!(
            serde_json::to_string(&NymVpnSubscriptionKind::SixMonths).unwrap(),
            "\"six_months\""
        );
    }
}
