// Copyright 2026 Nym Technologies SA <contact@nymtech.net>
// SPDX-License-Identifier: GPL-3.0-only

mod dpapi;
mod tpm;

use crate::{Result, SecureEnclaveError, SecureEnclaveKey, SecureEnclaveProvider};
use dpapi::{DpapiKey, DpapiKeyStorage};
use tpm::{TpmKey, TpmKeyStorage};

/// Backend storing the keys on Windows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyStorageBackend {
    /// Keys are stored in TPM 2.0.
    Tpm,
    /// Keys are derived by DPAPI from the user's master key.
    Dpapi,
}

/// Stores keys in the TPM or uses DPAPI, as selected by the caller.
///
/// Keys belong to the current user, which is SYSTEM for the daemon. User presence is not
/// supported, so [`SecureEnclaveProvider::unlock`] and [`SecureEnclaveProvider::lock`] do nothing.
pub struct WindowsSecureEnclaveProvider {
    storage: KeyStorage,
}

impl WindowsSecureEnclaveProvider {
    /// Fails with [`SecureEnclaveError::BackendUnavailable`] when TPM 2.0 is requested but not
    /// supported on this machine.
    pub fn new(backend: KeyStorageBackend) -> Result<Self> {
        let storage = match backend {
            KeyStorageBackend::Tpm => KeyStorage::Tpm(TpmKeyStorage::new()?),
            KeyStorageBackend::Dpapi => KeyStorage::Dpapi(DpapiKeyStorage),
        };
        Ok(Self { storage })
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
            self.storage.create_key(alias).await
        }
    }

    async fn delete_key(&self, alias: &str) -> Result<()> {
        self.storage.delete_key(alias).await
    }

    async fn get_key(&self, alias: &str) -> Result<Self::Key> {
        self.storage.get_key(alias).await
    }

    async fn unlock(&self, _reason: &str) -> Result<()> {
        Ok(())
    }

    async fn lock(&self) -> Result<()> {
        Ok(())
    }
}

/// Encrypts with the key of the selected backend.
pub struct WindowsSecureEnclaveKey {
    inner: Key,
}

#[async_trait::async_trait]
impl SecureEnclaveKey for WindowsSecureEnclaveKey {
    async fn encrypt(&self, bytes: &[u8]) -> Result<Vec<u8>> {
        match &self.inner {
            Key::Tpm(key) => key.encrypt(bytes).await,
            Key::Dpapi(key) => key.encrypt(bytes).await,
        }
    }

    async fn decrypt(&self, bytes: &[u8]) -> Result<Vec<u8>> {
        match &self.inner {
            Key::Tpm(key) => key.decrypt(bytes).await,
            Key::Dpapi(key) => key.decrypt(bytes).await,
        }
    }
}

enum Key {
    Tpm(TpmKey),
    Dpapi(DpapiKey),
}

/// Backend storing the keys, selected by [`KeyStorageBackend`].
enum KeyStorage {
    Tpm(TpmKeyStorage),
    Dpapi(DpapiKeyStorage),
}

impl KeyStorage {
    async fn create_key(&self, alias: &str) -> Result<WindowsSecureEnclaveKey> {
        let inner = match self {
            Self::Tpm(storage) => Key::Tpm(storage.create_key(alias).await?),
            Self::Dpapi(storage) => Key::Dpapi(storage.create_key(alias).await?),
        };
        Ok(WindowsSecureEnclaveKey { inner })
    }

    async fn delete_key(&self, alias: &str) -> Result<()> {
        match self {
            Self::Tpm(storage) => storage.delete_key(alias).await,
            Self::Dpapi(storage) => storage.delete_key(alias).await,
        }
    }

    async fn get_key(&self, alias: &str) -> Result<WindowsSecureEnclaveKey> {
        let inner = match self {
            Self::Tpm(storage) => Key::Tpm(storage.get_key(alias).await?),
            Self::Dpapi(storage) => Key::Dpapi(storage.get_key(alias).await?),
        };
        Ok(WindowsSecureEnclaveKey { inner })
    }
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
    use dpapi::DpapiKey;

    fn available_backend() -> KeyStorageBackend {
        if tpm::Provider::is_supported() {
            KeyStorageBackend::Tpm
        } else {
            KeyStorageBackend::Dpapi
        }
    }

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
        for backend in [available_backend(), KeyStorageBackend::Dpapi] {
            assert_key_round_trips(backend).await;
        }
    }

    async fn assert_key_round_trips(backend: KeyStorageBackend) {
        let provider = WindowsSecureEnclaveProvider::new(backend).unwrap();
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
    async fn rejects_user_presence() {
        let provider = WindowsSecureEnclaveProvider::new(available_backend()).unwrap();

        assert!(provider.create_key(&test_alias(), true).await.is_err());
    }
}
