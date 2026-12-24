// Copyright 2026 - Nym Technologies SA <contact@nymtech.net>
// SPDX-License-Identifier: GPL-3.0-only

#[derive(Debug)]
#[cfg_attr(feature = "uniffi-bindings", derive(uniffi::Record))]
pub struct QrUrl {
    pub url: String,
    /// Identifies the started pairing process in its `TunnelEvent::Pairing` events
    pub session_id: u32,
    /// How long the code can be used for, counted from the start of the pairing process
    pub ttl_seconds: u64,
}

#[derive(Debug)]
#[cfg_attr(feature = "uniffi-bindings", derive(uniffi::Record))]
pub struct QrPairingConfirmation {
    /// Identifies the started pairing process in its `TunnelEvent::Pairing` events
    pub session_id: u32,
}
