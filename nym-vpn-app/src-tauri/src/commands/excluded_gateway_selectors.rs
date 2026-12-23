//! Gateways, countries and regions the user excluded from gateway selection.
//!
//! The list lives in the daemon, which applies it when selecting gateways, so
//! every call goes through it.

use nym_vpn_lib_types as lib;
use tauri::State;
use tracing::{debug, info, instrument};

use crate::error::BackendError;
use crate::selector::GatewaySelector;
use crate::vpnd::client::VpndClient;

fn to_selector(selector: GatewaySelector) -> Result<lib::GatewaySelector, BackendError> {
    lib::GatewaySelector::try_from(selector)
        .map_err(|e| BackendError::internal_with_detail("invalid excluded selector", e.to_string()))
}

#[instrument(skip(vpnd))]
#[tauri::command]
pub async fn get_excluded_gateway_selectors(
    vpnd: State<'_, VpndClient>,
) -> Result<Vec<GatewaySelector>, BackendError> {
    let excluded = vpnd
        .excluded_gateway_selectors()
        .await
        .map_err(|e| {
            BackendError::internal_with_detail("failed to get excluded selectors", e.to_string())
        })?
        .into_iter()
        .map(GatewaySelector::from)
        .collect::<Vec<_>>();
    debug!("excluded: #{}", excluded.len());
    Ok(excluded)
}

#[instrument(skip(vpnd))]
#[tauri::command]
pub async fn add_excluded_gateway_selector(
    selector: GatewaySelector,
    vpnd: State<'_, VpndClient>,
) -> Result<(), BackendError> {
    info!("excluding {selector}");
    vpnd.add_excluded_gateway_selector(to_selector(selector)?)
        .await
        .map_err(|e| BackendError::internal_with_detail("failed to add exclusion", e.to_string()))
}

#[instrument(skip(vpnd))]
#[tauri::command]
pub async fn remove_excluded_gateway_selector(
    selector: GatewaySelector,
    vpnd: State<'_, VpndClient>,
) -> Result<(), BackendError> {
    info!("removing exclusion of {selector}");
    vpnd.remove_excluded_gateway_selector(to_selector(selector)?)
        .await
        .map_err(|e| {
            BackendError::internal_with_detail("failed to remove exclusion", e.to_string())
        })
}
