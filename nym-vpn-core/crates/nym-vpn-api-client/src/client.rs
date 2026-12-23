// Copyright 2024 - Nym Technologies SA <contact@nymtech.net>
// SPDX-License-Identifier: GPL-3.0-only

use std::{sync::Arc, time::Duration};

use futures::TryFutureExt;
use nym_credential_proxy_requests::api::v1::ticketbook::models::{
    AggregatedCoinIndicesSignaturesResponse, AggregatedExpirationDateSignaturesResponse,
    MasterVerificationKeyResponse, PartialVerificationKeysResponse,
};
use nym_http_api_client::{
    ApiClient, ApiClientCore, Client, HttpClientError, MANAGED_MARKER_HEADER, NO_PARAMS, Params,
    PathSegments, RetryStrategy, Url, UserAgent,
    reqwest::{
        RequestBuilder, Response,
        header::{DATE, HeaderMap},
    },
};
use nym_qr_pairing_requests::{
    NymVpnGetPairingSecretResponse, NymVpnPairingCheckResponse, NymVpnPairingResponse,
    PairAccountRequestBody, PairingCheckRequestBody, PairingConfirmPinRequestBody,
    SharePairSecretBody, TryToGetSecretRequestBody, TryToPairRequestBody,
};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use time::{
    Date, OffsetDateTime,
    format_description::{BorrowedFormatItem, well_known::Rfc2822},
};
use tokio::sync::Mutex;

use crate::{
    api_urls_to_urls,
    error::{Result, VpnApiClientError},
    fronted_http_client,
    jwt::Jwt,
    request::{
        AccountKind, AppleIntroOfferEligibilityRequestBody, ApplyFreepassRequestBody,
        CreateAndroidAccountRequestBody, CreateAppleAccountRequestBody, CreateSubscriptionKind,
        CreateSubscriptionRequestBody, LinkAccountRequestBody, RedeemFreepassRequestBody,
        RegisterDeviceRequestBody, RequestZkNymRequestBody, UpdateDeviceRequestBody,
        UpdateDeviceRequestStatus,
    },
    response::{
        AppleIntroOfferEligibilityResponse, NymDirectoryGatewayCountriesResponse,
        NymDirectoryGatewaysResponse, NymUserGeoIpLocationResponse, NymVpnAccountResponse,
        NymVpnAccountSummaryResponse, NymVpnAccountSummaryWithDeviceResponse,
        NymVpnCanonicalAccountIdentityResponse, NymVpnDevice, NymVpnDevicesResponse,
        NymVpnHealthResponse, NymVpnRegisterAccountResponse, NymVpnSubscription,
        NymVpnSubscriptionResponse, NymVpnSubscriptionsResponse, NymVpnUsagesResponse, NymVpnZkNym,
        NymVpnZkNymPost, NymVpnZkNymResponse, NymWellknownDiscoveryItem, StatusOk,
    },
    routes,
    skew_manager::{RemoteTimeProvider, SkewManager},
    types::{
        AccountSigner, Device, DeviceStatus, GatewayMinPerformance, GatewayType, Platform,
        VpnApiTime,
    },
};

