// Copyright 2024 - Nym Technologies SA <contact@nymtech.net>
// SPDX-License-Identifier: GPL-3.0-only

use crate::{Error, Result, commands::ReturnSender};
use nym_vpn_account::{VpnAccount, derive_ecash_keypair};
use nym_vpn_api_client::types::Device;
use nym_vpn_lib_types::{StorableAccount, VpnAccountSummary};
use nym_vpn_store::{
    VpnStorage,
    account::{StoredAccountIdentity, StoredAccountInformation},
    mnemonic::StoredMnemonic,
};
use tokio::sync::mpsc;

#[derive(Debug)]
pub(crate) struct AccountStorage<S>
where
    S: VpnStorage,
{
    storage: S,
}

impl<S> AccountStorage<S>
where
    S: VpnStorage,
{
    pub fn from(storage: S) -> Self {
        Self { storage }
    }

    pub async fn store_account(&self, account: StorableAccount) -> Result<()> {
        let account_identity = StoredAccountIdentity::new(account.mnemonic.clone(), account.mode)
            .map_err(|e| Error::InvalidMnemonic(e.into()))?;
        let ecash_keypair = derive_ecash_keypair(account.mnemonic.clone())
            .map_err(|err| Error::CreateEcashKeyPair(err.into()))?;

        self.remove_summary().await?;

        self.storage
            .store_mnemonic(StoredMnemonic {
                mnemonic: account.mnemonic,
            })
            .await
            .map_err(|err| Error::AccountStore(Box::new(err)))?;

        let result = self
            .storage
            .store_account(StoredAccountInformation {
                account_identity,
                ecash_keypair,
            })
            .await
            .map_err(|err| Error::AccountStore(Box::new(err)));

        // A leftover mnemonic would make every following log-in fail.
        if result.is_err()
            && let Err(err) = self.remove_account().await
        {
            tracing::error!("Failed to remove mnemonic: {err}");
        }
        result
    }

    pub async fn load_mnemonic(&self) -> Result<Option<StoredMnemonic>> {
        self.storage
            .load_mnemonic()
            .await
            .map_err(|err| Error::AccountStore(Box::new(err)))
    }

    pub async fn is_mnemonic_stored(&self) -> Result<bool> {
        self.storage
            .is_mnemonic_stored()
            .await
            .map_err(|err| Error::AccountStore(Box::new(err)))
    }

    pub async fn load_account_information(&self) -> Result<Option<StoredAccountInformation>> {
        self.storage
            .load_account()
            .await
            .map_err(|err| Error::AccountStore(Box::new(err)))
    }

    pub async fn remove_account(&self) -> Result<()> {
        self.storage
            .remove_mnemonic()
            .await
            .map_err(|err| Error::AccountStore(Box::new(err)))
    }

    pub async fn init_keys(&self) -> Result<()> {
        self.storage
            .init_keys(None)
            .await
            .map_err(|err| Error::KeyStore(Box::new(err)))
    }

    pub async fn reset_keys(&self, seed: Option<[u8; 32]>) -> Result<()> {
        self.storage
            .reset_keys(seed)
            .await
            .map_err(|err| Error::KeyStore(Box::new(err)))
    }

    pub async fn load_device_keys(&self) -> Result<Option<Device>> {
        let maybe_keys = self
            .storage
            .load_keys()
            .await
            .map_err(|err| Error::KeyStore(Box::new(err)))?;
        Ok(maybe_keys
            .map(|keys| Device::from(keys.device_keypair()))
            .inspect(|device| {
                tracing::debug!("Loading device keys: {}", device.identity_key());
            }))
    }

    pub async fn remove_device_keys(&self) -> Result<()> {
        self.storage
            .remove_keys()
            .await
            .map_err(|err| Error::KeyStore(Box::new(err)))
    }

    pub async fn load_summary(&self) -> Result<Option<VpnAccountSummary>> {
        self.storage
            .load_summary()
            .await
            .map_err(|err| Error::AccountSummaryStore(Box::new(err)))
    }

    pub async fn store_summary(&self, summary: &VpnAccountSummary) -> Result<()> {
        self.storage
            .store_summary(summary)
            .await
            .map_err(|err| Error::AccountSummaryStore(Box::new(err)))
    }

    pub async fn remove_summary(&self) -> Result<()> {
        self.storage
            .remove_summary()
            .await
            .map_err(|err| Error::AccountSummaryStore(Box::new(err)))
    }

    async fn init_account(&self, account: StorableAccount) -> Result<Device> {
        self.init_keys().await?;
        let device = self
            .load_device_keys()
            .await?
            .ok_or(Error::internal("No keys loaded right after initing them"))?;
        self.store_account(account).await?;

        Ok(device)
    }

    async fn reset_and_load_keys(&self, seed: Option<[u8; 32]>) -> Result<Device> {
        self.reset_keys(seed).await?;
        self.load_device_keys()
            .await?
            .ok_or(Error::internal("No keys loaded right after resetting them"))
    }

    async fn forget_account(&self) -> Result<()> {
        self.remove_account().await?;
        self.storage
            .remove_account()
            .await
            .map_err(|err| Error::AccountStore(Box::new(err)))?;
        self.remove_device_keys().await?;
        if let Err(err) = self.remove_summary().await {
            tracing::error!("Failed to remove account summary: {}", err);
        }
        Ok(())
    }

    async fn load_stored_account(&self) -> Result<Option<StorableAccount>> {
        let account_information = self.load_account_information().await?;

        match account_information {
            Some(StoredAccountInformation {
                account_identity, ..
            }) => self.load_mnemonic().await.map(|stored_mnemonic| {
                stored_mnemonic.map(|v| StorableAccount::new(v.mnemonic, account_identity.mode))
            }),
            None => Ok(None),
        }
    }

    pub(crate) async fn handle_storage_op(&self, op: AccountStorageOp) {
        match op {
            AccountStorageOp::GetStoredAccount(result_tx) => {
                result_tx.send(self.load_stored_account().await)
            }
            AccountStorageOp::StoreAccount(result_tx, account) => {
                result_tx.send(self.init_account(account).await)
            }
            AccountStorageOp::ForgetAccount(result_tx) => {
                result_tx.send(self.forget_account().await)
            }
            AccountStorageOp::ResetKeys(result_tx, seed) => {
                result_tx.send(self.reset_and_load_keys(seed).await)
            }
            AccountStorageOp::StoreAccountSummary(result_tx, summary) => {
                result_tx.send(self.store_summary(&summary).await)
            }
        }
    }
}

