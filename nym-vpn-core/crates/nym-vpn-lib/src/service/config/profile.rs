// Copyright 2026 - Nym Technologies SA <contact@nymtech.net>
// SPDX-License-Identifier: GPL-3.0-only

use nym_vpn_lib_types::{
    BridgeMode, BridgeTransport, EntryPoint, ExitPoint, FrontingMode, Profile, TunnelType,
};

pub struct ProfileSpecifics {
    pub entry_point: EntryPoint,
    pub exit_point: ExitPoint,
    pub tunnel_type: TunnelType,
    pub fronting_mode: FrontingMode,
    pub bridge_mode: BridgeMode,
    pub transport_preference: Option<BridgeTransport>,
}

impl From<Profile> for ProfileSpecifics {
    fn from(profile: Profile) -> Self {
        let (
            entry_point,
            exit_point,
            tunnel_type,
            fronting_mode,
            bridge_mode,
            transport_preference,
        ) = match profile {
            Profile::Safest => (
                EntryPoint::Auto {
                    exclude_user_country: true,
                },
                ExitPoint::Auto {
                    exclude_entry_point_country: true,
                    exclude_user_country: true,
                },
                TunnelType::Wireguard,
                FrontingMode::Always,
                BridgeMode::Off,
                None,
            ),
            Profile::MostPrivate => (
                EntryPoint::Auto {
                    exclude_user_country: true,
                },
                ExitPoint::Auto {
                    exclude_entry_point_country: true,
                    exclude_user_country: true,
                },
                TunnelType::Mixnet,
                FrontingMode::OnRetry,
                BridgeMode::Off,
                None,
            ),
            Profile::Fastest => (
                EntryPoint::Auto {
                    exclude_user_country: false,
                },
                ExitPoint::Auto {
                    exclude_entry_point_country: false,
                    exclude_user_country: false,
                },
                TunnelType::Wireguard,
                FrontingMode::OnRetry,
                BridgeMode::Off,
                None,
            ),
            Profile::Random => (
                EntryPoint::Random,
                ExitPoint::Random,
                TunnelType::Wireguard,
                FrontingMode::OnRetry,
                BridgeMode::Off,
                None,
            ),
            Profile::Restricted => (
                EntryPoint::Auto {
                    exclude_user_country: false,
                },
                ExitPoint::Auto {
                    exclude_entry_point_country: false,
                    exclude_user_country: false,
                },
                TunnelType::Wireguard,
                FrontingMode::Always,
                BridgeMode::On,
                Some(BridgeTransport::Tls),
            ),
        };
        Self {
            entry_point,
            exit_point,
            tunnel_type,
            fronting_mode,
            bridge_mode,
            transport_preference,
        }
    }
}
