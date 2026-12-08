// Copyright 2026 Nym Technologies SA <contact@nymtech.net>
// SPDX-License-Identifier: GPL-3.0-only

#[cfg(target_os = "windows")]
use std::path::PathBuf;
#[cfg(target_os = "android")]
use std::sync::Arc;

use typed_builder::TypedBuilder;

#[cfg(target_os = "linux")]
use super::LinuxSecureEnclaveProvider;
#[cfg(target_os = "windows")]
use super::WindowsSecureEnclaveProvider;
#[cfg(target_os = "android")]
use super::{AndroidKeyStoreProvider, AndroidSecureEnclaveProvider};
#[cfg(any(target_os = "macos", target_os = "ios"))]
use super::{AppleSecureEnclaveProvider, LocalAuthentication};
use super::{Result, SecureEnclaveProvider};

#[cfg(target_os = "android")]
type PlatformProvider = AndroidKeyStoreProvider;
#[cfg(any(target_os = "macos", target_os = "ios"))]
type PlatformProvider = AppleSecureEnclaveProvider;
#[cfg(target_os = "windows")]
type PlatformProvider = WindowsSecureEnclaveProvider;
#[cfg(target_os = "linux")]
type PlatformProvider = LinuxSecureEnclaveProvider;

/// Key type returned by [`SecureEnclave`] on the current platform.
pub type PlatformSecureEnclaveKey = <PlatformProvider as SecureEnclaveProvider>::Key;

/// Configuration of [`SecureEnclave`].
#[derive(TypedBuilder)]
pub struct SecureEnclaveConfig {
    /// Keystore implemented by the app.
    #[cfg(target_os = "android")]
    provider: Arc<dyn AndroidSecureEnclaveProvider>,

    /// Authentication used with keys requiring user presence.
    #[cfg(any(target_os = "macos", target_os = "ios"))]
    auth: LocalAuthentication,

    /// Keychain access group of the keys, or the default access group of the process if `None`.
    #[cfg(any(target_os = "macos", target_os = "ios"))]
    keychain_access_group: Option<&'static str>,

    /// Directory storing the file that records which backend holds the keys.
    ///
    /// [`SecureEnclave::new`] fails with
    /// [`SecureEnclaveError::KeyStorageBackendChanged`](crate::SecureEnclaveError::KeyStorageBackendChanged)
    /// when the recorded backend is no longer supported on this machine.
    #[cfg(target_os = "windows")]
    #[builder(setter(into))]
    config_dir: PathBuf,
}

pub struct SecureEnclave {
    inner: PlatformProvider,
}

impl SecureEnclave {
    pub fn new(
        #[cfg_attr(target_os = "linux", expect(unused_variables))] config: SecureEnclaveConfig,
    ) -> Result<Self> {
        Ok(Self {
            #[cfg(target_os = "android")]
            inner: AndroidKeyStoreProvider::new(config.provider),
            #[cfg(any(target_os = "macos", target_os = "ios"))]
            inner: AppleSecureEnclaveProvider::new(config.auth, config.keychain_access_group),
            #[cfg(windows)]
            inner: WindowsSecureEnclaveProvider::new(&config.config_dir)?,
            #[cfg(target_os = "linux")]
            inner: LinuxSecureEnclaveProvider,
        })
    }

    #[tracing::instrument(skip(self))]
    pub async fn create_key(
        &self,
        alias: &str,
        user_presence: bool,
    ) -> Result<PlatformSecureEnclaveKey> {
        self.inner.create_key(alias, user_presence).await
    }

    pub async fn delete_key(&self, alias: &str) -> Result<()> {
        self.inner.delete_key(alias).await
    }

    pub async fn get_key(&self, alias: &str) -> Result<PlatformSecureEnclaveKey> {
        self.inner.get_key(alias).await
    }

    /// Authenticate the user once, so that keys requiring user presence can be used without
    /// prompting until [`Self::lock`] is called.
    #[tracing::instrument(skip_all)]
    pub async fn unlock(&self, reason: &str) -> Result<()> {
        self.inner.unlock(reason).await
    }

    /// Revoke the authentication obtained with [`Self::unlock`].
    pub async fn lock(&self) -> Result<()> {
        self.inner.lock().await
    }
}
