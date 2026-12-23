// Copyright 2026 Nym Technologies SA <contact@nymtech.net>
// SPDX-License-Identifier: GPL-3.0-only

use aes_gcm::{
    Aes256Gcm, Key as AesKey, Nonce,
    aead::{Aead, KeyInit},
};
use std::sync::{Arc, Mutex, MutexGuard};
use windows::{
    Win32::{
        Foundation::{
            NTE_BAD_KEYSET, NTE_DEVICE_NOT_FOUND, NTE_EXISTS, NTE_NOT_FOUND, TBS_E_TPM_NOT_FOUND,
        },
        Security::Cryptography::{
            BCRYPT_OAEP_PADDING_INFO, BCRYPT_RSA_ALGORITHM, BCRYPT_SHA256_ALGORITHM, CERT_KEY_SPEC,
            MS_PLATFORM_CRYPTO_PROVIDER, NCRYPT_FLAGS, NCRYPT_KEY_HANDLE, NCRYPT_LENGTH_PROPERTY,
            NCRYPT_PAD_OAEP_FLAG, NCRYPT_PROV_HANDLE, NCRYPT_SILENT_FLAG, NCryptCreatePersistedKey,
            NCryptDecrypt, NCryptDeleteKey, NCryptEncrypt, NCryptFinalizeKey, NCryptFreeObject,
            NCryptOpenKey, NCryptOpenStorageProvider, NCryptSetProperty,
        },
        System::TpmBaseServices::{
            TBS_SUCCESS, TPM_DEVICE_INFO, TPM_VERSION_20, Tbsi_GetDeviceInfo,
        },
    },
    core::HSTRING,
};

use zeroize::Zeroizing;

use super::run_blocking;

const RSA_KEY_BITS: u32 = 2048;
const AES_KEY_LEN: usize = 32;
const NONCE_LEN: usize = 12;

type Result<T, E = TpmKeyStorageError> = std::result::Result<T, E>;

#[derive(thiserror::Error, Debug)]
pub enum TpmKeyStorageError {
    #[error("TPM 2.0 is not supported on this machine")]
    Unsupported,

