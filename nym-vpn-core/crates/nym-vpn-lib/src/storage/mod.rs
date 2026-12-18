// Copyright 2024 - Nym Technologies SA <contact@nymtech.net>
// SPDX-License-Identifier: GPL-3.0-only

#[cfg(target_os = "macos")]
mod apple;
#[cfg(target_os = "linux")]
mod linux;
#[cfg(not(any(target_os = "macos", target_os = "windows", target_os = "linux")))]
mod other;
#[cfg(target_os = "windows")]
mod windows;

#[cfg(target_os = "windows")]
use self::windows as platform;
#[cfg(target_os = "macos")]
use apple as platform;
#[cfg(target_os = "linux")]
use linux as platform;
#[cfg(not(any(target_os = "macos", target_os = "windows", target_os = "linux")))]
use other as platform;

use std::path::PathBuf;
#[cfg(any(target_os = "windows", target_os = "linux"))]
use std::sync::Arc;

#[cfg(target_os = "macos")]
use nym_secure_enclave::Keychain;
#[cfg(any(target_os = "windows", target_os = "linux"))]
use nym_secure_enclave::SecureEnclave;
use nym_vpn_lib_types::{StorableAccount, VpnAccountSummary};
use nym_vpn_store::{
    account::{AccountInformationStorage, on_disk::OnDiskMnemonicStorageError},
    account_summary::{
        AccountSummaryStorage,
        on_disk::{OnDiskAccountSummaryStorage, OnDiskAccountSummaryStorageError},
    },
    keys::device::{DeviceKeyStore, DeviceKeys},
    master_key::{MasterKey, MasterKeyStorageError, StorageKeys, StoreFile},
    store_ciphers::{aes_gcm_cipher::AesGcmStoreCipher, noop_cipher::NoopStoreCipher},
};
use typed_builder::TypedBuilder;

#[cfg(target_os = "macos")]
pub use apple::KEYCHAIN_ACCESS_GROUP;
use platform::PlatformDeviceKeys;

const MNEMONIC_FILE_NAME: &str = "mnemonic.json";
const ACCOUNT_SUMMARY_FILE_NAME: &str = "account_summary.bin";

/// Plaintext file replaced by the encrypted account summary
const LEGACY_ACCOUNT_SUMMARY_FILE_NAME: &str = "account_summary.json";

/// Configuration of [`VpnClientOnDiskStorage`].
///
/// The master key is stored per `network_name` in `keychain` on macOS, and in a file encrypted
/// with a key held by `secure_enclave` on Windows and Linux. On Linux without `systemd-creds` there
/// is nothing to protect the key with, so it is stored unencrypted and relies on file permissions.
/// Other platforms have no master key and store data unencrypted.
#[derive(TypedBuilder)]
pub struct StorageConfig {
    /// Directory of the network the storage belongs to.
    #[builder(setter(into))]
    base_data_directory: PathBuf,

    /// Account of the keychain items.
    #[cfg(target_os = "macos")]
    #[builder(setter(into))]
    network_name: String,

    #[cfg(target_os = "macos")]
    keychain: Keychain,

    #[cfg(any(target_os = "windows", target_os = "linux"))]
    secure_enclave: Arc<SecureEnclave>,
}

pub struct VpnClientOnDiskStorage {
    key_store: PlatformDeviceKeys,
    account_storage: nym_vpn_store::account::on_disk::OnDiskAccountStorage,
    summary_storage: OnDiskAccountSummaryStorage,
    storage_keys: Option<StorageKeys>,
}

impl VpnClientOnDiskStorage {
    /// Creates the storage, loading the master key or creating it on first use.
    pub async fn new(config: StorageConfig) -> Result<Self, MasterKeyStorageError> {
        let master_key = platform::master_key(&config).await?;
        let storage_keys = master_key
            .as_ref()
            .map(MasterKey::derive_storage_keys)
            .transpose()?;
        let summary_cipher = master_key
            .as_ref()
            .map(|master_key| master_key.derive_store_cipher(StoreFile::AccountSummary))
            .transpose()?;
        drop(master_key);

        Ok(Self::with_keys(config, storage_keys, summary_cipher))
    }

