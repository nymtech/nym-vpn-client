// Copyright 2026 - Nym Technologies SA <contact@nymtech.net>
// SPDX-License-Identifier: GPL-3.0-only

use nym_bandwidth_controller::{FetcherError, error::FetcherErrorKind};
use nym_credentials_interface::CompactEcashError;
use nym_vpn_api_client::error::{
    FAIR_USAGE_DEPLETED_CODE_ID, UPSTREAM_UNAVAILABLE_CODE_ID, VpnApiClientError,
};
use nym_vpn_lib_types::{VpnApiError, VpnApiErrorResponse};

use crate::{credential_request::ZkNymId, storage::error::PendingCredentialRequestsStorageError};

/// Errors returned by the VPN-API credential fetcher.

#[derive(Debug, thiserror::Error)]
pub enum VpnApiFetcherError {
    #[error("pending credential storage error: {0}")]
    Storage(#[from] PendingCredentialRequestsStorageError),

    #[error("epoch id mismatch")]
    EpochIdMismatch,

    #[error("VPN API has failed to issue zk-nym")]
    IssuanceError,

    #[error("polled zk nym has been revoked or is in the process of getting revoked")]
    ZkNymRevoked,

    #[error("ticket type mismatch")]
    TicketTypeMismatch,

    #[error("timeout polling for zknym {id}")]
    PollingTimeout { id: ZkNymId },

    #[error("the fetcher was cancelled")]
    Cancelled,

    #[error("the upgrade mode JWT is malformed")]
    MalformedUpgradeModeJWT,

    #[error("nym-vpn-api response is missing blinded shares")]
    MissingBlindedShares,

    #[error("decoded keys missing index")]
    DecodedKeysMissingIndex,

    #[error("response contains invalid ticketbook type: {0}")]
    InvalidTicketTypeInResponse(String),

    #[error("received response is inconsistent: {0}")]
    InconsistentResponse(String),

    // API client errors
    #[error("transport error calling {endpoint}: {source}")]
    Transport {
        endpoint: String,
        #[source]
        source: Box<VpnApiClientError>,
    },

    #[error("timeout calling {endpoint}")]
    Timeout { endpoint: String },

    #[error("received an {status_code} error while calling {endpoint}: {msg}")]
    ApiStatusCodeError {
        endpoint: String,
        msg: String,
        status_code: u16,
    },

    #[error("received an error while calling {endpoint}: {source}")]
    ApiErrorResponse {
        endpoint: String,
        #[source]
        source: VpnApiErrorResponse,
    },

    #[error("no fair usage left")]
    BandwidthExceeded,

    #[error("issuance is briefly unavailable upstream")]
    UpstreamUnavailable,

    #[error("the api is limiting credential requests for this device")]
    RateLimited,

    // Cryptographic errors
    #[error("failed to create ecash keypair: {0}")]
    CreateEcashKeyPair(String),

    #[error("failed to construct withdrawal request: {0}")]
    ConstructWithdrawalRequest(CompactEcashError),

    #[error("failed to aggregate wallets: {0}")]
    AggregateWallets(CompactEcashError),

    #[error("invalid verification key: {0}")]
    InvalidVerificationKey(CompactEcashError),

    #[error("failed to deserialize blinded signature: {0}")]
    DeserializeBlindedSignature(CompactEcashError),

    #[error("failed to verify issued partial wallet: {0}")]
    IssuanceVerification(CompactEcashError),
}

impl VpnApiFetcherError {
    /// Whether this error is worth retrying: a transient network/availability failure rather than a
    /// definitive protocol, cryptographic, or server-side rejection. Not the full retry picture:
    /// [`UpstreamUnavailable`](Self::UpstreamUnavailable) and [`RateLimited`](Self::RateLimited) are
    /// also retried, on their own fixed schedule in [`with_retries`](crate::utils::with_retries),
    /// deliberately outside this set.
    pub(crate) fn is_retryable(&self) -> bool {
        matches!(
            self,
            Self::Timeout { .. } | Self::Transport { .. } | Self::PollingTimeout { .. }
        )
    }

