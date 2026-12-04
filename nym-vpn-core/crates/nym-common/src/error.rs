// Copyright 2016-2024 Mullvad VPN AB. All Rights Reserved.
// Copyright 2024 Nym Technologies SA <contact@nymtech.net>
// SPDX-License-Identifier: GPL-3.0-only

use std::{error::Error, fmt::Write};

/// Placeholder written in place of a redacted URL path and query.
pub const REDACTED_URL_PATH: &str = "/<redacted>";

/// Used to generate string representations of error chains.
///
/// The output is meant for logs and user-visible error strings, so the path and
/// query of every `http://` or `https://` URL in it are redacted (see
/// [redact_url_paths]). VPN API request URLs carry account and device
/// identifiers in their path, and HTTP client errors include the request URL.
pub trait ErrorExt {
    /// Creates a string representation of the entire error chain.
    fn display_chain(&self) -> String;

    /// Like [Self::display_chain] but with an extra message at the start of the chain.
    fn display_chain_with_msg<S: AsRef<str>>(&self, msg: S) -> String;

    /// The error and its sources on one line, separated by `": "`, for messages that
    /// are shown to users or embedded in other messages. URL paths are redacted as in
    /// [Self::display_chain].
    fn display_chain_inline(&self) -> String;
}

/// Replaces the path and query of every `http://` or `https://` URL in `input`
/// with [REDACTED_URL_PATH], keeping the scheme, host and port so that
/// endpoint problems can still be diagnosed from logs. Credentials in the
/// authority (`user:pass@`) are redacted too.
///
/// `https://nymvpn.com/api/v1/account/n1abc/device` becomes
/// `https://nymvpn.com/<redacted>`.
pub fn redact_url_paths(input: &str) -> String {
    const SCHEMES: [&str; 2] = ["https://", "http://"];
    // Characters that end a URL embedded in free text.
    let is_url_end = |c: char| c.is_whitespace() || matches!(c, ')' | '"' | '\'' | '>' | ']' | ',');

    let mut out = String::with_capacity(input.len());
    let mut rest = input;
    loop {
        let next = SCHEMES
            .iter()
            .filter_map(|scheme| rest.find(scheme).map(|pos| (pos, scheme.len())))
            .min_by_key(|(pos, _)| *pos);
        let Some((start, scheme_len)) = next else {
            out.push_str(rest);
            return out;
        };

        let after_scheme = &rest[start + scheme_len..];
        let url_len = after_scheme.find(is_url_end).unwrap_or(after_scheme.len());
        // Sentence punctuation right after a URL ("... for {url}: {source}") is not part of it.
        let url_body = after_scheme[..url_len].trim_end_matches([':', '.', ';']);
        let url_len = url_body.len();
        let authority_len = url_body.find(['/', '?', '#']).unwrap_or(url_body.len());
        let authority = &url_body[..authority_len];
        let tail = &url_body[authority_len..];

        out.push_str(&rest[..start + scheme_len]);
        // Credentials in the authority ("user:pass@host") are dropped as well.
        match authority.rsplit_once('@') {
            Some((_, host)) => {
                out.push_str("<redacted>@");
                out.push_str(host);
            }
            None => out.push_str(authority),
        }
        if !tail.is_empty() && tail != "/" {
            out.push_str(REDACTED_URL_PATH);
        } else {
            out.push_str(tail);
        }
        rest = &after_scheme[url_len..];
    }
}

/// Placeholder written in place of a redacted account ID.
pub const REDACTED_ACCOUNT_ID: &str = "<account>";

/// Replaces every Nym account ID (a bech32 address: `n1` followed by 38 characters of
/// the bech32 alphabet) in `input` with [REDACTED_ACCOUNT_ID].
///
/// Meant as a last line of defence for text that leaves the device, such as
/// error-report messages and breadcrumbs.
pub fn redact_account_ids(input: &str) -> String {
    const PREFIX: &str = "n1";
    const DATA_LEN: usize = 38;
    let is_bech32 =
        |b: u8| matches!(b, b'0' | b'2'..=b'9' | b'a' | b'c'..=b'h' | b'j'..=b'n' | b'p'..=b'z');
    let is_word = |b: u8| b.is_ascii_alphanumeric() || b == b'_';

    let bytes = input.as_bytes();
    let mut out = String::with_capacity(input.len());
    let mut copied = 0;
    let mut i = 0;
    while i + PREFIX.len() + DATA_LEN <= bytes.len() {
        let end = i + PREFIX.len() + DATA_LEN;
        let starts_word = i == 0 || !is_word(bytes[i - 1]);
        if starts_word
            && bytes[i..].starts_with(PREFIX.as_bytes())
            && bytes[i + PREFIX.len()..end].iter().all(|b| is_bech32(*b))
            && bytes.get(end).is_none_or(|b| !is_word(*b))
        {
            out.push_str(&input[copied..i]);
            out.push_str(REDACTED_ACCOUNT_ID);
            copied = end;
            i = end;
        } else {
            i += 1;
        }
    }
    out.push_str(&input[copied..]);
    out
}

impl<E: Error> ErrorExt for E {
    fn display_chain(&self) -> String {
        let mut s = format!("Error: {self}");
        let mut source = self.source();
        while let Some(error) = source {
            write!(&mut s, "\nCaused by: {error}").expect("formatting failed");
            source = error.source();
        }
        redact_url_paths(&s)
    }

