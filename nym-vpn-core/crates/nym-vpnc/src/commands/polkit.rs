// Copyright 2026 - Nym Technologies SA <contact@nymtech.net>
// SPDX-License-Identifier: GPL-3.0-only

use anyhow::Result;

use nym_vpn_lib_types::{PolkitMode, PolkitTimeout};
use nym_vpn_proto::rpc_client::RpcClient;

#[derive(Debug, Clone, clap::Subcommand)]
pub enum Command {
    /// Get how often polkit prompts for authentication
    Get,

    /// Set how often polkit prompts for authentication
    Set {
        #[command(subcommand)]
        mode: Mode,
    },
}

#[derive(Debug, Clone, clap::Subcommand)]
pub enum Mode {
    /// Prompt on every connection
    Always,

    /// Prompt once for each terminal session, and again after the timeout
    TerminalSession {
        /// Minutes until the next prompt, or "never" to prompt only once
        #[arg(long, default_value_t, value_name = "MINUTES|never", value_parser = parse_timeout)]
        timeout: PolkitTimeout,
    },
}

impl Command {
    pub async fn execute(self, mut rpc_client: RpcClient) -> Result<()> {
        match self {
            Command::Get => {
                match rpc_client.get_polkit_mode().await? {
                    PolkitMode::Always => println!("Polkit mode: always"),
                    PolkitMode::TerminalSession { timeout } => {
                        println!("Polkit mode: terminal-session");
                        match timeout {
                            PolkitTimeout::Never => println!("Timeout: never"),
                            PolkitTimeout::Minutes(minutes) => println!("Timeout: {minutes} min"),
                        }
                    }
                }
                Ok(())
            }
            Command::Set { mode } => {
                rpc_client.set_polkit_mode(PolkitMode::from(mode)).await?;
                Ok(())
            }
        }
    }
}

impl From<Mode> for PolkitMode {
    fn from(value: Mode) -> Self {
        match value {
            Mode::Always => Self::Always,
            Mode::TerminalSession { timeout } => Self::TerminalSession { timeout },
        }
    }
}

fn parse_timeout(value: &str) -> Result<PolkitTimeout, String> {
    match value {
        "never" => Ok(PolkitTimeout::Never),
        _ => value
            .parse()
            .ok()
            .filter(|minutes| *minutes > 0)
            .map(PolkitTimeout::Minutes)
            .ok_or_else(|| "expected a number of minutes above 0, or \"never\"".to_owned()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_timeout() {
        assert_eq!(parse_timeout("never"), Ok(PolkitTimeout::Never));
        assert_eq!(parse_timeout("30"), Ok(PolkitTimeout::Minutes(30)));
        assert_eq!(
            parse_timeout(&PolkitTimeout::default().to_string()),
            Ok(PolkitTimeout::default())
        );
        for invalid in ["0", "-1", "5m", ""] {
            assert!(parse_timeout(invalid).is_err());
        }
    }
}
