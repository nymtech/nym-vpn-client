// Copyright 2026 - Nym Technologies SA <contact@nymtech.net>
// SPDX-License-Identifier: GPL-3.0-only

use std::ptr::NonNull;

use objc2_core_foundation::{CFData, CFError, CFRetained, CFString, kCFAllocatorNull};
use objc2_security::{
    SecAccessControl, SecAccessControlCreateFlags, errSecInteractionNotAllowed, errSecItemNotFound,
    kSecAttrAccessibleAfterFirstUnlockThisDeviceOnly, kSecAttrAccessibleWhenUnlockedThisDeviceOnly,
    kSecClassGenericPassword, kSecMatchLimitOne,
};
use zeroize::Zeroizing;

use super::{
    LocalAuthentication,
    keychain_attributes::{KeychainAttribute, KeychainAttributes},
    local_authentication::non_interactive_context,
    security::{OsStatus, SecError},
};

#[derive(Debug, Clone, thiserror::Error)]
pub enum KeychainError {
    #[error("failed to {ctx} keychain item: {message}")]
    Security {
        ctx: &'static str,
        /// `OSStatus` of the failure, if any.
        status: Option<OsStatus>,
        message: String,
    },

    #[error("unexpected keychain item data")]
    UnexpectedItemData,

    /// The item requires user presence, but local authentication is locked or the device is
    /// locked.
    #[error("keychain item is locked")]
    Locked,

    #[error("local authentication worker panic")]
    WorkerPanic,
}

pub type KeychainResult<T, E = KeychainError> = std::result::Result<T, E>;

impl KeychainError {
    pub fn security(ctx: &'static str, err: SecError) -> Self {
        Self::Security {
            ctx,
            status: err.os_status(),
            message: err.to_string(),
        }
    }
}

/// Access to a keychain item.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeychainAccess {
    /// Accessible after the first unlock.
    /// Items created with this attribute do not migrate to other devices during backup.
    AfterFirstUnlockThisDeviceOnly,

    /// Readable only with the authentication obtained by [`LocalAuthentication::authorize`], and
    /// only while the device is unlocked.
    /// Items created with this attribute do not migrate to other devices during backup.
    UserPresence,
}

/// Generic password item in the data protection keychain or in the default file-based keychain.
#[derive(Clone)]
pub struct KeychainItem {
    service: CFRetained<CFString>,
    account: CFRetained<CFString>,
    access_group: Option<CFRetained<CFString>>,
    access: Option<KeychainAccess>,
    auth: Option<LocalAuthentication>,
    is_data_protection: bool,
}

// SAFETY: the CoreFoundation strings are immutable.
unsafe impl Send for KeychainItem {}
unsafe impl Sync for KeychainItem {}

impl KeychainItem {
    /// Creates the item identified by keychain `service` and `account`. Without `access_group`,
    /// the item goes to the default access group of the process.
    ///
    /// Processes sharing the item, such as an app and its network extension, must use the same
    /// `access_group`.
    ///
    /// Items requiring [`KeychainAccess::UserPresence`] are accessed with the authentication
    /// obtained by [`LocalAuthentication::authorize`] on `auth`. Without `auth` they are locked.
    ///
    /// With `is_data_protection` the item is in the data protection keychain, which is the only
    /// one on iOS and is not available to launch daemons on macOS. Otherwise it is in the default
    /// file-based keychain, which does not support `access_group`, `access` and `auth`.
    pub fn new(
        service: &str,
        account: &str,
        access_group: Option<&str>,
        access: Option<KeychainAccess>,
        auth: Option<LocalAuthentication>,
        is_data_protection: bool,
    ) -> Self {
        KeychainItem {
            service: CFString::from_str(service),
            account: CFString::from_str(account),
            access_group: access_group.map(CFString::from_str),
            access,
            auth,
            is_data_protection,
        }
    }

