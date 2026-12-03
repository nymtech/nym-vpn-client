// Copyright 2025 - Nym Technologies SA <contact@nymtech.net>
// SPDX-License-Identifier: GPL-3.0-only

use std::{collections::HashSet, fmt, net::IpAddr, ops::RangeInclusive, path::PathBuf};

use strum::IntoEnumIterator;
use strum_macros::EnumIter;

const LOOP_COVER_DELAY_RANGE: RangeInclusive<u32> = 0..=200;
const AVG_PACKET_DELAY_RANGE: RangeInclusive<u32> = 0..=200;
const MESSAGE_SENDING_DELAY_RANGE: RangeInclusive<u32> = 5..=50;

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;

#[cfg(feature = "typescript-bindings")]
use ts_rs::TS;

use crate::{
    BridgeTransport, EntryPoint, ExitPoint, GatewayIndependence, GatewaySelectionAlgorithmConfig,
    NetworkStatisticsConfig, NymNetworkDetails, NymVpnNetwork,
};

#[derive(Clone, Debug, Eq, PartialEq)]
#[cfg_attr(
    feature = "uniffi-bindings",
    derive(uniffi::Record),
    uniffi::export(Display, Eq)
)]
#[cfg_attr(
    feature = "typescript-bindings",
    derive(TS),
    ts(export),
    ts(export_to = "bindings.ts")
)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "typescript-bindings", serde(rename_all = "camelCase"))]
pub struct VpnServiceConfig {
    pub entry_point: EntryPoint,
    pub exit_point: ExitPoint,
    pub allow_lan: bool,
    pub disable_ipv6: bool,
    pub enable_two_hop: bool,
    pub bridge_mode: BridgeMode,
    pub enable_ad_blocking: bool,
    pub enable_conflict_detection: bool,
    pub fronting_mode: FrontingMode,
    /// Pin bridge connections to one transport; `None` keeps today's QUIC-first-then-fallback.
    pub transport_preference: Option<BridgeTransport>,
    pub netstack: bool,
    pub min_gateway_vpn_performance: Option<u8>,
    pub residential_exit: bool,
    pub custom_dns: CustomDnsSettings,
    pub default_dns: DefaultDnsSettings,
    pub mixnet_traffic: MixnetTrafficConfig,
    pub network_stats: NetworkStatisticsConfig,
    pub split_tunnel: SplitTunnelSettings,
    pub geo_exclusion: GeoExclusionSettings,
    pub gateway_selection_algorithm_config: GatewaySelectionAlgorithmConfig,
    pub gateway_independence: GatewayIndependence,
    pub auto_connect: bool,
}

impl fmt::Display for VpnServiceConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(
            f,
            "entry point: {:?}, exit point: {:?}",
            self.entry_point, self.exit_point,
        )?;
        writeln!(
            f,
            "allow_lan: {}, disable_ipv6: {}, enable_two_hop: {},",
            self.allow_lan, self.disable_ipv6, self.enable_two_hop,
        )?;
        writeln!(
            f,
            "enable_ad_blocking: {}, enable_conflict_detection: {}, netstack: {}",
            self.enable_ad_blocking, self.enable_conflict_detection, self.netstack
        )?;

        writeln!(
            f,
            "min_gateway_vpn_performance: {:?}",
            self.min_gateway_vpn_performance
        )?;
        writeln!(f, "residential_exit: {}", self.residential_exit)?;
        writeln!(
            f,
            "custom_dns: enabled: {}, servers: {:?}",
            self.custom_dns.enabled, self.custom_dns.dns_servers
        )?;
        writeln!(
            f,
            "default_dns: enable_quad9: {}",
            self.default_dns.enable_quad9
        )?;
        writeln!(f, "mixnet traffic config: {}", self.mixnet_traffic)?;
        writeln!(f, "networks stats config: {}", self.network_stats)?;
        writeln!(f, "split tunnel settings: {}", self.split_tunnel)?;
        writeln!(f, "geo exclusion settings: {}", self.geo_exclusion)?;
        writeln!(
            f,
            "gateway selection algorithm: {}",
            self.gateway_selection_algorithm_config
        )?;
        writeln!(f, "gateway independence: {}", self.gateway_independence)?;
        writeln!(f, "auto_connect: {}", self.auto_connect)?;

        Ok(())
    }
}

