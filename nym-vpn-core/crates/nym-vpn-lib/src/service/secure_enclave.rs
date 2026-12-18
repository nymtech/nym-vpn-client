// Copyright 2024 - Nym Technologies SA <contact@nymtech.net>
// SPDX-License-Identifier: GPL-3.0-only

#[cfg(windows)]
use std::path::PathBuf;
use std::sync::Arc;

use nym_secure_enclave::{SecureEnclave, SecureEnclaveConfig};

use super::Error;

pub fn create_secure_enclave(
    #[cfg(windows)] config_dir: impl Into<PathBuf>,
) -> Result<Arc<SecureEnclave>, Error> {
    let builder = SecureEnclaveConfig::builder();

    #[cfg(windows)]
    let builder = builder.config_dir(config_dir.into());

    let config = builder.build();
    SecureEnclave::new(config)
        .map_err(Error::CreateSecureEnclave)
        .map(Arc::new)
}