const RFC_3339_DATE: &[BorrowedFormatItem<'static>] =
    time::macros::format_description!("[year]-[month]-[day]");

const DEVICE_AUTHORIZATION_HEADER: &str = "x-device-authorization";

// GET requests can unfortunately take a long time over the mixnet
pub(crate) const NYM_VPN_API_TIMEOUT: Duration = Duration::from_secs(30);

/// Whether a request that failed with a JWT error should be retried after
/// synchronizing with the remote time.
#[derive(Clone, Copy, Debug)]
enum RemoteTimeRetry {
    /// Synchronization succeeded: retry the request, using the remote time
    /// override, or the local time when `None` (clocks are aligned).
    Retry(Option<VpnApiTime>),
    /// The remote time could not be determined: keep the original error.
    GiveUp,
}

#[derive(Clone, Debug)]
pub struct VpnApiClient {
    inner: Client,
    skew_manager: SkewManager,
}

impl AsRef<Client> for VpnApiClient {
    fn as_ref(&self) -> &Client {
        &self.inner
    }
}

impl AsMut<Client> for VpnApiClient {
    fn as_mut(&mut self) -> &mut Client {
        &mut self.inner
    }
}

impl VpnApiClient {
    /// Builds a `RemoteTimeProvider` that queries this VPN API's health endpoint, over its own
    /// dedicated HTTP client. Useful for constructing a `SkewManager` before any `VpnApiClient`
    /// exists, so it can be shared (injected via `new`/`from_network`) rather than owned solely
    /// by the client.
    pub fn health_endpoint_time_provider(
        urls: Vec<Url>,
        user_agent: Option<UserAgent>,
    ) -> Result<impl RemoteTimeProvider + Send + Sync + 'static> {
        let inner = fronted_http_client(urls, user_agent, Some(NYM_VPN_API_TIMEOUT))?;
        Ok(VpnApiRemoteTimeProvider::new(inner))
    }

    pub fn new(urls: Vec<Url>, user_agent: Option<UserAgent>) -> Result<Self> {
        let inner = vpn_api_http_client(urls.clone(), user_agent.clone())?;

        let skew_manager = SkewManager::new(VpnApiRemoteTimeProvider::new(inner.clone()));

        Ok(Self {
            inner,
            skew_manager,
        })
    }

    #[cfg(feature = "network-defaults")]
    pub async fn from_network(
        network: &nym_network_defaults::v2::NymNetworkDetails,
        user_agent: Option<UserAgent>,
    ) -> Result<Self> {
        let api_urls = network.nym_vpn_api_urls();
        if api_urls.is_empty() {
            return Err(HttpClientError::NoUrlsProvided.into());
        }

        let urls = api_urls_to_urls(&api_urls)?;

        let inner = vpn_api_http_client(urls.clone(), user_agent.clone())?;

        let skew_manager = SkewManager::new(VpnApiRemoteTimeProvider::new(inner.clone()));

        Ok(Self {
            inner,
            skew_manager,
        })
    }

    pub fn with_skew_manager(mut self, skew_manager: SkewManager) -> Self {
        self.skew_manager = skew_manager;
        self
    }

    pub fn api_client(&self) -> &impl ApiClient {
        &self.inner
    }

    pub fn current_url(&self) -> &url::Url {
        self.inner.current_url().as_ref()
    }

    pub async fn get_remote_time(&self) -> Result<VpnApiTime> {
        self.skew_manager.get_remote_time().await
    }

    async fn device_time(&self) -> OffsetDateTime {
        self.skew_manager.device_time()
    }

    async fn remote_time_for_retry(
        &self,
        headers: &HeaderMap,
        time_before: OffsetDateTime,
        time_after: OffsetDateTime,
    ) -> RemoteTimeRetry {
        if let Some(remote_timestamp) = parse_date_header(headers) {
            match self
                .skew_manager
                .sync_with_response_timestamp(time_before, remote_timestamp, time_after)
                .await
            {
                Ok(jwt) => return RemoteTimeRetry::Retry(jwt),
                Err(err) => {
                    tracing::warn!(
                        "Failed to derive remote time from Date header: {err}. Falling back to fetching remote time"
                    );
                }
            }
        } else {
            tracing::debug!(
                "Response has no usable Date header, falling back to fetching remote time"
            );
        }

        match self.skew_manager.sync_with_remote_time().await {
            Ok(jwt) => RemoteTimeRetry::Retry(jwt),
            Err(err) => {
                tracing::error!("Failed to get remote time: {err}. Not retrying anymore");
                RemoteTimeRetry::GiveUp
            }
        }
    }

    // A read may use every address of the list, a write is sent once.
    fn all_endpoints(&self) -> Client {
        self.inner
            .clone()
            .with_retry_strategy(RetryStrategy::AllEndpoints)
    }

    async fn send(&self, request: RequestBuilder) -> Result<Response, HttpClientError> {
        // never resent: a failure before any answer only moves the next request to the next address
        let (client, request) = request.build_split();
        let mut request = request?;
        request.headers_mut().remove(MANAGED_MARKER_HEADER);
        Ok(client.execute(request).await.inspect_err(|err| {
            if err.is_timeout() || err.is_connect() {
                tracing::warn!(
                    skip_sentry = true,
                    "api address failed before an answer: {err:?}"
                );
                self.inner.maybe_rotate_hosts(err.url().map(Url::from));
            }
        })?)
    }

    // an address that stops sending the body moves the next request on, like one that fails to answer
    async fn parse_response<T: DeserializeOwned>(
        &self,
        response: Response,
    ) -> Result<T, HttpClientError> {
        nym_http_api_client::parse_response(response, false)
            .await
            .inspect_err(|err| {
                if let HttpClientError::ResponseReadFailure { url, .. } = err
                    && err.is_timeout()
                {
                    self.inner.maybe_rotate_hosts(Some(Url::from(&**url)));
                }
            })
    }

    async fn get_query<T>(
        &self,
        path: PathSegments<'_>,
        authorization: Authorization<'_>,
        remote_time: Option<VpnApiTime>,
    ) -> Result<T, HttpClientError>
    where
        T: DeserializeOwned,
    {
        let request = self
            .inner
            .create_get_request(path, NO_PARAMS)?
            .with_authorization(authorization, remote_time);
        let response = self.send(request).await?;
        self.parse_response(response).await
    }

    async fn get_authorized<T>(
        &self,
        path: PathSegments<'_>,
        authorization: Authorization<'_>,
    ) -> Result<T, HttpClientError>
    where
        T: DeserializeOwned,
    {
        self.execute_with_jwt_retry(|remote_time| self.get_query(path, authorization, remote_time))
            .await
    }

    async fn get_json_with_retry<T, K, V>(
        &self,
        path: PathSegments<'_>,
        params: Params<'_, K, V>,
    ) -> Result<T, HttpClientError>
    where
        for<'a> T: Deserialize<'a>,
        K: AsRef<str> + Sync,
        V: AsRef<str> + Sync,
    {
        self.all_endpoints().get_json(path, params).await
    }

    async fn post_query<T, B>(
        &self,
        path: PathSegments<'_>,
        json_body: &B,
        authorization: Authorization<'_>,
        remote_time: Option<VpnApiTime>,
    ) -> Result<T, HttpClientError>
    where
        T: DeserializeOwned,
        B: Serialize,
    {
        let request = self
            .inner
            .create_post_request(path, NO_PARAMS, json_body)?
            .with_authorization(authorization, remote_time);

        let response = self.send(request).await?;
        self.parse_response(response).await
    }

    async fn post_authorized<T, B>(
        &self,
        path: PathSegments<'_>,
        json_body: &B,
        authorization: Authorization<'_>,
    ) -> Result<T, HttpClientError>
    where
        T: DeserializeOwned,
        B: Serialize,
    {
        self.execute_with_jwt_retry(|remote_time| {
            self.post_query(path, json_body, authorization, remote_time)
        })
        .await
    }

    async fn delete_query<T>(
        &self,
        path: PathSegments<'_>,
        authorization: Authorization<'_>,
        remote_time: Option<VpnApiTime>,
    ) -> Result<T, HttpClientError>
    where
        T: DeserializeOwned,
    {
        let request = self
            .inner
            .create_delete_request(path, NO_PARAMS)?
            .with_authorization(authorization, remote_time);
        let response = self.send(request).await?;
        self.parse_response(response).await
    }

    async fn delete_authorized<T>(
        &self,
        path: PathSegments<'_>,
        authorization: Authorization<'_>,
    ) -> Result<T, HttpClientError>
    where
        T: DeserializeOwned,
    {
        self.execute_with_jwt_retry(|remote_time| {
            self.delete_query::<T>(path, authorization, remote_time)
        })
        .await
    }

    async fn patch_query<T, B>(
        &self,
        path: PathSegments<'_>,
        json_body: &B,
        authorization: Authorization<'_>,
        remote_time: Option<VpnApiTime>,
    ) -> Result<T, HttpClientError>
    where
        T: DeserializeOwned,
        B: Serialize,
    {
        let request = self
            .inner
            .create_patch_request(path, NO_PARAMS, json_body)?
            .with_authorization(authorization, remote_time);
        let response = self.send(request).await?;
        self.parse_response(response).await
    }

    async fn patch_authorized<T, B>(
        &self,
        path: PathSegments<'_>,
        json_body: &B,
        authorization: Authorization<'_>,
    ) -> Result<T, HttpClientError>
    where
        T: DeserializeOwned,
        B: Serialize,
    {
        self.execute_with_jwt_retry(|remote_time| {
            self.patch_query(path, json_body, authorization, remote_time)
        })
        .await
    }

    async fn execute_with_jwt_retry<T, F, Fut>(&self, mut query_fn: F) -> Result<T, HttpClientError>
    where
        T: DeserializeOwned,
        F: FnMut(Option<VpnApiTime>) -> Fut,
        Fut: Future<Output = Result<T, HttpClientError>>,
    {
        let jwt = self
            .skew_manager
            .current_remote_time()
            .await
            .unwrap_or_else(|err| {
                tracing::debug!(error = %err, "Failed to determine cached remote time");
                None
            });

        let time_before = self.device_time().await;

        query_fn(jwt)
            .or_else(|err| async {
                let time_after = self.device_time().await;

                if let HttpClientError::EndpointFailure { error, headers, .. } = &err
                    && jwt_error(&error.to_string())
                {
                    tracing::warn!(
                        "Encountered possible JWT error: {error}. Retrying query with remote time"
                    );

                    match self
                        .remote_time_for_retry(headers, time_before, time_after)
                        .await
                    {
                        RemoteTimeRetry::Retry(jwt) => {
                            // retry with the freshly synchronized time (remote override, or local
                            // time when the clocks are aligned), and return the result only if it
                            // succeeds, otherwise return the initial error
                            query_fn(jwt).await.map_err(|_err| err)
                        }
                        RemoteTimeRetry::GiveUp => Err(err),
                    }
                } else {
                    Err(err)
                }
            })
            .await
    }

    // ACCOUNT

    pub async fn get_account(&self, account: &dyn AccountSigner) -> Result<NymVpnAccountResponse> {
        self.get_authorized(
            &[routes::PUBLIC, routes::V1, routes::ACCOUNT, &account.id()],
            Authorization::default().account(account),
        )
        .await
        .map_err(VpnApiClientError::from)
    }

    pub async fn delete_account(
        &self,
        account: &dyn AccountSigner,
    ) -> Result<NymVpnAccountResponse> {
        self.delete_authorized(
            &[routes::PUBLIC, routes::V1, routes::ACCOUNT, &account.id()],
            Authorization::default().account(account),
        )
        .await
        .map_err(VpnApiClientError::from)
    }

    async fn post_account<B>(
        &self,
        platform_path: &str,
        body: &B,
    ) -> Result<NymVpnRegisterAccountResponse>
    where
        B: Serialize + ?Sized + Sync,
    {
        self.inner
            .post_json(
                &[routes::PUBLIC, routes::V1, routes::ACCOUNT, platform_path],
                NO_PARAMS,
                &body,
            )
            .await
            .map_err(VpnApiClientError::from)
    }

    async fn register_apple_account<B>(&self, body: &B) -> Result<NymVpnRegisterAccountResponse>
    where
        B: Serialize + ?Sized + Sync,
    {
        self.post_account(routes::APPLE, body).await
    }

    async fn register_android_account<B>(&self, body: &B) -> Result<NymVpnRegisterAccountResponse>
    where
        B: Serialize + ?Sized + Sync,
    {
        self.post_account(routes::ANDROID, body).await
    }

    pub async fn register_account(
        &self,
        account: &dyn AccountSigner,
        kind: AccountKind,
        platform: Platform,
    ) -> Result<NymVpnRegisterAccountResponse> {
        let account_addr = account.id();
        let pub_key = account.pub_key().to_owned();
        let signature_base64 = account_id_signature(account)?;
        match platform {
            Platform::Apple => {
                self.register_apple_account(&CreateAppleAccountRequestBody {
                    account_addr,
                    pub_key,
                    signature_base64,
                    kind,
                })
                .await
            }
            Platform::Android { purchase_token } => {
                self.register_android_account(&CreateAndroidAccountRequestBody {
                    account_addr,
                    pub_key,
                    signature_base64,
                    purchase_token,
                    kind,
                })
                .await
            }
        }
    }

    pub async fn get_health(&self) -> Result<NymVpnHealthResponse> {
        self.get_json_with_retry(&[routes::PUBLIC, routes::V1, routes::HEALTH], NO_PARAMS)
            .await
            .map_err(VpnApiClientError::from)
    }

    pub async fn get_wellknown_envs(&self) -> Result<crate::response::RegisteredNetworksResponse> {
        self.all_endpoints()
            .get_json(
                &[
                    routes::PUBLIC,
                    routes::V1,
                    routes::WELLKNOWN,
                    routes::ENVS_FILE,
                ],
                NO_PARAMS,
            )
            .await
            .map_err(VpnApiClientError::from)
    }

    pub async fn get_wellknown_discovery(
        &self,
        network: &str,
    ) -> Result<crate::response::NymWellknownDiscoveryItemResponse> {
        self.all_endpoints()
            .get_json(
                &[
                    routes::PUBLIC,
                    routes::V1,
                    routes::WELLKNOWN,
                    network,
                    routes::DISCOVERY_FILE,
                ],
                NO_PARAMS,
            )
            .await
            .map_err(VpnApiClientError::from)
    }

    pub async fn get_account_summary(
        &self,
        account: &dyn AccountSigner,
    ) -> Result<NymVpnAccountSummaryResponse> {
        self.get_authorized(
            &[
                routes::PUBLIC,
                routes::V1,
                routes::ACCOUNT,
                &account.id(),
                routes::SUMMARY,
            ],
            Authorization::default().account(account),
        )
        .await
        .map_err(VpnApiClientError::from)
    }

    /// Needs the account token too: this is called before the device is registered, and the API
    /// rejects the token of an unregistered device on its own.
    pub async fn get_account_summary_with_device(
        &self,
        account: &dyn AccountSigner,
        device: &Device,
    ) -> Result<NymVpnAccountSummaryWithDeviceResponse> {
        self.get_authorized(
            &[
                routes::PUBLIC,
                routes::V1,
                routes::ACCOUNT,
                &account.id(),
                routes::DEVICE,
                &device.identity_key().to_string(),
                routes::SUMMARY,
            ],
            Authorization::default().account(account).device(device),
        )
        .await
        .map_err(VpnApiClientError::from)
    }

    pub async fn link_account(
        &self,
        account: &dyn AccountSigner,
        linked_account: &dyn AccountSigner,
        label: &str,
    ) -> Result<StatusOk> {
        let pubkey = linked_account.pub_key().to_string();

        let signature_json = format!(
            r#"{{"canonical_account_addr":"{}","public_key_base58":"{}"}}"#,
            account.id(),
            linked_account.pub_key()
        );
        let signature = linked_account
            .sign_raw(signature_json.as_bytes())
            .map(hex::encode)
            .map_err(VpnApiClientError::AccountSigning)?;

        let request = LinkAccountRequestBody {
            pubkey,
            signature,
            kind: "privy_secp256k1".to_string(),
            label: label.to_string(),
        };

        self.post_authorized(
            &[
                routes::PUBLIC,
                routes::V1,
                routes::ACCOUNT,
                &account.id(),
                routes::AUTH_METHOD,
            ],
            &request,
            Authorization::default().account(account),
        )
        .await
        .inspect_err(|e| tracing::error!("Failed to link account: {e:?}"))
        .map_err(VpnApiClientError::from)
    }

    pub async fn pair_account(
        &self,
        account: &dyn AccountSigner,
        qr_pub_key: &str,
    ) -> Result<NymVpnPairingResponse> {
        let request = PairAccountRequestBody {
            pubkey: qr_pub_key.to_string(),
            account_id: account.id(),
        };

        self.post_authorized(
            &[
                routes::PUBLIC,
                routes::V1,
                routes::ACCOUNT,
                &account.id(),
                routes::PAIRING,
                routes::START,
            ],
            &request,
            Authorization::default().account(account),
        )
        .await
        .inspect_err(|e| tracing::error!("Failed to pair account: {e:?}"))
        .map_err(VpnApiClientError::from)
    }

    pub async fn check_pairing_account(
        &self,
        account: &dyn AccountSigner,
        qr_pub_key: &str,
    ) -> Result<NymVpnPairingCheckResponse> {
        let request = PairingCheckRequestBody {
            account_id: account.id(),
            pubkey: qr_pub_key.to_string(),
        };

        self.post_authorized(
            &[
                routes::PUBLIC,
                routes::V1,
                routes::ACCOUNT,
                &account.id(),
                routes::PAIRING,
                routes::CHECK,
            ],
            &request,
            Authorization::default().account(account),
        )
        .await
        .inspect_err(|e| tracing::error!("Failed to check pairing account status: {e:?}"))
        .map_err(VpnApiClientError::from)
    }

    pub async fn confirm_pin(
        &self,
        account: &dyn AccountSigner,
        qr_pub_key: &str,
        enc_pin_code: Vec<u8>,
        nonce: Vec<u8>,
    ) -> Result<StatusOk> {
        let request = PairingConfirmPinRequestBody {
            account_id: account.id(),
            pubkey: qr_pub_key.to_string(),
            enc_pin_code,
            nonce,
        };

        self.post_authorized(
            &[
                routes::PUBLIC,
                routes::V1,
                routes::ACCOUNT,
                &account.id(),
                routes::PAIRING,
                routes::CONFIRM_PIN,
            ],
            &request,
            Authorization::default().account(account),
        )
        .await
        .inspect_err(|e| tracing::error!("Failed to confirm pairing account PIN: {e:?}"))
        .map_err(VpnApiClientError::from)
    }

    pub async fn try_to_pair_to_account(
        &self,
        remote_qr_pub_key: &str,
        local_qr_pub_key: &str,
        encrypted_pin_code: &[u8],
        nonce: &[u8],
        token: &str,
    ) -> Result<NymVpnPairingResponse> {
        let request = TryToPairRequestBody {
            remote_pubkey: remote_qr_pub_key.to_string(),
            own_pubkey: local_qr_pub_key.to_string(),
            encrypted_pin_code: encrypted_pin_code.to_vec(),
            nonce: nonce.to_vec(),
            token: token.to_string(),
        };

        self.inner
            .post_json(
                &[routes::PUBLIC, routes::V1, routes::PAIRING, routes::PAIR],
                NO_PARAMS,
                &request,
            )
            .await
            .inspect_err(|e| tracing::error!("Failed trying to pair to account: {e:?}"))
            .map_err(VpnApiClientError::from)
    }

    pub async fn try_to_get_secret_account(
        &self,
        remote_qr_pub_key: &str,
        pairing_token: &str,
    ) -> Result<NymVpnGetPairingSecretResponse> {
        let request = TryToGetSecretRequestBody {
            remote_pubkey: remote_qr_pub_key.to_string(),
            pairing_token: pairing_token.to_string(),
        };

        self.inner
            .post_json(
                &[
                    routes::PUBLIC,
                    routes::V1,
                    routes::PAIRING,
                    routes::GET_SECRET,
                ],
                NO_PARAMS,
                &request,
            )
            .await
            .inspect_err(|e| tracing::error!("Failed to get pairing account secret: {e:?}"))
            .map_err(VpnApiClientError::from)
    }

    pub async fn share_secret_account(
        &self,
        account: &dyn AccountSigner,
        own_pubkey: &str,
        enc_mnemonic: Vec<u8>,
        nonce: Vec<u8>,
    ) -> Result<StatusOk> {
        let request = SharePairSecretBody {
            own_pubkey: own_pubkey.to_string(),
            enc_mnemonic,
            nonce,
            account_id: account.id(),
        };

        self.post_authorized(
            &[
                routes::PUBLIC,
                routes::V1,
                routes::ACCOUNT,
                &account.id(),
                routes::PAIRING,
                routes::SHARE_SECRET,
            ],
            &request,
            Authorization::default().account(account),
        )
        .await
        .inspect_err(|e| tracing::error!("Failed to share secret account: {e:?}"))
        .map_err(VpnApiClientError::from)
    }

    pub async fn get_canonical_account_identity(
        &self,
        account: &dyn AccountSigner,
    ) -> Result<NymVpnCanonicalAccountIdentityResponse> {
        self.get_authorized(
            &[
                routes::PUBLIC,
                routes::V1,
                routes::ACCOUNT,
                &account.id(),
                routes::CANONICAL,
            ],
            Authorization::default().account(account),
        )
        .await
        .inspect_err(|e| tracing::error!("Failed to get canonical account identity: {e:?}"))
        .map_err(VpnApiClientError::from)
    }

    // DEVICES

    pub async fn get_devices(&self, account: &dyn AccountSigner) -> Result<NymVpnDevicesResponse> {
        self.get_authorized(
            &[
                routes::PUBLIC,
                routes::V1,
                routes::ACCOUNT,
                &account.id(),
                routes::DEVICE,
            ],
            Authorization::default().account(account),
        )
        .await
        .map_err(VpnApiClientError::from)
    }

    pub async fn register_device(
        &self,
        account: &dyn AccountSigner,
        device: &Device,
    ) -> Result<NymVpnDevice> {
        let body = RegisterDeviceRequestBody {
            device_identity_key: device.identity_key().to_base58_string(),
            signature: device.sign_identity_key().to_base64_string(),
        };

        self.post_authorized(
            &[
                routes::PUBLIC,
                routes::V1,
                routes::ACCOUNT,
                &account.id(),
                routes::DEVICE,
            ],
            &body,
            Authorization::default().account(account),
        )
        .await
        .map_err(VpnApiClientError::from)
    }

    pub async fn get_active_devices(
        &self,
        account: &dyn AccountSigner,
    ) -> Result<NymVpnDevicesResponse> {
        self.get_authorized(
            &[
                routes::PUBLIC,
                routes::V1,
                routes::ACCOUNT,
                &account.id(),
                routes::DEVICE,
                routes::ACTIVE,
            ],
            Authorization::default().account(account),
        )
        .await
        .map_err(VpnApiClientError::from)
    }

    pub async fn get_device_by_id(
        &self,
        account_id: &str,
        device: &Device,
    ) -> Result<NymVpnDevice> {
        self.get_authorized(
            &[
                routes::PUBLIC,
                routes::V1,
                routes::ACCOUNT,
                account_id,
                routes::DEVICE,
                &device.identity_key().to_string(),
            ],
            Authorization::default().device(device),
        )
        .await
        .map_err(VpnApiClientError::from)
    }

    pub async fn update_device(
        &self,
        account_id: &str,
        device: &Device,
        status: DeviceStatus,
    ) -> Result<NymVpnDevice> {
        let body = UpdateDeviceRequestBody {
            status: UpdateDeviceRequestStatus::from(status),
        };

        self.patch_authorized(
            &[
                routes::PUBLIC,
                routes::V1,
                routes::ACCOUNT,
                account_id,
                routes::DEVICE,
                &device.identity_key().to_string(),
            ],
            &body,
            Authorization::default().device(device),
        )
        .await
        .map_err(VpnApiClientError::from)
    }

    // ZK-NYM

    pub async fn delete_device(
        &self,
        account: &dyn AccountSigner,
        device_identity_key: &str,
    ) -> Result<serde_json::Value> {
        // Device removal is a PATCH to `delete_me`, not an HTTP DELETE
        let body = UpdateDeviceRequestBody {
            status: UpdateDeviceRequestStatus::from(DeviceStatus::DeleteMe),
        };
        self.patch_authorized(
            &[
                routes::PUBLIC,
                routes::V1,
                routes::ACCOUNT,
                &account.id(),
                routes::DEVICE,
                device_identity_key,
            ],
            &body,
            Authorization::default().account(account),
        )
        .await
        .map_err(VpnApiClientError::from)
    }

    pub async fn get_device_zk_nyms(
        &self,
        account_id: &str,
        device: &Device,
    ) -> Result<NymVpnZkNymResponse> {
        self.get_authorized(
            &[
                routes::PUBLIC,
                routes::V1,
                routes::ACCOUNT,
                account_id,
                routes::DEVICE,
                &device.identity_key().to_string(),
                routes::ZKNYM,
            ],
            Authorization::default().device(device),
        )
        .await
        .map_err(VpnApiClientError::from)
    }

    pub async fn request_zk_nym(
        &self,
        account_id: &str,
        device: &Device,
        withdrawal_request: String,
        ecash_pubkey: String,
        expiration_date: String,
        ticketbook_type: String,
    ) -> Result<NymVpnZkNymPost> {
        tracing::debug!("Requesting zk-nym for type: {ticketbook_type}");
        let body = RequestZkNymRequestBody {
            withdrawal_request,
            ecash_pubkey,
            expiration_date,
            ticketbook_type,
            epoch_aware: true,
        };
        tracing::debug!("Request body: {body:#?}");

        self.post_authorized(
            &[
                routes::PUBLIC,
                routes::V1,
                routes::ACCOUNT,
                account_id,
                routes::DEVICE,
                &device.identity_key().to_string(),
                routes::ZKNYM,
            ],
            &body,
            Authorization::default().device(device),
        )
        .await
        .map_err(VpnApiClientError::from)
    }

    pub async fn get_zk_nyms_available_for_download(
        &self,
        account_id: &str,
        device: &Device,
    ) -> Result<NymVpnZkNymResponse> {
        self.get_authorized(
            &[
                routes::PUBLIC,
                routes::V1,
                routes::ACCOUNT,
                account_id,
                routes::DEVICE,
                &device.identity_key().to_string(),
                routes::ZKNYM,
                routes::AVAILABLE,
            ],
            Authorization::default().device(device),
        )
        .await
        .map_err(VpnApiClientError::from)
    }

    pub async fn get_zk_nym_by_id(
        &self,
        account_id: &str,
        device: &Device,
        id: &str,
    ) -> Result<NymVpnZkNym> {
        self.get_authorized(
            &[
                routes::PUBLIC,
                routes::V1,
                routes::ACCOUNT,
                account_id,
                routes::DEVICE,
                &device.identity_key().to_string(),
                routes::ZKNYM,
                id,
            ],
            Authorization::default().device(device),
        )
        .await
        .map_err(VpnApiClientError::from)
    }

    pub async fn confirm_zk_nym_download_by_id(
        &self,
        account_id: &str,
        device: &Device,
        id: &str,
    ) -> Result<StatusOk> {
        self.delete_authorized(
            &[
                routes::PUBLIC,
                routes::V1,
                routes::ACCOUNT,
                account_id,
                routes::DEVICE,
                &device.identity_key().to_string(),
                routes::ZKNYM,
                id,
            ],
            Authorization::default().device(device),
        )
        .await
        .map_err(VpnApiClientError::from)
    }

    // FREEPASS

    pub async fn get_free_passes(
        &self,
        account: &dyn AccountSigner,
    ) -> Result<NymVpnSubscriptionsResponse> {
        self.get_authorized(
            &[
                routes::PUBLIC,
                routes::V1,
                routes::ACCOUNT,
                &account.id(),
                routes::FREEPASS,
            ],
            Authorization::default().account(account),
        )
        .await
        .map_err(VpnApiClientError::from)
    }

    pub async fn apply_freepass(
        &self,
        account: &dyn AccountSigner,
        code: String,
    ) -> Result<NymVpnSubscription> {
        let body = ApplyFreepassRequestBody { code };

        self.post_authorized(
            &[
                routes::PUBLIC,
                routes::V1,
                routes::ACCOUNT,
                &account.id(),
                routes::FREEPASS,
            ],
            &body,
            Authorization::default().account(account),
        )
        .await
        .map_err(VpnApiClientError::from)
    }

    /// Creates the account on the API and applies the free pass to it in one request.
    pub async fn redeem_freepass(
        &self,
        account: &dyn AccountSigner,
        code: String,
    ) -> Result<NymVpnAccountResponse> {
        let body = RedeemFreepassRequestBody {
            redemption_code: code,
            account_addr: account.id(),
            pub_key: account.pub_key().to_owned(),
            signature_base64: account_id_signature(account)?,
        };

        self.inner
            .post_json(
                &[routes::PUBLIC, routes::V1, routes::FREEPASS, routes::REDEEM],
                NO_PARAMS,
                &body,
            )
            .await
            .map_err(VpnApiClientError::from)
    }

    // SUBSCRIPTIONS

    pub async fn get_subscriptions(
        &self,
        account: &dyn AccountSigner,
    ) -> Result<NymVpnSubscriptionsResponse> {
        self.get_authorized(
            &[
                routes::PUBLIC,
                routes::V1,
                routes::ACCOUNT,
                &account.id(),
                routes::SUBSCRIPTION,
            ],
            Authorization::default().account(account),
        )
        .await
        .map_err(VpnApiClientError::from)
    }

    pub async fn create_subscription(
        &self,
        account: &dyn AccountSigner,
    ) -> Result<NymVpnSubscription> {
        let body = CreateSubscriptionRequestBody {
            valid_from_utc: "todo".to_string(),
            subscription_kind: CreateSubscriptionKind::OneMonth,
        };

        self.post_authorized(
            &[
                routes::PUBLIC,
                routes::V1,
                routes::ACCOUNT,
                &account.id(),
                routes::SUBSCRIPTION,
            ],
            &body,
            Authorization::default().account(account),
        )
        .await
        .map_err(VpnApiClientError::from)
    }

    pub async fn get_active_subscriptions(
        &self,
        account: &dyn AccountSigner,
    ) -> Result<NymVpnSubscriptionResponse> {
        self.get_authorized(
            &[
                routes::PUBLIC,
                routes::V1,
                routes::ACCOUNT,
                &account.id(),
                routes::SUBSCRIPTION,
                routes::ACTIVE,
            ],
            Authorization::default().account(account),
        )
        .await
        .map_err(VpnApiClientError::from)
    }

    /// Asks the API for the account's Apple introductory-offer eligibility. `compact_jws` is a
    /// denying token, present only when the account may not be offered a free trial; the API
    /// never signs a granting one.
    pub async fn check_apple_intro_offer_eligibility(
        &self,
        account: &dyn AccountSigner,
        product_id: String,
        transaction_id: String,
    ) -> Result<AppleIntroOfferEligibilityResponse> {
        let body = AppleIntroOfferEligibilityRequestBody {
            product_id,
            transaction_id,
        };

        self.post_authorized(
            &[
                routes::PUBLIC,
                routes::V1,
                routes::ACCOUNT,
                &account.id(),
                routes::SUBSCRIPTION,
                routes::APPLE,
                routes::INTRO_OFFER_ELIGIBILITY,
            ],
            &body,
            Authorization::default().account(account),
        )
        .await
        .map_err(VpnApiClientError::from)
    }

    pub async fn get_usage(&self, account: &dyn AccountSigner) -> Result<NymVpnUsagesResponse> {
        self.get_authorized(
            &[
                routes::PUBLIC,
                routes::V1,
                routes::ACCOUNT,
                &account.id(),
                routes::USAGE,
            ],
            Authorization::default().account(account),
        )
        .await
        .map_err(VpnApiClientError::from)
    }

    // GATEWAYS

    pub async fn get_gateways(
        &self,
        min_performance: Option<GatewayMinPerformance>,
    ) -> Result<NymDirectoryGatewaysResponse> {
        self.get_json_with_retry(
            &[
                routes::PUBLIC,
                routes::V1,
                routes::DIRECTORY,
                routes::GATEWAYS,
            ],
            &min_performance.unwrap_or_default().to_param(),
        )
        .await
        .map_err(VpnApiClientError::from)
    }

    pub async fn get_gateways_by_type(
        &self,
        kind: GatewayType,
        min_performance: Option<GatewayMinPerformance>,
    ) -> Result<NymDirectoryGatewaysResponse> {
        match kind {
            GatewayType::MixnetEntry => self.get_entry_gateways(min_performance).await,
            GatewayType::MixnetExit => self.get_exit_gateways(min_performance).await,
            GatewayType::Wg => self.get_vpn_gateways(min_performance).await,
        }
    }

    pub async fn get_gateway_countries_by_type(
        &self,
        kind: GatewayType,
        min_performance: Option<GatewayMinPerformance>,
    ) -> Result<NymDirectoryGatewayCountriesResponse> {
        match kind {
            GatewayType::MixnetEntry => self.get_entry_gateway_countries(min_performance).await,
            GatewayType::MixnetExit => self.get_exit_gateway_countries(min_performance).await,
            GatewayType::Wg => self.get_vpn_gateway_countries(min_performance).await,
        }
    }

    pub async fn get_vpn_gateways(
        &self,
        min_performance: Option<GatewayMinPerformance>,
    ) -> Result<NymDirectoryGatewaysResponse> {
        let mut params = min_performance.unwrap_or_default().to_param();
        params.push((routes::SHOW_VPN_ONLY.to_string(), "true".to_string()));
        self.get_json_with_retry(
            &[
                routes::PUBLIC,
                routes::V1,
                routes::DIRECTORY,
                routes::GATEWAYS,
            ],
            &params,
        )
        .await
        .map_err(VpnApiClientError::from)
    }

    pub async fn get_vpn_gateway_countries(
        &self,
        min_performance: Option<GatewayMinPerformance>,
    ) -> Result<NymDirectoryGatewayCountriesResponse> {
        let mut params = min_performance.unwrap_or_default().to_param();
        params.push((routes::SHOW_VPN_ONLY.to_string(), "true".to_string()));
        self.get_json_with_retry(
            &[
                routes::PUBLIC,
                routes::V1,
                routes::DIRECTORY,
                routes::GATEWAYS,
                routes::COUNTRIES,
            ],
            &params,
        )
        .await
        .map_err(VpnApiClientError::from)
    }

    pub async fn get_gateway_countries(
        &self,
        min_performance: Option<GatewayMinPerformance>,
    ) -> Result<NymDirectoryGatewayCountriesResponse> {
        self.get_json_with_retry(
            &[
                routes::PUBLIC,
                routes::V1,
                routes::DIRECTORY,
                routes::GATEWAYS,
                routes::COUNTRIES,
            ],
            &min_performance.unwrap_or_default().to_param(),
        )
        .await
        .map_err(VpnApiClientError::from)
    }

    pub async fn get_entry_gateways(
        &self,
        min_performance: Option<GatewayMinPerformance>,
    ) -> Result<NymDirectoryGatewaysResponse> {
        self.get_json_with_retry(
            &[
                routes::PUBLIC,
                routes::V1,
                routes::DIRECTORY,
                routes::GATEWAYS,
                routes::ENTRY,
            ],
            &min_performance.unwrap_or_default().to_param(),
        )
        .await
        .map_err(VpnApiClientError::from)
    }

    pub async fn get_entry_gateway_countries(
        &self,
        min_performance: Option<GatewayMinPerformance>,
    ) -> Result<NymDirectoryGatewayCountriesResponse> {
        self.get_json_with_retry(
            &[
                routes::PUBLIC,
                routes::V1,
                routes::DIRECTORY,
                routes::GATEWAYS,
                routes::ENTRY,
                routes::COUNTRIES,
            ],
            &min_performance.unwrap_or_default().to_param(),
        )
        .await
        .map_err(VpnApiClientError::from)
    }

    pub async fn get_exit_gateways(
        &self,
        min_performance: Option<GatewayMinPerformance>,
    ) -> Result<NymDirectoryGatewaysResponse> {
        self.get_json_with_retry(
            &[
                routes::PUBLIC,
                routes::V1,
                routes::DIRECTORY,
                routes::GATEWAYS,
                routes::EXIT,
            ],
            &min_performance.unwrap_or_default().to_param(),
        )
        .await
        .map_err(VpnApiClientError::from)
    }

    pub async fn get_exit_gateway_countries(
        &self,
        min_performance: Option<GatewayMinPerformance>,
    ) -> Result<NymDirectoryGatewayCountriesResponse> {
        self.get_json_with_retry(
            &[
                routes::PUBLIC,
                routes::V1,
                routes::DIRECTORY,
                routes::GATEWAYS,
                routes::EXIT,
                routes::COUNTRIES,
            ],
            &min_performance.unwrap_or_default().to_param(),
        )
        .await
        .map_err(VpnApiClientError::from)
    }

    // DIRECTORY ZK-NYM

    pub async fn get_directory_zk_nyms_ticketbook_partial_verification_keys(
        &self,
        epoch_id: u64,
    ) -> Result<PartialVerificationKeysResponse> {
        self.get_json_with_retry(
            &[
                routes::PUBLIC,
                routes::V1,
                routes::DIRECTORY,
                routes::ZK_NYMS,
                routes::TICKETBOOK,
                routes::PARTIAL_VERIFICATION_KEYS,
            ],
            &[(routes::EPOCH_ID, epoch_id.to_string())],
        )
        .await
        .map_err(VpnApiClientError::from)
    }

    pub async fn get_directory_zk_nyms_ticketbook_master_verification_key(
        &self,
        epoch_id: u64,
    ) -> Result<MasterVerificationKeyResponse> {
        self.get_json_with_retry(
            &[
                routes::PUBLIC,
                routes::V1,
                routes::DIRECTORY,
                routes::ZK_NYMS,
                routes::TICKETBOOK,
                routes::MASTER_VERIFICATION_KEY,
            ],
            &[(routes::EPOCH_ID, epoch_id.to_string())],
        )
        .await
        .map_err(VpnApiClientError::from)
    }

    pub async fn get_directory_zk_nyms_ticketbook_aggregated_coin_indices_signatures(
        &self,
        epoch_id: u64,
    ) -> Result<AggregatedCoinIndicesSignaturesResponse> {
        self.get_json_with_retry(
            &[
                routes::PUBLIC,
                routes::V1,
                routes::DIRECTORY,
                routes::ZK_NYMS,
                routes::TICKETBOOK,
                routes::AGGREGATED_COIN_INDICES_SIGNATURES,
            ],
            &[(routes::EPOCH_ID, epoch_id.to_string())],
        )
        .await
        .map_err(VpnApiClientError::from)
    }

    pub async fn get_directory_zk_nyms_ticketbook_aggregated_expiration_date_signatures(
        &self,
        epoch_id: u64,
        expiration_date: Date,
    ) -> Result<AggregatedExpirationDateSignaturesResponse> {
        self.get_json_with_retry(
            &[
                routes::PUBLIC,
                routes::V1,
                routes::DIRECTORY,
                routes::ZK_NYMS,
                routes::TICKETBOOK,
                routes::AGGREGATED_EXPIRATION_DATE_SIGNATURES,
            ],
            &[
                (routes::EPOCH_ID, epoch_id.to_string()),
                (
                    routes::EXPIRATION_DATE,
                    expiration_date.format(&RFC_3339_DATE).unwrap(),
                ),
            ],
        )
        .await
        .map_err(VpnApiClientError::from)
    }

    pub async fn get_wellknown_current_env(&self) -> Result<NymWellknownDiscoveryItem> {
        tracing::debug!("Fetching nym vpn network details");
        self.all_endpoints()
            .get_json(
                &[
                    routes::PUBLIC,
                    routes::V1,
                    routes::WELLKNOWN,
                    routes::CURRENT_ENV,
                ],
                NO_PARAMS,
            )
            .await
            .map_err(VpnApiClientError::from)
    }

    pub async fn get_geo_ip(&self) -> Result<NymUserGeoIpLocationResponse> {
        tracing::debug!("Fetching user geolocation for determining gateway proximity");
        self.all_endpoints()
            .get_json(
                &[routes::PUBLIC, routes::V1, routes::GEO, routes::IP],
                NO_PARAMS,
            )
            .await
            .map_err(VpnApiClientError::from)
    }
}

