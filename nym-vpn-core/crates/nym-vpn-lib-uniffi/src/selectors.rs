// Copyright 2026 - Nym Technologies SA <contact@nymtech.net>
// SPDX-License-Identifier: GPL-3.0-only

use std::{path::PathBuf, sync::Arc};

use nym_gateway_selectors::{
    GatewaySelectorsError as LibGatewaySelectorsError, GatewaySelectorsManager, RecentsManager,
    exclusion::SharedExcludedGatewaySelectors,
};
use nym_vpn_lib_types::{
    ExcludedGatewaySelectors, FavoriteGatewaySelectors, GatewaySelector, RecentGateways, TunnelType,
};
use tokio::sync::RwLock;

use crate::gateway_cache::NymGatewayCache;

#[derive(Debug, thiserror::Error)]
enum GatewaySelectorsInnerError {
    #[error("failed to get recent gateways ({0})")]
    Recents(LibGatewaySelectorsError),

    #[error("failed to modify favorite selectors ({0})")]
    Favorites(LibGatewaySelectorsError),

    #[error("failed to modify excluded selectors ({0})")]
    Excluded(LibGatewaySelectorsError),
}

impl GatewaySelectorsInnerError {
    pub fn error_chain(&self) -> String {
        match self {
            Self::Recents(err) => err.to_string(),
            Self::Favorites(err) => err.to_string(),
            Self::Excluded(err) => err.to_string(),
        }
    }
}

#[derive(Debug, uniffi::Object)]
#[uniffi::export(Display)]
pub struct GatewaySelectorsError {
    inner: GatewaySelectorsInnerError,
}

impl GatewaySelectorsError {
    fn new(inner: GatewaySelectorsInnerError) -> Self {
        Self { inner }
    }
}

#[uniffi::export]
impl GatewaySelectorsError {
    /// Returns formatted error chain
    pub fn error_chain(&self) -> String {
        self.inner.error_chain()
    }
}

impl std::fmt::Display for GatewaySelectorsError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.inner.to_string())
    }
}

impl From<GatewaySelectorsInnerError> for GatewaySelectorsError {
    fn from(value: GatewaySelectorsInnerError) -> Self {
        Self::new(value)
    }
}

type Result<T, E = GatewaySelectorsError> = std::result::Result<T, E>;

#[uniffi::export(async_runtime = "tokio")]
pub async fn get_recent_gateways_no_service(
    data_dir: PathBuf,
    gateway_cache: &NymGatewayCache,
    tunnel_type: TunnelType,
) -> Result<RecentGateways> {
    let recent_gateway_cache = RecentsManager::new(&data_dir, gateway_cache).await;
    Ok(recent_gateway_cache
        .get_recent(tunnel_type)
        .await
        .map_err(GatewaySelectorsInnerError::Recents)?)
}

/// Edits `favorites.json`, a client-side file the vpn service never reads.
#[derive(uniffi::Object)]
pub struct FavoritesController {
    favorites_manager: Arc<RwLock<GatewaySelectorsManager<FavoriteGatewaySelectors>>>,
}

#[uniffi::export(async_runtime = "tokio")]
impl FavoritesController {
    #[uniffi::constructor]
    pub async fn open(data_dir: PathBuf) -> Self {
        let favorites_manager = Arc::new(RwLock::new(
            GatewaySelectorsManager::new_favorites(&data_dir).await,
        ));
        Self { favorites_manager }
    }

    pub async fn add_favorite_entry(
        &self,
        selector: GatewaySelector,
    ) -> Result<(), GatewaySelectorsError> {
        self.favorites_manager
            .write()
            .await
            .add_favorite_entry(selector)
            .await
            .map_err(GatewaySelectorsInnerError::Favorites)?;
        Ok(())
    }

    pub async fn add_favorite_exit(
        &self,
        selector: GatewaySelector,
    ) -> Result<(), GatewaySelectorsError> {
        self.favorites_manager
            .write()
            .await
            .add_favorite_exit(selector)
            .await
            .map_err(GatewaySelectorsInnerError::Favorites)?;
        Ok(())
    }

    pub async fn remove_favorite_entry(
        &self,
        selector: GatewaySelector,
    ) -> Result<(), GatewaySelectorsError> {
        self.favorites_manager
            .write()
            .await
            .remove_favorite_entry(selector)
            .await
            .map_err(GatewaySelectorsInnerError::Favorites)?;
        Ok(())
    }

    pub async fn remove_favorite_exit(
        &self,
        selector: GatewaySelector,
    ) -> Result<(), GatewaySelectorsError> {
        self.favorites_manager
            .write()
            .await
            .remove_favorite_exit(selector)
            .await
            .map_err(GatewaySelectorsInnerError::Favorites)?;
        Ok(())
    }

    pub async fn get_favorites(&self) -> FavoriteGatewaySelectors {
        self.favorites_manager.read().await.get_cache().clone()
    }
}

/// Edits `excluded.json`, which the vpn service reads when it selects gateways.
///
/// Kept apart from [`FavoritesController`] because the two files live in different folders:
/// the service loads exclusions from its per-network folder, while favorites are not
/// network-scoped. A service that is already running keeps its own copy of the list, so an
/// edit made here applies from the next time the service loads the file.
#[derive(uniffi::Object)]
pub struct ExclusionsController {
    exclusions_manager: GatewaySelectorsManager<SharedExcludedGatewaySelectors>,
}

#[uniffi::export(async_runtime = "tokio")]
impl ExclusionsController {
    /// `network_data_dir` must be the folder the vpn service uses for the current network,
    /// i.e. `data_dir.join(network_name)`.
    #[uniffi::constructor]
    pub async fn open(network_data_dir: PathBuf) -> Self {
        let exclusions_manager = GatewaySelectorsManager::new_excluded(&network_data_dir).await;
        Self { exclusions_manager }
    }

    pub async fn add_exclusion(&self, selector: GatewaySelector) -> Result<()> {
        self.exclusions_manager
            .add_excluded(selector)
            .await
            .map_err(GatewaySelectorsInnerError::Excluded)?;
        Ok(())
    }

    pub async fn remove_exclusion(&self, selector: GatewaySelector) -> Result<()> {
        self.exclusions_manager
            .remove_excluded(selector)
            .await
            .map_err(GatewaySelectorsInnerError::Excluded)?;
        Ok(())
    }

    pub async fn get_exclusions(&self) -> ExcludedGatewaySelectors {
        self.exclusions_manager.get_cache().read().await.clone()
    }
}