    pub(crate) fn from_vpn_api_error(endpoint: &str, err: VpnApiClientError) -> Self {
        if err.is_rate_limited() {
            return Self::RateLimited;
        }
        match VpnApiError::from(&err) {
            VpnApiError::Response(source) => {
                if source.code_reference_id.as_deref() == Some(FAIR_USAGE_DEPLETED_CODE_ID) {
                    Self::BandwidthExceeded
                } else if source.code_reference_id.as_deref() == Some(UPSTREAM_UNAVAILABLE_CODE_ID)
                {
                    Self::UpstreamUnavailable
                } else {
                    Self::ApiErrorResponse {
                        endpoint: endpoint.into(),
                        source,
                    }
                }
            }
            VpnApiError::StatusCode { code, msg } => Self::ApiStatusCodeError {
                endpoint: endpoint.into(),
                msg,
                status_code: code,
            },
            VpnApiError::Timeout(_) => Self::Timeout {
                endpoint: endpoint.into(),
            },
            VpnApiError::Other(_) => Self::Transport {
                endpoint: endpoint.into(),
                source: Box::new(err),
            },
        }
    }
}

impl FetcherError for VpnApiFetcherError {
    fn kind(&self) -> FetcherErrorKind {
        match self {
            VpnApiFetcherError::Timeout { .. }
            | VpnApiFetcherError::ApiStatusCodeError { .. }
            | VpnApiFetcherError::ApiErrorResponse { .. }
            | VpnApiFetcherError::Transport { .. }
            | VpnApiFetcherError::UpstreamUnavailable
            | VpnApiFetcherError::RateLimited
            | VpnApiFetcherError::IssuanceError => FetcherErrorKind::Api,

            VpnApiFetcherError::InconsistentResponse(_) => FetcherErrorKind::Unexpected,

            VpnApiFetcherError::Storage(_) => FetcherErrorKind::Storage,

            VpnApiFetcherError::CreateEcashKeyPair(_)
            | VpnApiFetcherError::ConstructWithdrawalRequest(_)
            | VpnApiFetcherError::InvalidTicketTypeInResponse(_)
            | VpnApiFetcherError::TicketTypeMismatch
            | VpnApiFetcherError::PollingTimeout { .. }
            | VpnApiFetcherError::MissingBlindedShares
            | VpnApiFetcherError::EpochIdMismatch
            | VpnApiFetcherError::InvalidVerificationKey(_)
            | VpnApiFetcherError::DeserializeBlindedSignature(_)
            | VpnApiFetcherError::DecodedKeysMissingIndex
            | VpnApiFetcherError::AggregateWallets(_)
            | VpnApiFetcherError::IssuanceVerification(_)
            | VpnApiFetcherError::MalformedUpgradeModeJWT
            | VpnApiFetcherError::ZkNymRevoked
            | VpnApiFetcherError::Cancelled => FetcherErrorKind::Other,

            VpnApiFetcherError::BandwidthExceeded => FetcherErrorKind::BandwidthDepleted,
        }
    }
}

#[cfg(test)]
mod tests {
    use nym_vpn_api_client::error::HttpClientError;

    use super::*;

    #[test]
    fn too_many_requests_is_rate_limited_not_an_api_error() {
        let err = VpnApiClientError::HttpClient(Box::new(HttpClientError::EndpointFailure {
            url: Box::new("https://nymvpn.test/api".parse().unwrap()),
            status: 429u16.try_into().unwrap(),
            headers: Box::default(),
            error: r#"{"message":"too many requests","status":"error"}"#.into(),
        }));

        assert!(matches!(
            VpnApiFetcherError::from_vpn_api_error("request_zk_nym", err),
            VpnApiFetcherError::RateLimited
        ));
    }
}
