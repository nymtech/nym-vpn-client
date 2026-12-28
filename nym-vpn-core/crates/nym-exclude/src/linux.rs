// Copyright 2016-2026 Mullvad VPN AB. All Rights Reserved.
// Copyright 2026 Nym Technologies SA <contact@nymtech.net>
// SPDX-License-Identifier: GPL-3.0-only

use std::{
    convert::Infallible,
    env,
    ffi::{CString, NulError},
    os::unix::ffi::OsStrExt,
};

use anyhow::Context;
use nix::unistd::{execvp, getpid};
use nym_vpn_proto::rpc_client::RpcClient;

/// Ask the daemon to exclude this process from the VPN tunnel, then replace it with the given program.
pub async fn main() -> anyhow::Result<Infallible> {
    let args = env::args_os()
        .skip(1)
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

    RpcClient::new()
        .await
        .context("Failed to connect to nym-vpnd")?
        .add_split_tunnel_process(getpid().as_raw())
        .await
        .context("Failed to exclude the process from the tunnel")?;

    execvp(program, &args).context("Failed to launch the process")
}