#[derive(Clone, Debug)]
pub struct VpnApiClientProvider {
    inner: Arc<Mutex<VpnApiClient>>,
}

impl VpnApiClientProvider {
    pub fn new(client: VpnApiClient) -> Self {
        Self {
            inner: Arc::new(Mutex::new(client)),
        }
    }

    pub async fn get_client(&self) -> VpnApiClient {
        self.inner.lock().await.clone()
    }

    #[cfg(feature = "network-defaults")]
    pub async fn update_network(
        &self,
        network: &nym_network_defaults::v2::NymNetworkDetails,
        user_agent: &UserAgent,
    ) -> Result<()> {
        let client = VpnApiClient::from_network(network, Some(user_agent.clone())).await?;
        let mut current = self.inner.lock().await;
        // Same addresses: keep the client, so what it learned about dead ones is not lost.
        if client.inner.base_urls() != current.inner.base_urls() {
            // The shared skew manager keeps its cached skew but asks the new client for the time.
            let skew_manager = current.skew_manager.clone();
            skew_manager
                .set_remote_time_provider(VpnApiRemoteTimeProvider::new(client.inner.clone()))
                .await;
            *current = client.with_skew_manager(skew_manager);
        }
        Ok(())
    }
}

// Reads opt in to every address per request with `all_endpoints`, a write is sent once.
fn vpn_api_http_client(urls: Vec<Url>, user_agent: Option<UserAgent>) -> Result<Client> {
    fronted_http_client(urls, user_agent, Some(NYM_VPN_API_TIMEOUT))
}

