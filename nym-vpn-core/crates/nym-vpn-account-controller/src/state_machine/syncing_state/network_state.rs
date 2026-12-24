// Copyright 2025 - Nym Technologies SA <contact@nymtech.net>
// SPDX-License-Identifier: GPL-3.0-only

use crate::Error;
use std::time::Duration;

use crate::{
    SharedAccountState,
    commands::{AccountCommand, common_handler, handler},
    state_machine::{
        AccountControllerStateHandler, DecentralisedState, ErrorState, LoggedOutState,
        NextAccountControllerState, OfflineState, PrivateAccountControllerState,
        syncing_state::{SyncMode, local_state::SyncingLocalState},
    },
    storage::{AccountStorageOp, request_vpn_api_account},
};
use futures::{FutureExt, future::Fuse};
use nym_common::trace_err_chain;
use nym_offline_monitor::ConnectivityMonitor;
use nym_vpn_api_client::{
    VpnApiClient,
    error::VpnApiClientError,
    response::NymErrorResponse,
    types::{Device, VpnAccountMode},
};
use nym_vpn_lib_types::{AccountControllerErrorStateReason, StoredAccountMode, VpnAccountSummary};
use tokio::sync::{mpsc, oneshot};
use tokio_util::sync::{CancellationToken, DropGuard};

const SYNCING_NETWORK_STATE_CONTEXT: &str = "SYNCING_NETWORK_STATE";

/// In optimistic mode, how long we wait for the summary fetch before falling back to the cached
/// summary.
const OPTIMISTIC_SYNC_TIMEOUT: Duration = Duration::from_secs(5);

type SyncResult = Result<Option<VpnAccountSummary>, SyncError>;

/// SyncingNetwork State
/// This is the "network" half of syncing: it talks to the VPN API to fetch the account summary
/// (after making sure the device clock isn't too desynced, otherwise zk-nyms would fail to verify
/// on gateways) and stores it both in memory and on disk.
///
/// If the API doesn't know the device, it's registered once and the summary is fetched again.
///
/// Once the summary is stored, control is handed over to [`SyncingLocalState`] which performs the
/// actual checks on it.
///
/// It operates in one of two [`SyncMode`]s:
/// - [`SyncMode::Optimistic`]: the fetch races a short timeout. If it doesn't complete in time or
///   fails for any reason, we fall back to the cached summary (one is guaranteed to exist - `enter`
///   downgrades to `Mandatory` when there is no cache) and run the checks on it.
/// - [`SyncMode::Mandatory`]: a full fetch with no cache fallback, used for forced/stale/retry
///   syncs. Failures retry with backoff and eventually land in the error state.
///
/// Possible next state :
/// - LoggedOutState : No account is stored
/// - SyncingLocalState : A summary is available (freshly fetched, or the cache after an optimistic
///   miss) and its checks can run. We always hand off with an existing non-stale summary.
/// - SyncingNetworkState : A mandatory fetch failed and we retry (with backoff)
/// - ErrorState : A mandatory fetch exhausted its retries, preventing us from proceeding
/// - OfflineState : the connectivity monitor is telling we're not connected
/// - DecentralisedState : The loaded account is set to "decentralised" mode
pub(crate) struct SyncingNetworkState {
    result_rx: Fuse<oneshot::Receiver<SyncResult>>,
    sync_cancel_token: Option<DropGuard>,
}

