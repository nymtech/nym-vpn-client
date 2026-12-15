// Copyright 2026 - Nym Technologies SA <contact@nymtech.net>
// SPDX-License-Identifier: GPL-3.0-only

use nym_crypto::asymmetric::ed25519::{PublicKey, Signature};
use nym_vpn_api_client::response::{NymWellknownDiscoveryItemResponse, SignedDiscoveryResponse};
use serde::Deserialize;
use time::{Duration, OffsetDateTime, format_description::well_known::Rfc3339};

use crate::{Error, Result};

const BODY_DOMAIN: &str = "nym-discovery-v1\n";
const DELEGATION_DOMAIN: &str = "nym-discovery-delegation-v1\n";
// Empty until the real root key lands after the key ceremony, so mainnet stays unsigned.
const MAINNET_DISCOVERY_ROOT_KEYS: &[&str] = &[];
const CLOCK_TOLERANCE: Duration = Duration::minutes(10);

#[derive(Deserialize)]
struct Payload {
    #[serde(with = "time::serde::rfc3339")]
    issued_at: OffsetDateTime,
    #[serde(with = "time::serde::rfc3339")]
    expires_at: OffsetDateTime,
    body: NymWellknownDiscoveryItemResponse,
}

pub(crate) fn root_keys(network_name: &str) -> &'static [&'static str] {
    if network_name == "mainnet" {
        MAINNET_DISCOVERY_ROOT_KEYS
    } else {
        &[]
    }
}

fn reject(reason: impl Into<String>) -> Error {
    Error::DiscoverySignature(reason.into())
}

fn parse_key(value: &str) -> Result<PublicKey> {
    let bytes = hex::decode(value).map_err(|_| reject("bad key"))?;
    PublicKey::from_bytes(&bytes).map_err(|_| reject("bad key"))
}

fn parse_signature(value: &str) -> Result<Signature> {
    let bytes = hex::decode(value).map_err(|_| reject("bad signature"))?;
    Signature::from_bytes(&bytes).map_err(|_| reject("bad signature"))
}

pub(crate) fn verify(
    signed: &SignedDiscoveryResponse,
    network_name: &str,
    roots: &[&str],
    now: OffsetDateTime,
) -> Result<NymWellknownDiscoveryItemResponse> {
    let delegation = &signed.delegation;
    let delegation_message = format!(
        "{DELEGATION_DOMAIN}{}\n{}",
        delegation.key, delegation.expires_at
    );
    let root_signature = parse_signature(&delegation.sig)?;
    let known_root = roots
        .iter()
        .filter_map(|root| parse_key(root).ok())
        .any(|root| root.verify(&delegation_message, &root_signature).is_ok());
    if !known_root {
        return Err(reject("delegation is not signed by a known root key"));
    }
    let delegation_expires =
        OffsetDateTime::parse(&delegation.expires_at, &Rfc3339).map_err(|_| reject("bad time"))?;
    if delegation_expires <= now {
        return Err(reject("delegation has expired"));
    }

    parse_key(&delegation.key)?
        .verify(
            format!("{BODY_DOMAIN}{}", signed.payload),
            &parse_signature(&signed.sig)?,
        )
        .map_err(|_| reject("payload signature is invalid"))?;

    let payload: Payload = serde_json::from_str(&signed.payload)
        .map_err(|err| reject(format!("bad payload ({:?})", err.classify())))?;
    if payload.body.network_name != network_name {
        return Err(reject("payload is for another network"));
    }
    if payload.issued_at > now + CLOCK_TOLERANCE {
        return Err(reject("payload is issued in the future"));
    }
    if payload.expires_at <= now {
        return Err(reject("payload has expired"));
    }
    if payload.expires_at > delegation_expires {
        return Err(reject("payload outlives its delegation"));
    }
    Ok(payload.body)
}

#[cfg(test)]
mod tests {
    use super::*;

    // Signed by a throwaway TypeScript signer; the private keys are not kept.
    const VECTOR: &str = include_str!("../tests/fixtures/signed-discovery-vector.json");
    const OUTLIVES: &str = include_str!("../tests/fixtures/signed-discovery-outlives-vector.json");

    fn vector(json: &str) -> (String, SignedDiscoveryResponse) {
        let value: serde_json::Value = serde_json::from_str(json).unwrap();
        (
            value["root_public"].as_str().unwrap().to_owned(),
            serde_json::from_value(value["signed"].clone()).unwrap(),
        )
    }

    #[test]
    fn test_verify_accepts_the_typescript_vector() {
        let (root, signed) = vector(VECTOR);

        let body = verify(
            &signed,
            "mainnet",
            &[&root],
            OffsetDateTime::parse("2026-11-26T12:30:00Z", &Rfc3339).unwrap(),
        )
        .unwrap();

        assert_eq!(
            body.networking.unwrap().nym_vpn_api_urls[0].url,
            "https://a.test/api/"
        );
    }

    #[test]
    fn test_verify_rejects_altered_or_stale_documents() {
        let (root, signed) = vector(VECTOR);
        let (outlives_root, outlives) = vector(OUTLIVES);
        let stranger = signed.delegation.key.clone();
        let mut tampered = signed.clone();
        tampered.payload = tampered.payload.replace("a.test", "other.test");

        let cases = [
            (
                "tampered payload",
                &tampered,
                "mainnet",
                root.as_str(),
                "2026-11-26T12:30:00Z",
                "payload signature",
            ),
            (
                "unknown root",
                &signed,
                "mainnet",
                stranger.as_str(),
                "2026-11-26T12:30:00Z",
                "known root",
            ),
            (
                "replayed after payload expiry",
                &signed,
                "mainnet",
                root.as_str(),
                "2026-11-29T13:00:00Z",
                "payload has expired",
            ),
            (
                "delegation expired",
                &signed,
                "mainnet",
                root.as_str(),
                "2027-01-02T00:00:00Z",
                "delegation has expired",
            ),
            (
                "other network",
                &signed,
                "sandbox",
                root.as_str(),
                "2026-11-26T12:30:00Z",
                "another network",
            ),
            (
                "issued in the future",
                &signed,
                "mainnet",
                root.as_str(),
                "2026-11-26T11:00:00Z",
                "issued in the future",
            ),
            (
                "payload outliving its delegation",
                &outlives,
                "mainnet",
                outlives_root.as_str(),
                "2026-11-26T12:30:00Z",
                "outlives its delegation",
            ),
        ];
        for (name, response, network, root, now, reason) in cases {
            match verify(
                response,
                network,
                &[root],
                OffsetDateTime::parse(now, &Rfc3339).unwrap(),
            ) {
                Err(Error::DiscoverySignature(got)) => {
                    assert!(got.contains(reason), "{name}: got '{got}'")
                }
                other => panic!("{name}: expected a signature error, got {other:?}"),
            }
        }
    }
}
