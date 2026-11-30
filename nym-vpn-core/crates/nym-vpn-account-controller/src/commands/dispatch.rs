// Copyright 2025 - Nym Technologies SA <contact@nymtech.net>
// SPDX-License-Identifier: GPL-3.0-only

use crate::{
    Error,
    deeplink::{CreateDeeplinkParams, DeeplinkMnemonic},
};
use nym_validator_client::nyxd::Coin;
use nym_vpn_api_client::{
    response::{NymVpnDevice, NymVpnUsage},
    types::Platform,
};
use nym_vpn_lib_types::{
    AutologinResponse, QrPairingConfirmation, QrUrl, RegisterAccountResponse, StorableAccount,
    StoredAccountMode, VpnAccountSummary,
};
use tokio::sync::oneshot;

#[derive(Debug, strum::Display)]
pub enum AccountCommand {
    /// Generate a mnemonic and store it, redeeming the free pass first when given
    CreateAccount(ReturnSender<(), Error>, Option<String>),

    /// Store the given account
    StoreAccount(ReturnSender<(), Error>, StorableAccount),

    /// Register the given account (meant to take the stored mnemonic). DOES NOT STORE IT. This is only used my mobile for IAP at the moment
    RegisterAccount(
        ReturnSender<RegisterAccountResponse, Error>,
        StorableAccount,
        Platform,
    ),

    /// Create the given account on the API with a free pass applied. DOES NOT STORE IT.
    RedeemFreepass(ReturnSender<(), Error>, StorableAccount, String),

    /// Delete the stored account and every associated data
    ForgetAccount(ReturnSender<(), Error>),

    /// Delete the account on the VPN API, then delete the stored account and every associated data
    DeleteAccount(ReturnSender<(), Error>),

    /// Link another account with the currently logged-on API account
    LinkAccount(ReturnSender<(), Error>, StorableAccount),

    /// Pair another device to this logged-on account via a QR code
    StartPairing(ReturnSender<QrUrl, Error>),

    /// Pair this device to a logged-on device account via a QR code
    ScannedKey(ReturnSender<QrPairingConfirmation, Error>, String),

    /// After confirming PIN match, the account mnemonic can be shared, encrypted
    VerifiedPairingPin(ReturnSender<(), Error>, u32),

    /// Stop the running pairing process, e.g. when the user closes the pairing window
    CancelPairingProcess(ReturnSender<(), Error>),

    /// Rotate the wireguard keys
    RotateKeys(ReturnSender<(), Error>),

    /// Retrieve current, on-chain, balance of the account. Only applicable for decentralised accounts
    AccountBalance(ReturnSender<Vec<Coin>, Error>),

    /// Attempt to obtain one ticketbook (per type) for the decentralised account
    ObtainTicketbooks(ReturnSender<(), Error>),

    /// Reset the device identity, optionally take a seed for reproducibility
    ResetDeviceIdentity(ReturnSender<(), Error>, Option<[u8; 32]>),

    /// Register the device with the account if it is not registered yet
    RegisterDevice(ReturnSender<(), Error>),

    /// Re-evaluates the account state
    RefreshAccountState(ReturnSender<(), Error>, bool),

    /// Tells the AC it's firewalled off the VPN API, so it should stop/pause network communication
    VpnApiFirewallUp(ReturnSender<(), Error>),

    /// Tells the AC free to go ahead
    VpnApiFirewallDown(ReturnSender<(), Error>),

    /// Read-only commands
    Common(CommonCommand),
}

