// Copyright 2026 - Nym Technologies SA <contact@nymtech.net>
// SPDX-License-Identifier: GPL-3.0-only

use nym_vpn_lib_types::{BridgeMode, BridgeTransport};

use crate::tunnel_state_machine::tunnel::transports::ClientConfig;

/// The bridge transports that connected but carried no traffic, which Auto moves on from.
#[derive(Default)]
pub(super) struct BridgeFailover {
    failed: Vec<BridgeTransport>,
}

impl BridgeFailover {
    /// The first of QUIC and TLS that has not failed, `None` while nothing failed or both have.
    pub(super) fn next_transport(&self) -> Option<BridgeTransport> {
        if self.failed.is_empty() {
            return None;
        }
        [BridgeTransport::Quic, BridgeTransport::Tls]
            .into_iter()
            .find(|transport| !self.failed.contains(transport))
    }

    /// Whether a fresh connect starts through a bridge: always for On, and for Auto once a
    /// transport failed while another one is left to try.
    pub(super) fn use_bridges(&self, mode: BridgeMode) -> bool {
        mode == BridgeMode::On || (mode == BridgeMode::Auto && self.next_transport().is_some())
    }

    /// Records a bridge transport that connected but carried no traffic, `false` when the user
    /// chose a transport or it is already recorded.
    pub(super) fn record_failure(
        &mut self,
        preference: Option<BridgeTransport>,
        transport: BridgeTransport,
    ) -> bool {
        if preference.is_some() || self.failed.contains(&transport) {
            return false;
        }
        tracing::warn!("The {transport:?} bridge carried no traffic, trying another transport");
        self.failed.push(transport);
        true
    }

    pub(super) fn clear(&mut self) {
        self.failed.clear();
    }
}

/// Narrows candidates to `preference`'s transport; `None` leaves both lists untouched.
pub(super) fn filter_by_preference(
    quic: Vec<ClientConfig>,
    fallback: Vec<ClientConfig>,
    preference: Option<BridgeTransport>,
) -> (Vec<ClientConfig>, Vec<ClientConfig>) {
    match preference {
        None => (quic, fallback),
        Some(BridgeTransport::Quic) => (quic, Vec::new()),
        Some(BridgeTransport::Tls) => (
            Vec::new(),
            fallback
                .into_iter()
                .filter(|c| matches!(c, ClientConfig::TlsPlain(_)))
                .collect(),
        ),
        Some(BridgeTransport::Ssh) => (
            Vec::new(),
            fallback
                .into_iter()
                .filter(|c| matches!(c, ClientConfig::SshPlain(_)))
                .collect(),
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bridge_failover_walks_quic_then_tls() {
        use BridgeTransport::{Quic, Tls};

        let mut failover = BridgeFailover::default();
        assert_eq!(failover.next_transport(), None);
        assert!(!failover.use_bridges(BridgeMode::Auto));
        assert!(failover.use_bridges(BridgeMode::On));

        assert!(!failover.record_failure(Some(Tls), Quic));
        assert!(failover.record_failure(None, Quic));
        assert!(!failover.record_failure(None, Quic));
        assert_eq!(failover.next_transport(), Some(Tls));
        assert!(failover.use_bridges(BridgeMode::Auto));
        assert!(!failover.use_bridges(BridgeMode::Off));

        assert!(failover.record_failure(None, Tls));
        assert_eq!(failover.next_transport(), None);
        assert!(!failover.use_bridges(BridgeMode::Auto));
    }
}
