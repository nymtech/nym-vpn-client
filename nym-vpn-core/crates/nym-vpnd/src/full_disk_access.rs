// Copyright 2026 - Nym Technologies SA <contact@nymtech.net>
// SPDX-License-Identifier: GPL-3.0-only

use std::process::{Command, Stdio};

use nym_vpn_lib::service::FullDiskAccessProbe;

/// Subcommand that makes nym-vpnd run [`nym_vpn_lib::has_full_disk_access`] and exit with
/// a zero status code when full-disk access is granted.
pub const CHECK_FULL_DISK_ACCESS_COMMAND: &str = "check-full-disk-access";

/// Checks full-disk access by running the current executable with
/// [`CHECK_FULL_DISK_ACCESS_COMMAND`].
pub struct SubcommandProbe;

impl FullDiskAccessProbe for SubcommandProbe {
    fn probe(&self) -> bool {
        std::env::current_exe()
            .and_then(|exe| {
                Command::new(exe)
                    .arg(CHECK_FULL_DISK_ACCESS_COMMAND)
                    .stdin(Stdio::null())
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .status()
            })
            .inspect_err(|err| tracing::error!("Failed to probe full-disk access: {err}"))
            .is_ok_and(|status| status.success())
    }
}
