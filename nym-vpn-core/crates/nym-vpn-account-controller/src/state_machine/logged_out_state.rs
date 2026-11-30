// Copyright 2025 - Nym Technologies SA <contact@nymtech.net>
// SPDX-License-Identifier: GPL-3.0-only

use crate::{
    Error, SharedAccountState,
    commands::{AccountCommand, CommonCommand, ReturnSender, common_handler, handler},
    state_machine::{
        AccountControllerStateHandler, NextAccountControllerState, OfflineState,
        PrivateAccountControllerState, SyncMode, SyncingNetworkState,
    },
};
use nym_offline_monitor::ConnectivityMonitor;
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

/// LoggedOut state
/// We are logged out
/// - We are online
/// - No account is stored
/// - This device does not have an identity
///
/// Our actions are limited, because most commands require an account.
///
///
/// Possible next state :
/// - SyncingNetworkState : A successful store_account command handling leads us into SyncingNetworkState, to determine where we are at
/// - OfflineState : the connectivity monitor is telling we're not connected
///
pub struct LoggedOutState;

impl LoggedOutState {
    pub async fn enter<C: ConnectivityMonitor>(
        shared_state: &mut SharedAccountState<C>,
    ) -> (
        Box<dyn AccountControllerStateHandler<C>>,
        PrivateAccountControllerState,
    ) {
        // No account: nothing for a credential fetcher to do.
        let _ = shared_state.clear_credential_fetcher().await;
        shared_state.qr_pairing_handler.cancel_pairing_check();

        (Box::new(Self), PrivateAccountControllerState::LoggedOut)
    }
}

