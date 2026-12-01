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
use zeroize::Zeroize;

use super::{run_blocking, tagged, unknown_format};
use crate::{Result, SecureEnclaveError, SecureEnclaveKey};

/// Marks data encrypted with DPAPI.
pub const DPAPI_TAG: u8 = 2;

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
}

#[async_trait::async_trait]
impl SecureEnclaveKey for DpapiKey {
    async fn encrypt(&self, bytes: &[u8]) -> Result<Vec<u8>> {
        let entropy = self.entropy.clone();
        let bytes = bytes.to_owned();
        run_blocking(move || {
            let ciphertext = encrypt(&bytes, &entropy)?;
            Ok(tagged(DPAPI_TAG, &ciphertext))
        })
        .await
    }

    async fn decrypt(&self, bytes: &[u8]) -> Result<Vec<u8>> {
        match bytes.split_first() {
            Some((&DPAPI_TAG, data)) => {
                let entropy = self.entropy.clone();
                let data = data.to_owned();
                run_blocking(move || decrypt(&data, &entropy)).await
            }
            _ => Err(unknown_format()),
        }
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
    .map_err(|err| SecureEnclaveError::Other(format!("failed to protect data: {err}")))?;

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
    .map_err(|err| SecureEnclaveError::Other(format!("failed to unprotect data: {err}")))?;

    Ok(take_output(output))
}

fn blob(data: &[u8]) -> Result<CRYPT_INTEGER_BLOB> {
    let len = u32::try_from(data.len())
        .map_err(|_| SecureEnclaveError::Other("data is too long".to_owned()))?;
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