fn jwt_error(error: &str) -> bool {
    error.to_lowercase().contains("jwt")
}

// Extracts the remote timestamp from the `Date` header of a response. The header is formatted
// as an RFC 7231 IMF-fixdate (e.g. "Sun, 06 Nov 1994 08:49:37 GMT"), which is a valid RFC 2822
// date.
fn parse_date_header(headers: &HeaderMap) -> Option<OffsetDateTime> {
    let date = headers.get(DATE)?.to_str().ok()?;
    OffsetDateTime::parse(date, &Rfc2822)
        .inspect_err(|err| tracing::debug!("Failed to parse Date header '{date}': {err}"))
        .ok()
}

#[derive(Debug)]
struct VpnApiRemoteTimeProvider {
    inner: Client,
}

impl VpnApiRemoteTimeProvider {
    pub fn new(inner: Client) -> Self {
        Self { inner }
    }
}

#[async_trait::async_trait]
impl RemoteTimeProvider for VpnApiRemoteTimeProvider {
    async fn request_remote_time(&self) -> Result<OffsetDateTime> {
        let res: NymVpnHealthResponse = self
            .inner
            .clone()
            .with_retry_strategy(RetryStrategy::AllEndpoints)
            .get_json(&[routes::PUBLIC, routes::V1, routes::HEALTH], NO_PARAMS)
            .await?;

        Ok(res.timestamp_utc)
    }
}

