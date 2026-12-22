// Copyright 2026 Nym Technologies SA <contact@nymtech.net>
// SPDX-License-Identifier: GPL-3.0-only

use std::{path::Path, sync::Arc};

use nym_gateway_directory::GatewayFilter;
use nym_vpn_lib_types::{ExcludedGatewaySelectors, GatewaySelector};
use tokio::sync::RwLock;

use crate::{
    GatewaySelectorsError, GatewaySelectorsManager,
    io::{parse_from_file, save_to_file},
};

const EXCLUSION_FILE_NAME: &str = "excluded.json";
pub type SharedExcludedGatewaySelectors = Arc<RwLock<ExcludedGatewaySelectors>>;

impl GatewaySelectorsManager<SharedExcludedGatewaySelectors> {
    pub async fn new_excluded(dir_path: &Path) -> Self {
        let file_path = dir_path.join(EXCLUSION_FILE_NAME);

        let inner_cache = match parse_from_file(&file_path).await {
            Some(cache) => cache,
            None => {
                let cache = ExcludedGatewaySelectors {
                    excluded: Vec::new(),
                };
                // flushing errors are logged, but they are not fatal on creating the manager
                let _ = save_to_file(&cache, &file_path).await;
                cache
            }
        };
        let cache = Arc::new(RwLock::new(inner_cache));

        Self { file_path, cache }
    }

    pub async fn add_excluded(
        &mut self,
        selector: GatewaySelector,
    ) -> Result<(), GatewaySelectorsError> {
        let mut lock = self.cache.write().await;
        let mut cache = lock.clone();
        crate::add(&mut cache.excluded, selector);
        save_to_file(&cache, &self.file_path).await?;
        *lock = cache;

        Ok(())
    }

    pub async fn remove_excluded(
        &mut self,
        selector: GatewaySelector,
    ) -> Result<(), GatewaySelectorsError> {
        let mut lock = self.cache.write().await;
        let mut cache = lock.clone();
        crate::remove(&mut cache.excluded, selector);
        save_to_file(&cache, &self.file_path).await?;
        *lock = cache;

        Ok(())
    }

    pub async fn get_filters(&self) -> Vec<GatewayFilter> {
        self.get_cache()
            .read()
            .await
            .excluded
            .clone()
            .into_iter()
            .map(|s| match s {
                GatewaySelector::Gateway { identity } => {
                    GatewayFilter::NotGateway(*identity.inner())
                }
                GatewaySelector::Country {
                    two_letter_iso_country_code,
                } => GatewayFilter::NotCountry(two_letter_iso_country_code),
                GatewaySelector::Region { region } => GatewayFilter::NotRegion(region),
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const GW_ID: &str = "2zHiExNRKiCXVKS35SNKtK4apGfZELMpA1jJ2gVevJoz";

    fn gateway() -> GatewaySelector {
        GatewaySelector::Gateway {
            identity: GW_ID.parse().unwrap(),
        }
    }

    fn country(code: &str) -> GatewaySelector {
        GatewaySelector::Country {
            two_letter_iso_country_code: code.to_string(),
        }
    }

    fn region(region: &str) -> GatewaySelector {
        GatewaySelector::Region {
            region: region.to_string(),
        }
    }

    async fn excluded(
        manager: &GatewaySelectorsManager<SharedExcludedGatewaySelectors>,
    ) -> Vec<GatewaySelector> {
        manager.get_cache().read().await.excluded.clone()
    }

    #[tokio::test]
    async fn starts_empty_without_a_file() {
        let dir = tempfile::tempdir().unwrap();
        let manager = GatewaySelectorsManager::new_excluded(dir.path()).await;

        assert!(excluded(&manager).await.is_empty());
        assert!(manager.get_filters().await.is_empty());
    }

    #[tokio::test]
    async fn undecodable_file_is_reset_to_an_empty_list() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join(EXCLUSION_FILE_NAME), b"not json").unwrap();

        let manager = GatewaySelectorsManager::new_excluded(dir.path()).await;

        assert!(excluded(&manager).await.is_empty());
    }

    #[tokio::test]
    async fn adding_twice_keeps_a_single_entry() {
        let dir = tempfile::tempdir().unwrap();
        let mut manager = GatewaySelectorsManager::new_excluded(dir.path()).await;

        manager.add_excluded(country("FR")).await.unwrap();
        manager.add_excluded(country("FR")).await.unwrap();

        assert_eq!(excluded(&manager).await, [country("FR")]);
    }

    #[tokio::test]
    async fn remove_only_drops_the_matching_selector() {
        let dir = tempfile::tempdir().unwrap();
        let mut manager = GatewaySelectorsManager::new_excluded(dir.path()).await;
        manager.add_excluded(gateway()).await.unwrap();
        manager.add_excluded(country("FR")).await.unwrap();

        // Not in the list: a no-op rather than an error.
        manager.remove_excluded(country("DE")).await.unwrap();
        assert_eq!(excluded(&manager).await, [gateway(), country("FR")]);

        manager.remove_excluded(gateway()).await.unwrap();
        assert_eq!(excluded(&manager).await, [country("FR")]);
    }

    /// The service edits one clone while the gateway provider reads filters from another.
    #[tokio::test]
    async fn clones_share_the_exclusion_list() {
        let dir = tempfile::tempdir().unwrap();
        let mut service_side = GatewaySelectorsManager::new_excluded(dir.path()).await;
        let provider_side = service_side.clone();

        service_side.add_excluded(country("FR")).await.unwrap();

        assert_eq!(
            provider_side.get_filters().await,
            [GatewayFilter::NotCountry("FR".to_string())]
        );
    }

    #[tokio::test]
    async fn every_selector_maps_to_its_negative_filter() {
        let dir = tempfile::tempdir().unwrap();
        let mut manager = GatewaySelectorsManager::new_excluded(dir.path()).await;
        for selector in [gateway(), country("FR"), region("California")] {
            manager.add_excluded(selector).await.unwrap();
        }

        assert_eq!(
            manager.get_filters().await,
            [
                GatewayFilter::NotGateway(GW_ID.parse().unwrap()),
                GatewayFilter::NotCountry("FR".to_string()),
                GatewayFilter::NotRegion("California".to_string()),
            ]
        );
    }

    #[tokio::test]
    async fn added_exclusions_survive_a_restart() {
        let dir = tempfile::tempdir().unwrap();
        let mut manager = GatewaySelectorsManager::new_excluded(dir.path()).await;
        manager.add_excluded(gateway()).await.unwrap();
        manager.add_excluded(country("FR")).await.unwrap();
        drop(manager);

        let reopened = GatewaySelectorsManager::new_excluded(dir.path()).await;

        assert_eq!(excluded(&reopened).await, [gateway(), country("FR")]);
    }

    #[tokio::test]
    async fn remaining_exclusions_survive_a_restart_after_a_removal() {
        let dir = tempfile::tempdir().unwrap();
        let mut manager = GatewaySelectorsManager::new_excluded(dir.path()).await;
        manager.add_excluded(gateway()).await.unwrap();
        manager.add_excluded(country("FR")).await.unwrap();
        manager.remove_excluded(gateway()).await.unwrap();
        drop(manager);

        let reopened = GatewaySelectorsManager::new_excluded(dir.path()).await;

        assert_eq!(excluded(&reopened).await, [country("FR")]);
    }
}
