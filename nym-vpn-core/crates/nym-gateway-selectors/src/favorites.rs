// Copyright 2026 Nym Technologies SA <contact@nymtech.net>
// SPDX-License-Identifier: GPL-3.0-only

use std::path::Path;

use nym_vpn_lib_types::{FavoriteGatewaySelectors, GatewaySelector};

use crate::{
    GatewaySelectorsError, GatewaySelectorsManager,
    io::{parse_from_file, save_to_file},
};

const FAVORITES_FILE_NAME: &str = "favorites.json";

enum FavoriteOpts {
    Entry,
    Exit,
}

impl GatewaySelectorsManager<FavoriteGatewaySelectors> {
    pub async fn new_favorites(dir_path: &Path) -> Self {
        let file_path = dir_path.join(FAVORITES_FILE_NAME);

        let cache = match parse_from_file(&file_path).await {
            Some(cache) => cache,
            None => {
                let cache = FavoriteGatewaySelectors {
                    entry: Vec::new(),
                    exit: Vec::new(),
                };
                // flushing errors are logged, but they are not fatal on creating the manager
                let _ = save_to_file(&cache, &file_path).await;
                cache
            }
        };

        Self { file_path, cache }
    }

    fn get_mut_list(
        selectors: &mut FavoriteGatewaySelectors,
        opts: FavoriteOpts,
    ) -> &mut Vec<GatewaySelector> {
        match opts {
            FavoriteOpts::Entry => &mut selectors.entry,
            FavoriteOpts::Exit => &mut selectors.exit,
        }
    }

    async fn add_and_flush(
        &mut self,
        selector: GatewaySelector,
        opts: FavoriteOpts,
    ) -> Result<(), GatewaySelectorsError> {
        let mut cache = self.cache.clone();
        crate::add(Self::get_mut_list(&mut cache, opts), selector);
        save_to_file(&cache, &self.file_path).await?;
        self.cache = cache;

        Ok(())
    }

    async fn remove_and_flush(
        &mut self,
        selector: GatewaySelector,
        opts: FavoriteOpts,
    ) -> Result<(), GatewaySelectorsError> {
        let mut cache = self.cache.clone();
        crate::remove(Self::get_mut_list(&mut cache, opts), selector);
        save_to_file(&cache, &self.file_path).await?;
        self.cache = cache;

        Ok(())
    }

    pub async fn add_favorite_entry(
        &mut self,
        selector: GatewaySelector,
    ) -> Result<(), GatewaySelectorsError> {
        self.add_and_flush(selector, FavoriteOpts::Entry).await
    }

    pub async fn remove_favorite_entry(
        &mut self,
        selector: GatewaySelector,
    ) -> Result<(), GatewaySelectorsError> {
        self.remove_and_flush(selector, FavoriteOpts::Entry).await
    }

    pub async fn add_favorite_exit(
        &mut self,
        selector: GatewaySelector,
    ) -> Result<(), GatewaySelectorsError> {
        self.add_and_flush(selector, FavoriteOpts::Exit).await
    }

    pub async fn remove_favorite_exit(
        &mut self,
        selector: GatewaySelector,
    ) -> Result<(), GatewaySelectorsError> {
        self.remove_and_flush(selector, FavoriteOpts::Exit).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn country(code: &str) -> GatewaySelector {
        GatewaySelector::Country {
            two_letter_iso_country_code: code.to_string(),
        }
    }

    #[tokio::test]
    async fn entry_and_exit_lists_are_independent() {
        let dir = tempfile::tempdir().unwrap();
        let mut manager = GatewaySelectorsManager::new_favorites(dir.path()).await;
        assert!(manager.get_cache().entry.is_empty());
        assert!(manager.get_cache().exit.is_empty());

        manager.add_favorite_entry(country("FR")).await.unwrap();
        manager.add_favorite_exit(country("DE")).await.unwrap();
        assert_eq!(manager.get_cache().entry, [country("FR")]);
        assert_eq!(manager.get_cache().exit, [country("DE")]);

        // Each removal only looks at its own list.
        manager.remove_favorite_entry(country("DE")).await.unwrap();
        manager.remove_favorite_exit(country("FR")).await.unwrap();
        assert_eq!(manager.get_cache().entry, [country("FR")]);
        assert_eq!(manager.get_cache().exit, [country("DE")]);

        manager.remove_favorite_entry(country("FR")).await.unwrap();
        manager.remove_favorite_exit(country("DE")).await.unwrap();
        assert!(manager.get_cache().entry.is_empty());
        assert!(manager.get_cache().exit.is_empty());
    }

    #[tokio::test]
    async fn adding_twice_keeps_a_single_entry() {
        let dir = tempfile::tempdir().unwrap();
        let mut manager = GatewaySelectorsManager::new_favorites(dir.path()).await;

        manager.add_favorite_entry(country("FR")).await.unwrap();
        manager.add_favorite_entry(country("FR")).await.unwrap();

        assert_eq!(manager.get_cache().entry, [country("FR")]);
    }

    #[tokio::test]
    async fn favorites_survive_a_restart() {
        let dir = tempfile::tempdir().unwrap();
        let mut manager = GatewaySelectorsManager::new_favorites(dir.path()).await;
        manager.add_favorite_entry(country("FR")).await.unwrap();
        manager.add_favorite_entry(country("CH")).await.unwrap();
        manager.add_favorite_exit(country("DE")).await.unwrap();
        manager.remove_favorite_entry(country("FR")).await.unwrap();
        drop(manager);

        let reopened = GatewaySelectorsManager::new_favorites(dir.path()).await;

        assert_eq!(reopened.get_cache().entry, [country("CH")]);
        assert_eq!(reopened.get_cache().exit, [country("DE")]);
    }
}
