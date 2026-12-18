// Copyright 2026 - Nym Technologies SA <contact@nymtech.net>
// SPDX-License-Identifier: GPL-3.0-only

use nym_http_api_client::{AddressKind, Client};
use nym_vpn_api_client::VpnApiClientProvider;
use nym_vpn_lib_types::{ApiRoute, ApiRoutes, TunnelEvent};
use tokio::{sync::broadcast, task::JoinHandle};

fn route(kind: AddressKind) -> ApiRoute {
    match kind {
        AddressKind::Primary => ApiRoute::Direct,
        AddressKind::Fronted => ApiRoute::Front,
        AddressKind::Alternative => ApiRoute::Relay,
    }
}

/// Publishes the route of each client on every change until aborted or both clients are gone.
pub(super) fn spawn_publisher(
    provider: VpnApiClientProvider,
    nym_api: Client,
    event_sender: broadcast::Sender<TunnelEvent>,
) -> JoinHandle<()> {
    tokio::spawn(async move {
        let mut vpn_api = provider.get_client().await.as_ref().address_state();
        let mut nym_api = nym_api.address_state();
        let mut last = None;
        loop {
            let routes = ApiRoutes {
                vpn_api: route(vpn_api.borrow_and_update().kind()),
                nym_api: route(nym_api.borrow_and_update().kind()),
            };
            if last.replace(routes) != Some(routes) {
                let _ = event_sender.send(TunnelEvent::ApiRoutesChanged(routes));
            }
            tokio::select! {
                Ok(()) = vpn_api.changed() => {}
                Ok(()) = nym_api.changed() => {}
                else => break,
            }
        }
    })
}