impl AccountCommand {
    pub fn return_error(self, error: Error) {
        match self {
            AccountCommand::CreateAccount(return_sender, _) => return_sender.send(Err(error)),
            AccountCommand::StoreAccount(return_sender, _) => return_sender.send(Err(error)),
            AccountCommand::RegisterAccount(return_sender, _, _) => return_sender.send(Err(error)),
            AccountCommand::RedeemFreepass(return_sender, _, _) => return_sender.send(Err(error)),
            AccountCommand::ForgetAccount(return_sender) => return_sender.send(Err(error)),
            AccountCommand::DeleteAccount(return_sender) => return_sender.send(Err(error)),
            AccountCommand::LinkAccount(return_sender, _) => return_sender.send(Err(error)),
            AccountCommand::StartPairing(return_sender) => return_sender.send(Err(error)),
            AccountCommand::ScannedKey(return_sender, _) => return_sender.send(Err(error)),
            AccountCommand::VerifiedPairingPin(return_sender, _) => return_sender.send(Err(error)),
            AccountCommand::CancelPairingProcess(return_sender) => return_sender.send(Err(error)),
            AccountCommand::RotateKeys(return_sender) => return_sender.send(Err(error)),
            AccountCommand::AccountBalance(return_sender) => return_sender.send(Err(error)),
            AccountCommand::ObtainTicketbooks(return_sender) => return_sender.send(Err(error)),
            AccountCommand::ResetDeviceIdentity(return_sender, _) => return_sender.send(Err(error)),
            AccountCommand::RegisterDevice(return_sender) => return_sender.send(Err(error)),
            AccountCommand::RefreshAccountState(return_sender, _) => return_sender.send(Err(error)),
            AccountCommand::VpnApiFirewallUp(return_sender) => return_sender.send(Err(error)),
            AccountCommand::VpnApiFirewallDown(return_sender) => return_sender.send(Err(error)),
            AccountCommand::Common(common_command) => match common_command {
                CommonCommand::GetStoredAccount(return_sender) => return_sender.send(Err(error)),
                CommonCommand::GetAccountIdentity(return_sender) => return_sender.send(Err(error)),
                CommonCommand::GetCanonicalAccountIdentity(return_sender) => {
                    return_sender.send(Err(error))
                }
                CommonCommand::GetAccountMode(return_sender) => return_sender.send(Err(error)),
                CommonCommand::GetDeviceIdentity(return_sender) => return_sender.send(Err(error)),
                CommonCommand::GetUsage(return_sender) => return_sender.send(Err(error)),
                CommonCommand::GetDevices(return_sender) => return_sender.send(Err(error)),
                CommonCommand::GetActiveDevices(return_sender) => return_sender.send(Err(error)),
                CommonCommand::GetAccountSummary(return_sender) => return_sender.send(Err(error)),
                CommonCommand::IsTrialEligible(return_sender) => return_sender.send(Err(error)),
                CommonCommand::CheckAppleIntroOfferEligibility(return_sender, _, _) => {
                    return_sender.send(Err(error))
                }
                CommonCommand::ApplyFreepass(return_sender, _) => return_sender.send(Err(error)),
                CommonCommand::GetDeeplink(return_sender, _) => return_sender.send(Err(error)),
                CommonCommand::GetAutologinDeeplink(return_sender, _) => {
                    return_sender.send(Err(error))
                }
                CommonCommand::DeriveDeeplinkMnemonic(return_sender, _) => {
                    return_sender.send(Err(error))
                }
            },
        }
    }
}

/// These commands have no impact on the state. Handling can be grouped in some cases
#[derive(Debug, strum::Display)]
pub enum CommonCommand {
    /// Returns Some(account) if an account is stored, None otherwise
    GetStoredAccount(ReturnSender<Option<StorableAccount>, Error>),

    /// Returns Some(address) if an account is stored, None otherwise
    GetAccountIdentity(ReturnSender<Option<String>, Error>),

    /// Returns the identifier of the canonical (API) account, or error.
    GetCanonicalAccountIdentity(ReturnSender<Option<String>, Error>),

    /// Returns Some(mode) if an account is logged-in, None otherwise
    GetAccountMode(ReturnSender<Option<StoredAccountMode>, Error>),

    /// Returns Some(id) if the current device has an identity (is registered), None otherwise
    GetDeviceIdentity(ReturnSender<Option<String>, Error>),

    /// Returns the state of the account
    GetUsage(ReturnSender<Vec<NymVpnUsage>, Error>),

    /// Get the list of devices registered to that account
    GetDevices(ReturnSender<Vec<NymVpnDevice>, Error>),

    /// Get the list of active devices registered to that account
    GetActiveDevices(ReturnSender<Vec<NymVpnDevice>, Error>),

    /// Returns the VPN account summary if the account is logged-in
    GetAccountSummary(ReturnSender<Option<VpnAccountSummary>, Error>),

    /// Asks the API whether the account may be offered a free trial. True when the API says so,
    /// or when the account is not registered with the API yet (no history). False otherwise.
    IsTrialEligible(ReturnSender<bool, Error>),

    /// Asks the API for a signed Apple introductory-offer eligibility token for the given product
    /// id and transaction id. The token is present only when the account may not be offered a
    /// free trial; an eligible account, or one not registered with the API yet, gets `None` and
    /// Apple's own rule decides.
    CheckAppleIntroOfferEligibility(ReturnSender<Option<String>, Error>, String, String),

    /// Redeems a free pass code on the account. The subscription arrives with the next sync.
    ApplyFreepass(ReturnSender<(), Error>, String),

    /// Return the deeplink URL for the specfied deeplink kind and name
    GetDeeplink(ReturnSender<String, Error>, CreateDeeplinkParams),

    /// Return the autologin deeplink URL for the specfied deeplink kind and name
    GetAutologinDeeplink(ReturnSender<AutologinResponse, Error>, CreateDeeplinkParams),

    /// Derive the mnemonic from the deeplink callback URL
    DeriveDeeplinkMnemonic(ReturnSender<DeeplinkMnemonic, Error>, String),
}

#[derive(Debug)]
pub struct ReturnSender<T, E> {
    sender: oneshot::Sender<Result<T, E>>,
}

impl<T, E> ReturnSender<T, E>
where
    T: std::fmt::Debug,
    E: std::fmt::Debug,
{
    pub fn new() -> (Self, oneshot::Receiver<Result<T, E>>) {
        let (sender, receiver) = oneshot::channel();
        (Self { sender }, receiver)
    }

    pub fn send(self, response: Result<T, E>)
    where
        T: Send,
        E: Send,
    {
        self.sender
            .send(response)
            .inspect_err(|_| {
                // Replies can carry tokens and ERROR lines reach Sentry, so the payload stays
                // out of the log.
                tracing::error!("Failed to send response: receiver dropped");
            })
            .ok();
    }
}
