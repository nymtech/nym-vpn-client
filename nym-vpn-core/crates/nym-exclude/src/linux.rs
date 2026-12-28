// Copyright 2016-2026 Mullvad VPN AB. All Rights Reserved.
// Copyright 2026 Nym Technologies SA <contact@nymtech.net>
// SPDX-License-Identifier: GPL-3.0-only

use std::{
    convert::Infallible,
    env,
    ffi::{CString, NulError},
    io::Read,
    os::unix::ffi::OsStrExt,
};

use anyhow::Context;
use nix::unistd::{execvp, getpid};
use nym_vpn_proto::rpc_client::RpcClient;

/// Makes `nym-exclude` wait for a byte on stdin instead of connecting to the daemon.
///
/// Used by the desktop app, which excludes the PID over its own connection to the daemon, so that
/// the user isn't asked for a password again. Left out of the usage text because the program isn't
/// excluded unless the parent does it.
const WAIT_FOR_PARENT: &str = "--wait-for-parent";

/// Ask the daemon to exclude this process from the VPN tunnel, then replace it with the given program.
pub async fn main() -> anyhow::Result<Infallible> {
    let mut args = env::args_os().skip(1).peekable();
    let wait_for_parent = args.next_if(|arg| arg == WAIT_FOR_PARENT).is_some();
    let args = args
        .map(|arg| CString::new(arg.as_bytes()))
        .collect::<Result<Vec<CString>, NulError>>()
        .context("An argument contains interior nul bytes")?;

    let Some(program) = args.first() else {
        let program = env::args()
            .next()
            .unwrap_or_else(|| env!("CARGO_PKG_NAME").to_owned());
        eprintln!("Usage: {program} COMMAND [ARGS]");
        std::process::exit(1);
    };

    if wait_for_parent {
        std::io::stdin()
            .read_exact(&mut [0])
            .context("The parent process did not exclude this process from the tunnel")?;
    } else {
        RpcClient::new()
            .await
            .context("Failed to connect to nym-vpnd")?
            .add_split_tunnel_process(getpid().as_raw())
            .await
            .context("Failed to exclude the process from the tunnel")?;
    }

    execvp(program, &args).context("Failed to launch the process")
}
