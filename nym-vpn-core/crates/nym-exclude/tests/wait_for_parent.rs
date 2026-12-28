// Copyright 2026 Nym Technologies SA <contact@nymtech.net>
// SPDX-License-Identifier: GPL-3.0-only

#![cfg(target_os = "linux")]

use std::{
    io::Write,
    process::{Command, Output, Stdio},
};

fn run(input: &[u8]) -> (u32, Output) {
    let mut child = Command::new(env!("CARGO_BIN_EXE_nym-exclude"))
        .args(["--wait-for-parent", "sh", "-c", "echo $$; exit 7"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(input).unwrap();
    (child.id(), child.wait_with_output().unwrap())
}

#[test]
fn launches_program_once_told_to() {
    let (pid, output) = run(b"\n");
    assert_eq!(output.stdout, format!("{pid}\n").as_bytes());
    assert_eq!(output.status.code(), Some(7));
}

#[test]
fn does_not_launch_program_when_parent_goes_away() {
    let (_, output) = run(b"");
    assert!(output.stdout.is_empty());
    assert_eq!(output.status.code(), Some(1));
}
