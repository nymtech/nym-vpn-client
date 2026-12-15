use nym_selectors::SelectorsManager;
use nym_vpn_lib_types as lib;
use serde::{Deserialize, Serialize};
use tokio::sync::Mutex;
use ts_rs::TS;

use crate::selector::Selector;

pub type FavoritesManager = SelectorsManager<lib::FavoriteSelectors>;

#[derive(Serialize, Deserialize, Debug, Clone, Default, TS)]
#[ts(export, export_to = "tauri.ts")]
pub struct Favorites {
    pub entry: Vec<Selector>,
    pub exit: Vec<Selector>,
}

impl From<lib::FavoriteSelectors> for Favorites {
    fn from(selectors: lib::FavoriteSelectors) -> Self {
        Favorites {
            entry: selectors.entry.into_iter().map(Selector::from).collect(),
            exit: selectors.exit.into_iter().map(Selector::from).collect(),
        }
    }
}

pub struct FavoritesState(pub Mutex<Option<FavoritesManager>>);

impl FavoritesState {
    pub fn new(manager: Option<FavoritesManager>) -> Self {
        Self(Mutex::new(manager))
    }
}
