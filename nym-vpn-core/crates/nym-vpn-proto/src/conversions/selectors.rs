// Copyright 2026 - Nym Technologies SA <contact@nymtech.net>
// SPDX-License-Identifier: GPL-3.0-only

use crate::{conversions::ConversionError, proto};

impl From<nym_vpn_lib_types::Selector> for proto::SelectorArgs {
    fn from(value: nym_vpn_lib_types::Selector) -> Self {
        let selector = Some(match value {
            nym_vpn_lib_types::Selector::Gateway { identity } => {
                proto::selector_args::Selector::Gateway(proto::GatewayId {
                    id: identity.to_base58_string(),
                })
            }
            nym_vpn_lib_types::Selector::Country {
                two_letter_iso_country_code,
            } => proto::selector_args::Selector::Country(proto::Country {
                two_letter_iso_country_code,
            }),
            nym_vpn_lib_types::Selector::Region { region } => {
                proto::selector_args::Selector::Region(proto::Region { region })
            }
        });

        proto::SelectorArgs { selector }
    }
}

impl TryFrom<proto::SelectorArgs> for nym_vpn_lib_types::Selector {
    type Error = ConversionError;

    fn try_from(value: proto::SelectorArgs) -> Result<Self, Self::Error> {
        let selector = value
            .selector
            .ok_or(ConversionError::NoValueSet("SelectorArgs.selector"))?;
        let selector = match selector {
            proto::selector_args::Selector::Gateway(gateway_id) => {
                nym_vpn_lib_types::Selector::Gateway {
                    identity: nym_vpn_lib_types::NodeIdentity::from_base58_string(&gateway_id.id)
                        .map_err(|err| {
                        ConversionError::Generic(format!("failed to parse gateway id: {err}"))
                    })?,
                }
            }
            proto::selector_args::Selector::Country(country) => {
                nym_vpn_lib_types::Selector::Country {
                    two_letter_iso_country_code: country.two_letter_iso_country_code,
                }
            }
            proto::selector_args::Selector::Region(region) => nym_vpn_lib_types::Selector::Region {
                region: region.region,
            },
        };

        Ok(selector)
    }
}

impl From<nym_vpn_lib_types::ExcludedSelectors> for proto::ExcludedSelectors {
    fn from(value: nym_vpn_lib_types::ExcludedSelectors) -> Self {
        let excluded = value.excluded.into_iter().map(From::from).collect();

        proto::ExcludedSelectors { excluded }
    }
}

impl TryFrom<proto::ExcludedSelectors> for nym_vpn_lib_types::ExcludedSelectors {
    type Error = ConversionError;

    fn try_from(value: proto::ExcludedSelectors) -> Result<Self, Self::Error> {
        let excluded = value
            .excluded
            .into_iter()
            .map(nym_vpn_lib_types::Selector::try_from)
            .collect::<Result<_, _>>()?;

        Ok(nym_vpn_lib_types::ExcludedSelectors { excluded })
    }
}

#[cfg(test)]
mod tests {
    use nym_vpn_lib_types::{ExcludedSelectors, Selector};

    use super::*;

    fn all_selectors() -> Vec<Selector> {
        vec![
            Selector::Gateway {
                identity: "2zHiExNRKiCXVKS35SNKtK4apGfZELMpA1jJ2gVevJoz"
                    .parse()
                    .unwrap(),
            },
            Selector::Country {
                two_letter_iso_country_code: "FR".to_string(),
            },
            Selector::Region {
                region: "California".to_string(),
            },
        ]
    }

    #[test]
    fn excluded_selectors_round_trip() {
        let encoded = proto::ExcludedSelectors::from(ExcludedSelectors {
            excluded: all_selectors(),
        });
        let decoded = ExcludedSelectors::try_from(encoded).unwrap();

        assert_eq!(decoded.excluded, all_selectors());
    }

    #[test]
    fn selector_without_a_value_is_rejected() {
        let err = Selector::try_from(proto::SelectorArgs { selector: None }).unwrap_err();

        assert!(
            matches!(err, ConversionError::NoValueSet(_)),
            "expected NoValueSet, got {err:?}"
        );
    }

    #[test]
    fn one_invalid_gateway_id_rejects_the_whole_list() {
        let mut encoded = proto::ExcludedSelectors::from(ExcludedSelectors {
            excluded: all_selectors(),
        });
        encoded.excluded.push(proto::SelectorArgs {
            selector: Some(proto::selector_args::Selector::Gateway(proto::GatewayId {
                id: "not a gateway id".to_string(),
            })),
        });

        let err = ExcludedSelectors::try_from(encoded).unwrap_err();

        assert!(
            matches!(err, ConversionError::Generic(_)),
            "expected Generic, got {err:?}"
        );
    }
}
