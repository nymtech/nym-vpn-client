// Copyright 2023 - Nym Technologies SA <contact@nymtech.net>
// SPDX-License-Identifier: GPL-3.0-only

use std::{net::SocketAddr, sync::Arc};

use nym_crypto::asymmetric::x25519::KeyPair;
use nym_gateway_directory::{
    BlacklistedGateways, EntryPoint, ExitPoint, Gateway, GatewayFilter, GatewayFilters,
    GatewayList, GatewayType, Location,
};
use nym_gateway_selectors::{GatewaySelectorsManager, exclusion::SharedExcludedGatewaySelectors};
use nym_registration_client::RegistrationNymNode;
use nym_registration_common::{NymNodeInformation, NymNodeLPInformation};
use nym_vpn_store::keys::wireguard::{WireguardKeyStore, WireguardKeysDb};

use crate::tunnel_state_machine::{
    TunnelType,
    tunnel::{
        self,
        gateway_provider::{
            GatewayProviderEvent, GatewayProviderEventSender, GatewayProviderSettings,
            error::GatewayProviderError,
            gateway_cache::GatewayCache,
            geo_ip::{closest_gateway, same_jurisdiction},
            independence::gateways_are_independent,
        },
    },
};

#[derive(Clone)]
pub struct GatewayWithKeys {
    pub(crate) gateway: Gateway,
    pub(crate) keys: Arc<KeyPair>,
}

impl TryFrom<GatewayWithKeys> for RegistrationNymNode {
    type Error = tunnel::Error;
    fn try_from(value: GatewayWithKeys) -> Result<Self, Self::Error> {
        let ip_address = value
            .gateway
            .lookup_ip()
            .ok_or(tunnel::Error::NoIpAddressAnnounced {
                gateway_id: value.gateway.identity().to_base58_string(),
            })?;

        if let Some(data) = value.gateway.lewes_protocol_details.as_ref()
            && !data.verify(&value.gateway.identity)
        {
            tracing::warn!(
                "Gateway {} has malformed LP information, something fishy is going on",
                value.gateway.identity
            );
            // Signature check doesn't pass, something fishy is going on
            return Err(tunnel::Error::SelectGateways(Box::new(
                GatewayProviderError::MalformedGateway(
                    nym_gateway_directory::Error::MalformedGateway,
                ),
            )));
        }

        let lp_data = value.gateway.lewes_protocol_details.and_then(|data| {
            let kem_keys = data.content.kem_keys().ok()?;
            let ciphersuite = nym_lp::Ciphersuite::from_node_version(
                semver::Version::parse(value.gateway.version.as_ref()?).ok()?,
            )?;

            Some(NymNodeLPInformation {
                address: SocketAddr::new(ip_address, data.content.control_port),
                expected_kem_key_hashes: kem_keys,
                x25519: data.content.x25519,
                ciphersuite,
                // \/ TODO: proper derivation from build version
                lp_protocol_version: 1, // From @JS : for now just hardcode it to 1, we'll update it later (famous last words)
            })
        });
        Ok(Self {
            node: NymNodeInformation {
                identity: value.gateway.identity,
                ipr_address: value.gateway.ipr_address.map(Into::into),
                authenticator_address: value.gateway.authenticator_address.map(Into::into),
                ip_address,
                version: value.gateway.version.clone().into(),
                lp_data,
            },
            keys: value.keys.clone(),
        })
    }
}

impl std::fmt::Debug for GatewayWithKeys {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GatewayWithKeys")
            .field("gateway", &self.gateway)
            .field("client_wireguard_public_key", &self.keys.public_key())
            .finish()
    }
}

/// User-defined excluded gateway selectors and automatically defined ones via
/// blacklisting mechanism
pub(crate) struct ExcludedGatewaySelectors {
    pub(crate) blacklisted_gateways: BlacklistedGateways,
    pub(crate) excluded_gateway_selectors_manager:
        GatewaySelectorsManager<SharedExcludedGatewaySelectors>,
}

#[derive(Debug, Clone)]
pub struct SelectedGateways {
    pub(crate) entry: Box<GatewayWithKeys>,
    pub(crate) exit: Box<GatewayWithKeys>,
}

impl SelectedGateways {
    pub fn entry_gateway(&self) -> &Gateway {
        &self.entry.gateway
    }

    pub fn exit_gateway(&self) -> &Gateway {
        &self.exit.gateway
    }

    pub fn entry_keypair(&self) -> &Arc<KeyPair> {
        &self.entry.keys
    }

    pub fn exit_keypair(&self) -> &Arc<KeyPair> {
        &self.exit.keys
    }

    pub fn entry(&self) -> &GatewayWithKeys {
        &self.entry
    }

    pub fn exit(&self) -> &GatewayWithKeys {
        &self.exit
    }
}

#[derive(Debug, Clone)]
pub enum OrderingCriteria<T> {
    Random(T),
    ClosestTo(Location),
}