    #[error(transparent)]
    Provider(#[from] ProviderError),

    #[error(transparent)]
    Key(#[from] KeyError),

    #[error("TPM key lock is poisoned")]
    LockPoisoned,

    #[error("failed to join blocking task: {0}")]
    Join(#[from] tokio::task::JoinError),
}

#[derive(thiserror::Error, Debug)]
pub enum ProviderError {
    #[error("failed to open TPM provider: {0}")]
    Open(#[source] windows::core::Error),

    #[error("TPM key is not found")]
    KeyNotFound,

    #[error("TPM key already exists")]
    KeyAlreadyExists,

    #[error("failed to {context}: {source}")]
    Ncrypt {
        context: &'static str,
        #[source]
        source: windows::core::Error,
    },
}

#[derive(thiserror::Error, Debug)]
pub enum KeyError {
    #[error("failed to {context}: {source}")]
    Ncrypt {
        context: &'static str,
        #[source]
        source: windows::core::Error,
    },

    #[error("invalid AES key length")]
    InvalidAesKeyLength,

    #[error("failed to encrypt data")]
    Encrypt,

    #[error("failed to decrypt data")]
    Decrypt,

    #[error("wrapped key is too long")]
    WrappedKeyTooLong,

    #[error("invalid encrypted data")]
    InvalidData,
}

/// Stores keys in TPM 2.0.
pub struct TpmKeyStorage {
    provider: Arc<Provider>,
}

impl TpmKeyStorage {
    pub fn new() -> Result<Self> {
        if Provider::is_supported() {
            Ok(Self {
                provider: Arc::new(Provider::open()?),
            })
        } else {
            tracing::warn!("TPM 2.0 is not supported");
            Err(TpmKeyStorageError::Unsupported)
        }
    }

    pub async fn create_key(&self, alias: &str) -> Result<TpmKey> {
        let alias = alias.to_owned();
        let provider = self.provider.clone();
        let key = run_blocking(move || {
            provider
                .create_key(&alias)
                .map_err(TpmKeyStorageError::from)
        })
        .await?;
        Ok(TpmKey::new(key))
    }

    pub async fn delete_key(&self, alias: &str) -> Result<()> {
        let alias = alias.to_owned();
        let provider = self.provider.clone();
        run_blocking(move || Ok(provider.open_key(&alias)?.delete()?)).await
    }

    pub async fn get_key(&self, alias: &str) -> Result<TpmKey> {
        let alias = alias.to_owned();
        let provider = self.provider.clone();
        let key = run_blocking(move || provider.open_key(&alias).map_err(TpmKeyStorageError::from))
            .await?;
        Ok(TpmKey::new(key))
    }
}

/// Platform Crypto Provider, storing keys in the TPM.
pub struct Provider(NCRYPT_PROV_HANDLE);

impl Provider {
    pub fn open() -> Result<Self, ProviderError> {
        Self::open_raw().map_err(ProviderError::Open)
    }

    /// Returns `false` when the machine has no TPM 2.0. A TPM that fails to open is supported.
    pub fn is_supported() -> bool {
        if tpm_version() != Some(TPM_VERSION_20) {
            false
        } else {
            match Self::open_raw() {
                Ok(_) => true,
                Err(err) => err.code() != NTE_DEVICE_NOT_FOUND && err.code() != TBS_E_TPM_NOT_FOUND,
            }
        }
    }

    pub fn open_key(self: &Arc<Self>, name: &str) -> Result<Key, ProviderError> {
        let mut handle = NCRYPT_KEY_HANDLE::default();
        unsafe {
            NCryptOpenKey(
                self.0,
                &mut handle,
                &HSTRING::from(name),
                CERT_KEY_SPEC(0),
                NCRYPT_SILENT_FLAG,
            )
        }
        .map_err(|err| {
            if err.code() == NTE_BAD_KEYSET || err.code() == NTE_NOT_FOUND {
                ProviderError::KeyNotFound
            } else {
                provider_error("open TPM key", err)
            }
        })?;
        Ok(Key {
            handle,
            _provider: self.clone(),
        })
    }

    /// Creates a non-exportable RSA key for wrapping the keys encrypting the data.
    pub fn create_key(self: &Arc<Self>, name: &str) -> Result<Key, ProviderError> {
        let mut handle = NCRYPT_KEY_HANDLE::default();
        unsafe {
            NCryptCreatePersistedKey(
                self.0,
                &mut handle,
                BCRYPT_RSA_ALGORITHM,
                &HSTRING::from(name),
                CERT_KEY_SPEC(0),
                NCRYPT_FLAGS(0),
            )
        }
        .map_err(|err| map_create_error("create TPM key", err))?;
        let key = Key {
            handle,
            _provider: self.clone(),
        };

        unsafe {
            NCryptSetProperty(
                key.handle.into(),
                NCRYPT_LENGTH_PROPERTY,
                &RSA_KEY_BITS.to_le_bytes(),
                NCRYPT_FLAGS(0),
            )
        }
        .map_err(|err| provider_error("set TPM key length", err))?;

        unsafe { NCryptFinalizeKey(key.handle, NCRYPT_SILENT_FLAG) }
            .map_err(|err| map_create_error("finalize TPM key", err))?;

        Ok(key)
    }

    fn open_raw() -> windows::core::Result<Self> {
        let mut handle = NCRYPT_PROV_HANDLE::default();
        unsafe { NCryptOpenStorageProvider(&mut handle, MS_PLATFORM_CRYPTO_PROVIDER, 0) }?;
        Ok(Self(handle))
    }
}

impl Drop for Provider {
    fn drop(&mut self) {
        let _ = unsafe { NCryptFreeObject(self.0.into()) };
    }
}

/// Key in the TPM, keeping its provider open.
pub struct Key {
    handle: NCRYPT_KEY_HANDLE,
    _provider: Arc<Provider>,
}

impl Key {
    pub fn delete(mut self) -> Result<(), KeyError> {
        unsafe { NCryptDeleteKey(self.handle, 0) }
            .map_err(|err| key_error("delete TPM key", err))?;
        // A successful deletion frees the handle.
        self.handle = NCRYPT_KEY_HANDLE::default();
        Ok(())
    }

    /// Encrypts the data with a random AES-256-GCM key wrapped with the TPM key.
    ///
    /// The output is the length of the wrapped key as u16 LE, the wrapped key, the nonce and the
    /// ciphertext.
    pub fn encrypt(&self, data: &[u8]) -> Result<Vec<u8>, KeyError> {
        let mut aes_key = Zeroizing::new(vec![0u8; AES_KEY_LEN]);
        rand::fill(aes_key.as_mut_slice());
        let nonce: [u8; NONCE_LEN] = rand::random();

        let aes_key_ref = <&AesKey<Aes256Gcm>>::try_from(aes_key.as_slice())
            .map_err(|_| KeyError::InvalidAesKeyLength)?;
        let ciphertext = Aes256Gcm::new(aes_key_ref)
            .encrypt(&Nonce::from(nonce), data)
            .map_err(|_| KeyError::Encrypt)?;
        let wrapped_key = self.rsa_encrypt(&aes_key)?;
        let wrapped_key_len =
            u16::try_from(wrapped_key.len()).map_err(|_| KeyError::WrappedKeyTooLong)?;

        let mut output = Vec::with_capacity(2 + wrapped_key.len() + NONCE_LEN + ciphertext.len());
        output.extend_from_slice(&wrapped_key_len.to_le_bytes());
        output.extend_from_slice(&wrapped_key);
        output.extend_from_slice(&nonce);
        output.extend_from_slice(&ciphertext);
        Ok(output)
    }

    pub fn decrypt(&self, data: &[u8]) -> Result<Vec<u8>, KeyError> {
        let (wrapped_key_len, data) = data.split_first_chunk::<2>().ok_or_else(invalid_data)?;
        let wrapped_key_len = usize::from(u16::from_le_bytes(*wrapped_key_len));
        let (wrapped_key, data) = data
            .split_at_checked(wrapped_key_len)
            .ok_or_else(invalid_data)?;
        let (nonce, ciphertext) = data
            .split_first_chunk::<NONCE_LEN>()
            .ok_or_else(invalid_data)?;

        let aes_key = self.rsa_decrypt(wrapped_key)?;
        let aes_key: &[u8; AES_KEY_LEN] =
            aes_key.as_slice().try_into().map_err(|_| invalid_data())?;

        Aes256Gcm::new(<&AesKey<Aes256Gcm>>::from(aes_key))
            .decrypt(&Nonce::from(*nonce), ciphertext)
            .map_err(|_| KeyError::Decrypt)
    }

    fn rsa_encrypt(&self, data: &[u8]) -> Result<Vec<u8>, KeyError> {
        let padding = oaep_padding();
        let padding = Some(&raw const padding as *const core::ffi::c_void);
        let flags = NCRYPT_PAD_OAEP_FLAG | NCRYPT_SILENT_FLAG;

        let mut len = 0;
        unsafe { NCryptEncrypt(self.handle, Some(data), padding, None, &mut len, flags) }
            .map_err(|err| key_error("get TPM encryption size", err))?;

        let mut output = vec![0; len as usize];
        unsafe {
            NCryptEncrypt(
                self.handle,
                Some(data),
                padding,
                Some(&mut output),
                &mut len,
                flags,
            )
        }
        .map_err(|err| key_error("encrypt with TPM key", err))?;
        output.truncate(len as usize);
        Ok(output)
    }

    fn rsa_decrypt(&self, data: &[u8]) -> Result<Zeroizing<Vec<u8>>, KeyError> {
        let padding = oaep_padding();
        let padding = Some(&raw const padding as *const core::ffi::c_void);
        let flags = NCRYPT_PAD_OAEP_FLAG | NCRYPT_SILENT_FLAG;

        let mut len = 0;
        unsafe { NCryptDecrypt(self.handle, Some(data), padding, None, &mut len, flags) }
            .map_err(|err| key_error("get TPM decryption size", err))?;

        let mut output = Zeroizing::new(vec![0; len as usize]);
        unsafe {
            NCryptDecrypt(
                self.handle,
                Some(data),
                padding,
                Some(&mut output),
                &mut len,
                flags,
            )
        }
        .map_err(|err| key_error("decrypt with TPM key", err))?;
        output.truncate(len as usize);
        Ok(output)
    }
}

impl Drop for Key {
    fn drop(&mut self) {
        if !self.handle.is_invalid() {
            let _ = unsafe { NCryptFreeObject(self.handle.into()) };
        }
    }
}

/// Encrypts data with the TPM key. Operations on the key are serialized.
pub struct TpmKey {
    key: Arc<Mutex<Key>>,
}

impl TpmKey {
    pub fn new(key: Key) -> Self {
        Self {
            key: Arc::new(Mutex::new(key)),
        }
    }

    pub async fn encrypt(&self, bytes: &[u8]) -> Result<Vec<u8>> {
        let key = self.key.clone();
        let bytes = Zeroizing::new(bytes.to_owned());
        run_blocking(move || Ok(lock(&key)?.encrypt(&bytes)?)).await
    }

    pub async fn decrypt(&self, bytes: &[u8]) -> Result<Vec<u8>> {
        let key = self.key.clone();
        let bytes = bytes.to_owned();
        run_blocking(move || Ok(lock(&key)?.decrypt(&bytes)?)).await
    }
}

fn lock(key: &Mutex<Key>) -> Result<MutexGuard<'_, Key>> {
    key.lock().map_err(|_| TpmKeyStorageError::LockPoisoned)
}

fn tpm_version() -> Option<u32> {
    let mut info = TPM_DEVICE_INFO::default();
    let result =
        unsafe { Tbsi_GetDeviceInfo(size_of::<TPM_DEVICE_INFO>() as u32, (&raw mut info).cast()) };
    (result == TBS_SUCCESS).then_some(info.tpmVersion)
}

fn oaep_padding() -> BCRYPT_OAEP_PADDING_INFO {
    BCRYPT_OAEP_PADDING_INFO {
        pszAlgId: BCRYPT_SHA256_ALGORITHM,
        pbLabel: std::ptr::null_mut(),
        cbLabel: 0,
    }
}

fn map_create_error(ctx: &'static str, err: windows::core::Error) -> ProviderError {
    if err.code() == NTE_EXISTS {
        ProviderError::KeyAlreadyExists
    } else {
        provider_error(ctx, err)
    }
}

fn provider_error(ctx: &'static str, err: windows::core::Error) -> ProviderError {
    ProviderError::Ncrypt {
        context: ctx,
        source: err,
    }
}

fn key_error(ctx: &'static str, err: windows::core::Error) -> KeyError {
    KeyError::Ncrypt {
        context: ctx,
        source: err,
    }
}

fn invalid_data() -> KeyError {
    KeyError::InvalidData
}
