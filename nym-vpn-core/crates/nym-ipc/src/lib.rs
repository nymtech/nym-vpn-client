// Copyright 2025 - Nym Technologies SA <contact@nymtech.net>
// SPDX-License-Identifier: GPL-3.0-only

#![cfg(any(target_os = "linux", target_os = "windows", target_os = "macos"))]

mod auth_result;
pub mod client;
#[cfg(feature = "daemon")]
pub mod server;

#[cfg(target_os = "windows")]
#[cfg(feature = "daemon")]
mod named_pipe;

#[cfg(feature = "daemon")]
mod authentication;
#[cfg(feature = "daemon")]
pub use authentication::AuthenticationMaterial;
#[cfg(all(target_os = "macos", feature = "daemon"))]
pub use authentication::SigningRequirements;
#[cfg(all(target_os = "linux", feature = "daemon"))]
pub use authentication::{PolkitGrants, error::AuthenticationError};

#[cfg(any(
    target_os = "linux",
    all(target_os = "macos", debug_assertions, not(feature = "xpc"))
))]
#[cfg(feature = "daemon")]
mod uds;
#[cfg(all(target_os = "macos", any(not(debug_assertions), feature = "xpc")))]
mod xpc;
#[cfg(all(target_os = "macos", debug_assertions, not(feature = "xpc")))]
use objc2_foundation as _;

/// Identity of the process on the other end of a daemon connection.
#[cfg(target_os = "macos")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PeerCredentials {
    pub user_id: u32,
    /// Audit session of the peer, if the transport provides it.
    pub audit_session_id: Option<i32>,
}
