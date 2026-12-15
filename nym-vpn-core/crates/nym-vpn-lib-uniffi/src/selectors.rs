// Copyright 2026 - Nym Technologies SA <contact@nymtech.net>
// SPDX-License-Identifier: GPL-3.0-only

use std::{path::PathBuf, sync::Arc};

use nym_selectors::{RecentsManager, SelectorsError as LibSelectorsError, SelectorsManager};
use nym_vpn_lib_types::{
    ExcludedSelectors, FavoriteSelectors, RecentGateways, Selector, TunnelType,
};
use tokio::sync::RwLock;

use crate::gateway_cache::NymGatewayCache;

#[derive(Debug, thiserror::Error)]
enum SelectorsInnerError {
    #[error("failed to get recent gateways ({0})")]
    Recents(LibSelectorsError),

    #[error("failed to modify favorite selectors ({0})")]
    Favorites(LibSelectorsError),

    #[error("failed to modify excluded selectors ({0})")]
    Excluded(LibSelectorsError),
}

impl SelectorsInnerError {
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
pub struct SelectorsError {
    inner: SelectorsInnerError,
}

impl SelectorsError {
    fn new(inner: SelectorsInnerError) -> Self {
        Self { inner }
    }
}

#[uniffi::export]
impl SelectorsError {
    /// Returns formatted error chain
    pub fn error_chain(&self) -> String {
        self.inner.error_chain()
    }
}

impl std::fmt::Display for SelectorsError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.inner.to_string())
    }
}

impl From<SelectorsInnerError> for SelectorsError {
    fn from(value: SelectorsInnerError) -> Self {
        Self::new(value)
    }
}

type Result<T, E = SelectorsError> = std::result::Result<T, E>;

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
        .map_err(SelectorsInnerError::Recents)?)
}

#[uniffi::export(async_runtime = "tokio")]
pub async fn add_exclusion_no_service(data_dir: PathBuf, selector: Selector) -> Result<()> {
    SelectorsManager::new_excluded(&data_dir)
        .await
        .add_excluded(selector)
        .await
        .map_err(SelectorsInnerError::Excluded)?;
    Ok(())
}

#[uniffi::export(async_runtime = "tokio")]
pub async fn remove_exclusion_no_service(data_dir: PathBuf, selector: Selector) -> Result<()> {
    SelectorsManager::new_excluded(&data_dir)
        .await
        .remove_excluded(selector)
        .await
        .map_err(SelectorsInnerError::Excluded)?;
    Ok(())
}

#[uniffi::export(async_runtime = "tokio")]
pub async fn get_exclusions_no_service(data_dir: PathBuf) -> ExcludedSelectors {
    SelectorsManager::new_excluded(&data_dir)
        .await
        .get_cache()
        .read()
        .await
        .clone()
}

#[derive(uniffi::Object)]
pub struct FavoritesController {
    favorites_manager: Arc<RwLock<SelectorsManager<FavoriteSelectors>>>,
}

#[uniffi::export(async_runtime = "tokio")]
impl FavoritesController {
    #[uniffi::constructor]
    pub async fn open(data_dir: PathBuf) -> Self {
        let favorites_manager = Arc::new(RwLock::new(
            SelectorsManager::new_favorites(&data_dir).await,
        ));
        Self { favorites_manager }
    }

    pub async fn add_favorite_entry(&self, selector: Selector) -> Result<(), SelectorsError> {
        self.favorites_manager
            .write()
            .await
            .add_favorite_entry(selector)
            .await
            .map_err(SelectorsInnerError::Favorites)?;
        Ok(())
    }

    pub async fn add_favorite_exit(&self, selector: Selector) -> Result<(), SelectorsError> {
        self.favorites_manager
            .write()
            .await
            .add_favorite_exit(selector)
            .await
            .map_err(SelectorsInnerError::Favorites)?;
        Ok(())
    }

    pub async fn remove_favorite_entry(&self, selector: Selector) -> Result<(), SelectorsError> {
        self.favorites_manager
            .write()
            .await
            .remove_favorite_entry(selector)
            .await
            .map_err(SelectorsInnerError::Favorites)?;
        Ok(())
    }

    pub async fn remove_favorite_exit(&self, selector: Selector) -> Result<(), SelectorsError> {
        self.favorites_manager
            .write()
            .await
            .remove_favorite_exit(selector)
            .await
            .map_err(SelectorsInnerError::Favorites)?;
        Ok(())
    }

    pub async fn get_favorites(&self) -> FavoriteSelectors {
        self.favorites_manager.read().await.get_cache().clone()
    }
}
