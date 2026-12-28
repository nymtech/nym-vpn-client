// Copyright 2016-2026 Mullvad VPN AB. All Rights Reserved.
// Copyright 2026 Nym Technologies SA <contact@nymtech.net>
// SPDX-License-Identifier: GPL-3.0-only

#![cfg(target_os = "linux")]
use anyhow::{Context as _, anyhow};
use nix::{
    errno::Errno,
    sys::statfs::{FsType, fstatfs},
};
use std::{
    ffi::OsStr,
    fs::{self, File},
    os::unix::{ffi::OsStrExt, fs::OpenOptionsExt},
    path::{Path, PathBuf},
};

pub mod v1;
pub mod v2;

pub const SPLIT_TUNNEL_CGROUP_NAME: &str = "nym-exclusions";

/// The path where linux normally mounts the cgroup2 filesystem.
pub const CGROUP2_DEFAULT_MOUNT_PATH: &str = "/sys/fs/cgroup";

/// The path where linux normally mounts the net_cls cgroup v1 filesystem.
pub const DEFAULT_NET_CLS_DIR: &str = "/sys/fs/cgroup/net_cls";

/// Errors related to cgroups.
#[derive(thiserror::Error, Debug)]
#[error("CGroup error")]
pub struct Error(#[from] anyhow::Error);

impl Error {
    /// Returns true if the operation failed because the process doesn't exist.
    pub fn is_no_such_process(&self) -> bool {
        self.0.downcast_ref::<Errno>() == Some(&Errno::ESRCH)
    }
}

/// Find the path of the cgroup v1 net_cls controller mount if it exists.
///
/// Returns an error if `/proc/mounts` does not exist.
pub fn find_net_cls_mount() -> Result<Option<PathBuf>, Error> {
    let mounts =
        fs::read("/proc/mounts").with_context(|| anyhow!("Failed to stat `/proc/mounts`"))?;
    Ok(find_net_cls_mount_inner(&mounts))
}

/// Open `cgroup.procs` in `cgroup_dir`, making sure that it lives on the `expected_fs` filesystem.
fn open_procs(cgroup_dir: &Path, expected_fs: FsType) -> Result<File, Error> {
    let procs_path = cgroup_dir.join("cgroup.procs");
    let procs = fs::OpenOptions::new()
        .write(true)
        .read(true)
        .create(false)
        .custom_flags(nix::libc::O_NOFOLLOW)
        .open(&procs_path)
        .with_context(|| anyhow!("Failed to open {procs_path:?}"))?;

    let actual_fs = fstatfs(&procs)
        .with_context(|| anyhow!("Failed to statfs {procs_path:?}"))?
        .filesystem_type();

    if actual_fs == expected_fs {
        Ok(procs)
    } else {
        Err(anyhow!("{procs_path:?} is not on a cgroup filesystem").into())
    }
}

fn find_net_cls_mount_inner(mounts: &[u8]) -> Option<PathBuf> {
    mounts
        .split(|byte| *byte == b'\n')
        .find_map(parse_mount_line)
}

fn parse_mount_line(line: &[u8]) -> Option<PathBuf> {
    // Each line contains multiple values separated by space.
    // `cgroup /sys/fs/cgroup/net_cls,net_prio cgroup
    // rw,nosuid,nodev,noexec,relatime,net_cls,net_prio 0 0`  Value meanings:
    // 1. device type
    // 2. mount path
    // 3. filesystem type
    // 4. mount options
    // 5./6. legacy dummy values
    let mut parts = line.split(|byte| *byte == b' ');
    let _device_type = parts.next()?;
    let mount_path = parts.next()?;
    let filesystem_type = parts.next()?;
    let mount_options = parts.next()?;
    // The expected device type and fs type is "cgroup";
    if filesystem_type != b"cgroup" {
        return None;
    }

    if !mount_options
        .split(|byte| *byte == b',')
        .any(|key| key == b"net_cls")
    {
        return None;
    }

    Some(PathBuf::from(OsStr::from_bytes(mount_path)))
}

#[cfg(test)]
mod test {
    use super::*;

    #[test]
    fn test_find_net_cls_path() {
        let input =
            br#"cgroup /sys/fs/cgroup/memory cgroup rw,nosuid,nodev,noexec,relatime,memory 0 0
cgroup /sys/fs/cgroup/net_cls,net_prio cgroup rw,nosuid,nodev,noexec,relatime,net_cls,net_prio 0 0
"#;

        assert_eq!(
            find_net_cls_mount_inner(input),
            Some(PathBuf::from("/sys/fs/cgroup/net_cls,net_prio"))
        )
    }

    #[test]
    fn test_fail_to_find_net_cls_path() {
        let input =
            br#"cgroup /sys/fs/cgroup/memory cgroup rw,nosuid,nodev,noexec,relatime,memory 0 0
cgroup /sys/fs/cgroup/net_cls,net_prio cgroup rw,nosuid,nodev,noexec,relatime,,net_prio 0 0
cgroup /sys/fs/cgroup/net_cls,net_prio cgroup2 rw,nosuid,nodev,noexec,relatime,net_cls,net_prio 0 0
cgroup /sys/fs/cgroup/net_cls,net_prio garbage rw,nosuid,nodev,noexec,relatime,net_cls,net_prio 0 0
cgroup /nope
"#;

        assert_eq!(find_net_cls_mount_inner(input), None)
    }

    #[test]
    fn test_is_no_such_process() {
        let add_pid_error = |errno: Errno| {
            Err::<(), _>(errno)
                .with_context(|| anyhow!("Failed to add process"))
                .map_err(Error::from)
                .unwrap_err()
        };

        assert!(add_pid_error(Errno::ESRCH).is_no_such_process());
        assert!(!add_pid_error(Errno::EACCES).is_no_such_process());
    }

    #[test]
    fn test_reject_procs_outside_cgroup_filesystem() {
        let dir = tempfile::tempdir().unwrap();
        let victim = dir.path().join("victim");
        fs::write(&victim, "untouched").unwrap();

        let regular_file = dir.path().join("regular-file");
        fs::create_dir(&regular_file).unwrap();
        fs::write(regular_file.join("cgroup.procs"), "").unwrap();

        let symlink = dir.path().join("symlink");
        fs::create_dir(&symlink).unwrap();
        std::os::unix::fs::symlink(&victim, symlink.join("cgroup.procs")).unwrap();

        for path in [regular_file, symlink] {
            assert!(v1::CGroup1::open(&path).is_err());
            assert!(v2::CGroup2::open(&path).is_err());
        }
        assert_eq!(fs::read_to_string(&victim).unwrap(), "untouched");
    }
}
