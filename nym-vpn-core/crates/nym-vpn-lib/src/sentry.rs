// Copyright 2024 - Nym Technologies SA <contact@nymtech.net>
// SPDX-License-Identifier: GPL-3.0-only

use nym_common::{redact_account_ids, redact_url_paths};
use sentry::{ClientInitGuard, protocol::Value};
use std::time::Duration;

/// Removes account IDs and URL paths (which carry account and device identifiers) from text
/// that is sent to Sentry.
fn scrub(text: &str) -> String {
    redact_account_ids(&redact_url_paths(text))
}

fn scrub_value(value: &mut Value) {
    match value {
        Value::String(s) => *s = scrub(s),
        Value::Array(items) => items.iter_mut().for_each(scrub_value),
        Value::Object(map) => map.values_mut().for_each(scrub_value),
        _ => {}
    }
}

fn scrub_breadcrumb(breadcrumb: &mut sentry::Breadcrumb) {
    if let Some(message) = &mut breadcrumb.message {
        *message = scrub(message);
    }
    breadcrumb.data.values_mut().for_each(scrub_value);
}

pub fn init_sentry() -> Option<ClientInitGuard> {
    let Some(dsn) = sentry_dsn() else {
        eprintln!("failed to init sentry: SENTRY_DSN is not set");
        return None;
    };

    let os_info = nym_platform_metadata::SysInfo::new();
    let opts = sentry::ClientOptions::new()
        .maybe_release(sentry::release_name!())
        .dsn(&dsn)
        .send_default_pii(false)
        .sample_rate(1.0)
        .traces_sample_rate(1.0)
        .shutdown_timeout(Duration::from_secs(2))
        .server_name("nym")
        .before_breadcrumb(|mut breadcrumb| {
            scrub_breadcrumb(&mut breadcrumb);
            Some(breadcrumb)
        })
        .before_send(|mut event| {
            if let Some(message) = &mut event.message {
                *message = scrub(message);
            }
            for exception in event.exception.values.iter_mut() {
                if let Some(value) = &mut exception.value {
                    *value = scrub(value);
                }
            }
            event
                .breadcrumbs
                .values
                .iter_mut()
                .for_each(scrub_breadcrumb);
            event.extra.values_mut().for_each(scrub_value);
            // sentry-tracing puts structured tracing fields into tags and into the
            // "Rust Tracing Fields" context.
            event.tags.values_mut().for_each(|tag| *tag = scrub(tag));
            for context in event.contexts.values_mut() {
                if let sentry::protocol::Context::Other(fields) = context {
                    fields.values_mut().for_each(scrub_value);
                }
            }
            Some(event)
        });

    println!("Sentry monitoring enabled");
    let guard = sentry::init(opts);
    sentry::configure_scope(|scope| {
        scope.set_tag("os_version", &os_info.os_version);
        if !os_info.extra.is_empty() {
            scope.set_tag("extra_metadata", os_info.extra.join(", "));
        }
        scope.set_user(Some(sentry::User {
            id: Some(os_info.hash_identifier()), // anonymized user identifier
            ip_address: None,
            ..Default::default()
        }));
    });

    Some(guard)
}

// Note: desktop and mobile apps use different env variable to access DSN
#[cfg(not(any(target_os = "android", target_os = "ios")))]
pub fn sentry_dsn() -> Option<String> {
    std::env::var("SENTRY_DSN")
        .ok()
        .or_else(|| option_env!("SENTRY_DSN").map(|s| s.to_string()))
}

#[cfg(any(target_os = "android", target_os = "ios"))]
pub fn sentry_dsn() -> Option<String> {
    std::env::var("VPNLIB_SENTRY_DSN")
        .ok()
        .or_else(|| option_env!("VPNLIB_SENTRY_DSN").map(|s| s.to_string()))
}

#[cfg(test)]
mod tests {
    use super::scrub;

    #[test]
    fn scrubs_url_paths_and_account_ids_but_keeps_ips() {
        assert_eq!(
            scrub(
                "request for https://192.0.2.1:8080/api/v1/account/n1qyzx7e6k0v8hkya2cdefghj0234567890xyzac failed, account n1qyzx7e6k0v8hkya2cdefghj0234567890xyzac, gateway 198.51.100.7:51822"
            ),
            "request for https://192.0.2.1:8080/<redacted> failed, account <account>, gateway 198.51.100.7:51822"
        );
    }
}
