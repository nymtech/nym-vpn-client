// Copyright 2024 - Nym Technologies SA <contact@nymtech.net>
// SPDX-License-Identifier: GPL-3.0-only

// The account controller is responsible for
// 1. checking if the account exists
// 2. register the device

mod command_sender;
mod commands;
mod config;
mod controller;
mod deeplink;
mod error;
mod event;
mod event_sender;
mod nyxd_client;
mod qr_pairing;
mod shared_state;
mod state_machine;
mod state_receiver;
mod storage;

pub(crate) use shared_state::SharedAccountState;

pub use command_sender::AccountCommandSender;
pub use config::AccountControllerConfig;
pub use controller::{AccountController, AccountControllerChannels, AccountControllerClients};
pub use deeplink::{CreateDeeplinkParams, Deeplink, DeeplinkError, DeeplinkMnemonic, Deeplinks};
pub use error::{Error, Result};
pub use event::AccountControllerEvent;
pub use event_sender::{AccountControllerEventReceiver, AccountControllerEventSender};
pub use nyxd_client::NyxdClient;
pub use state_receiver::AccountStateReceiver;
pub use storage::remove_files_for_account;
