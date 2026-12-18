// Copyright 2026 - Nym Technologies SA <contact@nymtech.net>
// SPDX-License-Identifier: GPL-3.0-only

use nym_vpn_store::{
    keys::device::DeviceKeysPaths,
    master_key::{KeySecret, MasterKey, MasterKeyStorageError},
};

use super::StorageConfig;

pub type PlatformDeviceKeys = nym_vpn_store::keys::device::OnDiskKeys;

/// No master key, so data is stored unencrypted.
pub async fn master_key(
    _config: &StorageConfig,
) -> Result<Option<MasterKey>, MasterKeyStorageError> {
    Ok(None)
}

pub fn device_keys(config: &StorageConfig, key_secret: Option<KeySecret>) -> PlatformDeviceKeys {
    PlatformDeviceKeys::new(
        DeviceKeysPaths::new(&config.base_data_directory),
        key_secret,
    )
}
