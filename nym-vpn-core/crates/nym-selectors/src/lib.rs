// Copyright 2026 Nym Technologies SA <contact@nymtech.net>
// SPDX-License-Identifier: GPL-3.0-only

use std::path::PathBuf;

use nym_vpn_lib_types::Selector;

pub use error::SelectorsError;
pub use gateway_cache::RecentGatewayCache;
pub use recents::RecentsManager;

mod error;
pub mod exclusion;
pub mod favorites;
mod gateway_cache;
pub(crate) mod io;
pub mod recents;

#[derive(Clone)]
pub struct SelectorsManager<C> {
    file_path: PathBuf,
    cache: C,
}

pub(crate) fn add(list: &mut Vec<Selector>, selector: Selector) {
    if !list.contains(&selector) {
        list.push(selector);
    }
}

pub(crate) fn remove(list: &mut Vec<Selector>, selector: Selector) {
    if let Some(idx) = list.iter_mut().position(|s| *s == selector) {
        list.swap_remove(idx);
    }
}

impl<C> SelectorsManager<C> {
    pub fn get_cache(&self) -> &C {
        &self.cache
    }
}
