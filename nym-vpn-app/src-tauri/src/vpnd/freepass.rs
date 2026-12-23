use url::Url;

/// Extract a free pass code from user input: a bare code, or a nym.com link carrying one.
/// Shape check only, the API decides whether the code is valid
pub fn parse_code(input: &str) -> Option<String> {
    let input = input.trim();
    if is_code(input) {
        return Some(input.to_string());
    }

    // typed links often lack the scheme
    let url = if input.contains("://") {
        Url::parse(input)
    } else {
        Url::parse(&format!("https://{input}"))
    }
    .ok()?;
    if url.scheme() != "https"
        || !matches!(url.host_str(), Some("nym.com" | "www.nym.com"))
        || url.port().is_some()
        || !url.username().is_empty()
        || url.password().is_some()
    {
        return None;
    }

    let params = match url.path().trim_end_matches('/') {
        "/account/freepass" if url.fragment().is_none() => url.query(),
        "/download" => url.fragment(),
        _ => None,
    }?;
    params
        .split('&')
        .find_map(|param| param.strip_prefix("code="))
        .filter(|code| is_code(code))
        .map(str::to_string)
}

fn is_code(text: &str) -> bool {
    (4..=30).contains(&text.len()) && text.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_bare_codes_and_redemption_links() {
        for (input, expected) in [
            ("TESTCODE01", "TESTCODE01"),
            ("  abcd_1234 \n", "abcd_1234"),
            (
                "https://nym.com/account/freepass?code=TESTCODE01",
                "TESTCODE01",
            ),
            (
                "https://www.nym.com/account/freepass?code=TESTCODE01",
                "TESTCODE01",
            ),
            (
                "https://nym.com/account/freepass?utm_source=qr&code=TESTCODE01",
                "TESTCODE01",
            ),
            ("nym.com/account/freepass?code=TESTCODE01", "TESTCODE01"),
            (
                "https://nym.com/account/freepass/?code=TESTCODE01",
                "TESTCODE01",
            ),
            ("https://nym.com/download#code=TESTCODE01", "TESTCODE01"),
            ("nym.com/download#code=TESTCODE01", "TESTCODE01"),
            ("https://nym.com/download/#code=TESTCODE02", "TESTCODE02"),
            (
                "www.nym.com/download?utm_source=qr#code=TESTCODE01",
                "TESTCODE01",
            ),
        ] {
            assert_eq!(parse_code(input).as_deref(), Some(expected), "{input}");
        }
    }

    #[test]
    fn rejects_anything_else() {
        let too_long = "a".repeat(31);
        for input in [
            "",
            "abc",
            &too_long,
            "TEST-CODE",
            "http://nym.com/account/freepass?code=TESTCODE01",
            "https://nym.com.evil.example/account/freepass?code=TESTCODE01",
            "https://user@nym.com/account/freepass?code=TESTCODE01",
            "https://nym.com:8443/account/freepass?code=TESTCODE01",
            "https://nym.com/account/other?code=TESTCODE01",
            "https://nym.com/account/freepass?code=TESTCODE01#frag",
            "https://nym.com/account/freepass?code=TEST%2DCODE",
            "https://nym.com/account/freepass",
            "https://nym.com/download?code=TESTCODE01",
            "https://nym.com/download#code=TEST-CODE",
            "http://nym.com/download#code=TESTCODE01",
            "evil.example/download#code=TESTCODE01",
            "nym.com.evil.example/download#code=TESTCODE01",
            "https://nym.com/qr-pairing?pubkey=9Ez7Qw3hLk2sVtYpRbN4cJmA6uXfD8gH1iKoP5rStUvW",
        ] {
            assert_eq!(parse_code(input), None, "{input}");
        }
    }
}