impl Default for VpnServiceConfig {
    fn default() -> Self {
        Self {
            entry_point: EntryPoint::Auto {
                exclude_user_country: true,
            },
            exit_point: ExitPoint::Auto {
                exclude_entry_point_country: true,
                exclude_user_country: true,
            },
            allow_lan: false,
            disable_ipv6: false,
            enable_two_hop: true,
            bridge_mode: BridgeMode::default(),
            enable_ad_blocking: false,
            enable_conflict_detection: true,
            fronting_mode: FrontingMode::default(),
            transport_preference: None,
            netstack: false,
            min_gateway_vpn_performance: None,
            residential_exit: false,
            custom_dns: CustomDnsSettings::default(),
            default_dns: DefaultDnsSettings::default(),
            network_stats: Default::default(),
            mixnet_traffic: MixnetTrafficConfig::default(),
            split_tunnel: SplitTunnelSettings::default(),
            geo_exclusion: GeoExclusionSettings::default(),
            gateway_selection_algorithm_config: Default::default(),
            gateway_independence: Default::default(),
            auto_connect: false,
        }
    }
}

/// Returns the default `VpnServiceConfig`.
#[cfg(feature = "uniffi-bindings")]
pub fn default_vpn_service_config() -> VpnServiceConfig {
    VpnServiceConfig::default()
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
#[cfg_attr(
    feature = "uniffi-bindings",
    derive(uniffi::Record),
    uniffi::export(Display)
)]
#[cfg_attr(
    feature = "typescript-bindings",
    derive(TS),
    ts(export),
    ts(export_to = "bindings.ts")
)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "typescript-bindings", serde(rename_all = "camelCase"))]
pub struct MixnetTrafficConfig {
    pub poisson_parameter_for_loop_cover_stream: Option<u32>,
    pub average_packet_delay: Option<u32>,
    pub message_sending_average_delay: Option<u32>,

    pub disable_poisson_rate: bool,
    pub disable_background_cover_traffic: bool,

    pub min_mixnode_performance: Option<u8>,
    pub min_gateway_mixnet_performance: Option<u8>,
}

impl fmt::Display for MixnetTrafficConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(
            f,
            "poisson_parameter_for_loop_cover_stream: {:?}, average_packet_delay: {:?}, message_sending_average_delay: {:?}",
            self.poisson_parameter_for_loop_cover_stream,
            self.average_packet_delay,
            self.message_sending_average_delay,
        )?;
        writeln!(
            f,
            "disable_poisson_rate: {}, disable_background_cover_traffic: {}",
            self.disable_poisson_rate, self.disable_background_cover_traffic
        )?;
        write!(
            f,
            "min_mixnode_performance: {:?}, min_gateway_mixnet_performance: {:?}",
            self.min_mixnode_performance, self.min_gateway_mixnet_performance
        )?;
        Ok(())
    }
}

#[derive(Debug, thiserror::Error)]
#[cfg_attr(feature = "uniffi-bindings", derive(uniffi::Error))]
pub enum MixnetTrafficConfigValidationError {
    #[error(
        "poisson_parameter_for_loop_cover_stream must be between {start} and {end} ms (got {actual})"
    )]
    InvalidPoissonParameterForLoopCoverStream { start: u32, end: u32, actual: u32 },

    #[error("average_packet_delay must be between {start} and {end} ms (got {actual})")]
    InvalidAveragePacketDelay { start: u32, end: u32, actual: u32 },

    #[error("message_sending_average_delay must be between {start} and {end} ms (got {actual})")]
    InvalidMessageSendingAverageDelay { start: u32, end: u32, actual: u32 },
}