    /// Returns `None` when the item does not exist.
    ///
    /// Fails with [`KeychainError::Locked`] instead of prompting the user when the item requires
    /// [`KeychainAccess::UserPresence`] and is not unlocked.
    pub async fn get_value(&self) -> KeychainResult<Option<Zeroizing<Vec<u8>>>> {
        self.run(|item, query| item.get_value_with_query(query))
            .await
    }

    /// Stores `value`, replacing the existing one.
    ///
    /// Fails with [`KeychainError::Locked`] when replacing the value of an item requiring
    /// [`KeychainAccess::UserPresence`] that is not unlocked.
    pub async fn set_value(&self, value: &[u8]) -> KeychainResult<()> {
        let value = Zeroizing::new(value.to_vec());
        self.run(move |item, query| item.set_value_with_query(&value, query))
            .await
    }

    /// Stores `value` unless the item exists. Returns whether it was added.
    pub fn add(&self, value: &[u8]) -> KeychainResult<bool> {
        let access = self.access.map(KeychainAccess::attribute).transpose()?;
        let value = cf_data_no_copy(value)?;
        self.attributes()
            .merge(&values(&value, access.as_ref()))
            .add()
    }

    /// Whether the item exists, without reading its value or requiring user presence.
    pub fn exists(&self) -> KeychainResult<bool> {
        self.run_without_interaction(|_, query| {
            let query = unsafe {
                query
                    .with(KeychainAttribute::ReturnAttributes(true))
                    .with(KeychainAttribute::MatchLimit(kSecMatchLimitOne))
            };
            Ok(query.find()?.is_some())
        })
    }

    /// Deletes the item. Succeeds when it does not exist.
    pub fn delete(&self) -> KeychainResult<()> {
        self.attributes().delete().map(|_| ())
    }

    /// Runs `f` with the query finding the item. Items requiring user presence are accessed on the
    /// worker thread with the shared authentication.
    async fn run<T, F>(&self, f: F) -> KeychainResult<T>
    where
        F: FnOnce(&Self, KeychainAttributes) -> KeychainResult<T> + Send + 'static,
        T: Send + 'static,
    {
        if self.access != Some(KeychainAccess::UserPresence) {
            return self.run_without_interaction(f);
        }

        let result = match &self.auth {
            Some(auth) => {
                let item = self.clone();
                auth.run(move |auth| {
                    f(
                        &item,
                        item.attributes()
                            .with(KeychainAttribute::UseAuthenticationContext(&auth.context)),
                    )
                })
                .await
                .map_err(|_| KeychainError::WorkerPanic)?
            }
            None => self.run_without_interaction(f),
        };

        match result {
            Err(KeychainError::Security {
                status: Some(status),
                ..
            }) if status == errSecInteractionNotAllowed => Err(KeychainError::Locked),
            result => result,
        }
    }

    /// Runs `f` with the query finding the item, which fails instead of prompting the user when
    /// the item requires user presence.
    fn run_without_interaction<T>(&self, f: impl FnOnce(&Self, KeychainAttributes) -> T) -> T {
        if self.is_data_protection {
            let context = non_interactive_context();
            f(
                self,
                self.attributes()
                    .with(KeychainAttribute::UseAuthenticationContext(&context)),
            )
        } else {
            f(self, self.attributes())
        }
    }

    fn get_value_with_query(
        &self,
        query: KeychainAttributes,
    ) -> KeychainResult<Option<Zeroizing<Vec<u8>>>> {
        let query = unsafe {
            query
                .with(KeychainAttribute::ReturnData(true))
                .with(KeychainAttribute::MatchLimit(kSecMatchLimitOne))
        };
        let Some(result) = query.find()? else {
            return Ok(None);
        };

        // The returned CFData is immutable and cannot be zeroized.
        let data = result
            .downcast::<CFData>()
            .map_err(|_| KeychainError::UnexpectedItemData)?;

        Ok(Some(Zeroizing::new(data.to_vec())))
    }

