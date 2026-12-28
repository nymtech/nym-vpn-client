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

use nym_vpn_lib_types::PolkitMode;

const GRANT_LIFETIME: Duration = Duration::from_secs(5 * 60);

/// Remembers who has authenticated through polkit.
///
/// Polkit's own `auth_self_keep` can't be used for this: it only covers the process that
/// authenticated, and every `nym-vpnc` command is a new process.
#[derive(Clone)]
pub struct PolkitGrants(Arc<Mutex<State>>);

struct State {
    mode: PolkitMode,
    /// Time since boot at which each scope was granted.
    grants: HashMap<GrantScope, Duration>,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum GrantScope {
    User {
        uid: u32,
    },
    TerminalSession {
        uid: u32,
        session_id: i32,
        /// Tells apart sessions that reuse the same ID.
        leader_start_time: u64,
    },
}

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

    /// What a successful prompt for this client would cover, or `None` if it covers only the
    /// current connection.
    pub fn scope(&self, cred: &UnixCredentials) -> Option<GrantScope> {
        match self.mode() {
            PolkitMode::Always => None,
            PolkitMode::FiveMinutes => Some(GrantScope::User { uid: cred.uid() }),
            PolkitMode::TerminalSession => terminal_session(cred),
        }
    }

    pub fn contains(&self, scope: &GrantScope) -> bool {
        boot_time().is_some_and(|now| self.contains_at(scope, now))
    }

    pub fn insert(&self, scope: GrantScope) {
        if let Some(now) = boot_time() {
            self.0.lock().unwrap().grants.insert(scope, now);
        }
    }

    fn contains_at(&self, scope: &GrantScope, now: Duration) -> bool {
        self.0
            .lock()
            .unwrap()
            .grants
            .get(scope)
            .is_some_and(|granted_at| match scope {
                GrantScope::User { .. } => now.saturating_sub(*granted_at) < GRANT_LIFETIME,
                GrantScope::TerminalSession { .. } => true,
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

fn terminal_session(cred: &UnixCredentials) -> Option<GrantScope> {
    let client = ProcessStat::read(cred.pid())?;
    if client.tty == 0 {
        tracing::debug!("Client is not running in a terminal");
        None
    } else {
        let leader = ProcessStat::read(client.session_id)?;
        Some(GrantScope::TerminalSession {
            uid: cred.uid(),
            session_id: client.session_id,
            leader_start_time: leader.start_time,
        })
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn user_grant_expires() {
        let grants = PolkitGrants::new(PolkitMode::FiveMinutes);
        let scope = GrantScope::User { uid: 1000 };
        grants.insert(scope.clone());
        let granted_at = boot_time().unwrap();

        assert!(grants.contains(&scope));
        assert!(!grants.contains(&GrantScope::User { uid: 1001 }));
        assert!(!grants.contains_at(&scope, granted_at + GRANT_LIFETIME));
    }

    #[test]
    fn terminal_session_grant_covers_only_that_session() {
        let grants = PolkitGrants::new(PolkitMode::TerminalSession);
        let session = |uid, session_id, leader_start_time| GrantScope::TerminalSession {
            uid,
            session_id,
            leader_start_time,
        };
        grants.insert(session(1000, 42, 7));
        let granted_at = boot_time().unwrap();

        assert!(grants.contains_at(&session(1000, 42, 7), granted_at + GRANT_LIFETIME * 100));
        assert!(!grants.contains(&session(1001, 42, 7)));
        assert!(!grants.contains(&session(1000, 43, 7)));
        assert!(!grants.contains(&session(1000, 42, 8)));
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
