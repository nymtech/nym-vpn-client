// Copyright 2026 Nym Technologies SA <contact@nymtech.net>
// SPDX-License-Identifier: GPL-3.0-only

mod dpapi;
mod tpm;

use std::{io::Write, path::Path};

use dpapi::{DpapiError, DpapiKey, DpapiKeyStorage};
use tpm::{ProviderError, TpmKey, TpmKeyStorage, TpmKeyStorageError};

use crate::{Result, SecureEnclaveError, SecureEnclaveKey, SecureEnclaveProvider};

const KEY_STORAGE_BACKEND_FILE: &str = "key-storage-backend";

/// Backend storing the keys on Windows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyStorageBackend {
    /// Keys are stored in TPM 2.0.
    Tpm,
    /// Keys are derived by DPAPI from the user's master key.
    Dpapi,
}

impl KeyStorageBackend {
    /// Encode enum value as single byte
    pub fn as_u8(self) -> u8 {
        match self {
            Self::Tpm => 0,
            Self::Dpapi => 1,
        }
    }
}

impl TryFrom<u8> for KeyStorageBackend {
    type Error = InvalidKeyStorageBackend;

    fn try_from(value: u8) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(Self::Tpm),
            1 => Ok(Self::Dpapi),
            n => Err(InvalidKeyStorageBackend(n)),
        }
    }
}

#[derive(thiserror::Error, Debug)]
#[error("invalid key storage backend raw value: {0}")]
pub struct InvalidKeyStorageBackend(u8);

/// Stores keys in the TPM, or uses DPAPI when TPM 2.0 is not supported on this machine.
///
/// Keys belong to the current user, which is SYSTEM for the daemon. User presence is not
/// supported, so [`SecureEnclaveProvider::unlock`] and [`SecureEnclaveProvider::lock`] do nothing.
pub struct WindowsSecureEnclaveProvider {
    storage: KeyStorage,
}

impl WindowsSecureEnclaveProvider {
    /// Uses the backend recorded in `config_dir`. On first use, selects TPM 2.0 with fallback to
    /// DPAPI and records the selection, so keys are never looked up in a different backend.
    ///
    /// Fails with [`SecureEnclaveError::KeyStorageBackendChanged`] when the recorded backend is no
    /// longer available, e.g. TPM was disabled after the keys were created.
    pub fn new(config_dir: &Path) -> Result<Self> {
        let config_path = config_dir.join(KEY_STORAGE_BACKEND_FILE);
        match read_backend(&config_path)? {
            Some(backend) => Self::with_backend(backend),
            None => {
                let provider = Self::with_fallback()?;
                write_backend(&config_path, provider.storage.key_storage_backend())?;
                Ok(provider)
            }
        }
    }

    fn with_backend(backend: KeyStorageBackend) -> Result<Self> {
        let storage = match backend {
            KeyStorageBackend::Tpm => {
                KeyStorage::Tpm(TpmKeyStorage::new().map_err(|err| match err {
                    TpmKeyStorageError::Unsupported => SecureEnclaveError::KeyStorageBackendChanged,
                    err => SecureEnclaveError::from(err),
                })?)
            }
            KeyStorageBackend::Dpapi => KeyStorage::Dpapi(DpapiKeyStorage),
        };
        Ok(Self { storage })
    }