/// Base64-encoded signature on the account identifier, proving ownership of the account key.
fn account_id_signature(account: &dyn AccountSigner) -> Result<String> {
    account
        .sign_raw(account.id().as_bytes())
        .map(|signature| base64_url::encode(&signature))
        .map_err(VpnApiClientError::AccountSigning)
}

#[derive(Clone, Copy, Default)]
struct Authorization<'a> {
    account: Option<&'a dyn AccountSigner>,
    device: Option<&'a Device>,
}

impl<'a> Authorization<'a> {
    fn account(mut self, account: &'a dyn AccountSigner) -> Self {
        self.account = Some(account);
        self
    }

    fn device(mut self, device: &'a Device) -> Self {
        self.device = Some(device);
        self
    }
}

trait AuthorizationExt {
    fn with_authorization(self, auth: Authorization, remote_time: Option<VpnApiTime>) -> Self;
}

impl AuthorizationExt for RequestBuilder {
    fn with_authorization(mut self, auth: Authorization, remote_time: Option<VpnApiTime>) -> Self {
        if let Some(account) = auth.account {
            let jwt = match remote_time {
                Some(remote_time) => Jwt::new_secp256k1_synced(account, remote_time),
                None => Jwt::new_secp256k1(account),
            };
            match jwt {
                Ok(jwt) => self = self.bearer_auth(jwt.to_string()),
                Err(err) => tracing::error!("Failed to create account JWT: {err}"),
            }
        }

        if let Some(device) = auth.device {
            self = self.header(
                DEVICE_AUTHORIZATION_HEADER,
                format!("Bearer {}", device.jwt(remote_time)),
            );
        }

        self
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    };

