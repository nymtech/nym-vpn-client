use std::fmt;
use std::str::FromStr;

use nym_vpn_lib_types as lib;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// A gateway, a country or a region, as used by favorites and exclusions.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq, TS)]
#[serde(rename_all = "lowercase")]
#[ts(export, export_to = "tauri.ts")]
pub enum Selector {
    Country { code: String },
    Gateway { id: String },
    Region(String),
}

impl TryFrom<Selector> for lib::Selector {
    type Error = anyhow::Error;

    fn try_from(selector: Selector) -> Result<Self, Self::Error> {
        Ok(match selector {
            Selector::Country { code } => lib::Selector::Country {
                two_letter_iso_country_code: code,
            },
            Selector::Region(region) => lib::Selector::Region { region },
            Selector::Gateway { id } => lib::Selector::Gateway {
                identity: lib::NodeIdentity::from_str(&id)?,
            },
        })
    }
}

impl From<lib::Selector> for Selector {
    fn from(selector: lib::Selector) -> Self {
        match selector {
            lib::Selector::Country {
                two_letter_iso_country_code: code,
            } => Selector::Country { code },
            lib::Selector::Region { region } => Selector::Region(region),
            lib::Selector::Gateway { identity } => Selector::Gateway {
                id: identity.to_base58_string(),
            },
        }
    }
}

impl fmt::Display for Selector {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Selector::Country { code } => write!(f, "country [{}]", code.to_uppercase()),
            Selector::Region(region) => write!(f, "region {region}"),
            Selector::Gateway { id } => write!(f, "gateway [{id}]"),
        }
    }
}
