// Copyright 2026 - Nym Technologies SA <contact@nymtech.net>
// SPDX-License-Identifier: GPL-3.0-only

use nym_vpn_lib_types::{PolkitMode, PolkitTimeout};

use crate::{conversions::ConversionError, proto};

impl TryFrom<proto::PolkitSettings> for PolkitMode {
    type Error = ConversionError;

    fn try_from(value: proto::PolkitSettings) -> Result<Self, Self::Error> {
        let mode = proto::PolkitMode::try_from(value.mode)
            .map_err(|err| ConversionError::Decode("PolkitSettings.mode", err))?;

        Ok(match mode {
            proto::PolkitMode::Always => Self::Always,
            proto::PolkitMode::TerminalSession => Self::TerminalSession {
                timeout: value
                    .timeout
                    .map(PolkitTimeout::from)
                    .ok_or(ConversionError::NoValueSet("PolkitSettings.timeout"))?,
            },
        })
    }
}

impl From<PolkitMode> for proto::PolkitSettings {
    fn from(value: PolkitMode) -> Self {
        match value {
            PolkitMode::Always => Self {
                mode: proto::PolkitMode::Always as i32,
                timeout: None,
            },
            PolkitMode::TerminalSession { timeout } => Self {
                mode: proto::PolkitMode::TerminalSession as i32,
                timeout: Some(proto::polkit_settings::Timeout::from(timeout)),
            },
        }
    }
}

impl From<proto::polkit_settings::Timeout> for PolkitTimeout {
    fn from(value: proto::polkit_settings::Timeout) -> Self {
        match value {
            proto::polkit_settings::Timeout::Never(()) => Self::Never,
            proto::polkit_settings::Timeout::Minutes(minutes) => Self::Minutes(minutes),
        }
    }
}

impl From<PolkitTimeout> for proto::polkit_settings::Timeout {
    fn from(value: PolkitTimeout) -> Self {
        match value {
            PolkitTimeout::Never => Self::Never(()),
            PolkitTimeout::Minutes(minutes) => Self::Minutes(minutes),
        }
    }
}