impl OrderingCriteria<EntryPoint> {
    pub fn new_entry(
        entry_gateways: &mut GatewayList,
        entry_point: nym_vpn_lib_types::EntryPoint,
        gateway_provider_event_sender: Option<GatewayProviderEventSender>,
        device_location: Option<&Location>,
    ) -> Self {
        match entry_point {
            nym_vpn_lib_types::EntryPoint::Gateway { identity } => {
                OrderingCriteria::Random(EntryPoint::Gateway {
                    identity: *identity.inner(),
                })
            }
            nym_vpn_lib_types::EntryPoint::Country {
                two_letter_iso_country_code,
            } => OrderingCriteria::Random(EntryPoint::Country {
                two_letter_iso_country_code,
            }),
            nym_vpn_lib_types::EntryPoint::Region { region } => {
                OrderingCriteria::Random(EntryPoint::Region { region })
            }
            nym_vpn_lib_types::EntryPoint::Random => OrderingCriteria::Random(EntryPoint::Random),
            nym_vpn_lib_types::EntryPoint::Auto {
                exclude_user_country,
            } => {
                if let Some(device_location) = device_location {
                    if exclude_user_country {
                        // Remove same jurisdiction as device from entry gateways
                        entry_gateways.retain_gateways_by(|gateway| {
                            gateway
                                .location
                                .as_ref()
                                .is_some_and(|entry_gateway_location| {
                                    !same_jurisdiction(entry_gateway_location, device_location)
                                })
                        });
                    }
                    OrderingCriteria::ClosestTo(device_location.clone())
                } else {
                    if let Some(gateway_provider_event_sender) = gateway_provider_event_sender {
                        gateway_provider_event_sender
                            .send(GatewayProviderEvent::FallbackToRandomEntry)
                            .ok();
                    }
                    OrderingCriteria::Random(EntryPoint::Random)
                }
            }
        }
    }
}

impl OrderingCriteria<ExitPoint> {
    pub fn new_exit(
        entry_gateway_location: Option<Location>,
        exit_gateways: &mut GatewayList,
        exit_point: nym_vpn_lib_types::ExitPoint,
        gateway_provider_event_sender: Option<GatewayProviderEventSender>,
        device_location: Option<&Location>,
    ) -> Self {
        match exit_point {
            nym_vpn_lib_types::ExitPoint::Gateway { identity } => {
                OrderingCriteria::Random(ExitPoint::Gateway {
                    identity: *identity.inner(),
                })
            }
            nym_vpn_lib_types::ExitPoint::Address { address } => {
                OrderingCriteria::Random(ExitPoint::Address {
                    address: Box::new(nym_gateway_directory::Recipient::from(*address)),
                })
            }
            nym_vpn_lib_types::ExitPoint::Country {
                two_letter_iso_country_code,
            } => OrderingCriteria::Random(ExitPoint::Country {
                two_letter_iso_country_code,
            }),
            nym_vpn_lib_types::ExitPoint::Region { region } => {
                OrderingCriteria::Random(ExitPoint::Region { region })
            }
            nym_vpn_lib_types::ExitPoint::Random => OrderingCriteria::Random(ExitPoint::Random),
            nym_vpn_lib_types::ExitPoint::Auto {
                exclude_entry_point_country,
                exclude_user_country,
            } => {
                let fallback_criteria = if let Some(device_location) = device_location
                    && exclude_user_country
                {
                    // Remove same jurisdiction as device from exit gateways
                    exit_gateways.retain_gateways_by(|gateway| {
                        gateway
                            .location
                            .as_ref()
                            .is_some_and(|exit_gateway_location| {
                                !same_jurisdiction(exit_gateway_location, device_location)
                            })
                    });
                    // save it, just in case entry gateway doesn't have a location, we can use the device location instead
                    Some(OrderingCriteria::ClosestTo(device_location.clone()))
                } else {
                    None
                };
                if let Some(entry_gateway_location) = entry_gateway_location {
                    if exclude_entry_point_country {
                        // Remove same jurisdiction as entry gateway from exit gateways
                        exit_gateways.retain_gateways_by(|gateway| {
                            gateway
                                .location
                                .as_ref()
                                .is_some_and(|exit_gateway_location| {
                                    !same_jurisdiction(
                                        exit_gateway_location,
                                        &entry_gateway_location,
                                    )
                                })
                        });
                    }
                    OrderingCriteria::ClosestTo(entry_gateway_location)
                } else if let Some(criteria) = fallback_criteria {
                    criteria
                } else {
                    if let Some(gateway_provider_event_sender) = gateway_provider_event_sender {
                        gateway_provider_event_sender
                            .send(GatewayProviderEvent::FallbackToRandomExit)
                            .ok();
                    }
                    OrderingCriteria::Random(ExitPoint::Random)
                }
            }
        }
    }
}

fn find_best_entry_gateway(
    entry_gateways: &GatewayList,
    selection_criteria: OrderingCriteria<EntryPoint>,
    entry_filters: &GatewayFilters,
) -> Result<Gateway, nym_gateway_directory::Error> {
    match selection_criteria {
        OrderingCriteria::Random(entry_point) => {
            entry_gateways.find_best_entry_point_gateway(&entry_point, entry_filters)
        }
        OrderingCriteria::ClosestTo(geo_location) => entry_gateways
            .find_best_ordering_criteria_gateway(
                |gw1, gw2| closest_gateway(&geo_location, gw1, gw2),
                entry_filters,
            ),
    }
}

