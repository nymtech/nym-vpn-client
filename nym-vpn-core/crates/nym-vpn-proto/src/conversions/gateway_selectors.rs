// Copyright 2026 - Nym Technologies SA <contact@nymtech.net>
// SPDX-License-Identifier: GPL-3.0-only

use crate::{conversions::ConversionError, proto};

impl From<nym_vpn_lib_types::GatewaySelector> for proto::GatewaySelectorArgs {
    fn from(value: nym_vpn_lib_types::GatewaySelector) -> Self {
        let selector = Some(match value {
            nym_vpn_lib_types::GatewaySelector::Gateway { identity } => {
                proto::gateway_selector_args::GatewaySelector::Gateway(proto::GatewayId {
                    id: identity.to_base58_string(),
                })
            }
            nym_vpn_lib_types::GatewaySelector::Country {
                two_letter_iso_country_code,
            } => proto::gateway_selector_args::GatewaySelector::Country(proto::Country {
                two_letter_iso_country_code,
            }),
            nym_vpn_lib_types::GatewaySelector::Region { region } => {
                proto::gateway_selector_args::GatewaySelector::Region(proto::Region { region })
            }
        });

        proto::GatewaySelectorArgs {
            gateway_selector: selector,
        }
    }
}

impl TryFrom<proto::GatewaySelectorArgs> for nym_vpn_lib_types::GatewaySelector {
    type Error = ConversionError;

    fn try_from(value: proto::GatewaySelectorArgs) -> Result<Self, Self::Error> {
        let selector = value.gateway_selector.ok_or(ConversionError::NoValueSet(
            "GatewaySelectorArgs.gateway_selector",
        ))?;
        let selector = match selector {
            proto::gateway_selector_args::GatewaySelector::Gateway(gateway_id) => {
                nym_vpn_lib_types::GatewaySelector::Gateway {
                    identity: nym_vpn_lib_types::NodeIdentity::from_base58_string(&gateway_id.id)
                        .map_err(|err| {
                        ConversionError::Generic(format!("failed to parse gateway id: {err}"))
                    })?,
                }
            }
            proto::gateway_selector_args::GatewaySelector::Country(country) => {
                nym_vpn_lib_types::GatewaySelector::Country {
                    two_letter_iso_country_code: country.two_letter_iso_country_code,
                }
            }
            proto::gateway_selector_args::GatewaySelector::Region(region) => {
                nym_vpn_lib_types::GatewaySelector::Region {
                    region: region.region,
                }
            }
        };

        Ok(selector)
    }
}

impl From<nym_vpn_lib_types::ExcludedGatewaySelectors> for proto::ExcludedGatewaySelectors {
    fn from(value: nym_vpn_lib_types::ExcludedGatewaySelectors) -> Self {
        let excluded = value.excluded.into_iter().map(From::from).collect();

        proto::ExcludedGatewaySelectors { excluded }
    }
}

impl TryFrom<proto::ExcludedGatewaySelectors> for nym_vpn_lib_types::ExcludedGatewaySelectors {
    type Error = ConversionError;

    fn try_from(value: proto::ExcludedGatewaySelectors) -> Result<Self, Self::Error> {
        let excluded = value
            .excluded
            .into_iter()
            .map(nym_vpn_lib_types::GatewaySelector::try_from)
            .collect::<Result<_, _>>()?;

        Ok(nym_vpn_lib_types::ExcludedGatewaySelectors { excluded })
    }
}

#[cfg(test)]
mod tests {
    use nym_vpn_lib_types::{ExcludedGatewaySelectors, GatewaySelector};

    use super::*;

    fn all_selectors() -> Vec<GatewaySelector> {
        vec![
            GatewaySelector::Gateway {
                identity: "2zHiExNRKiCXVKS35SNKtK4apGfZELMpA1jJ2gVevJoz"
                    .parse()
                    .unwrap(),
            },
            GatewaySelector::Country {
                two_letter_iso_country_code: "FR".to_string(),
            },
            GatewaySelector::Region {
                region: "California".to_string(),
            },
        ]
    }

    #[test]
    fn excluded_gateway_selectors_round_trip() {
        let encoded = proto::ExcludedGatewaySelectors::from(ExcludedGatewaySelectors {
            excluded: all_selectors(),
        });
        let decoded = ExcludedGatewaySelectors::try_from(encoded).unwrap();

        assert_eq!(decoded.excluded, all_selectors());
    }

    #[test]
    fn selector_without_a_value_is_rejected() {
        let err = GatewaySelector::try_from(proto::GatewaySelectorArgs {
            gateway_selector: None,
        })
        .unwrap_err();

        assert!(
            matches!(err, ConversionError::NoValueSet(_)),
            "expected NoValueSet, got {err:?}"
        );
    }

    #[test]
    fn one_invalid_gateway_id_rejects_the_whole_list() {
        let mut encoded = proto::ExcludedGatewaySelectors::from(ExcludedGatewaySelectors {
            excluded: all_selectors(),
        });
        encoded.excluded.push(proto::GatewaySelectorArgs {
            gateway_selector: Some(proto::gateway_selector_args::GatewaySelector::Gateway(
                proto::GatewayId {
                    id: "not a gateway id".to_string(),
                },
            )),
        });

        let err = ExcludedGatewaySelectors::try_from(encoded).unwrap_err();

        assert!(
            matches!(err, ConversionError::Generic(_)),
            "expected Generic, got {err:?}"
        );
    }
}
