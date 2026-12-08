// Copyright 2026 Nym Technologies SA <contact@nymtech.net>
// SPDX-License-Identifier: GPL-3.0-only

use std::sync::Arc;

use windows::{
    Win32::{
        Foundation::{HLOCAL, LocalFree},
        Security::Cryptography::{
            CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN, CryptProtectData, CryptUnprotectData,
        },
    },
    core::PCWSTR,
};
use zeroize::{Zeroize, Zeroizing};

use super::run_blocking;

type Result<T, E = DpapiError> = std::result::Result<T, E>;

#[derive(thiserror::Error, Debug)]
pub enum DpapiError {
    #[error("failed to protect data: {0}")]
    Protect(#[source] windows::core::Error),

    #[error("failed to unprotect data: {0}")]
    Unprotect(#[source] windows::core::Error),

    #[error("data is too long")]
    DataTooLong,

    #[error("failed to join blocking task: {0}")]
    Join(#[from] tokio::task::JoinError),
}

/// Derives keys with DPAPI, so nothing is stored.
pub struct DpapiKeyStorage;

impl DpapiKeyStorage {
    pub async fn create_key(&self, alias: &str) -> Result<DpapiKey> {
        Ok(DpapiKey::new(alias))
    }

    pub async fn delete_key(&self, _alias: &str) -> Result<()> {
        // DPAPI keys are derived from the user's master key and the alias, so nothing is
        // stored to delete. Data encrypted with the key remains decryptable.
        Ok(())
    }

    pub async fn get_key(&self, alias: &str) -> Result<DpapiKey> {
        Ok(DpapiKey::new(alias))
    }
}

/// Encrypts data with DPAPI for the current user, using the alias as entropy.
pub struct DpapiKey {
    entropy: Arc<[u8]>,
}

impl DpapiKey {
    pub fn new(alias: &str) -> Self {
        Self {
            entropy: Arc::from(alias.as_bytes()),
        }
    }

    pub async fn encrypt(&self, bytes: &[u8]) -> Result<Vec<u8>> {
        let entropy = self.entropy.clone();
        let bytes = Zeroizing::new(bytes.to_owned());
        run_blocking(move || encrypt(&bytes, &entropy)).await
    }

    pub async fn decrypt(&self, bytes: &[u8]) -> Result<Vec<u8>> {
        let entropy = self.entropy.clone();
        let bytes = bytes.to_owned();
        run_blocking(move || decrypt(&bytes, &entropy)).await
    }
}

/// Encrypts the data with DPAPI for the current user. The `entropy` is required for decryption.
fn encrypt(data: &[u8], entropy: &[u8]) -> Result<Vec<u8>> {
    let input = blob(data)?;
    let entropy = blob(entropy)?;
    let mut output = CRYPT_INTEGER_BLOB::default();

    unsafe {
        CryptProtectData(
            &input,
            PCWSTR::null(),
            Some(&entropy),
            None,
            None,
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut output,
        )
    }
    .map_err(DpapiError::Protect)?;

    Ok(take_output(output))
}

fn decrypt(data: &[u8], entropy: &[u8]) -> Result<Vec<u8>> {
    let input = blob(data)?;
    let entropy = blob(entropy)?;
    let mut output = CRYPT_INTEGER_BLOB::default();

    unsafe {
        CryptUnprotectData(
            &input,
            None,
            Some(&entropy),
            None,
            None,
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut output,
        )
    }
    .map_err(DpapiError::Unprotect)?;

    Ok(take_output(output))
}

fn blob(data: &[u8]) -> Result<CRYPT_INTEGER_BLOB> {
    let len = u32::try_from(data.len()).map_err(|_| DpapiError::DataTooLong)?;
    Ok(CRYPT_INTEGER_BLOB {
        cbData: len,
        pbData: data.as_ptr().cast_mut(),
    })
}

/// Copies the output allocated by DPAPI, zeroing and freeing the original buffer.
fn take_output(output: CRYPT_INTEGER_BLOB) -> Vec<u8> {
    if output.pbData.is_null() {
        Vec::new()
    } else {
        let buffer =
            unsafe { std::slice::from_raw_parts_mut(output.pbData, output.cbData as usize) };
        let data = buffer.to_vec();
        buffer.zeroize();
        unsafe { LocalFree(Some(HLOCAL(output.pbData.cast()))) };
        data
    }
}