fn find_best_exit_gateway(
    exit_gateways: &GatewayList,
    selection_criteria: OrderingCriteria<ExitPoint>,
    exit_filters: &GatewayFilters,
) -> Result<Gateway, nym_gateway_directory::Error> {
    match selection_criteria {
        OrderingCriteria::Random(exit_point) => {
            exit_gateways.find_best_exit_point_gateway(&exit_point, exit_filters)
        }
        OrderingCriteria::ClosestTo(geo_location) => exit_gateways
            .find_best_ordering_criteria_gateway(
                |gw1, gw2| closest_gateway(&geo_location, gw1, gw2),
                exit_filters,
            ),
    }
}

async fn select_entry(
    mut entry_gateways: GatewayList,
    excluded_gateway_selectors: &ExcludedGatewaySelectors,
    settings: &GatewayProviderSettings,
    use_bridges: bool,
    filter_lp: bool,
    gateway_provider_event_sender: Option<GatewayProviderEventSender>,
    device_location: Option<&Location>,
) -> Result<Gateway, GatewayProviderError> {
    // A gateway picked by identity is the user's call, so the blacklist does not exclude it.
    let pinned_entry = matches!(
        settings.entry_point.as_ref(),
        nym_vpn_lib_types::EntryPoint::Gateway { .. }
    );
    let mut entry_filters = if pinned_entry
        || excluded_gateway_selectors
            .blacklisted_gateways
            .is_empty()
            .unwrap_or(true)
    {
        GatewayFilters::default()
    } else {
        GatewayFilters::from(&[GatewayFilter::NotBlacklisted(
            excluded_gateway_selectors.blacklisted_gateways.clone(),
        )])
    };
    entry_filters = entry_filters.with(
        &excluded_gateway_selectors
            .excluded_gateway_selectors_manager
            .get_filters()
            .await,
    );

    // The entry needs a bridge of the transport the user pinned, QUIC otherwise.
    let bridge_filter = match settings.wireguard_tunnel_options.transport_preference {
        Some(nym_vpn_lib_types::BridgeTransport::Tls) => GatewayFilter::TlsEnabled,
        Some(nym_vpn_lib_types::BridgeTransport::Ssh) => GatewayFilter::SshEnabled,
        _ => GatewayFilter::QuicEnabled,
    };
    if use_bridges {
        entry_filters.add(bridge_filter.clone());
    }
    if filter_lp && !pinned_entry {
        entry_filters.add(GatewayFilter::LpCanRegister);
    }

    let entry_ordering_criteria = OrderingCriteria::new_entry(
        &mut entry_gateways,
        settings.entry_point.as_ref().clone(),
        gateway_provider_event_sender,
        device_location,
    );

    let entry_gateway = find_best_entry_gateway(
        &entry_gateways,
        entry_ordering_criteria.clone(),
        &entry_filters,
    );
    if entry_gateway.is_err() && use_bridges {
        entry_filters.remove(&bridge_filter);
        if find_best_entry_gateway(&entry_gateways, entry_ordering_criteria, &entry_filters).is_ok()
        {
            return Err(GatewayProviderError::EntryGatewayHasNoBridge);
        }
    }
    entry_gateway.map_err(GatewayProviderError::EntryGatewayUnavailable)
}

async fn select_exit(
    entry_gateway: &Gateway,
    mut exit_gateways: GatewayList,
    excluded_gateway_selectors: &ExcludedGatewaySelectors,
    settings: &GatewayProviderSettings,
    filter_lp: bool,
    gateway_provider_event_sender: Option<GatewayProviderEventSender>,
    device_location: Option<&Location>,
) -> Result<Gateway, GatewayProviderError> {
    // Exclude the entry gateway from the list of exit gateways for privacy reasons
    exit_gateways.retain_gateways_by(|exit_gateway| {
        gateways_are_independent(entry_gateway, exit_gateway, settings.gateway_independence)
    });

    let exit_ordering_criteria = OrderingCriteria::new_exit(
        entry_gateway.location.clone(),
        &mut exit_gateways,
        settings.exit_point.as_ref().clone(),
        gateway_provider_event_sender,
        device_location,
    );

    let mut exit_filters = GatewayFilters::default();
    if settings.residential_exit {
        exit_filters.add(GatewayFilter::Exit);
        exit_filters.add(GatewayFilter::Residential);
    }
    let pinned_exit = matches!(
        settings.exit_point.as_ref(),
        nym_vpn_lib_types::ExitPoint::Gateway { .. } | nym_vpn_lib_types::ExitPoint::Address { .. }
    );
    if !pinned_exit
        && !excluded_gateway_selectors
            .blacklisted_gateways
            .is_empty()
            .unwrap_or(true)
    {
        exit_filters.add(GatewayFilter::NotBlacklisted(
            excluded_gateway_selectors.blacklisted_gateways.clone(),
        ));
    }
    if filter_lp && !pinned_exit {
        exit_filters.add(GatewayFilter::LpCanRegister);
    }
    exit_filters = exit_filters.with(
        &excluded_gateway_selectors
            .excluded_gateway_selectors_manager
            .get_filters()
            .await,
    );

    find_best_exit_gateway(&exit_gateways, exit_ordering_criteria, &exit_filters)
        .map_err(GatewayProviderError::ExitGatewayUnavailable)
}