#[cfg_attr(feature = "uniffi-bindings", uniffi::export)]
impl MixnetTrafficConfig {
    pub fn validate(&self) -> Result<(), MixnetTrafficConfigValidationError> {
        if let Some(v) = self.poisson_parameter_for_loop_cover_stream
            && !LOOP_COVER_DELAY_RANGE.contains(&v)
        {
            Err(
                MixnetTrafficConfigValidationError::InvalidPoissonParameterForLoopCoverStream {
                    start: *LOOP_COVER_DELAY_RANGE.start(),
                    end: *LOOP_COVER_DELAY_RANGE.end(),
                    actual: v,
                },
            )
        } else if let Some(v) = self.average_packet_delay
            && !AVG_PACKET_DELAY_RANGE.contains(&v)
        {
            Err(
                MixnetTrafficConfigValidationError::InvalidAveragePacketDelay {
                    start: *AVG_PACKET_DELAY_RANGE.start(),
                    end: *AVG_PACKET_DELAY_RANGE.end(),
                    actual: v,
                },
            )
        } else if let Some(v) = self.message_sending_average_delay
            && !MESSAGE_SENDING_DELAY_RANGE.contains(&v)
        {
            Err(
                MixnetTrafficConfigValidationError::InvalidMessageSendingAverageDelay {
                    start: *MESSAGE_SENDING_DELAY_RANGE.start(),
                    end: *MESSAGE_SENDING_DELAY_RANGE.end(),
                    actual: v,
                },
            )
        } else {
            Ok(())
        }
    }

    /// Calculate the expected round-trip latency (RTT) in milliseconds based on the current
    /// configuration parameters.
    ///
    /// Formula: RTT = 2 × (6 × 50ms + 3 × mixing_delay)
    /// - 6 × 50ms = base latency from 6 hops at 50ms each
    /// - 3 × mixing_delay = additional delay from mixing at 3 mix nodes
    /// - 2× for round-trip
    ///
    /// Example: 15ms mixing delay → 2 × (300 + 45) = 690ms
    pub fn calculate_traffic_latency(&self) -> f64 {
        const BASE_HOP_DELAY_MS: f64 = 50.0;
        const NUM_HOPS: f64 = 6.0;
        const NUM_MIX_NODES: f64 = 3.0;

        let mixing_delay = self.average_packet_delay.unwrap_or(0) as f64;
        let latency = 2.0 * (NUM_HOPS * BASE_HOP_DELAY_MS + NUM_MIX_NODES * mixing_delay);

        (latency / 10.0).round() * 10.0
    }
}

/// Type providing default values and constraints for mixnet traffic configuration.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
#[cfg_attr(feature = "uniffi-bindings", derive(uniffi::Object))]
pub struct MixnetTrafficDefaults;

#[allow(unused)]
#[cfg_attr(feature = "uniffi-bindings", uniffi::export)]
impl MixnetTrafficDefaults {
    #[cfg(feature = "uniffi-bindings")]
    #[uniffi::constructor]
    pub fn new() -> Self {
        Self
    }

    pub fn default_mixing_delay(&self) -> MixingDelay {
        MixingDelay::default()
    }

    pub fn default_disable_poission_rate(&self) -> bool {
        false
    }

    pub fn default_background_traffic(&self) -> BackgroundCoverTrafficRate {
        BackgroundCoverTrafficRate::default()
    }

    pub fn default_continuous_traffic(&self) -> ContinuousTrafficSendingRate {
        ContinuousTrafficSendingRate::default()
    }

    pub fn all_background_traffic(&self) -> Vec<BackgroundCoverTrafficRate> {
        BackgroundCoverTrafficRate::iter().collect()
    }

    pub fn all_continuous_traffic(&self) -> Vec<ContinuousTrafficSendingRate> {
        ContinuousTrafficSendingRate::iter().collect()
    }
}

// Maps to average_packet_delay
#[derive(Clone, Debug, Eq, PartialEq)]
#[cfg_attr(feature = "uniffi-bindings", derive(uniffi::Record))]
#[cfg_attr(
    feature = "typescript-bindings",
    derive(TS),
    ts(export),
    ts(export_to = "bindings.ts")
)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "typescript-bindings", serde(rename_all = "camelCase"))]
pub struct MixingDelay {
    pub min_value: u32,
    pub max_value: u32,
    pub default_value: u32,
}

impl Default for MixingDelay {
    fn default() -> Self {
        Self {
            min_value: *AVG_PACKET_DELAY_RANGE.start(),
            max_value: *AVG_PACKET_DELAY_RANGE.end(),
            default_value: 15, // DEFAULT_AVERAGE_PACKET_DELAY
        }
    }
}