    fn with_fallback() -> Result<Self> {
        let storage = match TpmKeyStorage::new() {
            Ok(tpm) => Ok(KeyStorage::Tpm(tpm)),
            Err(TpmKeyStorageError::Unsupported) => Ok(KeyStorage::Dpapi(DpapiKeyStorage)),
            Err(err) => Err(SecureEnclaveError::from(err)),
        }?;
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

impl From<TpmKeyStorageError> for SecureEnclaveError {
    fn from(err: TpmKeyStorageError) -> Self {
        match err {
            TpmKeyStorageError::Provider(ProviderError::KeyNotFound) => Self::KeyNotFound,
            TpmKeyStorageError::Provider(ProviderError::KeyAlreadyExists) => Self::KeyAlreadyExists,
            err => Self::Other(err.to_string()),
        }
    }
}

impl From<DpapiError> for SecureEnclaveError {
    fn from(err: DpapiError) -> Self {
        Self::Other(err.to_string())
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
            Key::Tpm(key) => Ok(key.encrypt(bytes).await?),
            Key::Dpapi(key) => Ok(key.encrypt(bytes).await?),
        }
    }

    async fn decrypt(&self, bytes: &[u8]) -> Result<Vec<u8>> {
        match &self.inner {
            Key::Tpm(key) => Ok(key.decrypt(bytes).await?),
            Key::Dpapi(key) => Ok(key.decrypt(bytes).await?),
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
            Self::Tpm(storage) => Ok(storage.delete_key(alias).await?),
            Self::Dpapi(storage) => Ok(storage.delete_key(alias).await?),
        }
    }

    async fn get_key(&self, alias: &str) -> Result<WindowsSecureEnclaveKey> {
        let inner = match self {
            Self::Tpm(storage) => Key::Tpm(storage.get_key(alias).await?),
            Self::Dpapi(storage) => Key::Dpapi(storage.get_key(alias).await?),
        };
        Ok(WindowsSecureEnclaveKey { inner })
    }

    fn key_storage_backend(&self) -> KeyStorageBackend {
        match self {
            Self::Tpm(_) => KeyStorageBackend::Tpm,
            Self::Dpapi(_) => KeyStorageBackend::Dpapi,
        }
    }
}

fn read_backend(path: &Path) -> Result<Option<KeyStorageBackend>> {
    match std::fs::read(path) {
        Ok(bytes) => match bytes.as_slice() {
            [byte] => KeyStorageBackend::try_from(*byte)
                .map(Some)
                .map_err(|err| SecureEnclaveError::Other(err.to_string())),
            _ => Err(SecureEnclaveError::Other(format!(
                "invalid key storage backend file of {} bytes",
                bytes.len()
            ))),
        },
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(err) => Err(SecureEnclaveError::Other(format!(
            "failed to read key storage backend: {err}"
        ))),
    }
}

fn write_backend(path: &Path, backend: KeyStorageBackend) -> Result<()> {
    write_atomically(path, &[backend.as_u8()]).map_err(|err| {
        SecureEnclaveError::Other(format!("failed to write key storage backend: {err}"))
    })
}

fn write_atomically(path: &Path, contents: &[u8]) -> std::io::Result<()> {
    let tmp = path.with_extension("tmp");
    let mut file = std::fs::File::create(&tmp)?;
    file.write_all(contents)?;
    file.sync_all()?;
    std::fs::rename(&tmp, path)
}

async fn run_blocking<T, E, F>(f: F) -> Result<T, E>
where
    T: Send + 'static,
    E: From<tokio::task::JoinError> + Send + 'static,
    F: FnOnce() -> Result<T, E> + Send + 'static,
{
    tokio::task::spawn_blocking(f).await?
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
        let provider = WindowsSecureEnclaveProvider::with_backend(backend).unwrap();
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
        let provider = WindowsSecureEnclaveProvider::with_backend(available_backend()).unwrap();

        assert!(provider.create_key(&test_alias(), true).await.is_err());
    }

    #[test]
    fn persists_selected_backend() {
        let config_dir = std::env::temp_dir().join(test_alias());
        std::fs::create_dir(&config_dir).unwrap();

        let provider = WindowsSecureEnclaveProvider::new(&config_dir).unwrap();
        let backend = provider.storage.key_storage_backend();
        assert_eq!(backend, available_backend());

        let config_path = config_dir.join(KEY_STORAGE_BACKEND_FILE);
        assert_eq!(read_backend(&config_path).unwrap(), Some(backend));

        write_backend(&config_path, KeyStorageBackend::Dpapi).unwrap();
        let provider = WindowsSecureEnclaveProvider::new(&config_dir).unwrap();
        assert_eq!(
            provider.storage.key_storage_backend(),
            KeyStorageBackend::Dpapi
        );

        std::fs::write(&config_path, [2]).unwrap();
        assert!(WindowsSecureEnclaveProvider::new(&config_dir).is_err());

        std::fs::remove_dir_all(&config_dir).unwrap();
    }

    #[test]
    fn test_key_storate_backend_conversions() {
        for s in [KeyStorageBackend::Tpm, KeyStorageBackend::Dpapi] {
            assert_eq!(KeyStorageBackend::try_from(s.as_u8()).unwrap(), s);
        }
        assert!(KeyStorageBackend::try_from(2u8).is_err());
    }
}