pub(crate) enum AccountStorageOp {
    GetStoredAccount(ReturnSender<Option<StorableAccount>, Error>),
    StoreAccount(ReturnSender<Device, Error>, StorableAccount),
    ForgetAccount(ReturnSender<(), Error>),
    ResetKeys(ReturnSender<Device, Error>, Option<[u8; 32]>),
    StoreAccountSummary(ReturnSender<(), Error>, Box<VpnAccountSummary>),
}

/// Retrieves the stored account through the storage task.
///
/// This goes into storage each time to trigger the platform's step-up authentication when secure
/// storage is used.
pub(crate) async fn request_stored_account(
    storage_op_sender: &mpsc::UnboundedSender<AccountStorageOp>,
) -> Result<Option<StorableAccount>> {
    let (tx, rx) = ReturnSender::new();
    storage_op_sender
        .send(AccountStorageOp::GetStoredAccount(tx))
        .map_err(Error::internal)?;
    rx.await.map_err(Error::internal)?
}

/// Materializes the stored account as [`VpnAccount`], which requires step-up authentication.
pub(crate) async fn request_vpn_api_account(
    storage_op_sender: &mpsc::UnboundedSender<AccountStorageOp>,
) -> Result<VpnAccount> {
    request_stored_account(storage_op_sender)
        .await?
        .ok_or(Error::NoAccountStored)
        .and_then(|account| VpnAccount::try_from(account).map_err(Error::internal))
}