impl SyncingNetworkState {
    pub(crate) async fn enter<C: ConnectivityMonitor>(
        shared_state: &mut SharedAccountState<C>,
        sync_mode: SyncMode,
    ) -> (
        Box<dyn AccountControllerStateHandler<C>>,
        PrivateAccountControllerState,
    ) {
        let Some(account_identity) = shared_state
            .account
            .as_ref()
            .map(|state| &state.account_identity)
        else {
            return LoggedOutState::enter(shared_state).await;
        };

        if account_identity.mode == StoredAccountMode::Decentralised {
            return DecentralisedState::enter();
        }

        let Some(device) = shared_state.device.clone() else {
            return ErrorState::enter(
                shared_state,
                AccountControllerErrorStateReason::Internal {
                    context: SYNCING_NETWORK_STATE_CONTEXT.into(),
                    details: "Logged in, but no device keys".into(),
                },
            )
            .await;
        };

        let vpn_api_client = shared_state.vpn_api_client.clone();
        let storage_op_sender = shared_state.storage_op_sender.clone();

        // Use the provided sync mode unless there is no cache
        let has_summary = shared_state.summary.is_some();
        let sync_mode = if !has_summary {
            SyncMode::Mandatory
        } else {
            sync_mode
        };
        tracing::debug!("Optimistic sync? : {}", sync_mode == SyncMode::Optimistic);

        let (result_tx, result_rx) = oneshot::channel();
        let sync_cancel_token = CancellationToken::new();

        // This handle does not need to be awaited since event channel and cancellation token are sufficient.
        let account_id = account_identity.id.clone();
        let account_mode = account_identity.mode;
        let child_token = sync_cancel_token.child_token().clone();
        let _syncing_state_handle = tokio::spawn(async move {
            child_token
                .run_until_cancelled_owned(SyncingNetworkState::sync_network(
                    result_tx,
                    vpn_api_client,
                    storage_op_sender,
                    &account_id,
                    account_mode,
                    device,
                    sync_mode,
                ))
                .await
        });

        (
            Box::new(Self {
                result_rx: result_rx.fuse(),
                sync_cancel_token: Some(sync_cancel_token.drop_guard()),
            }),
            PrivateAccountControllerState::Syncing,
        )
    }

    async fn sync_network(
        result_tx: oneshot::Sender<SyncResult>,
        vpn_api_client: VpnApiClient,
        storage_op_sender: mpsc::UnboundedSender<AccountStorageOp>,
        account_id: &str,
        account_mode: StoredAccountMode,
        device: Device,
        sync_mode: SyncMode,
    ) {
        let fetch = async {
            match Self::fetch_summary(&vpn_api_client, account_id, account_mode, &device).await {
                Err(SyncError::DeviceNotRegistered) => {
                    Self::register_device(&vpn_api_client, &storage_op_sender, &device).await?;
                    Self::fetch_summary(&vpn_api_client, account_id, account_mode, &device).await
                }
                result => result,
            }
        };

        let sync_result = match sync_mode {
            SyncMode::Optimistic => {
                match tokio::time::timeout(OPTIMISTIC_SYNC_TIMEOUT, fetch).await {
                    Ok(Ok(summary)) => Ok(Some(summary)),
                    Ok(Err(err)) => {
                        // We are packing all errors here, but we don't expect a lot of errors that aren't API failure
                        // Hence it can wait a next forced sync
                        tracing::warn!(
                            "optimistic account summary sync ended with an error : {err}"
                        );
                        Ok(None)
                    }
                    Err(_elapsed) => {
                        tracing::warn!(
                            skip_sentry = true,
                            "optimistic account summary sync timed out"
                        );
                        Ok(None)
                    }
                }
            }
            SyncMode::Mandatory => fetch.await.map(Some),
        };
        result_tx.send(sync_result).ok();
    }

    async fn register_device(
        vpn_api_client: &VpnApiClient,
        storage_op_sender: &mpsc::UnboundedSender<AccountStorageOp>,
        device: &Device,
    ) -> Result<(), SyncError> {
        tracing::info!("Registering device with the account");
        let vpn_api_account = request_vpn_api_account(storage_op_sender)
            .await
            .map_err(|err| {
                tracing::warn!("Can't load account to register device: {err}");
                SyncError::DeviceNotRegistered
            })?;
        vpn_api_client
            .register_device(&vpn_api_account, device)
            .await
            .map(|_| ())
            .map_err(|err| {
                trace_err_chain!(err, "failed to register device");
                SyncError::DeviceNotRegistered
            })
    }

    async fn fetch_summary(
        vpn_api_client: &VpnApiClient,
        account_id: &str,
        account_mode: StoredAccountMode,
        device: &Device,
    ) -> Result<VpnAccountSummary, SyncError> {
        let summary = vpn_api_client
            .get_account_summary_with_device(account_id, device)
            .await?;

        // The full summary holds the account address, auth methods and device keys;
        // log only the state that matters for troubleshooting.
        let account_summary = &summary.account_summary;
        tracing::debug!(
            "Account summary: account status {:?}, subscription active: {}, devices {}/{}, active device: {:?}",
            account_summary.account.status,
            account_summary.subscription.is_active,
            account_summary.devices.active,
            account_summary.devices.max,
            summary.active_device.as_ref().map(|device| &device.status),
        );

        let summary = VpnAccountSummary::from_parts(&summary, VpnAccountMode::from(account_mode))
            .map_err(|err| SyncError::ApiResponseError {
            details: format!("Failed to create account summary from API response: {err}"),
        })?;

        Ok(summary)
    }
}

