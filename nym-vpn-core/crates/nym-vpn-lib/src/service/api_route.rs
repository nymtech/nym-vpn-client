// Copyright 2026 - Nym Technologies SA <contact@nymtech.net>
// SPDX-License-Identifier: GPL-3.0-only

use std::time::Duration;

use nym_http_api_client::Client;
use nym_vpn_api_client::VpnApiClientProvider;
use nym_vpn_lib_types::{ApiRoute, ApiRoutes, TunnelEvent};
use tokio::{sync::broadcast, task::JoinHandle};

// A front is fronting. Any other base url than the first is a relay. The client does not publish
// this, so the task below reads the next request's target.
fn route_of(client: &Client) -> ApiRoute {
    if client.current_front_host().is_some() {
        return ApiRoute::Front;
    }
    let primary = client.base_urls().first().map(|url| url.as_str());
    if primary.is_some_and(|url| url != client.current_url().as_str()) {
        ApiRoute::Relay
    } else {
        ApiRoute::Direct
    }
}

/// Publishes the route of each client on every change until aborted.
pub(super) fn spawn_publisher(
    provider: VpnApiClientProvider,
    nym_api: Client,
    event_sender: broadcast::Sender<TunnelEvent>,
) -> JoinHandle<()> {
    tokio::spawn(async move {
        let vpn_api = provider.get_client().await;
        let mut last = None;
        loop {
            let routes = ApiRoutes {
                vpn_api: route_of(vpn_api.as_ref()),
                nym_api: route_of(&nym_api),
            };
            if last.replace(routes) != Some(routes) {
                let _ = event_sender.send(TunnelEvent::ApiRoutesChanged(routes));
            }
            tokio::time::sleep(Duration::from_millis(250)).await;
        }
    })
}