// Maps to poisson_parameter_for_loop_cover_stream
#[derive(Clone, Debug, Default, Eq, PartialEq, EnumIter)]
#[cfg_attr(feature = "uniffi-bindings", derive(uniffi::Enum))]
#[cfg_attr(
    feature = "typescript-bindings",
    derive(TS),
    ts(export),
    ts(export_to = "bindings.ts")
)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "typescript-bindings", serde(rename_all = "camelCase"))]
pub enum BackgroundCoverTrafficRate {
    #[default]
    Ms200, // DEFAULT_LOOP_COVER_STREAM_AVERAGE_DELAY
    Ms40,
    Ms20,
    Ms10,
}

#[allow(unused)]
#[cfg_attr(feature = "uniffi-bindings", uniffi::export)]
impl BackgroundCoverTrafficRate {
    pub fn value(&self) -> u32 {
        match self {
            Self::Ms10 => 10,
            Self::Ms20 => 20,
            Self::Ms40 => 40,
            Self::Ms200 => 200,
        }
    }

    pub fn multiplier(&self) -> String {
        match self {
            Self::Ms200 => "Base",
            Self::Ms40 => "5x",
            Self::Ms20 => "10x",
            Self::Ms10 => "20x",
        }
        .to_owned()
    }
}

// Maps to message_sending_average_delay
#[derive(Clone, Debug, Default, Eq, PartialEq, EnumIter)]
#[cfg_attr(feature = "uniffi-bindings", derive(uniffi::Enum))]
#[cfg_attr(
    feature = "typescript-bindings",
    derive(TS),
    ts(export),
    ts(export_to = "bindings.ts")
)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "typescript-bindings", serde(rename_all = "camelCase"))]
pub enum ContinuousTrafficSendingRate {
    Ms30,
    #[default]
    Ms20,
    Ms10,
}

#[allow(unused)]
#[cfg_attr(feature = "uniffi-bindings", uniffi::export)]
impl ContinuousTrafficSendingRate {
    pub fn value(&self) -> u32 {
        match self {
            Self::Ms10 => 10,
            Self::Ms20 => 20,
            Self::Ms30 => 30,
        }
    }

    pub fn throughput(&self) -> String {
        match self {
            Self::Ms10 => "2 Mbps",
            Self::Ms20 => "1 Mbps",
            Self::Ms30 => "0.7 Mbps",
        }
        .to_owned()
    }
}

/// How the WireGuard tunnel uses bridges (QUIC).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
#[cfg_attr(feature = "uniffi-bindings", derive(uniffi::Enum))]
#[cfg_attr(
    feature = "typescript-bindings",
    derive(TS),
    ts(export),
    ts(export_to = "bindings.ts")
)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "typescript-bindings", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "clap", derive(clap::ValueEnum))]
pub enum BridgeMode {
    /// Plain WireGuard first, then bridges when an attempt fails.
    Auto,
    /// Bridges only.
    On,
    /// Plain WireGuard only.
    #[default]
    Off,
}

impl From<bool> for BridgeMode {
    fn from(enable_bridges: bool) -> Self {
        if enable_bridges { Self::On } else { Self::Off }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
#[cfg_attr(feature = "uniffi-bindings", derive(uniffi::Enum))]
#[cfg_attr(
    feature = "typescript-bindings",
    derive(TS),
    ts(export),
    ts(export_to = "bindings.ts")
)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "typescript-bindings", serde(rename_all = "camelCase"))]
pub enum FrontingMode {
    Off,
    #[default]
    OnRetry,
    Always,
}

/// Single application participating in split tunneling.
#[derive(Debug, Clone, Eq, PartialEq)]
#[cfg_attr(feature = "uniffi-bindings", derive(uniffi::Record))]
#[cfg_attr(
    feature = "typescript-bindings",
    derive(TS),
    ts(export),
    ts(export_to = "bindings.ts")
)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "typescript-bindings", serde(rename_all = "camelCase"))]
pub struct SplitApp {
    /// Path to executable
    #[cfg_attr(feature = "typescript-bindings", ts(as = "String"))]
    pub path: String,
}

impl SplitApp {
    pub fn new(path: String) -> Self {
        Self { path }
    }

    pub fn path_buf(&self) -> PathBuf {
        PathBuf::from(&self.path)
    }
}

impl fmt::Display for SplitApp {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.path)
    }
}