#[async_trait::async_trait]
impl<C: ConnectivityMonitor> AccountControllerStateHandler<C> for SyncingNetworkState {
    async fn handle_event(
        mut self: Box<Self>,
        shutdown_token: &CancellationToken,
        command_rx: &'async_trait mut mpsc::UnboundedReceiver<AccountCommand>,
        shared_state: &'async_trait mut SharedAccountState<C>,
    ) -> NextAccountControllerState<C> {
        tokio::select! {
            biased;
            _ = shutdown_token.cancelled() => {
                NextAccountControllerState::Finished
            }
            Some(connectivity) = shared_state.connectivity_handle.next() => {
                if connectivity.is_offline() {
                    NextAccountControllerState::NewState(OfflineState::enter())
                } else {
                    NextAccountControllerState::SameState(self)
                }
            }
            sync_result = &mut self.result_rx => {
                match sync_result {
                    Ok(Ok(Some(response))) => {
                        // The summary is stored (and propagated to disk) even if the subsequent
                        // local checks eventually fail.
                        if let Err(err) = shared_state.store_summary(response).await {
                            trace_err_chain!(err, "failed to store account summary");
                        }
                        NextAccountControllerState::NewState(SyncingLocalState::enter(shared_state).await)

                    }
                    Ok(Ok(None)) => {
                        // An optimistic refresh failed, no big deal
                        NextAccountControllerState::NewState(SyncingLocalState::enter(shared_state).await)
                    }
                    Ok(Err(err)) => {
                        // A mandatory sync failed
                        trace_err_chain!(err, "Mandatory sync failed");
                        NextAccountControllerState::NewState(ErrorState::enter(shared_state, err.into_error_reason()).await)
                    }
                    Err(e) => {
                        tracing::error!("No result from network sync, task probably got cancelled : {e}");
                        NextAccountControllerState::SameState(self)
                    }
                }
            }
            Some(command) = command_rx.recv() => {
                match command {
                    AccountCommand::CreateAccount(return_sender, _) => return_sender.send(Err(Error::ExistingAccount)),
                    AccountCommand::StoreAccount(return_sender, _) => return_sender.send(Err(Error::ExistingAccount)),
                    AccountCommand::RegisterAccount(return_sender, account, platform) => {
                        let res = handler::handle_register_account(shared_state, account, platform).await;
                        return_sender.send(res);
                    }
                    AccountCommand::RedeemFreepass(return_sender, account, code) => {
                        let res = handler::handle_redeem_freepass(shared_state, account, code).await;
                        return_sender.send(res);
                    }
                    AccountCommand::ForgetAccount(return_sender) => {
                        let res = handler::handle_forget_account(shared_state).await;
                        let error = res.is_err();
                        return_sender.send(res);
                        return if error {
                            NextAccountControllerState::SameState(self)
                        } else {
                            NextAccountControllerState::NewState(LoggedOutState::enter(shared_state).await)
                        }
                    },
                    AccountCommand::DeleteAccount(return_sender) => {
                        let res = handler::handle_delete_account(shared_state).await;
                        let error = res.is_err();
                        return_sender.send(res);
                        return if error {
                            NextAccountControllerState::SameState(self)
                        } else {
                            NextAccountControllerState::NewState(LoggedOutState::enter(shared_state).await)
                        }
                    },
                    AccountCommand::LinkAccount(return_sender, privy_account) => {
                        let res = handler::handle_link_account(shared_state, privy_account).await;
                        return_sender.send(res);
                    },
                    AccountCommand::StartPairing(return_sender) => {
                        let res = handler::handle_qr_pair_account(shared_state).await;
                        return_sender.send(res);
                    },
                    AccountCommand::ScannedKey(return_sender, _) => return_sender.send(Err(Error::ExistingAccount)),
                    AccountCommand::VerifiedPairingPin(return_sender, session_id) => {
                        let res = handler::handle_qr_verified_pairing_pin(shared_state, session_id).await;
                        return_sender.send(res);
                    },
                    AccountCommand::CancelPairingProcess(return_sender) => {
                        return_sender.send(handler::handle_qr_cancel_pairing_process(shared_state));
                    },
                    AccountCommand::RotateKeys(return_sender) => {
                        let res = handler::handle_rotate_keys(shared_state).await;
                        return_sender.send(res);
                    },
                    AccountCommand::AccountBalance(return_sender) => return_sender.send(Err(Error::AccountNotDecentralised)),
                    AccountCommand::ObtainTicketbooks(return_sender) => return_sender.send(Err(Error::AccountNotDecentralised)),
                    AccountCommand::RegisterDevice(return_sender) => {
                        let res = handler::handle_register_device(shared_state).await;
                        let registered = res.is_ok();
                        return_sender.send(res);
                        if registered {
                            return NextAccountControllerState::NewState(SyncingNetworkState::enter(shared_state, SyncMode::Mandatory).await);
                        }
                    },
                    AccountCommand::RefreshAccountState(return_sender, force) => {
                        return_sender.send(Ok(()));
                        return if shared_state.firewall_active {
                            NextAccountControllerState::SameState(self)
                        } else {
                            if force {
                                if let Err(err) = shared_state.mark_summary_as_stale().await {
                                    trace_err_chain!(err, "failed to mark account summary as stale");
                                }
                                return NextAccountControllerState::NewState(SyncingNetworkState::enter(shared_state, SyncMode::Mandatory).await);
                            } else {
                                return NextAccountControllerState::NewState(SyncingNetworkState::enter(shared_state, SyncMode::Optimistic).await);
                            }
                        }
                    },
                    AccountCommand::ResetDeviceIdentity(return_sender, seed) => {
                        return_sender.send(handler::handle_reset_device_identity(shared_state, seed).await);
                        return NextAccountControllerState::NewState(SyncingNetworkState::enter(shared_state, SyncMode::Mandatory).await);
                    },

                    AccountCommand::VpnApiFirewallDown(return_sender) =>  {
                        return_sender.send(Ok(()));
                        // No-op if the firewall was already down
                        if shared_state.set_firewall_state(false) {
                            return NextAccountControllerState::NewState(SyncingNetworkState::enter(shared_state, SyncMode::Optimistic).await);
                        }
                    },

                    AccountCommand::VpnApiFirewallUp(return_sender) => {
                        if shared_state.set_firewall_state(true) {
                            // Explicitly cancel sync task since the same state persists.
                            // Sync will restart once firewall permits traffic to flow again.
                            self.sync_cancel_token.take();
                        }
                        return_sender.send(Ok(()));
                    },

                    AccountCommand::Common(common_command) => {
                        common_handler::handle_common_command(common_command, shared_state).await
                    },
                }
                NextAccountControllerState::SameState(self)
            }

        }
    }
}

