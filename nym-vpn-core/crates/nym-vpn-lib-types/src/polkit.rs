// Copyright 2026 - Nym Technologies SA <contact@nymtech.net>
// SPDX-License-Identifier: GPL-3.0-only

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

/// How often polkit asks a user to authenticate before they can access the daemon (Linux).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "clap", derive(clap::ValueEnum))]
pub enum PolkitMode {
    /// Prompt on every connection
    #[default]
    Always,
    /// Prompt once every 5 minutes for each user
    FiveMinutes,
    /// Prompt once for each terminal session
    TerminalSession,
}
