// Copyright 2026 - Nym Technologies SA <contact@nymtech.net>
// SPDX-License-Identifier: GPL-3.0-only

use std::{
    collections::HashMap,
    fs,
    sync::{Arc, Mutex},
    time::Duration,
};

use nix::{
    sys::socket::UnixCredentials,
    time::{ClockId, clock_gettime},
};

use nym_vpn_lib_types::{PolkitMode, PolkitTimeout};

/// Remembers who has authenticated through polkit.
///
/// Polkit's own `auth_self_keep` can't be used for this: it only covers the process that
/// authenticated, and every `nym-vpnc` command is a new process.
#[derive(Clone)]
pub struct PolkitGrants(Arc<Mutex<State>>);

impl PolkitGrants {
    pub fn new(mode: PolkitMode) -> Self {
        Self(Arc::new(Mutex::new(State {
            mode,
            grants: HashMap::new(),
        })))
    }

    pub fn mode(&self) -> PolkitMode {
        self.0.lock().unwrap().mode
    }

    /// Changes the mode and revokes all grants.
    pub fn set_mode(&self, mode: PolkitMode) {
        let mut state = self.0.lock().unwrap();
        state.mode = mode;
        state.grants.clear();
    }

    pub fn contains(&self, session: &TerminalSession) -> bool {
        boot_time().is_some_and(|now| self.contains_at(session, now))
    }

    pub fn insert(&self, session: TerminalSession) {
        if let Some(now) = boot_time() {
            self.0.lock().unwrap().grants.insert(session, now);
        }
    }

    fn contains_at(&self, session: &TerminalSession, now: Duration) -> bool {
        let state = self.0.lock().unwrap();
        match state.mode {
            PolkitMode::Always => false,
            PolkitMode::TerminalSession { timeout } => {
                state
                    .grants
                    .get(session)
                    .is_some_and(|granted_at| match timeout {
                        PolkitTimeout::Never => true,
                        PolkitTimeout::Minutes(minutes) => {
                            now.saturating_sub(*granted_at)
                                < Duration::from_secs(u64::from(minutes) * 60)
                        }
                    })
            }
        }
    }
}

struct State {
    mode: PolkitMode,
    /// Time since boot at which each session was granted access.
    grants: HashMap<TerminalSession, Duration>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct TerminalSession {
    pub uid: u32,
    pub session_id: i32,
    /// Tells apart sessions that reuse the same ID.
    pub leader_start_time: u64,
}

impl TerminalSession {
    /// Returns `None` if the client is not running in a terminal.
    pub fn new(cred: &UnixCredentials) -> Option<Self> {
        let client = ProcessStat::read(cred.pid())?;
        if client.tty == 0 {
            tracing::debug!("Client is not running in a terminal");
            None
        } else {
            let leader = ProcessStat::read(client.session_id)?;
            Some(Self {
                uid: cred.uid(),
                session_id: client.session_id,
                leader_start_time: leader.start_time,
            })
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
struct ProcessStat {
    session_id: i32,
    tty: i32,
    start_time: u64,
}

impl ProcessStat {
    fn read(pid: i32) -> Option<Self> {
        fs::read_to_string(format!("/proc/{pid}/stat"))
            .inspect_err(|err| tracing::debug!("Could not read the stat of process {pid}: {err}"))
            .ok()
            .and_then(|stat| Self::parse(&stat))
    }

    /// See proc_pid_stat(5). The process name can contain spaces and parentheses, so fields are
    /// counted from the last closing one.
    fn parse(stat: &str) -> Option<Self> {
        let (_, fields) = stat.rsplit_once(')')?;
        let fields: Vec<&str> = fields.split_whitespace().collect();

        Some(Self {
            session_id: fields.get(3)?.parse().ok()?,
            tty: fields.get(4)?.parse().ok()?,
            start_time: fields.get(19)?.parse().ok()?,
        })
    }
}

/// Unlike `Instant`, keeps counting while the system is suspended.
fn boot_time() -> Option<Duration> {
    clock_gettime(ClockId::CLOCK_BOOTTIME)
        .inspect_err(|err| tracing::warn!("Could not get the time since boot: {err}"))
        .ok()
        .map(Duration::from)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grant_expires_after_timeout() {
        let grants = PolkitGrants::new(PolkitMode::TerminalSession {
            timeout: PolkitTimeout::Minutes(5),
        });
        let session = TerminalSession {
            uid: 1000,
            session_id: 42,
            leader_start_time: 7,
        };
        grants.insert(session);
        let granted_at = boot_time().unwrap();

        assert!(grants.contains(&session));
        assert!(grants.contains_at(&session, granted_at + Duration::from_secs(4 * 60)));
        assert!(!grants.contains_at(&session, granted_at + Duration::from_secs(5 * 60)));
    }

    #[test]
    fn grant_covers_only_its_session() {
        let grants = PolkitGrants::new(PolkitMode::TerminalSession {
            timeout: PolkitTimeout::Never,
        });
        let session = TerminalSession {
            uid: 1000,
            session_id: 42,
            leader_start_time: 7,
        };
        grants.insert(session);
        let granted_at = boot_time().unwrap();

        assert!(grants.contains_at(&session, granted_at + Duration::from_secs(365 * 24 * 3600)));
        assert!(!grants.contains(&TerminalSession {
            uid: 1001,
            ..session
        }));
        assert!(!grants.contains(&TerminalSession {
            session_id: 43,
            ..session
        }));
        assert!(!grants.contains(&TerminalSession {
            leader_start_time: 8,
            ..session
        }));
    }

    #[test]
    fn parses_process_stat() {
        let stat = "4242 (evil) 1 (name) S 4000 4242 4001 34816 4242 4194304 100 0 0 0 1 2 0 0 20 0 1 0 987654 1000 200";
        assert_eq!(
            ProcessStat::parse(stat),
            Some(ProcessStat {
                session_id: 4001,
                tty: 34816,
                start_time: 987654,
            })
        );
        assert_eq!(ProcessStat::parse("4242 (short) S 1"), None);
    }
}
