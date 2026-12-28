// Copyright 2016-2026 Mullvad VPN AB. All Rights Reserved.
// Copyright 2026 Nym Technologies SA <contact@nymtech.net>
// SPDX-License-Identifier: GPL-3.0-only

#[cfg(target_os = "linux")]
mod linux;

#[cfg(target_os = "linux")]
#[tokio::main(flavor = "current_thread")]
async fn main() -> anyhow::Result<std::convert::Infallible> {
    linux::main().await
}

#[cfg(not(target_os = "linux"))]
fn main() {
    println!("This program is only supposed to run on Linux.")
}
