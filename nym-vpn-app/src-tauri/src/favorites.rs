use nym_gateway_selectors::GatewaySelectorsManager;
use nym_vpn_lib_types as lib;
use serde::{Deserialize, Serialize};
use tokio::sync::Mutex;
use ts_rs::TS;

use crate::selector::GatewaySelector;

pub type FavoritesManager = GatewaySelectorsManager<lib::FavoriteGatewaySelectors>;

#[derive(Serialize, Deserialize, Debug, Clone, Default, TS)]
#[ts(export, export_to = "tauri.ts")]
pub struct Favorites {
    pub entry: Vec<GatewaySelector>,
    pub exit: Vec<GatewaySelector>,
}

impl From<lib::FavoriteGatewaySelectors> for Favorites {
    fn from(selectors: lib::FavoriteGatewaySelectors) -> Self {
        Favorites {
            entry: selectors
                .entry
                .into_iter()
                .map(GatewaySelector::from)
                .collect(),
            exit: selectors
                .exit
                .into_iter()
                .map(GatewaySelector::from)
                .collect(),
        }
    }
}

pub struct FavoritesState(pub Mutex<Option<FavoritesManager>>);

impl FavoritesState {
    pub fn new(manager: Option<FavoritesManager>) -> Self {
        Self(Mutex::new(manager))
    }
}
