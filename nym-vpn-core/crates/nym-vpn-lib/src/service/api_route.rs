// Copyright 2026 - Nym Technologies SA <contact@nymtech.net>
// SPDX-License-Identifier: GPL-3.0-only

use nym_http_api_client::{AddressState, Client};
use nym_vpn_api_client::VpnApiClientProvider;
use nym_vpn_lib_types::{ApiRoute, TunnelEvent};
use tokio::{sync::broadcast, task::JoinHandle};

/// The shared client that failed over most decides; fronted is Front, host 0 is Direct, else Relay.
/// A failover that is back at the main host keeps the route shown, so it publishes nothing.
fn api_route(vpn_api: AddressState, nym_api: AddressState) -> Option<ApiRoute> {
    let s = std::cmp::max_by_key(nym_api, vpn_api, |s| s.attempt);
    match (s.attempt, s.fronted, s.host) {
        (0, _, _) => Some(ApiRoute::Direct),
        (_, true, _) => Some(ApiRoute::Front),
        (_, false, 0) => None,
        (_, false, _) => Some(ApiRoute::Relay),
    }
}

/// Publishes the API route on every change until aborted or both clients are gone.
pub(super) fn spawn_publisher(
    provider: VpnApiClientProvider,
    nym_api: Client,
    event_sender: broadcast::Sender<TunnelEvent>,
) -> JoinHandle<()> {
    tokio::spawn(async move {
        let mut vpn_api = provider.get_client().await.as_ref().address_state();
        let mut nym_api = nym_api.address_state();
        loop {
            if let Some(route) =
                api_route(*vpn_api.borrow_and_update(), *nym_api.borrow_and_update())
            {
                let _ = event_sender.send(TunnelEvent::ApiRouteChanged(route));
            }
            tokio::select! {
                Ok(()) = vpn_api.changed() => {}
                Ok(()) = nym_api.changed() => {}
                else => break,
            }
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn api_route_picks_higher_attempt_and_maps_kind() {
        let state = |fronted, host, attempt| AddressState {
            fronted,
            host,
            attempt,
            total: 6,
            ..Default::default()
        };

        assert_eq!(
            api_route(state(false, 0, 0), state(false, 0, 0)),
            Some(ApiRoute::Direct)
        );
        assert_eq!(
            api_route(state(false, 1, 1), state(true, 0, 2)),
            Some(ApiRoute::Front)
        );
        assert_eq!(
            api_route(state(false, 1, 3), state(true, 0, 2)),
            Some(ApiRoute::Relay)
        );
        assert_eq!(api_route(state(false, 0, 1), state(false, 0, 0)), None);
    }
}