    fn display_chain_with_msg<S: AsRef<str>>(&self, msg: S) -> String {
        let mut s = format!("Error: {}\nCaused by: {}", msg.as_ref(), self);
        let mut source = self.source();
        while let Some(error) = source {
            write!(&mut s, "\nCaused by: {error}").expect("formatting failed");
            source = error.source();
        }
        redact_url_paths(&s)
    }

    fn display_chain_inline(&self) -> String {
        let mut s = self.to_string();
        let mut source = self.source();
        while let Some(error) = source {
            write!(&mut s, ": {error}").expect("formatting failed");
            source = error.source();
        }
        redact_url_paths(&s)
    }
}

#[macro_export]
macro_rules! trace_err_chain {
    ($err:expr) => {
        ::tracing::error!("{}", $crate::ErrorExt::display_chain(&$err))
    };
    ($err:expr, $($args:tt)*) => {
        ::tracing::error!("{}", $crate::ErrorExt::display_chain_with_msg(&$err, ::std::format!($($args)*)))
    };
}

#[cfg(test)]
mod tests {
    use tracing_test::traced_test;

    use super::{ErrorExt, redact_account_ids, redact_url_paths};

    #[test]
    fn redacts_account_ids() {
        let id = "n1qyzx7e6k0v8hkya2cdefghj0234567890xyzac";
        assert_eq!(id.len(), 40);
        assert_eq!(
            redact_account_ids(&format!(
                "account_addr: \"{id}\", pubkey: \"{id}\" ünïcode {id}"
            )),
            "account_addr: \"<account>\", pubkey: \"<account>\" ünïcode <account>"
        );
    }

    #[test]
    fn keeps_text_that_only_resembles_an_account_id() {
        for text in [
            // too short, too long, embedded in a word, and non-bech32 characters (b, i, o, 1)
            "n1qyzx7e6k0v8hkya2cdefghj0234567890xyza",
            "n1qyzx7e6k0v8hkya2cdefghj0234567890xyzace",
            "xn1qyzx7e6k0v8hkya2cdefghj0234567890xyzac",
            "n1byzx7e6k0v8hkya2cdefghj0234567890xyzac",
            "nym_vpn_lib::tunnel_state_machine and n1 alone",
        ] {
            assert_eq!(redact_account_ids(text), text);
        }
    }

    #[test]
    fn redacts_url_path_and_query() {
        assert_eq!(
            redact_url_paths(
                "failed to send request for https://nymvpn.com/api/v1/account/n1abc/device?x=1: timeout"
            ),
            "failed to send request for https://nymvpn.com/<redacted>: timeout"
        );
    }

    #[test]
    fn redacts_url_credentials() {
        assert_eq!(
            redact_url_paths("proxy http://user:secret@proxy.example:8080 refused"),
            "proxy http://<redacted>@proxy.example:8080 refused"
        );
    }

    #[test]
    fn keeps_host_port_and_bare_urls() {
        assert_eq!(
            redact_url_paths("http://127.0.0.1:8080 and https://example.com/"),
            "http://127.0.0.1:8080 and https://example.com/"
        );
    }

    #[test]
    fn redacts_every_url_and_stops_at_delimiters() {
        assert_eq!(
            redact_url_paths("(https://a.example/x/y) 'http://b.example/z', no url here"),
            "(https://a.example/<redacted>) 'http://b.example/<redacted>', no url here"
        );
    }

    #[test]
    fn display_chain_inline_is_one_redacted_line() {
        #[derive(Debug)]
        struct Outer(std::io::Error);
        impl std::fmt::Display for Outer {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str("failed to check pairing")
            }
        }
        impl std::error::Error for Outer {
            fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
                Some(&self.0)
            }
        }

        let err = Outer(std::io::Error::other(
            "request for https://nymvpn.com/api/v1/account/n1abc failed",
        ));
        assert_eq!(
            err.display_chain_inline(),
            "failed to check pairing: request for https://nymvpn.com/<redacted> failed"
        );
    }

    #[test]
    fn display_chain_redacts_urls() {
        let err =
            std::io::Error::other("request for https://nymvpn.com/api/v1/account/n1abc failed");
        assert_eq!(
            err.display_chain(),
            "Error: request for https://nymvpn.com/<redacted> failed"
        );
    }

    use std::{io, path::PathBuf};

    #[test]
    #[traced_test]
    fn test_trace_err_chain() {
        trace_err_chain!(io::Error::other("file not found"));
        assert!(logs_contain("Error: file not found"));
    }

    #[test]
    #[traced_test]
    fn test_trace_err_chain_with_msg() {
        trace_err_chain!(io::Error::other("file not found"), "failed to open file");
        assert!(logs_contain("Error: failed to open file"));
        // todo: fix once it supports multiline messages
        // https://github.com/dbrgn/tracing-test/issues/48
        // assert!(logs_contain("Caused by: file not found"));
    }

    #[test]
    #[traced_test]
    fn test_trace_err_chain_with_msgfmt() {
        trace_err_chain!(
            io::Error::other("file not found"),
            "failed to open file: {}",
            PathBuf::from("test.txt").display()
        );
        assert!(logs_contain("Error: failed to open file: test.txt"));
        // todo: fix once it supports multiline messages
        // https://github.com/dbrgn/tracing-test/issues/48
        // assert!(logs_contain("Caused by: file not found"));
    }
}