    fn set_value_with_query(&self, value: &[u8], query: KeychainAttributes) -> KeychainResult<()> {
        let access = self.access.map(KeychainAccess::attribute).transpose()?;
        let value = cf_data_no_copy(value)?;
        let values = values(&value, access.as_ref());

        // The last update handles the item added by another process since the first one.
        if query.update(&values)?
            || self.attributes().merge(&values).add()?
            || query.update(&values)?
        {
            Ok(())
        } else {
            Err(KeychainError::security(
                "update",
                SecError::Os(errSecItemNotFound),
            ))
        }
    }

    /// Attributes identifying the item.
    fn attributes(&self) -> KeychainAttributes<'_> {
        let attributes = unsafe {
            KeychainAttributes::default()
                .with(KeychainAttribute::Class(kSecClassGenericPassword))
                .with(KeychainAttribute::Service(&self.service))
                .with(KeychainAttribute::Account(&self.account))
                .with(KeychainAttribute::UseDataProtectionKeychain(
                    self.is_data_protection,
                ))
        };
        match &self.access_group {
            Some(access_group) => attributes.with(KeychainAttribute::AccessGroup(access_group)),
            None => attributes,
        }
    }
}

impl KeychainAccess {
    fn attribute(self) -> KeychainResult<AccessAttribute> {
        match self {
            Self::AfterFirstUnlockThisDeviceOnly => Ok(AccessAttribute::Accessible(unsafe {
                kSecAttrAccessibleAfterFirstUnlockThisDeviceOnly
            })),
            Self::UserPresence => {
                let mut err: *mut CFError = std::ptr::null_mut();
                let acl = unsafe {
                    SecAccessControl::with_flags(
                        None,
                        kSecAttrAccessibleWhenUnlockedThisDeviceOnly,
                        SecAccessControlCreateFlags::UserPresence,
                        &mut err,
                    )
                };
                if let Some(err) = NonNull::new(err) {
                    let err = SecError::Cf(unsafe { CFRetained::from_raw(err) });
                    return Err(KeychainError::security("create access control for", err));
                }
                acl.map(AccessAttribute::AccessControl)
                    .ok_or(KeychainError::UnexpectedItemData)
            }
        }
    }
}

enum AccessAttribute {
    Accessible(&'static CFString),
    AccessControl(CFRetained<SecAccessControl>),
}

impl AccessAttribute {
    fn attribute(&self) -> KeychainAttribute<'_> {
        match self {
            Self::Accessible(accessible) => KeychainAttribute::Accessible(accessible),
            Self::AccessControl(acl) => KeychainAttribute::AccessControl(acl),
        }
    }
}

/// Attributes holding the value of the item and the access to it.
fn values<'a>(value: &'a CFData, access: Option<&'a AccessAttribute>) -> KeychainAttributes<'a> {
    let values = KeychainAttributes::default().with(KeychainAttribute::ValueData(value));
    match access.map(AccessAttribute::attribute) {
        Some(access) => values.with(access),
        None => values,
    }
}

fn cf_data_no_copy(value: &[u8]) -> KeychainResult<CFRetained<CFData>> {
    unsafe { CFData::with_bytes_no_copy(None, value.as_ptr(), value.len() as _, kCFAllocatorNull) }
        .ok_or(KeychainError::UnexpectedItemData)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    #[ignore = "writes to the default keychain"]
    async fn sets_adds_and_deletes() {
        let item = KeychainItem::new(
            "net.nymtech.vpn.tests.keychain-item",
            "test",
            None,
            None,
            None,
            false,
        );

        item.delete().unwrap();
        assert!(!item.exists().unwrap());
        assert!(item.get_value().await.unwrap().is_none());

        assert!(item.add(b"first").unwrap());
        assert!(!item.add(b"second").unwrap());
        assert!(item.exists().unwrap());
        assert_eq!(
            item.get_value().await.unwrap().unwrap().as_slice(),
            b"first"
        );

        item.set_value(b"third").await.unwrap();
        assert_eq!(
            item.get_value().await.unwrap().unwrap().as_slice(),
            b"third"
        );

        item.delete().unwrap();
        assert!(item.get_value().await.unwrap().is_none());
    }
}
