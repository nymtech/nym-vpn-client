// Copyright 2026 - Nym Technologies SA <contact@nymtech.net>
// SPDX-License-Identifier: GPL-3.0-only

use nym_vpn_lib_types::PolkitMode;

use crate::{conversions::ConversionError, proto};

impl TryFrom<proto::PolkitSettings> for PolkitMode {
    type Error = ConversionError;

    fn try_from(value: proto::PolkitSettings) -> Result<Self, Self::Error> {
        let mode = proto::PolkitMode::try_from(value.mode)
            .map_err(|err| ConversionError::Decode("PolkitSettings.mode", err))?;

        Ok(match mode {
            proto::PolkitMode::Always => Self::Always,
            proto::PolkitMode::FiveMinutes => Self::FiveMinutes,
            proto::PolkitMode::TerminalSession => Self::TerminalSession,
        })
    }
}

impl From<PolkitMode> for proto::PolkitSettings {
    fn from(value: PolkitMode) -> Self {
        let mode = match value {
            PolkitMode::Always => proto::PolkitMode::Always,
            PolkitMode::FiveMinutes => proto::PolkitMode::FiveMinutes,
            PolkitMode::TerminalSession => proto::PolkitMode::TerminalSession,
        };

        Self { mode: mode as i32 }
    }
}
