//! Gateways, countries and regions the user excluded from gateway selection.
//!
//! The list lives in the daemon, which applies it when selecting gateways, so
//! every call goes through it.

use nym_vpn_lib_types as lib;
use tauri::State;
use tracing::{debug, info, instrument};

use crate::error::BackendError;
use crate::selector::Selector;
use crate::vpnd::client::VpndClient;

fn to_selector(selector: Selector) -> Result<lib::Selector, BackendError> {
    lib::Selector::try_from(selector)
        .map_err(|e| BackendError::internal_with_detail("invalid excluded selector", e.to_string()))
}

#[instrument(skip(vpnd))]
#[tauri::command]
pub async fn get_excluded(vpnd: State<'_, VpndClient>) -> Result<Vec<Selector>, BackendError> {
    let excluded = vpnd
        .excluded_selectors()
        .await
        .map_err(|e| {
            BackendError::internal_with_detail("failed to get excluded selectors", e.to_string())
        })?
        .into_iter()
        .map(Selector::from)
        .collect::<Vec<_>>();
    debug!("excluded: #{}", excluded.len());
    Ok(excluded)
}

#[instrument(skip(vpnd))]
#[tauri::command]
pub async fn add_excluded(
    selector: Selector,
    vpnd: State<'_, VpndClient>,
) -> Result<(), BackendError> {
    info!("excluding {selector}");
    vpnd.add_excluded_selector(to_selector(selector)?)
        .await
        .map_err(|e| BackendError::internal_with_detail("failed to add exclusion", e.to_string()))
}

#[instrument(skip(vpnd))]
#[tauri::command]
pub async fn remove_excluded(
    selector: Selector,
    vpnd: State<'_, VpndClient>,
) -> Result<(), BackendError> {
    info!("removing exclusion of {selector}");
    vpnd.remove_excluded_selector(to_selector(selector)?)
        .await
        .map_err(|e| {
            BackendError::internal_with_detail("failed to remove exclusion", e.to_string())
        })
}