#[derive(Debug, Default, Clone, Eq, PartialEq)]
#[cfg_attr(feature = "uniffi-bindings", derive(uniffi::Record))]
#[cfg_attr(
    feature = "typescript-bindings",
    derive(TS),
    ts(export),
    ts(export_to = "bindings.ts")
)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "typescript-bindings", serde(rename_all = "camelCase"))]
pub struct SplitTunnelSettings {
    /// Whether split tunneling is enabled.
    pub enabled: bool,

    /// Applications participating in split tunneling.
    pub apps: Vec<SplitApp>,
}

impl SplitTunnelSettings {
    pub fn add_app(&mut self, app: SplitApp) {
        if !self.apps.iter().any(|v| v.path == app.path) {
            self.apps.push(app);
        }
    }

    pub fn remove_app(&mut self, app: SplitApp) {
        self.apps.retain(|v| v.path != app.path);
    }

    pub fn clear_apps(&mut self) {
        self.apps.clear();
    }

    /// Returns the effective list of applications participating in split tunneling when split tunneling is enabled.
    /// Otherwise, returns an empty slice.
    pub fn effective_apps(&self) -> &[SplitApp] {
        if self.enabled { &self.apps } else { &[] }
    }

    /// Returns effective list of application paths participating in split tunneling when split tunneling is enabled.
    /// Otherwise, returns an empty set.
    pub fn effective_app_paths(&self) -> HashSet<PathBuf> {
        HashSet::from_iter(self.effective_apps().iter().map(|v| v.path_buf()))
    }
}

impl fmt::Display for SplitTunnelSettings {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(f, "enabled: {}", self.enabled)?;
        writeln!(f, "apps:")?;
        for app in self.apps.iter() {
            writeln!(f, "- {app}")?;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Eq, PartialEq)]
#[cfg_attr(feature = "uniffi-bindings", derive(uniffi::Record))]
#[cfg_attr(
    feature = "typescript-bindings",
    derive(TS),
    ts(export),
    ts(export_to = "bindings.ts")
)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "typescript-bindings", serde(rename_all = "camelCase"))]
pub struct GeoExclusionSettings {
    pub enabled: bool,
    pub listen_port: u16,
    pub excluded_countries: Vec<String>,
}

impl fmt::Display for GeoExclusionSettings {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(f, "enabled: {}", self.enabled)?;
        writeln!(f, "listen_port: {}", self.listen_port)?;
        writeln!(
            f,
            "excluded_countries: {}",
            self.excluded_countries.join(", ")
        )?;
        Ok(())
    }
}

impl Default for GeoExclusionSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            listen_port: 1081,
            excluded_countries: vec!["CN".to_string()],
        }
    }
}

#[derive(Debug, Default, Clone, Eq, PartialEq)]
#[cfg_attr(feature = "uniffi-bindings", derive(uniffi::Record))]
#[cfg_attr(
    feature = "typescript-bindings",
    derive(TS),
    ts(export),
    ts(export_to = "bindings.ts")
)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "typescript-bindings", serde(rename_all = "camelCase"))]
pub struct CustomDnsSettings {
    /// Use `dns_servers` instead of the default DNS servers when there is at least one.
    pub enabled: bool,
    pub dns_servers: Vec<DnsServer>,
}

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
#[cfg_attr(feature = "uniffi-bindings", derive(uniffi::Record))]
#[cfg_attr(
    feature = "typescript-bindings",
    derive(TS),
    ts(export),
    ts(export_to = "bindings.ts")
)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "typescript-bindings", serde(rename_all = "camelCase"))]
pub struct DefaultDnsSettings {
    /// Allow Quad9 among the default DNS servers. Quad9 is still excluded when the user or the
    /// exit gateway is in France.
    pub enable_quad9: bool,
}

impl Default for DefaultDnsSettings {
    fn default() -> Self {
        Self { enable_quad9: true }
    }
}

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
#[cfg_attr(feature = "uniffi-bindings", derive(uniffi::Enum))]
#[cfg_attr(
    feature = "typescript-bindings",
    derive(TS),
    ts(export),
    ts(export_to = "bindings.ts")
)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "typescript-bindings", serde(rename_all = "camelCase"))]
pub enum PlainDnsProtocol {
    Udp,
    Tcp,
    UdpAndTcp,
}

