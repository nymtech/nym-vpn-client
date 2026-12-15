// Copyright 2024 - Nym Technologies SA <contact@nymtech.net>
// SPDX-License-Identifier: GPL-3.0-only

mod api_route;
mod config;
mod error;
#[cfg(target_os = "linux")]
mod network_manager;
#[cfg(any(
    target_os = "ios",
    target_os = "android",
    target_os = "windows",
    target_os = "linux"
))]
mod secure_enclave;
mod socks5;
mod vpn_service;

pub use config::{
    ConfigSetupError, DEFAULT_GLOBAL_CONFIG_FILE_JSON, DEFAULT_GLOBAL_CONFIG_FILE_TOML,
    ProfileSpecifics, read_json_config_file, read_toml_config_file, write_json_config_file,
};
pub use error::{
    AccountLinksError, Error, GeoExclusionConfigError, GlobalConfigError, ListGatewaysError,
    SetCustomDnsError, SetNetworkError, SetTransportPreferenceError,
};
pub use socks5::{
    Socks5Error, Socks5Service, Socks5Status, socks5_idle_timeout, socks5_request_timeout,
};
#[cfg(target_os = "macos")]
pub use vpn_service::FullDiskAccessProbe;
pub use vpn_service::{
    ClientRequest, NymVpnService, NymVpnServiceParameters, ServiceConfigStorageType,
    VpnServiceCommand,
};
