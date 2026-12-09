// Copyright 2026 - Nym Technologies SA <contact@nymtech.net>
// SPDX-License-Identifier: GPL-3.0-only

use nym_vpn_lib_types::{BridgeMode, BridgeTransport};

use crate::tunnel_state_machine::tunnel::transports::ClientConfig;

/// The first of QUIC and TLS that has not failed, `None` while nothing failed or both have.
pub(super) fn next_after_failures(failed: &[BridgeTransport]) -> Option<BridgeTransport> {
    if failed.is_empty() {
        return None;
    }
    [BridgeTransport::Quic, BridgeTransport::Tls]
        .into_iter()
        .find(|transport| !failed.contains(transport))
}

/// Whether a fresh connect starts through a bridge: always for On, and for Auto once a transport
/// failed while another one is left to try.
pub(super) fn use_bridges(mode: BridgeMode, failed: &[BridgeTransport]) -> bool {
    mode == BridgeMode::On || (mode == BridgeMode::Auto && next_after_failures(failed).is_some())
}

/// Records a bridge transport that connected but carried no traffic, `false` when the user chose
/// a transport or it is already recorded.
pub(super) fn record_failure(
    failed: &mut Vec<BridgeTransport>,
    preference: Option<BridgeTransport>,
    transport: BridgeTransport,
) -> bool {
    if preference.is_some() || failed.contains(&transport) {
        return false;
    }
    tracing::warn!("The {transport:?} bridge carried no traffic, trying another transport");
    failed.push(transport);
    true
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
    fn next_after_failures_walks_quic_then_tls() {
        use BridgeTransport::{Quic, Tls};

        assert_eq!(next_after_failures(&[]), None);
        assert_eq!(next_after_failures(&[Quic]), Some(Tls));
        assert_eq!(next_after_failures(&[Quic, Tls]), None);
    }

    #[test]
    fn record_failure_skips_a_chosen_transport_and_repeats() {
        use BridgeTransport::{Quic, Tls};

        let mut failed = Vec::new();
        assert!(!record_failure(&mut failed, Some(Tls), Quic));
        assert!(record_failure(&mut failed, None, Quic));
        assert!(!record_failure(&mut failed, None, Quic));
        assert_eq!(failed, [Quic]);
    }

    #[test]
    fn use_bridges_in_auto_only_while_a_transport_is_left() {
        use BridgeTransport::{Quic, Tls};

        assert!(use_bridges(BridgeMode::On, &[]));
        assert!(!use_bridges(BridgeMode::Off, &[Quic]));
        assert!(!use_bridges(BridgeMode::Auto, &[]));
        assert!(use_bridges(BridgeMode::Auto, &[Quic]));
        assert!(!use_bridges(BridgeMode::Auto, &[Quic, Tls]));
    }
}
