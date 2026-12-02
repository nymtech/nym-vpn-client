// Copyright 2026 Nym Technologies SA <contact@nymtech.net>
// SPDX-License-Identifier: GPL-3.0-only

mod dpapi;
mod tpm;

use crate::{Result, SecureEnclaveError, SecureEnclaveKey, SecureEnclaveProvider};
use dpapi::DpapiKey;
use tpm::TpmKey;

/// Stores keys in the TPM, or uses DPAPI when the machine has no TPM or has TPM 1.2.
///
/// Keys belong to the current user, which is SYSTEM for the daemon. User presence is not
/// supported, so [`SecureEnclaveProvider::unlock`] and [`SecureEnclaveProvider::lock`] do nothing.
pub struct WindowsSecureEnclaveProvider {
    tpm_supported: bool,
}

impl Default for WindowsSecureEnclaveProvider {
    fn default() -> Self {
        let tpm_supported = tpm::Provider::is_supported();
        if !tpm_supported {
            tracing::warn!("TPM 2.0 is not supported, using DPAPI");
        }
        Self { tpm_supported }
    }
}

#[async_trait::async_trait]
impl SecureEnclaveProvider for WindowsSecureEnclaveProvider {
    type Key = WindowsSecureEnclaveKey;

    async fn create_key(&self, alias: &str, user_presence: bool) -> Result<Self::Key> {
        if user_presence {
            Err(SecureEnclaveError::Other(
                "user presence is not supported on Windows".to_owned(),
            ))
        } else {
            let tpm_key = if self.tpm_supported {
                let alias = alias.to_owned();
                Some(run_blocking(move || tpm::Provider::open()?.create_key(&alias)).await?)
            } else {
                None
            };
            Ok(WindowsSecureEnclaveKey::new(alias, tpm_key))
        }
    }

    async fn delete_key(&self, alias: &str) -> Result<()> {
        if self.tpm_supported {
            let alias = alias.to_owned();
            run_blocking(move || tpm::Provider::open()?.open_key(&alias)?.delete()).await
        } else {
            // DPAPI keys are derived from the user's master key and the alias, so nothing is
            // stored to delete. Data encrypted with the key remains decryptable.
            Ok(())
        }
    }

    async fn get_key(&self, alias: &str) -> Result<Self::Key> {
        let tpm_key = if self.tpm_supported {
            let alias = alias.to_owned();
            Some(run_blocking(move || tpm::Provider::open()?.open_key(&alias)).await?)
        } else {
            None
        };
        Ok(WindowsSecureEnclaveKey::new(alias, tpm_key))
    }

    async fn unlock(&self, _reason: &str) -> Result<()> {
        Ok(())
    }

    async fn lock(&self) -> Result<()> {
        Ok(())
    }
}

/// Encrypts with the TPM key, or with DPAPI when the TPM is not supported.
pub struct WindowsSecureEnclaveKey {
    inner: Box<dyn SecureEnclaveKey>,
}

impl WindowsSecureEnclaveKey {
    fn new(alias: &str, tpm_key: Option<tpm::Key>) -> Self {
        let inner: Box<dyn SecureEnclaveKey> = match tpm_key {
            Some(tpm_key) => Box::new(TpmKey::new(tpm_key)),
            None => Box::new(DpapiKey::new(alias)),
        };
        Self { inner }
    }
}

#[async_trait::async_trait]
impl SecureEnclaveKey for WindowsSecureEnclaveKey {
    async fn encrypt(&self, bytes: &[u8]) -> Result<Vec<u8>> {
        self.inner.encrypt(bytes).await
    }

    async fn decrypt(&self, bytes: &[u8]) -> Result<Vec<u8>> {
        self.inner.decrypt(bytes).await
    }
}

/// Prefixes the ciphertext with the tag of the backend that encrypted it.
fn tagged(tag: u8, ciphertext: &[u8]) -> Vec<u8> {
    let mut output = Vec::with_capacity(1 + ciphertext.len());
    output.push(tag);
    output.extend_from_slice(ciphertext);
    output
}

fn unknown_format() -> SecureEnclaveError {
    SecureEnclaveError::Other("unknown encrypted data format".to_owned())
}

async fn run_blocking<T, F>(f: F) -> Result<T>
where
    T: Send + 'static,
    F: FnOnce() -> Result<T> + Send + 'static,
{
    tokio::task::spawn_blocking(f)
        .await
        .map_err(|err| SecureEnclaveError::Other(format!("failed to join blocking task: {err}")))?
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_alias() -> String {
        format!("net.nymtech.vpn.test-{:016x}", rand::random::<u64>())
    }

    #[tokio::test]
    async fn dpapi_round_trips() {
        let key = DpapiKey::new("entropy");
        let encrypted = key.encrypt(b"secret").await.unwrap();

        assert_ne!(encrypted, b"secret");
        assert_eq!(key.decrypt(&encrypted).await.unwrap(), b"secret");
        assert!(DpapiKey::new("other").decrypt(&encrypted).await.is_err());
    }

    #[tokio::test]
    async fn key_round_trips() {
        let provider = WindowsSecureEnclaveProvider::default();
        let alias = test_alias();
        let data = vec![0x5a; 1024];

        let key = provider.create_key(&alias, false).await.unwrap();
        let encrypted = key.encrypt(&data).await.unwrap();
        let decrypted = provider
            .get_key(&alias)
            .await
            .unwrap()
            .decrypt(&encrypted)
            .await
            .unwrap();
        provider.delete_key(&alias).await.unwrap();

        assert_eq!(decrypted, data);
    }

    #[tokio::test]
    async fn encrypts_with_tpm_when_available() {
        let provider = WindowsSecureEnclaveProvider::default();
        let alias = test_alias();
        let expected_tag = if provider.tpm_supported {
            tpm::TPM_TAG
        } else {
            dpapi::DPAPI_TAG
        };

        let key = provider.create_key(&alias, false).await.unwrap();
        let encrypted = key.encrypt(b"secret").await.unwrap();
        provider.delete_key(&alias).await.unwrap();

        assert_eq!(encrypted[0], expected_tag);
    }

    #[tokio::test]
    async fn rejects_user_presence() {
        let provider = WindowsSecureEnclaveProvider::default();

        assert!(provider.create_key(&test_alias(), true).await.is_err());
    }
}
