// Copyright 2026 - Nym Technologies SA <contact@nymtech.net>
// SPDX-License-Identifier: GPL-3.0-only

use std::fmt;

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

/// How often polkit asks a user to authenticate before they can access the daemon (Linux).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum PolkitMode {
    /// Prompt on every connection
    #[default]
    Always,
    /// Prompt once for each terminal session, and again after the timeout
    TerminalSession { timeout: PolkitTimeout },
}

/// How long an authentication lasts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum PolkitTimeout {
    Never,
    Minutes(u32),
}

impl Default for PolkitTimeout {
    fn default() -> Self {
        Self::Minutes(5)
    }
}

impl fmt::Display for PolkitTimeout {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Never => f.write_str("never"),
            Self::Minutes(minutes) => write!(f, "{minutes}"),
        }
    }
}
