use std::fmt;
use std::str::FromStr;

use nym_vpn_lib_types as lib;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// A gateway, a country or a region, as used by favorites and exclusions.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq, TS)]
#[serde(rename_all = "lowercase")]
#[ts(export, export_to = "tauri.ts")]
pub enum GatewaySelector {
    Country { code: String },
    Gateway { id: String },
    Region(String),
}

impl TryFrom<GatewaySelector> for lib::GatewaySelector {
    type Error = anyhow::Error;

    fn try_from(selector: GatewaySelector) -> Result<Self, Self::Error> {
        Ok(match selector {
            GatewaySelector::Country { code } => lib::GatewaySelector::Country {
                two_letter_iso_country_code: code,
            },
            GatewaySelector::Region(region) => lib::GatewaySelector::Region { region },
            GatewaySelector::Gateway { id } => lib::GatewaySelector::Gateway {
                identity: lib::NodeIdentity::from_str(&id)?,
            },
        })
    }
}

impl From<lib::GatewaySelector> for GatewaySelector {
    fn from(selector: lib::GatewaySelector) -> Self {
        match selector {
            lib::GatewaySelector::Country {
                two_letter_iso_country_code: code,
            } => GatewaySelector::Country { code },
            lib::GatewaySelector::Region { region } => GatewaySelector::Region(region),
            lib::GatewaySelector::Gateway { identity } => GatewaySelector::Gateway {
                id: identity.to_base58_string(),
            },
        }
    }
}

impl fmt::Display for GatewaySelector {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            GatewaySelector::Country { code } => write!(f, "country [{}]", code.to_uppercase()),
            GatewaySelector::Region(region) => write!(f, "region {region}"),
            GatewaySelector::Gateway { id } => write!(f, "gateway [{id}]"),
        }
    }
}