    /// Creates the storage without encryption, on platforms without a master key.
    #[cfg(not(any(target_os = "macos", target_os = "windows", target_os = "linux")))]
    pub fn unencrypted(config: StorageConfig) -> Self {
        Self::with_keys(config, None, None)
    }

    /// Keys encrypting the on-disk databases and private key files, if the platform has a master key.
    pub fn storage_keys(&self) -> Option<&StorageKeys> {
        self.storage_keys.as_ref()
    }

    fn with_keys(
        config: StorageConfig,
        storage_keys: Option<StorageKeys>,
        summary_cipher: Option<AesGcmStoreCipher>,
    ) -> Self {
        let base_data_directory = &config.base_data_directory;

        let summary_storage = match summary_cipher {
            Some(cipher) => OnDiskAccountSummaryStorage::new(
                base_data_directory.join(ACCOUNT_SUMMARY_FILE_NAME),
                cipher,
            )
            .with_legacy_plaintext(base_data_directory.join(LEGACY_ACCOUNT_SUMMARY_FILE_NAME)),
            None => OnDiskAccountSummaryStorage::new(
                base_data_directory.join(LEGACY_ACCOUNT_SUMMARY_FILE_NAME),
                NoopStoreCipher,
            ),
        };

        let key_store = platform::device_keys(
            &config,
            storage_keys.as_ref().map(|keys| keys.key_secret.clone()),
        );
        let account_storage = nym_vpn_store::account::on_disk::OnDiskAccountStorage::new(
            base_data_directory.join(MNEMONIC_FILE_NAME),
        );

        VpnClientOnDiskStorage {
            key_store,
            account_storage,
            summary_storage,
            storage_keys,
        }
    }
}

impl nym_vpn_store::VpnStorage for VpnClientOnDiskStorage {}

#[async_trait::async_trait]
impl DeviceKeyStore for VpnClientOnDiskStorage {
    type StorageError = <PlatformDeviceKeys as DeviceKeyStore>::StorageError;

    async fn load_keys(&self) -> Result<Option<DeviceKeys>, Self::StorageError> {
        self.key_store.load_keys().await
    }

    async fn store_keys(&self, keys: &DeviceKeys) -> Result<(), Self::StorageError> {
        self.key_store.store_keys(keys).await
    }

    async fn init_keys(&self, seed: Option<[u8; 32]>) -> Result<(), Self::StorageError> {
        self.key_store.init_keys(seed).await
    }

    async fn reset_keys(&self, seed: Option<[u8; 32]>) -> Result<(), Self::StorageError> {
        self.key_store.reset_keys(seed).await
    }

    async fn remove_keys(&self) -> Result<(), Self::StorageError> {
        self.key_store.remove_keys().await
    }
}

#[async_trait::async_trait]
impl AccountInformationStorage for VpnClientOnDiskStorage {
    type StorageError = OnDiskMnemonicStorageError;

    async fn load_account(&self) -> Result<Option<StorableAccount>, Self::StorageError> {
        self.account_storage.load_account().await
    }

    async fn store_account(&self, account: StorableAccount) -> Result<(), Self::StorageError> {
        self.account_storage.store_account(account).await
    }

    async fn remove_account(&self) -> Result<(), Self::StorageError> {
        self.account_storage.remove_account().await
    }
}

#[async_trait::async_trait]
impl AccountSummaryStorage for VpnClientOnDiskStorage {
    type StorageError = OnDiskAccountSummaryStorageError;

    async fn load_summary(&self) -> Result<Option<VpnAccountSummary>, Self::StorageError> {
        self.summary_storage.load_summary().await
    }

    async fn store_summary(&self, summary: &VpnAccountSummary) -> Result<(), Self::StorageError> {
        self.summary_storage.store_summary(summary).await
    }

    async fn remove_summary(&self) -> Result<(), Self::StorageError> {
        self.summary_storage.remove_summary().await
    }
}