#[async_trait::async_trait]
impl<C: ConnectivityMonitor> AccountControllerStateHandler<C> for LoggedOutState {
    async fn handle_event(
        mut self: Box<Self>,
        shutdown_token: &CancellationToken,
        command_rx: &'async_trait mut mpsc::UnboundedReceiver<AccountCommand>,
        shared_state: &'async_trait mut SharedAccountState<C>,
    ) -> NextAccountControllerState<C> {
        tokio::select! {
            Some(command) = command_rx.recv() => {
                // Intentionally no command grouping for clarity
                match command {
                    AccountCommand::CreateAccount(return_sender, freepass) => {
                        return if let Err(e) = handler::handle_create_account(shared_state, freepass).await {
                            return_sender.send(Err(e));
                            NextAccountControllerState::SameState(self)
                        } else {
                            return_sender.send(Ok(()));
                            shared_state.qr_pairing_handler.cancel_get_pairing_secret();
                            NextAccountControllerState::NewState(SyncingNetworkState::enter(shared_state, SyncMode::Mandatory).await)
                        }
                    }
                    AccountCommand::StoreAccount(return_sender, storable_account) => {
                        return match handler::handle_store_account(shared_state, storable_account).await {
                            Err(e) => {
                                return_sender.send(Err(e));
                                NextAccountControllerState::SameState(self)
                            }
                            Ok(vpn_account) => {
                                return_sender.send(Ok(()));
                                shared_state.qr_pairing_handler.cancel_get_pairing_secret();
                                handler::handle_register_device_on_login(shared_state, &vpn_account).await;
                                NextAccountControllerState::NewState(SyncingNetworkState::enter(shared_state, SyncMode::Mandatory).await)
                            }
                        }
                    },
                    AccountCommand::ForgetAccount(return_sender) => return_sender.send(Ok(())),
                    AccountCommand::DeleteAccount(return_sender) => return_no_account(return_sender),
                    AccountCommand::LinkAccount(return_sender, _) => return_no_account(return_sender),
                    AccountCommand::StartPairing(return_sender) => return_no_account(return_sender),
                    AccountCommand::ScannedKey(return_sender, remote_qr_pub_key) => {
                        return_sender.send(handler::handle_qr_scanned_key(shared_state, &remote_qr_pub_key).await);
                    }
                    AccountCommand::VerifiedPairingPin(return_sender, _) => return_no_account(return_sender),
                    AccountCommand::CancelPairingProcess(return_sender) => {
                        return_sender.send(handler::handle_qr_cancel_pairing_process(shared_state));
                    },
                    AccountCommand::RotateKeys(return_sender) => return_sender.send(Ok(())),
                    AccountCommand::AccountBalance(return_sender) => return_no_account(return_sender),
                    AccountCommand::ObtainTicketbooks(return_sender) => return_no_account(return_sender),
                    // We don't even have an identity at this point, so we might as well not do anything
                    AccountCommand::ResetDeviceIdentity(return_sender, _) => return_sender.send(Ok(())),

                    AccountCommand::RegisterAccount(return_sender, _, _) => return_no_account(return_sender),
                    AccountCommand::RedeemFreepass(return_sender, _, _) => return_no_account(return_sender),
                    AccountCommand::RegisterDevice(return_sender) => return_no_account(return_sender),
                    AccountCommand::RefreshAccountState(return_sender, _) => return_no_account(return_sender),
                    AccountCommand::VpnApiFirewallDown(return_sender) =>  {
                        shared_state.set_firewall_state(false);
                        return_sender.send(Ok(()));
                    },
                    AccountCommand::VpnApiFirewallUp(return_sender) => {
                        shared_state.set_firewall_state(true);
                        return_sender.send(Ok(()));
                    },

                    AccountCommand::Common(common_command) => {
                        match common_command {
                            CommonCommand::GetAccountIdentity(return_sender) => return_sender.send(Ok(None)),
                            CommonCommand::GetCanonicalAccountIdentity(return_sender) => return_sender.send(Ok(None)),
                            CommonCommand::GetAccountMode(return_sender) => return_sender.send(Ok(None)),
                            CommonCommand::GetStoredAccount(return_sender) => return_sender.send(Ok(None)),
                            CommonCommand::GetDeviceIdentity(return_sender) => return_sender.send(Ok(None)),

                            CommonCommand::GetUsage(return_sender) => return_no_account(return_sender),
                            CommonCommand::GetDevices(return_sender) => return_no_account(return_sender),
                            CommonCommand::GetActiveDevices(return_sender) => return_no_account(return_sender),
                            CommonCommand::GetAccountSummary(return_sender) => return_sender.send(Ok(None)),
                            CommonCommand::IsTrialEligible(return_sender) => return_no_account(return_sender),
                            CommonCommand::CheckAppleIntroOfferEligibility(return_sender, _, _) => return_no_account(return_sender),
                            CommonCommand::ApplyFreepass(return_sender, _) => return_no_account(return_sender),
                            CommonCommand::GetDeeplink(return_sender, params) => return_sender.send(common_handler::handle_get_deeplink(shared_state, params).await),
                            CommonCommand::GetAutologinDeeplink(return_sender, params) => return_sender.send(common_handler::handle_get_autologin_deeplink(shared_state, params).await),
                            CommonCommand::DeriveDeeplinkMnemonic(return_sender, deeplink_callback_url) => return_sender.send(common_handler::handle_derive_deeplink_mnemonic(shared_state, deeplink_callback_url).await),
                        }
                    },
                }
                NextAccountControllerState::SameState(self)
            }
            Some(connectivity) = shared_state.connectivity_handle.next() => {
                if connectivity.is_offline() {
                    NextAccountControllerState::NewState(OfflineState::enter())
                } else {
                    NextAccountControllerState::SameState(self)
                }
            }
            _ = shutdown_token.cancelled() => {
                NextAccountControllerState::Finished
            }
        }
    }
}

fn return_no_account<S>(result_tx: ReturnSender<S, Error>)
where
    S: std::fmt::Debug + std::marker::Send,
{
    result_tx.send(Err(Error::NoAccountStored))
}