impl std::fmt::Display for PlainDnsProtocol {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Udp => "udp",
            Self::Tcp => "tcp",
            Self::UdpAndTcp => "udp/tcp",
        })
    }
}

#[derive(Debug, Clone, Eq, PartialEq)]
#[cfg_attr(feature = "uniffi-bindings", derive(uniffi::Enum))]
#[cfg_attr(
    feature = "typescript-bindings",
    derive(TS),
    ts(export),
    ts(export_to = "bindings.ts")
)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "typescript-bindings", serde(rename_all = "camelCase"))]
pub enum DnsServer {
    Plain {
        address: IpAddr,
        port: Option<u16>,
        ip_proto: PlainDnsProtocol,
    },
    Tls {
        address: IpAddr,
        port: Option<u16>,
        server_name: String,
    },
    Https {
        address: IpAddr,
        port: Option<u16>,
        server_name: String,
        /// Defaults to '/dns-query' when unspecified
        query_path: Option<String>,
    },
    Quic {
        address: IpAddr,
        port: Option<u16>,
        server_name: String,
    },
    Http3 {
        address: IpAddr,
        port: Option<u16>,
        server_name: String,
        /// Defaults to '/dns-query' when unspecified
        query_path: Option<String>,
    },
}

impl DnsServer {
    pub fn address(&self) -> IpAddr {
        match self {
            Self::Plain { address, .. } => *address,
            Self::Tls { address, .. } => *address,
            Self::Https { address, .. } => *address,
            Self::Quic { address, .. } => *address,
            Self::Http3 { address, .. } => *address,
        }
    }

    pub fn set_address(&mut self, new_address: IpAddr) {
        match self {
            Self::Plain { address, .. }
            | Self::Tls { address, .. }
            | Self::Https { address, .. }
            | Self::Quic { address, .. }
            | Self::Http3 { address, .. } => *address = new_address,
        }
    }

    /// Returns server name in the given DNS configuration if present, otherwise `None`
    pub fn server_name(&self) -> Option<&String> {
        match self {
            Self::Plain { .. } => None,
            Self::Tls { server_name, .. } => Some(server_name),
            Self::Https { server_name, .. } => Some(server_name),
            Self::Quic { server_name, .. } => Some(server_name),
            Self::Http3 { server_name, .. } => Some(server_name),
        }
    }

    /// Returns `true` if server name is set to empty string
    pub fn is_empty_server_name(&self) -> bool {
        self.server_name().is_some_and(|v| v.is_empty())
    }

    /// Replaces port 0 with `None` so that the default port is used
    pub fn normalize_port(&mut self) {
        let port = match self {
            Self::Plain { port, .. }
            | Self::Tls { port, .. }
            | Self::Https { port, .. }
            | Self::Quic { port, .. }
            | Self::Http3 { port, .. } => port,
        };
        if *port == Some(0) {
            *port = None;
        }
    }

    /// Prepends `/` to the query path if it's missing
    pub fn normalize_query_path(&mut self) {
        let query_path = match self {
            Self::Https { query_path, .. } | Self::Http3 { query_path, .. } => query_path.as_mut(),
            Self::Plain { .. } | Self::Tls { .. } | Self::Quic { .. } => None,
        };
        if let Some(path) = query_path
            && !path.starts_with('/')
        {
            path.insert(0, '/');
        }
    }
}

impl std::fmt::Display for DnsServer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Plain {
                address,
                port,
                ip_proto,
            } => {
                write!(f, "plain: {}", address)?;
                if let Some(port) = port {
                    write!(f, ", port = {}", port)?;
                }
                write!(f, " {}", ip_proto)
            }
            Self::Tls {
                address,
                port,
                server_name,
            } => {
                write!(f, "tls: {}", address)?;
                if let Some(port) = port {
                    write!(f, ", port = {}", port)?;
                }
                write!(f, ", server-name: {}", server_name)
            }
            Self::Https {
                address,
                port,
                server_name,
                query_path,
            } => {
                write!(f, "https: {}", address)?;
                if let Some(port) = port {
                    write!(f, ", port = {}", port)?;
                }
                write!(f, ", server-name: {}", server_name)?;
                if let Some(query_path) = query_path {
                    write!(f, ", query-path: {}", query_path)?;
                }
                Ok(())
            }
            Self::Quic {
                address,
                port,
                server_name,
            } => {
                write!(f, "quic: {}", address)?;
                if let Some(port) = port {
                    write!(f, ", port = {}", port)?;
                }
                write!(f, ", server-name: {}", server_name)
            }
            Self::Http3 {
                address,
                port,
                server_name,
                query_path,
            } => {
                write!(f, "h3: {}", address)?;
                if let Some(port) = port {
                    write!(f, ", port = {}", port)?;
                }
                write!(f, ", server-name: {}", server_name)?;
                if let Some(query_path) = query_path {
                    write!(f, ", query-path: {}", query_path)?;
                }
                Ok(())
            }
        }
    }
}