#[allow(clippy::too_many_arguments)]
async fn loop_select(
    mut entry_gateways: GatewayList,
    exit_gateways: GatewayList,
    excluded_gateway_selectors: &ExcludedGatewaySelectors,
    settings: &GatewayProviderSettings,
    use_bridges: bool,
    filter_lp: bool,
    gateway_provider_event_sender: Option<GatewayProviderEventSender>,
    device_location: Option<&Location>,
) -> Result<(Gateway, Gateway), GatewayProviderError> {
    let mut exit_error = None;
    loop {
        let entry_gateway = select_entry(
            entry_gateways.clone(),
            excluded_gateway_selectors,
            settings,
            use_bridges,
            filter_lp,
            gateway_provider_event_sender.clone(),
            device_location,
        )
        .await
        // if we failed previously on exit selection, we return that error
        // entry error is returned if there was no previous exit selection error
        .map_err(|entry_error| exit_error.unwrap_or(entry_error))?;
        match select_exit(
            &entry_gateway,
            exit_gateways.clone(),
            excluded_gateway_selectors,
            settings,
            filter_lp,
            gateway_provider_event_sender.clone(),
            device_location,
        )
        .await
        {
            Ok(exit_gateway) => return Ok((entry_gateway, exit_gateway)),
            Err(err) => {
                exit_error = Some(err);
                entry_gateways
                    .retain_gateways_by(|gateway| gateway.identity() != entry_gateway.identity());
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
async fn select_pair(
    entry_gateways: GatewayList,
    exit_gateways: GatewayList,
    excluded_gateway_selectors: &ExcludedGatewaySelectors,
    settings: &GatewayProviderSettings,
    use_bridges: bool,
    filter_lp: bool,
    gateway_provider_event_sender: Option<GatewayProviderEventSender>,
    device_location: Option<&Location>,
) -> Result<(Gateway, Gateway), GatewayProviderError> {
    if settings.gateway_independence.active() {
        // Try with gateway independent gateways first
        if let Ok(pair) = loop_select(
            entry_gateways.clone(),
            exit_gateways.clone(),
            excluded_gateway_selectors,
            settings,
            use_bridges,
            filter_lp,
            gateway_provider_event_sender.clone(),
            device_location,
        )
        .await
        {
            Ok(pair)
        } else {
            // Check if removing the independence criteria allows us to select a gateway pair
            // so we know what to tell the user.
            let mut no_gateway_independence_settings = settings.clone();
            no_gateway_independence_settings
                .gateway_independence
                .set_enabled(false);
            // if we still can't select, we just return the error
            loop_select(
                entry_gateways,
                exit_gateways,
                excluded_gateway_selectors,
                &no_gateway_independence_settings,
                use_bridges,
                filter_lp,
                gateway_provider_event_sender,
                device_location,
            )
            .await?;
            // otherwise we return an error that prompts the user to explicitly agree to possible non-independent gateways
            Err(GatewayProviderError::NeedsRelaxedIndependenceCriteria)
        }
    } else {
        // Drop an entry that has no usable exit (e.g. it is the pinned exit) and try the next.
        loop_select(
            entry_gateways,
            exit_gateways,
            excluded_gateway_selectors,
            settings,
            use_bridges,
            filter_lp,
            gateway_provider_event_sender,
            device_location,
        )
        .await
    }
}

pub async fn select_gateways(
    gateway_cache: impl GatewayCache,
    excluded_gateway_selectors: &ExcludedGatewaySelectors,
    settings: &GatewayProviderSettings,
    use_bridges: bool,
    gateway_provider_event_sender: Option<GatewayProviderEventSender>,
    device_location: Option<Location>,
    wg_keys_db: &WireguardKeysDb,
) -> Result<SelectedGateways, GatewayProviderError> {
    // The set of exit gateways is smaller than the set of entry gateways, so we start by selecting
    // the exit gateway and then filter out the exit gateway from the set of entry gateways.

    if let (
        nym_vpn_lib_types::EntryPoint::Gateway {
            identity: entry_identity,
        },
        nym_vpn_lib_types::ExitPoint::Gateway {
            identity: exit_identity,
        },
    ) = (settings.entry_point.as_ref(), settings.exit_point.as_ref())
        && *entry_identity == *exit_identity
    {
        return Err(GatewayProviderError::SameEntryAndExitGateway {
            identity: entry_identity.to_string(),
        });
    };

    let tunnel_type = settings.tunnel_type;
    // Bridges are a WireGuard transport; the mixnet entry list is never narrowed to them.
    let use_bridges = use_bridges && matches!(tunnel_type, TunnelType::Wireguard);

    let (entry_gateways, exit_gateways) = match tunnel_type {
        TunnelType::Wireguard => {
            let all_gateways = gateway_cache
                .lookup_gateways(GatewayType::Wg)
                .await
                .map_err(GatewayProviderError::LookupGateways)?;

            (all_gateways.clone(), all_gateways)
        }
        TunnelType::Mixnet => {
            // Setup the gateway that we will use as the exit point
            let exit_gateways = gateway_cache
                .lookup_gateways(GatewayType::MixnetExit)
                .await
                .map_err(GatewayProviderError::LookupGateways)?;
            // Setup the gateway that we will use as the entry point
            let entry_gateways = gateway_cache
                .lookup_gateways(GatewayType::MixnetEntry)
                .await
                .map_err(GatewayProviderError::LookupGateways)?;
            (entry_gateways, exit_gateways)
        }
    };

    // Prefer gateways that pass the LP registration probe, but don't let probe results that
    // reject every candidate pair block the connection.
    let filter_lp = tunnel_type == TunnelType::Wireguard;
    let select = |filter_lp| {
        select_pair(
            entry_gateways.clone(),
            exit_gateways.clone(),
            excluded_gateway_selectors,
            settings,
            use_bridges,
            filter_lp,
            gateway_provider_event_sender.clone(),
            device_location.as_ref(),
        )
    };
    let (entry_gateway, exit_gateway) = match select(filter_lp).await {
        Err(err) if filter_lp => {
            tracing::warn!(
                "Gateway selection failed with the LP registration probe filter ({err}), retrying without it"
            );
            select(false).await?
        }
        result => result?,
    };

    let entry_keys = wg_keys_db
        .load_or_create_keys(&entry_gateway.identity().to_string())
        .await
        .map_err(|source| GatewayProviderError::LoadKeypair {
            identity: entry_gateway.identity().to_string(),
            source,
        })?
        .entry_keypair()
        .clone();
    let exit_keys = wg_keys_db
        .load_or_create_keys(&exit_gateway.identity().to_string())
        .await
        .map_err(|source| GatewayProviderError::LoadKeypair {
            identity: exit_gateway.identity().to_string(),
            source,
        })?
        .exit_keypair()
        .clone();

    Ok(SelectedGateways {
        entry: Box::new(GatewayWithKeys {
            gateway: entry_gateway,
            keys: entry_keys,
        }),
        exit: Box::new(GatewayWithKeys {
            gateway: exit_gateway,
            keys: exit_keys,
        }),
    })
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use nym_gateway_directory::{
        Asn, AsnKind, BlacklistReason, BlacklistedGateways, Location, Performance, ScoreValue,
    };
    use nym_vpn_lib_types::{EntryPoint, ExitPoint, GatewayIndependence, GatewaySelector};
    use nym_vpn_store::keys::wireguard::WireguardKeysDb;
    use tokio::sync::RwLock;

    use crate::tunnel_state_machine::tunnel::gateway_provider::{
        error::GatewayProviderError,
        gateway_cache::tests::MockGatewayCache,
        tests::{default_tunnel_settings, excluded_gateway_selectors, gateway_id_to_gateway},
    };

    use super::*;

    const GW_ID_1: &str = "2zHiExNRKiCXVKS35SNKtK4apGfZELMpA1jJ2gVevJoz";
    const GW_ID_2: &str = "38zcSsvjXsAX7C28ko2H3Lt55X4TYxfZYkPADxKXZHUj";
    const GW_ID_3: &str = "5XjrYTRu5j5npwtMenq5vanVtDBREu3iX5yymS8qxnu9";

    fn make_gw_with_asn(id: &str, asn: Asn) -> Gateway {
        Gateway::builder()
            .identity(id.parse().unwrap())
            .location(Location {
                asn: Some(asn),
                ..Default::default()
            })
            .performance(Performance {
                last_updated_utc: Default::default(),
                score: ScoreValue::High,
                mixnet_score: ScoreValue::High,
                load: ScoreValue::Low,
                uptime_percentage_last_24_hours: Default::default(),
            })
            .build()
    }

    #[tokio::test]
    async fn same_entry_and_exit_gateway_identity_returns_error() {
        let gateways = Arc::new(RwLock::new(Some(vec![
            gateway_id_to_gateway(GW_ID_1),
            gateway_id_to_gateway(GW_ID_2),
        ])));
        let gateway_cache = MockGatewayCache::new(gateways);

        let identity: nym_vpn_lib_types::NodeIdentity = GW_ID_1.parse().unwrap();
        let mut settings = default_tunnel_settings();
        *settings.entry_point = EntryPoint::Gateway {
            identity: identity.clone(),
        };
        *settings.exit_point = ExitPoint::Gateway { identity };

        let result = select_gateways(
            gateway_cache,
            &excluded_gateway_selectors(BlacklistedGateways::new(), []).await,
            &settings,
            false,
            None,
            None,
            &WireguardKeysDb::Ephemeral(Default::default()),
        )
        .await;

        assert!(matches!(
            result,
            Err(GatewayProviderError::SameEntryAndExitGateway { .. })
        ));
    }

    async fn select_pinned_without_bridge(
        bridge_mode: nym_vpn_lib_types::BridgeMode,
    ) -> Result<SelectedGateways, GatewayProviderError> {
        let gateways = Arc::new(RwLock::new(Some(vec![
            gateway_id_to_gateway(GW_ID_1),
            gateway_id_to_gateway(GW_ID_2),
        ])));
        let mut settings = default_tunnel_settings();
        *settings.entry_point = EntryPoint::Gateway {
            identity: GW_ID_1.parse().unwrap(),
        };
        settings.wireguard_tunnel_options.bridge_mode = bridge_mode;

        select_gateways(
            MockGatewayCache::new(gateways),
            &excluded_gateway_selectors(BlacklistedGateways::new(), []).await,
            &settings,
            true,
            None,
            None,
            &WireguardKeysDb::Ephemeral(Default::default()),
        )
        .await
    }

    fn gw_rejecting_lp_registration(id: &str) -> Gateway {
        let mut gateway = gateway_id_to_gateway(id);
        gateway.last_probe = Some(nym_gateway_directory::Probe {
            last_updated_utc: Default::default(),
            outcome: nym_gateway_directory::ProbeOutcome {
                as_entry: nym_gateway_directory::Entry {
                    can_connect: true,
                    can_route: true,
                },
                as_exit: None,
                wg: None,
                socks5: None,
                lp: Some(nym_gateway_directory::Lp {
                    can_connect: true,
                    can_handshake: true,
                    can_register: false,
                    error: None,
                }),
            },
        });
        gateway
    }

    const GW_ID_3: &str = "7CWjY3QFoA9dgE535u9bQiXCfzgMZvSpJu842GA1Wn42";

    async fn select_wireguard(
        gateways: Vec<Gateway>,
        entry_point: EntryPoint,
    ) -> Result<SelectedGateways, GatewayProviderError> {
        let mut settings = default_tunnel_settings();
        *settings.entry_point = entry_point;
        select_gateways(
            MockGatewayCache::new(Arc::new(RwLock::new(Some(gateways)))),
            &excluded_gateway_selectors(BlacklistedGateways::new(), []).await,
            &settings,
            false,
            None,
            None,
            &WireguardKeysDb::Ephemeral(Default::default()),
        )
        .await
    }

    // Selection is random; 32 picks make a pass by chance 1 in 2^32.
    #[tokio::test]
    async fn wireguard_entry_rejecting_lp_registration_is_skipped() {
        for _ in 0..32 {
            let entry = select_entry(
                GatewayList::new(
                    Some(GatewayType::Wg),
                    vec![
                        gw_rejecting_lp_registration(GW_ID_1),
                        gateway_id_to_gateway(GW_ID_2),
                    ],
                ),
                &excluded_gateway_selectors(BlacklistedGateways::new(), []).await,
                &default_tunnel_settings(),
                false,
                true,
                None,
                None,
            )
            .await
            .unwrap();
            assert_eq!(entry.identity().to_base58_string(), GW_ID_2);
        }
    }

    #[tokio::test]
    async fn wireguard_exit_rejecting_lp_registration_is_skipped() {
        for _ in 0..32 {
            let selected = select_wireguard(
                vec![
                    gw_rejecting_lp_registration(GW_ID_1),
                    gateway_id_to_gateway(GW_ID_2),
                    gateway_id_to_gateway(GW_ID_3),
                ],
                EntryPoint::Gateway {
                    identity: GW_ID_3.parse().unwrap(),
                },
            )
            .await
            .unwrap();
            assert_eq!(
                selected.exit_gateway().identity().to_base58_string(),
                GW_ID_2
            );
        }
    }

    // An entry pick that lands on the pinned exit must move on to the next LP-passing entry,
    // not fall back to an LP-rejecting one.
    // A broken retry passes an iteration with probability 2/3, so 32 runs miss it about 2e-6.
    #[tokio::test]
    async fn entry_colliding_with_pinned_exit_tries_next_lp_passing_entry() {
        for _ in 0..32 {
            let mut settings = default_tunnel_settings();
            *settings.exit_point = ExitPoint::Gateway {
                identity: GW_ID_1.parse().unwrap(),
            };
            let selected = select_gateways(
                MockGatewayCache::new(Arc::new(RwLock::new(Some(vec![
                    gateway_id_to_gateway(GW_ID_1),
                    gateway_id_to_gateway(GW_ID_2),
                    gw_rejecting_lp_registration(GW_ID_3),
                ])))),
                &excluded_gateway_selectors(BlacklistedGateways::new(), []).await,
                &settings,
                false,
                None,
                None,
                &WireguardKeysDb::Ephemeral(Default::default()),
            )
            .await
            .unwrap();
            assert_eq!(
                selected.entry_gateway().identity().to_base58_string(),
                GW_ID_2
            );
        }
    }

    #[tokio::test]
    async fn lp_rejecting_gateways_are_used_when_no_other_candidate() {
        let selected = select_wireguard(
            vec![
                gw_rejecting_lp_registration(GW_ID_1),
                gw_rejecting_lp_registration(GW_ID_2),
            ],
            EntryPoint::Random,
        )
        .await;

        assert!(selected.is_ok());
    }

    // Pinned LP-rejecting gateways are exempt from the filter, so the other side is still
    // filtered. If a pinned gateway were filtered, the filtered pass would fail and the
    // unfiltered retry could pick the LP-rejecting candidate on the other side.
    async fn select_with_pinned(
        entry_point: EntryPoint,
        exit_point: ExitPoint,
    ) -> SelectedGateways {
        let mut settings = default_tunnel_settings();
        *settings.entry_point = entry_point;
        *settings.exit_point = exit_point;
        select_gateways(
            MockGatewayCache::new(Arc::new(RwLock::new(Some(vec![
                gw_rejecting_lp_registration(GW_ID_1),
                gw_rejecting_lp_registration(GW_ID_2),
                gateway_id_to_gateway(GW_ID_3),
            ])))),
            &excluded_gateway_selectors(BlacklistedGateways::new(), []).await,
            &settings,
            false,
            None,
            None,
            &WireguardKeysDb::Ephemeral(Default::default()),
        )
        .await
        .unwrap()
    }

    #[tokio::test]
    async fn pinned_exit_rejecting_lp_registration_is_kept() {
        for _ in 0..32 {
            let selected = select_with_pinned(
                EntryPoint::Random,
                ExitPoint::Gateway {
                    identity: GW_ID_1.parse().unwrap(),
                },
            )
            .await;
            assert_eq!(
                selected.exit_gateway().identity().to_base58_string(),
                GW_ID_1
            );
            assert_eq!(
                selected.entry_gateway().identity().to_base58_string(),
                GW_ID_3
            );
        }
    }

    #[tokio::test]
    async fn pinned_entry_rejecting_lp_registration_is_kept() {
        for _ in 0..32 {
            let selected = select_with_pinned(
                EntryPoint::Gateway {
                    identity: GW_ID_1.parse().unwrap(),
                },
                ExitPoint::Random,
            )
            .await;
            assert_eq!(
                selected.entry_gateway().identity().to_base58_string(),
                GW_ID_1
            );
            assert_eq!(
                selected.exit_gateway().identity().to_base58_string(),
                GW_ID_3
            );
        }
    }

    #[tokio::test]
    async fn bridge_mode_on_pinned_entry_without_bridge_returns_error() {
        let result = select_pinned_without_bridge(nym_vpn_lib_types::BridgeMode::On).await;

        assert!(matches!(
            result,
            Err(GatewayProviderError::EntryGatewayHasNoBridge)
        ));
    }

    #[tokio::test]
    async fn active_independence_criteria_triggers_needs_relaxed_error() {
        // Both gateways share the same ASN so no independent pair can be found with the default
        // (fully active) independence criteria. Without any criteria they CAN be paired, so the
        // selector should suggest relaxing the criteria.
        let gateways = Arc::new(RwLock::new(Some(vec![
            make_gw_with_asn(
                GW_ID_1,
                Asn {
                    asn: "AS100".to_string(),
                    name: "ISP".to_string(),
                    route: "10.10.10.10/16".parse().unwrap(),
                    kind: AsnKind::Other,
                },
            ),
            make_gw_with_asn(
                GW_ID_2,
                Asn {
                    asn: "AS100".to_string(),
                    name: "ISP".to_string(),
                    route: "10.11.10.10/16".parse().unwrap(),
                    kind: AsnKind::Other,
                },
            ),
        ])));
        let gateway_cache = MockGatewayCache::new(gateways);

        let mut settings = default_tunnel_settings();
        settings.gateway_independence = GatewayIndependence::default();

        let result = select_gateways(
            gateway_cache,
            &excluded_gateway_selectors(BlacklistedGateways::new(), []).await,
            &settings,
            false,
            None,
            None,
            &WireguardKeysDb::Ephemeral(Default::default()),
        )
        .await;

        assert!(matches!(
            result,
            Err(GatewayProviderError::NeedsRelaxedIndependenceCriteria)
        ));
    }

    #[tokio::test]
    async fn gateways_with_different_asns_succeed_with_full_independence_criteria() {
        // Gateways have different ASNs and no node family, so the full independence criteria
        // is satisfied (missing family is treated as independent).
        let gateways = Arc::new(RwLock::new(Some(vec![
            make_gw_with_asn(
                GW_ID_1,
                Asn {
                    asn: "AS100".to_string(),
                    name: "ISP".to_string(),
                    route: "10.10.10.10/16".parse().unwrap(),
                    kind: AsnKind::Other,
                },
            ),
            make_gw_with_asn(
                GW_ID_2,
                Asn {
                    asn: "AS200".to_string(),
                    name: "ISP".to_string(),
                    route: "10.11.10.10/16".parse().unwrap(),
                    kind: AsnKind::Other,
                },
            ),
        ])));
        let gateway_cache = MockGatewayCache::new(gateways);

        let mut settings = default_tunnel_settings();
        settings.gateway_independence = GatewayIndependence::default();

        let result = select_gateways(
            gateway_cache,
            &excluded_gateway_selectors(BlacklistedGateways::new(), []).await,
            &settings,
            false,
            None,
            None,
            &WireguardKeysDb::Ephemeral(Default::default()),
        )
        .await;

        assert!(result.is_ok());
    }

    #[tokio::test]
    async fn pinned_gateways_ignore_the_blacklist() {
        let asn = Asn {
            asn: "AS100".to_string(),
            name: "ISP".to_string(),
            route: "10.10.10.10/16".parse().unwrap(),
            kind: AsnKind::Other,
        };
        let gateways = Arc::new(RwLock::new(Some(vec![
            make_gw_with_asn(GW_ID_1, asn.clone()),
            make_gw_with_asn(GW_ID_2, asn),
        ])));
        let blacklisted_gateways = BlacklistedGateways::new();
        for id in [GW_ID_1, GW_ID_2] {
            let identity = id.parse().unwrap();
            blacklisted_gateways
                .add(identity, BlacklistReason::ConnectionFailed)
                .unwrap();
        }
        let excluded_gateway_selectors = excluded_gateway_selectors(blacklisted_gateways, []).await;

        let mut settings = default_tunnel_settings();
        *settings.entry_point = EntryPoint::Gateway {
            identity: GW_ID_1.parse().unwrap(),
        };
        *settings.exit_point = ExitPoint::Gateway {
            identity: GW_ID_2.parse().unwrap(),
        };
        let selected = select_gateways(
            MockGatewayCache::new(gateways.clone()),
            &excluded_gateway_selectors,
            &settings,
            false,
            None,
            None,
            &WireguardKeysDb::Ephemeral(Default::default()),
        )
        .await
        .unwrap();
        assert_eq!(selected.entry_gateway().identity().to_string(), GW_ID_1);
        assert_eq!(selected.exit_gateway().identity().to_string(), GW_ID_2);

        // An unpinned entry still honours the blacklist.
        *settings.entry_point = EntryPoint::Random;
        let result = select_gateways(
            MockGatewayCache::new(gateways),
            &excluded_gateway_selectors,
            &settings,
            false,
            None,
            None,
            &WireguardKeysDb::Ephemeral(Default::default()),
        )
        .await;
        assert!(result.is_err());
    }

    fn make_gw_in(id: &str, country: &str, region: &str) -> Gateway {
        let mut gateway = gateway_id_to_gateway(id);
        gateway.location = Some(Location {
            two_letter_iso_country_code: country.to_string(),
            region: region.to_string(),
            ..Default::default()
        });
        gateway
    }

    /// Every way of excluding the third gateway of [`exclusion_pool`], and only that one.
    fn selectors_excluding_the_third_gateway() -> [GatewaySelector; 3] {
        [
            GatewaySelector::Gateway {
                identity: GW_ID_3.parse().unwrap(),
            },
            GatewaySelector::Country {
                two_letter_iso_country_code: "US".to_string(),
            },
            GatewaySelector::Region {
                region: "California".to_string(),
            },
        ]
    }

    fn exclusion_pool() -> Arc<RwLock<Option<Vec<Gateway>>>> {
        Arc::new(RwLock::new(Some(vec![
            make_gw_in(GW_ID_1, "FR", "Aquitaine"),
            make_gw_in(GW_ID_2, "DE", "Bavaria"),
            make_gw_in(GW_ID_3, "US", "California"),
        ])))
    }

    #[tokio::test]
    async fn excluded_gateway_selectors_are_never_used_as_entry_or_exit() {
        for selector in selectors_excluding_the_third_gateway() {
            let excluded_gateway_selectors =
                excluded_gateway_selectors(BlacklistedGateways::new(), [selector.clone()]).await;

            // Selection is random, so repeat it enough for a leak to show up.
            for _ in 0..64 {
                let selected = select_gateways(
                    MockGatewayCache::new(exclusion_pool()),
                    &excluded_gateway_selectors,
                    &default_tunnel_settings(),
                    false,
                    None,
                    None,
                    &WireguardKeysDb::Ephemeral(Default::default()),
                )
                .await
                .expect("the two other gateways still form a pair");

                for gateway in [selected.entry_gateway(), selected.exit_gateway()] {
                    assert_ne!(
                        gateway.identity().to_string(),
                        GW_ID_3,
                        "{selector:?} is excluded but was selected"
                    );
                }
            }
        }
    }

    #[tokio::test]
    async fn exclusions_that_leave_a_single_gateway_return_an_error() {
        let excluded_gateway_selectors = excluded_gateway_selectors(
            BlacklistedGateways::new(),
            [
                GatewaySelector::Gateway {
                    identity: GW_ID_1.parse().unwrap(),
                },
                GatewaySelector::Country {
                    two_letter_iso_country_code: "US".to_string(),
                },
            ],
        )
        .await;

        let result = select_gateways(
            MockGatewayCache::new(exclusion_pool()),
            &excluded_gateway_selectors,
            &default_tunnel_settings(),
            false,
            None,
            None,
            &WireguardKeysDb::Ephemeral(Default::default()),
        )
        .await;

        assert!(
            matches!(result, Err(GatewayProviderError::ExitGatewayUnavailable(_))),
            "only one gateway is left, so there is no exit; got {result:?}"
        );
    }

    /// Unlike the blacklist, an exclusion is the user's own choice, so it also applies to a
    /// gateway picked by identity.
    #[tokio::test]
    async fn pinned_gateways_cannot_bypass_an_exclusion() {
        let pinned: nym_vpn_lib_types::NodeIdentity = GW_ID_3.parse().unwrap();
        let mut pinned_entry = default_tunnel_settings();
        *pinned_entry.entry_point = EntryPoint::Gateway {
            identity: pinned.clone(),
        };
        let mut pinned_exit = default_tunnel_settings();
        *pinned_exit.exit_point = ExitPoint::Gateway { identity: pinned };

        for selector in selectors_excluding_the_third_gateway() {
            let excluded_gateway_selectors =
                excluded_gateway_selectors(BlacklistedGateways::new(), [selector.clone()]).await;
            let select = async |settings| {
                select_gateways(
                    MockGatewayCache::new(exclusion_pool()),
                    &excluded_gateway_selectors,
                    settings,
                    false,
                    None,
                    None,
                    &WireguardKeysDb::Ephemeral(Default::default()),
                )
                .await
            };

            let entry = select(&pinned_entry).await;
            assert!(
                matches!(
                    entry,
                    Err(GatewayProviderError::EntryGatewayUnavailable(
                        nym_gateway_directory::Error::GatewayFilteredOut { .. }
                    ))
                ),
                "entry pinned to a gateway excluded by {selector:?}; got {entry:?}"
            );

            let exit = select(&pinned_exit).await;
            assert!(
                matches!(
                    exit,
                    Err(GatewayProviderError::ExitGatewayUnavailable(
                        nym_gateway_directory::Error::GatewayFilteredOut { .. }
                    ))
                ),
                "exit pinned to a gateway excluded by {selector:?}; got {exit:?}"
            );
        }
    }
}
