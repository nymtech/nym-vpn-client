// Copyright 2024 - Nym Technologies SA <contact@nymtech.net>
// SPDX-License-Identifier: GPL-3.0-only

use std::{path::PathBuf, sync::Arc};

use nym_secure_enclave::{SecureEnclave, SecureEnclaveConfig};

use super::Error;

pub fn create_secure_enclave(
    #[cfg(windows)] config_dir: impl Into<PathBuf>,
) -> Result<Arc<SecureEnclave>, Error> {
    let builder = SecureEnclaveConfig::builder();

    #[cfg(target_os = "android")]
    let builder = builder.provider(parameters.secure_enclave_provider);

    #[cfg(target_os = "ios")]
    let builder = builder
        .auth(local_auth)
        .keychain_access_group(crate::storage::KEYCHAIN_ACCESS_GROUP);

    #[cfg(windows)]
    let builder = builder.config_dir(config_dir.into());

    let config = builder.build();
    SecureEnclave::new(config)
        .map_err(Error::CreateSecureEnclave)
        .map(Arc::new)
}