/// The target tunnel state.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
#[cfg_attr(feature = "uniffi-bindings", derive(uniffi::Enum))]
#[cfg_attr(
    feature = "typescript-bindings",
    derive(TS),
    ts(export),
    ts(export_to = "bindings.ts")
)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "typescript-bindings", serde(rename_all = "camelCase"))]
pub enum TargetState {
    /// Unsecure the device.
    Unsecured,

    /// Secure the device.
    Secured,
}

impl fmt::Display for TargetState {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let s = match self {
            TargetState::Unsecured => "Unsecured",
            TargetState::Secured => "Secured",
        };
        write!(f, "{s}")
    }
}

#[derive(Clone, Debug)]
#[cfg_attr(feature = "uniffi-bindings", derive(uniffi::Record))]
#[cfg_attr(
    feature = "typescript-bindings",
    derive(TS),
    ts(export),
    ts(export_to = "bindings.ts")
)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "typescript-bindings", serde(rename_all = "camelCase"))]
pub struct VpnServiceInfo {
    pub version: String,
    #[cfg_attr(feature = "typescript-bindings", ts(as = "String"))]
    #[cfg_attr(feature = "serde", serde(with = "time::serde::iso8601::option"))]
    pub build_timestamp: Option<OffsetDateTime>,
    pub triple: String,
    pub platform: String,
    pub git_commit: String,
    pub nym_network: NymNetworkDetails,
    pub nym_vpn_network: NymVpnNetwork,
}

#[cfg(test)]
mod tests {
    use std::net::Ipv4Addr;

    use super::*;

    fn https(query_path: Option<&str>) -> DnsServer {
        DnsServer::Https {
            address: IpAddr::V4(Ipv4Addr::LOCALHOST),
            port: None,
            server_name: "dns.example".to_owned(),
            query_path: query_path.map(str::to_owned),
        }
    }

    fn http3(query_path: Option<&str>) -> DnsServer {
        DnsServer::Http3 {
            address: IpAddr::V4(Ipv4Addr::LOCALHOST),
            port: None,
            server_name: "dns.example".to_owned(),
            query_path: query_path.map(str::to_owned),
        }
    }

    #[test]
    fn normalize_port() {
        let address = IpAddr::V4(Ipv4Addr::LOCALHOST);
        let server_name = "dns.example".to_owned();
        let make_all = |port: Option<u16>| {
            [
                DnsServer::Plain {
                    address,
                    port,
                    ip_proto: PlainDnsProtocol::UdpAndTcp,
                },
                DnsServer::Tls {
                    address,
                    port,
                    server_name: server_name.clone(),
                },
                DnsServer::Https {
                    address,
                    port,
                    server_name: server_name.clone(),
                    query_path: None,
                },
                DnsServer::Quic {
                    address,
                    port,
                    server_name: server_name.clone(),
                },
                DnsServer::Http3 {
                    address,
                    port,
                    server_name: server_name.clone(),
                    query_path: None,
                },
            ]
        };

        for (input, expected) in [(None, None), (Some(0), None), (Some(5353), Some(5353))] {
            for (mut server, expected) in make_all(input).into_iter().zip(make_all(expected)) {
                server.normalize_port();
                assert_eq!(server, expected);
            }
        }
    }

    #[test]
    fn normalize_query_path() {
        for make in [https, http3] {
            for (input, expected) in [
                (None, None),
                (Some(""), Some("/")),
                (Some("dns-query"), Some("/dns-query")),
                (Some("/dns-query"), Some("/dns-query")),
            ] {
                let mut server = make(input);
                server.normalize_query_path();
                assert_eq!(server, make(expected));
            }
        }
    }
}
