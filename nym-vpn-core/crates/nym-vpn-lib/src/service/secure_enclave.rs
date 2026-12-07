// Copyright 2024 - Nym Technologies SA <contact@nymtech.net>
// SPDX-License-Identifier: GPL-3.0-only

use std::path::Path;

use nym_secure_enclave::{SecureEnclave, SecureEnclaveConfig};

use super::Error;

pub fn create_secure_enclave(network_data_dir: &Path) -> Result<SecureEnclave, Error> {
    let builder = SecureEnclaveConfig::builder();

    #[cfg(target_os = "android")]
    let builder = builder.provider(parameters.secure_enclave_provider);

    #[cfg(target_os = "ios")]
    let builder = builder
        .auth(local_auth)
        .keychain_access_group(crate::storage::KEYCHAIN_ACCESS_GROUP);

    #[cfg(windows)]
    let builder = builder.config_dir(network_data_dir);

    let config = builder.build();
    SecureEnclave::new(config).map_err(Error::CreateSecureEnclave)
}