#[derive(Debug, thiserror::Error)]
enum SyncError {
    #[error("API request error: {0}")]
    ApiRequestError(String),

    #[error("API response error: {details}")]
    ApiResponseError { details: String },

    #[error("failed to unregister account")]
    UnregisteredAccount,

    #[error("device is not registered")]
    DeviceNotRegistered,
}

impl SyncError {
    /// Maps a network fetch failure to the reason carried into the error state.
    fn into_error_reason(self) -> AccountControllerErrorStateReason {
        use SyncError::*;
        match self {
            ApiRequestError(e) => AccountControllerErrorStateReason::ApiFailure {
                context: SYNCING_NETWORK_STATE_CONTEXT.into(),
                details: format!("Failure to reach the API {}", e),
            },
            ApiResponseError { details } => AccountControllerErrorStateReason::ApiFailure {
                context: SYNCING_NETWORK_STATE_CONTEXT.into(),
                details: format!("API returned an error: {}", details),
            },
            UnregisteredAccount => AccountControllerErrorStateReason::AccountStatusNotActive {
                status: "unregistered".into(),
            },
            DeviceNotRegistered => AccountControllerErrorStateReason::DeviceNotRegistered,
        }
    }
}

impl From<VpnApiClientError> for SyncError {
    fn from(value: VpnApiClientError) -> Self {
        match NymErrorResponse::try_from(value) {
            Ok(error_response) => {
                if error_response.is_account_not_found() {
                    // Request was fine, but account is unregistered
                    // Later down the line we can maybe register it here
                    SyncError::UnregisteredAccount
                } else if error_response.is_device_not_found() {
                    SyncError::DeviceNotRegistered
                } else {
                    SyncError::ApiResponseError {
                        details: error_response
                            .code_reference_id
                            .unwrap_or(error_response.message),
                    }
                }
            }
            Err(e) => SyncError::ApiRequestError(e.to_string()),
        }
    }
}