    use nym_http_api_client::reqwest::header::HeaderValue;

    use super::*;
    use crate::skew_manager::DeviceTimeProvider;

    // Thu, 16 Jul 2026 12:00:00 UTC
    fn device_time() -> OffsetDateTime {
        OffsetDateTime::from_unix_timestamp(1_784_203_200).unwrap()
    }

    #[derive(Debug)]
    struct FixedDeviceTimeProvider;

    impl DeviceTimeProvider for FixedDeviceTimeProvider {
        fn device_time(&self) -> OffsetDateTime {
            device_time()
        }
    }

    #[derive(Debug)]
    struct CountingRemoteTimeProvider {
        calls: Arc<AtomicUsize>,
        remote_time: OffsetDateTime,
    }

    #[async_trait::async_trait]
    impl RemoteTimeProvider for CountingRemoteTimeProvider {
        async fn request_remote_time(&self) -> Result<OffsetDateTime> {
            self.calls.fetch_add(1, Ordering::SeqCst);
            Ok(self.remote_time)
        }
    }

    // Returns a client that never makes real network requests: the device clock is fixed and
    // remote time requests are counted and answered with `remote_time`.
    fn test_client(remote_time: OffsetDateTime) -> (VpnApiClient, Arc<AtomicUsize>) {
        let calls = Arc::new(AtomicUsize::new(0));
        let remote_time_provider = CountingRemoteTimeProvider {
            calls: calls.clone(),
            remote_time,
        };
        let skew_manager =
            SkewManager::new_for_testing(FixedDeviceTimeProvider, remote_time_provider);
        let inner = fronted_http_client(
            vec![Url::new("https://nymvpn.test/api/", None).unwrap()],
            None,
            Some(NYM_VPN_API_TIMEOUT),
        )
        .unwrap();
        (
            VpnApiClient {
                inner,
                skew_manager,
            },
            calls,
        )
    }

