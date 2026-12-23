use nym_vpn_lib_types as lib;
use serde::Serialize;
use ts_rs::TS;

// None of these types implement `Debug`, as the URL and the PIN must stay out of the logs

/// Used with older daemons, which don't send `ttl_seconds` and leave it at 0
const DEFAULT_TTL_SECONDS: u64 = 5 * 60;

/// Code to show as a QR code for another device to scan
#[derive(Serialize, Clone, TS)]
#[ts(export, export_to = "tauri.ts")]
#[serde(rename_all = "camelCase")]
pub struct PairingCode {
    pub url: String,
    /// Identifies the pairing in its events
    pub session_id: u32,
    /// How long the code can be used for
    #[ts(type = "number")]
    pub ttl_seconds: u64,
}

impl From<lib::QrUrl> for PairingCode {
    fn from(qr: lib::QrUrl) -> Self {
        Self {
            url: qr.url,
            session_id: qr.session_id,
            ttl_seconds: match qr.ttl_seconds {
                0 => DEFAULT_TTL_SECONDS,
                ttl => ttl,
            },
        }
    }
}

#[derive(Serialize, Clone, TS)]
#[ts(export, export_to = "tauri.ts")]
#[serde(rename_all = "camelCase")]
pub struct PairingEvent {
    pub session_id: u32,
    pub result: PairingResult,
}

#[derive(Serialize, Clone, TS)]
#[ts(export, export_to = "tauri.ts")]
#[serde(rename_all = "kebab-case")]
pub enum PairingResult {
    Cancelled,
    TimedOut,
    Error,
    /// The user has to check that the other device shows the same PIN
    PinCode(String),
    /// Only sent to the device that scanned the code
    StoredMnemonic,
}

impl From<lib::PairingEvent> for PairingEvent {
    fn from(event: lib::PairingEvent) -> Self {
        Self {
            session_id: event.session_id,
            result: match event.result {
                lib::PairingResult::Cancelled => PairingResult::Cancelled,
                lib::PairingResult::TimedOut => PairingResult::TimedOut,
                lib::PairingResult::Error(_) => PairingResult::Error,
                lib::PairingResult::PinCode(pin) => PairingResult::PinCode(pin),
                lib::PairingResult::StoredMnemonic => PairingResult::StoredMnemonic,
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};

    fn payload(result: lib::PairingResult) -> Value {
        let event = lib::PairingEvent {
            session_id: 7,
            result,
        };
        serde_json::to_value(PairingEvent::from(event)).unwrap()
    }

    #[test]
    fn code_lasts_for_the_time_sent_by_the_daemon_or_5_min() {
        for (sent, expected) in [(90, 90), (0, 300)] {
            let code = PairingCode::from(lib::QrUrl {
                url: "https://nym.com".into(),
                session_id: 7,
                ttl_seconds: sent,
            });
            assert_eq!(
                serde_json::to_value(code).unwrap(),
                json!({ "url": "https://nym.com", "sessionId": 7, "ttlSeconds": expected })
            );
        }
    }

    #[test]
    fn pin_event_carries_the_pin_and_its_session() {
        assert_eq!(
            payload(lib::PairingResult::PinCode("042917".into())),
            json!({ "sessionId": 7, "result": { "pin-code": "042917" } })
        );
    }

    #[test]
    fn error_event_leaves_the_daemon_details_out() {
        assert_eq!(
            payload(lib::PairingResult::Error("api details".into())),
            json!({ "sessionId": 7, "result": "error" })
        );
    }
}
