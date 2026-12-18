// Copyright 2026 - Nym Technologies SA <contact@nymtech.net>
// SPDX-License-Identifier: GPL-3.0-only

use nym_secure_enclave::{KeychainAccess, KeychainItem};
use nym_vpn_store::{
    keys::device::DeviceKeysPaths,
    master_key::{KeySecret, MasterKey, MasterKeyStorageError, keychain::KeychainMasterKeyStorage},
};

use super::StorageConfig;

pub type PlatformDeviceKeys = nym_vpn_store::keys::device::KeychainKeys;

/// Keys stay in the default access group of the daemon.
pub const KEYCHAIN_ACCESS_GROUP: Option<&str> = None;

/// Keychain services of the items, each stored per network.
const MASTER_KEY_KEYCHAIN_SERVICE: &str = "net.nymtech.vpn.master-key";
const DEVICE_KEYS_KEYCHAIN_SERVICE: &str = "net.nymtech.vpn.device-keys";

fn keychain_item(config: &StorageConfig, service: &str) -> KeychainItem {
    config.keychain.item(
        service,
        &config.network_name,
        KeychainAccess::AfterFirstUnlockThisDeviceOnly,
    )
}

pub async fn master_key(
    config: &StorageConfig,
) -> Result<Option<MasterKey>, MasterKeyStorageError> {
    KeychainMasterKeyStorage::new(keychain_item(config, MASTER_KEY_KEYCHAIN_SERVICE))
        .load_or_create()
        .await
        .map(Some)
}

/// Moves plaintext device keys found on disk to the keychain.
pub fn device_keys(config: &StorageConfig, _key_secret: Option<KeySecret>) -> PlatformDeviceKeys {
    PlatformDeviceKeys::new(keychain_item(config, DEVICE_KEYS_KEYCHAIN_SERVICE))
        .with_plaintext_migration(DeviceKeysPaths::new(&config.base_data_directory))
}