    fn headers_with_date(date: &str) -> HeaderMap {
        let mut headers = HeaderMap::new();
        headers.insert(DATE, HeaderValue::from_str(date).unwrap());
        headers
    }

    #[test]
    fn parse_date_header_accepts_imf_fixdate() {
        let headers = headers_with_date("Sun, 06 Nov 1994 08:49:37 GMT");
        let parsed = parse_date_header(&headers).expect("valid IMF-fixdate");
        assert_eq!(parsed.unix_timestamp(), 784_111_777);
    }

    #[test]
    fn parse_date_header_rejects_garbage() {
        assert!(parse_date_header(&headers_with_date("not a date")).is_none());
        assert!(parse_date_header(&HeaderMap::new()).is_none());
    }

    #[tokio::test]
    async fn date_header_skew_avoids_remote_time_request() {
        let (client, remote_calls) = test_client(device_time());
        // Remote time is 2 hours behind the device time
        let headers = headers_with_date("Thu, 16 Jul 2026 10:00:00 GMT");

        let RemoteTimeRetry::Retry(Some(jwt)) = client
            .remote_time_for_retry(&headers, device_time(), device_time())
            .await
        else {
            panic!("skew is significant, expected retry with remote time override");
        };

        assert_eq!(remote_calls.load(Ordering::SeqCst), 0);
        assert_eq!(jwt.local_time_ahead_skew().whole_hours(), 2);

        // The derived skew is cached and reused without any network request
        let cached = client
            .skew_manager
            .current_remote_time()
            .await
            .unwrap()
            .expect("cached skew is significant");
        assert_eq!(remote_calls.load(Ordering::SeqCst), 0);
        assert_eq!(cached.local_time_ahead_skew().whole_hours(), 2);
    }

