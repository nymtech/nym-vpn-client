// Copyright 2026 - Nym Technologies SA <contact@nymtech.net>
// SPDX-License-Identifier: GPL-3.0-only

use std::{mem::discriminant, ptr::NonNull};

use objc2_core_foundation::{CFBoolean, CFData, CFDictionary, CFRetained, CFString, CFType};
use objc2_local_authentication::LAContext;
use objc2_security::{
    SecAccessControl, SecItemAdd, SecItemCopyMatching, SecItemDelete, SecItemUpdate,
    errSecDuplicateItem, errSecItemNotFound, errSecSuccess, kSecAttrAccessControl,
    kSecAttrAccessGroup, kSecAttrAccessible, kSecAttrAccount, kSecAttrService, kSecClass,
    kSecMatchLimit, kSecReturnAttributes, kSecReturnData, kSecUseAuthenticationContext,
    kSecUseDataProtectionKeychain, kSecValueData,
};

use super::{
    KeychainError, KeychainResult,
    security::{OsStatus, SecError, as_cf_type, dict},
};

/// Attribute of a keychain item with its value.
#[derive(Clone, Copy)]
pub enum KeychainAttribute<'a> {
    AccessControl(&'a SecAccessControl),
    AccessGroup(&'a CFString),
    Accessible(&'a CFString),
    Account(&'a CFString),
    Service(&'a CFString),
    Class(&'a CFString),
    MatchLimit(&'a CFString),
    ReturnAttributes(bool),
    ReturnData(bool),
    UseAuthenticationContext(&'a LAContext),
    UseDataProtectionKeychain(bool),
    ValueData(&'a CFData),
}

impl<'a> KeychainAttribute<'a> {
    fn to_pair(self) -> (&'static CFString, &'a CFType) {
        unsafe {
            match self {
                Self::AccessControl(acl) => (kSecAttrAccessControl, acl),
                Self::AccessGroup(access_group) => (kSecAttrAccessGroup, access_group),
                Self::Accessible(accessible) => (kSecAttrAccessible, accessible),
                Self::Account(account) => (kSecAttrAccount, account),
                Self::Service(service) => (kSecAttrService, service),
                Self::Class(class) => (kSecClass, class),
                Self::MatchLimit(limit) => (kSecMatchLimit, limit),
                Self::ReturnAttributes(value) => (kSecReturnAttributes, CFBoolean::new(value)),
                Self::ReturnData(value) => (kSecReturnData, CFBoolean::new(value)),
                Self::UseAuthenticationContext(context) => {
                    (kSecUseAuthenticationContext, as_cf_type(context))
                }
                Self::UseDataProtectionKeychain(value) => {
                    (kSecUseDataProtectionKeychain, CFBoolean::new(value))
                }
                Self::ValueData(data) => (kSecValueData, data),
            }
        }
    }
}

/// Attributes of a keychain item, used either as a query to look the item up, or as the
/// values to store in it.
#[derive(Clone, Default)]
pub struct KeychainAttributes<'a> {
    attributes: Vec<KeychainAttribute<'a>>,
}

impl<'a> KeychainAttributes<'a> {
    /// Sets `attribute`, replacing the existing one with the same key.
    pub fn with(mut self, attribute: KeychainAttribute<'a>) -> Self {
        self.attributes
            .retain(|existing| discriminant(existing) != discriminant(&attribute));
        self.attributes.push(attribute);
        self
    }

    /// Sets all attributes of `other`, replacing the existing ones with the same keys.
    pub fn merge(self, other: &Self) -> Self {
        other.attributes.iter().copied().fold(self, Self::with)
    }

    /// Finds the item matching the query. Returns `None` when it does not exist.
    pub fn find(&self) -> KeychainResult<Option<CFRetained<CFType>>> {
        let mut result: *const CFType = std::ptr::null();
        let status = unsafe { SecItemCopyMatching(self.to_dict().as_opaque(), &mut result) };
        if status == errSecItemNotFound {
            return Ok(None);
        }
        check_status(status, "find")?;

        let result = NonNull::new(result.cast_mut()).ok_or(KeychainError::UnexpectedItemData)?;
        Ok(Some(unsafe { CFRetained::from_raw(result) }))
    }

    /// Adds the item with these attributes. Returns `false` when it already exists.
    pub fn add(&self) -> KeychainResult<bool> {
        let status = unsafe { SecItemAdd(self.to_dict().as_opaque(), std::ptr::null_mut()) };
        if status == errSecDuplicateItem {
            Ok(false)
        } else {
            check_status(status, "add").map(|()| true)
        }
    }

    /// Updates the item matching the query with `values`. Returns `false` when it does not exist.
    pub fn update(&self, values: &Self) -> KeychainResult<bool> {
        let status =
            unsafe { SecItemUpdate(self.to_dict().as_opaque(), values.to_dict().as_opaque()) };
        if status == errSecItemNotFound {
            Ok(false)
        } else {
            check_status(status, "update").map(|()| true)
        }
    }

    /// Deletes the item matching the query. Returns `false` when it does not exist.
    pub fn delete(&self) -> KeychainResult<bool> {
        let status = unsafe { SecItemDelete(self.to_dict().as_opaque()) };
        if status == errSecItemNotFound {
            Ok(false)
        } else {
            check_status(status, "delete").map(|()| true)
        }
    }

    fn to_dict(&self) -> CFRetained<CFDictionary<CFString, CFType>> {
        let pairs: Vec<(&CFString, &CFType)> = self
            .attributes
            .iter()
            .map(|attribute| attribute.to_pair())
            .collect();
        dict(&pairs)
    }
}

fn check_status(status: OsStatus, ctx: &'static str) -> KeychainResult<()> {
    if status == errSecSuccess {
        Ok(())
    } else {
        Err(KeychainError::security(ctx, SecError::Os(status)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn merge_replaces_attributes_with_same_key() {
        let old = CFString::from_str("old");
        let new = CFString::from_str("new");
        let service = CFString::from_str("service");

        let merged = KeychainAttributes::default()
            .with(KeychainAttribute::Service(&service))
            .with(KeychainAttribute::Account(&old))
            .merge(&KeychainAttributes::default().with(KeychainAttribute::Account(&new)));

        assert!(matches!(
            merged.attributes[..],
            [KeychainAttribute::Service(s), KeychainAttribute::Account(a)]
                if *s == *service && *a == *new
        ));
    }
}
