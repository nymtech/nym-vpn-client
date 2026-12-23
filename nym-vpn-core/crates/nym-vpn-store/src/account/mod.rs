// Copyright 2024 - Nym Technologies SA <contact@nymtech.net>
// SPDX-License-Identifier: GPL-3.0-only

use std::error::Error;

use bip39::Mnemonic;
use nym_credentials_interface::KeyPairUser;
use nym_validator_client::{
    DirectSecp256k1HdWallet,
    signing::{direct_wallet::DirectSecp256k1HdWalletError, signer::OfflineSigner},
};
use nym_vpn_lib_types::StoredAccountMode;
use serde::{Deserialize, Serialize};
use zeroize::ZeroizeOnDrop;

pub mod ephemeral;
#[cfg(any(target_os = "ios", target_os = "macos"))]
pub mod keychain;
pub mod on_disk;

#[derive(Debug, thiserror::Error)]
pub enum DeviceAccountError {
    #[error("wallet error")]
    Wallet(#[from] DirectSecp256k1HdWalletError),

    #[error("no accounts in wallet")]
    NoAccounts,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StoredAccountIdentity {
    /// Cosmos account identifier of the first derived account.
    pub id: String, // nym_validator_client::nyxd::AccountId,

    /// Base58-encoded public (secp256k1) key of the first derived account.
    pub pub_key: String,

    /// Mode of operation of this account
    pub mode: StoredAccountMode,

    /// Base64-encoded signature on the account identifier of this account.
    // Note that it is seemingly (?) only ever used once during account creation,
    // so lack of replay protection whilst sketchy is fine.
    pub signature_base64: String,
}

impl StoredAccountIdentity {
    pub fn new(mnemonic: Mnemonic, mode: StoredAccountMode) -> Result<Self, DeviceAccountError> {
        let wallet = DirectSecp256k1HdWallet::checked_from_mnemonic("n", mnemonic)?;
        Self::derive_from_wallet(wallet, mode)
    }

    fn derive_from_wallet(
        wallet: DirectSecp256k1HdWallet,
        mode: StoredAccountMode,
    ) -> Result<Self, DeviceAccountError> {
        let accounts = wallet.get_accounts();
        let Some(first) = accounts.first() else {
            return Err(DeviceAccountError::NoAccounts);
        };
        let address = first.address();
        let id = address.to_string();
        let raw_pub_key = first.public_key();
        let pub_key = bs58::encode(raw_pub_key.to_bytes()).into_string();

        let signature = wallet.sign_raw(address, &id)?;
        let signature_bytes = signature.to_bytes();
        let signature_base64 = base64_url::encode(&signature_bytes);

        Ok(Self {
            id,
            pub_key,
            mode,
            signature_base64,
        })
    }
}

pub const ECASH_SEED_LEN: usize = 32;
// pub type EcashSeed = [u8; ECASH_SEED_LEN];

#[derive(Clone, ZeroizeOnDrop, Serialize, Deserialize, Eq, PartialEq)]
pub struct EcashSeed([u8; ECASH_SEED_LEN]);

impl AsRef<[u8; ECASH_SEED_LEN]> for EcashSeed {
    fn as_ref(&self) -> &[u8; ECASH_SEED_LEN] {
        &self.0
    }
}

impl std::fmt::Debug for EcashSeed {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("EcashSeed").finish_non_exhaustive()
    }
}

/// Account information persisted while logged in
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StoredAccountInformation {
    pub account_identity: StoredAccountIdentity,
    pub ecash_keypair: KeyPairUser,
}

impl std::fmt::Debug for StoredAccountInformation {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("StoredAccountInformation")
            .field("account_identity", &self.account_identity)
            .field("ecash_keypair", &"[redacted]")
            .finish()
    }
}

#[async_trait::async_trait]
pub trait AccountInformationStorage {
    type StorageError: Error + Send + Sync + 'static;

    /// Returns `None` when no state is stored.
    async fn load_account(&self) -> Result<Option<StoredAccountInformation>, Self::StorageError>;

    async fn store_account(
        &self,
        state: StoredAccountInformation,
    ) -> Result<(), Self::StorageError>;

    async fn remove_account(&self) -> Result<(), Self::StorageError>;
}