    #[tokio::test]
    async fn date_header_negligible_skew_retries_with_local_time() {
        let (client, remote_calls) = test_client(device_time());
        // Remote time is only 30 seconds ahead of the device time: below the threshold
        let headers = headers_with_date("Thu, 16 Jul 2026 12:00:30 GMT");

        let retry = client
            .remote_time_for_retry(&headers, device_time(), device_time())
            .await;

        assert!(matches!(retry, RemoteTimeRetry::Retry(None)));
        assert_eq!(remote_calls.load(Ordering::SeqCst), 0);
    }

    #[tokio::test]
    async fn aligned_date_header_corrects_stale_cached_skew_and_retries() {
        let (client, remote_calls) = test_client(device_time());

        // Seed the cache with a stale skew: the device clock used to be 2 hours ahead
        client
            .skew_manager
            .sync_with_response_timestamp(
                device_time(),
                device_time() - Duration::from_hours(2),
                device_time(),
            )
            .await
            .unwrap()
            .expect("seeded skew is significant");

        // The failing request's Date header shows the clocks are now aligned
        let headers = headers_with_date("Thu, 16 Jul 2026 12:00:00 GMT");
        let retry = client
            .remote_time_for_retry(&headers, device_time(), device_time())
            .await;

        // Synchronization succeeded, so the request must still be retried, now
        // with local time since the clocks are aligned
        assert!(matches!(retry, RemoteTimeRetry::Retry(None)));
        assert_eq!(remote_calls.load(Ordering::SeqCst), 0);

        // The stale cached skew was replaced: no override and no network request
        let cached = client.skew_manager.current_remote_time().await.unwrap();
        assert!(cached.is_none());
        assert_eq!(remote_calls.load(Ordering::SeqCst), 0);
    }

    #[tokio::test]
    async fn missing_date_header_falls_back_to_remote_time_request() {
        let (client, remote_calls) = test_client(device_time() - Duration::from_hours(2));

        let RemoteTimeRetry::Retry(Some(jwt)) = client
            .remote_time_for_retry(&HeaderMap::new(), device_time(), device_time())
            .await
        else {
            panic!("skew is significant, expected retry with remote time override");
        };

        assert_eq!(remote_calls.load(Ordering::SeqCst), 1);
        assert_eq!(jwt.local_time_ahead_skew().whole_hours(), 2);
    }

    #[tokio::test]
    async fn malformed_date_header_falls_back_to_remote_time_request() {
        let (client, remote_calls) = test_client(device_time() - Duration::from_hours(2));
        let headers = headers_with_date("not a date");

        let RemoteTimeRetry::Retry(Some(jwt)) = client
            .remote_time_for_retry(&headers, device_time(), device_time())
            .await
        else {
            panic!("skew is significant, expected retry with remote time override");
        };

        assert_eq!(remote_calls.load(Ordering::SeqCst), 1);
        assert_eq!(jwt.local_time_ahead_skew().whole_hours(), 2);
    }

    #[tokio::test]
    async fn untrustworthy_request_time_falls_back_to_remote_time_request() {
        let (client, remote_calls) = test_client(device_time() - Duration::from_hours(2));
        let headers = headers_with_date("Thu, 16 Jul 2026 10:00:00 GMT");

        // The request appears to have finished before it started, so the Date header
        // cannot be trusted
        let RemoteTimeRetry::Retry(Some(jwt)) = client
            .remote_time_for_retry(
                &headers,
                device_time(),
                device_time() - Duration::from_secs(1),
            )
            .await
        else {
            panic!("skew is significant, expected retry with remote time override");
        };

        assert_eq!(remote_calls.load(Ordering::SeqCst), 1);
        assert_eq!(jwt.local_time_ahead_skew().whole_hours(), 2);
    }

    fn endpoint_failure(error: &str, headers: HeaderMap) -> HttpClientError {
        HttpClientError::EndpointFailure {
            url: Box::new(
                nym_http_api_client::reqwest::Url::parse("https://nymvpn.test/api/").unwrap(),
            ),
            status: nym_http_api_client::reqwest::StatusCode::UNAUTHORIZED,
            headers: Box::new(headers),
            error: error.to_owned(),
        }
    }

    fn endpoint_failure_message(err: &HttpClientError) -> &str {
        match err {
            HttpClientError::EndpointFailure { error, .. } => error,
            other => panic!("expected endpoint failure, got {other}"),
        }
    }

    // Runs `execute_with_jwt_retry` with a query answering with `responses` in order. Returns the
    // result along with the skew (in whole hours) of the remote time override passed to each
    // attempt, or `None` when the attempt used local time.
    async fn run_with_jwt_retry(
        client: &VpnApiClient,
        responses: Vec<Result<String, HttpClientError>>,
    ) -> (Result<String, HttpClientError>, Vec<Option<i64>>) {
        let mut responses = responses.into_iter();
        let mut attempts = Vec::new();

        let result = client
            .execute_with_jwt_retry(|remote_time| {
                attempts.push(remote_time.map(|time| time.local_time_ahead_skew().whole_hours()));
                let response = responses.next().expect("unexpected query attempt");
                async move { response }
            })
            .await;

        (result, attempts)
    }

    #[tokio::test]
    async fn jwt_retry_succeeds_without_retry() {
        let (client, remote_calls) = test_client(device_time());

        let (result, attempts) = run_with_jwt_retry(&client, vec![Ok("ok".to_owned())]).await;

        assert_eq!(result.unwrap(), "ok");
        assert_eq!(attempts, vec![None]);
        // Cold skew cache is filled once before the first attempt
        assert_eq!(remote_calls.load(Ordering::SeqCst), 1);
    }

    #[tokio::test]
    async fn jwt_retry_does_not_retry_non_jwt_error() {
        let (client, remote_calls) = test_client(device_time());
        let headers = headers_with_date("Thu, 16 Jul 2026 10:00:00 GMT");

        let (result, attempts) = run_with_jwt_retry(
            &client,
            vec![Err(endpoint_failure("internal server error", headers))],
        )
        .await;

        let err = result.unwrap_err();
        assert_eq!(endpoint_failure_message(&err), "internal server error");
        assert_eq!(attempts, vec![None]);
        assert_eq!(remote_calls.load(Ordering::SeqCst), 1);
    }

    #[tokio::test]
    async fn jwt_retry_retries_jwt_error_with_remote_time() {
        let (client, remote_calls) = test_client(device_time());
        // Remote time is 2 hours behind the device time
        let headers = headers_with_date("Thu, 16 Jul 2026 10:00:00 GMT");

        let (result, attempts) = run_with_jwt_retry(
            &client,
            vec![
                Err(endpoint_failure("JWT expired", headers)),
                Ok("ok".to_owned()),
            ],
        )
        .await;

        assert_eq!(result.unwrap(), "ok");
        assert_eq!(attempts, vec![None, Some(2)]);
        // Skew for the retry is derived from the Date header, not a remote time request
        assert_eq!(remote_calls.load(Ordering::SeqCst), 1);
    }

    #[tokio::test]
    async fn jwt_retry_returns_initial_error_when_retry_fails() {
        let (client, _remote_calls) = test_client(device_time());
        let headers = headers_with_date("Thu, 16 Jul 2026 10:00:00 GMT");

        let (result, attempts) = run_with_jwt_retry(
            &client,
            vec![
                Err(endpoint_failure("JWT expired", headers)),
                Err(endpoint_failure("retry failed", HeaderMap::new())),
            ],
        )
        .await;

        let err = result.unwrap_err();
        assert_eq!(endpoint_failure_message(&err), "JWT expired");
        assert_eq!(attempts, vec![None, Some(2)]);
    }
}
