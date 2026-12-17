use std::time::Duration;

use crate::error::VpnApiClientError;
use nym_http_api_client::{Client, ClientBuilder, FrontPolicy, Url, UserAgent, registry};
use nym_network_defaults::ApiUrl;

// Covers the connection and the handshake of one address. Pinned names resolve without a lookup.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
// A pooled connection skips the connect timeout, so this bounds each wait for the server's next bytes.
const READ_TIMEOUT: Duration = Duration::from_secs(10);

pub fn fronted_http_client(
    urls: Vec<Url>,
    user_agent: Option<UserAgent>,
    timeout: Option<Duration>,
) -> Result<Client, VpnApiClientError> {
    Ok(fronted_http_client_builder(urls, user_agent, timeout)?.build()?)
}

/// For a client that only reads: the address list is the only way through a blocked network, so
/// every request may use all of it. A client that writes is sent once.
pub fn fronted_read_only_http_client(
    urls: Vec<Url>,
    user_agent: Option<UserAgent>,
    timeout: Option<Duration>,
) -> Result<Client, VpnApiClientError> {
    let client = fronted_http_client(urls, user_agent, timeout)?;
    Ok(with_all_endpoints(client))
}

// One idempotent call can reach every plain address and, when fronting is configured, every
// front. `OnRetry` alternates the two pools, so that walk is twice the larger pool. The first
// send is not a retry. A plain 500 stays on the same address until the retries run out.
pub(crate) fn with_all_endpoints(mut client: Client) -> Client {
    let urls = client.base_urls();
    let plain = urls.len();
    let fronted: usize = urls
        .iter()
        .filter_map(|url| url.fronts())
        .map(|fronts| fronts.len())
        .sum();
    let attempts = if fronted > 0 {
        2 * plain.max(fronted)
    } else {
        plain
    };

    client.change_retry_limit(attempts.saturating_sub(1));
    client
}

pub fn fronted_http_client_builder(
    urls: Vec<Url>,
    user_agent: Option<UserAgent>,
    timeout: Option<Duration>,
) -> Result<ClientBuilder, VpnApiClientError> {
    let has_front = urls.iter().any(|url| url.has_front());

    let mut builder = ClientBuilder::new_with_urls(urls)?;

    // By default, HTTP client uses a singleton instance of reqwest client and hickory resolver.
    // This is not going to work in test environment since singletons are tied to single runtime and each test case uses a new runtime.
    if option_env!("CI_TESTING")
        .and_then(|s| <bool as std::str::FromStr>::from_str(s).ok())
        .unwrap_or_default()
    {
        builder = builder.no_hickory_dns();
    }

    if let Some(user_agent) = user_agent {
        builder = builder.with_user_agent(user_agent.clone());
    }

    if let Some(timeout) = timeout {
        builder = builder.with_timeout(timeout);
    }

    builder = builder.with_reqwest_builder(
        registry::default_builder()
            .connect_timeout(CONNECT_TIMEOUT)
            .read_timeout(READ_TIMEOUT),
    );

    if has_front {
        builder = builder.with_fronting(Some(FrontPolicy::OnRetry));
    }

    Ok(builder)
}

pub fn api_url_to_url(api_url: &ApiUrl) -> Result<Url, VpnApiClientError> {
    let url = parse_url(&api_url.url)?;

    let fronts: Option<Vec<url::Url>> = api_url
        .front_hosts
        .as_ref()
        .map(|hosts| {
            hosts
                .iter()
                .map(|host| parse_url(host))
                .collect::<Result<Vec<_>, _>>()
        })
        .transpose()?;

    let http_url = Url::new(url, fronts).map_err(|e| VpnApiClientError::InvalidUrl {
        url: api_url.url.clone(),
        reason: e.to_string(),
    })?;

    Ok(http_url)
}

pub fn api_urls_to_urls(api_urls: &[ApiUrl]) -> Result<Vec<Url>, VpnApiClientError> {
    api_urls
        .iter()
        .map(api_url_to_url)
        .collect::<Result<Vec<_>, _>>()
}

// Returns (url, Some(domain))
pub fn api_url_to_url_and_domain(
    api_url: &ApiUrl,
) -> Result<(Url, Option<String>), VpnApiClientError> {
    let url = parse_url(&api_url.url)?;

    // For URLs like "http://127.0.0.1:49675", `domain()` returns `None`.
    let domain = url.domain().map(|s| s.to_string());

    let fronts: Option<Vec<url::Url>> = api_url
        .front_hosts
        .as_ref()
        .map(|hosts| {
            hosts
                .iter()
                .map(|api_url| parse_url(api_url))
                .collect::<Result<Vec<_>, _>>()
        })
        .transpose()?;

    let http_url = Url::new(url, fronts).map_err(|e| VpnApiClientError::InvalidUrl {
        url: api_url.url.clone(),
        reason: e.to_string(),
    })?;

    Ok((http_url, domain))
}

fn parse_url(s: &str) -> Result<url::Url, VpnApiClientError> {
    match url::Url::parse(s) {
        Ok(url) => Ok(url),
        Err(_) => {
            let with_scheme = format!("https://{s}");
            url::Url::parse(&with_scheme).map_err(|e| VpnApiClientError::InvalidUrl {
                url: s.to_owned(),
                reason: e.to_string(),
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_api_url_to_url_domain() {
        let api_url = ApiUrl {
            url: "example.com/api".to_string(),
            front_hosts: Some(vec!["front1.com".to_string(), "front2.com".to_string()]),
        };
        let (url, domain) = api_url_to_url_and_domain(&api_url).unwrap();
        assert_eq!(url.as_str(), "https://example.com/api");
        assert_eq!(domain, Some("example.com".to_string()));
    }

    #[test]
    fn test_api_url_to_url_ipaddr() {
        let api_url = ApiUrl {
            url: "http://127.0.0.1:49675".to_string(),
            front_hosts: Some(vec!["front1.com".to_string(), "front2.com".to_string()]),
        };
        let (url, domain) = api_url_to_url_and_domain(&api_url).unwrap();
        assert_eq!(url.as_str(), "http://127.0.0.1:49675/");
        assert!(domain.is_none());
    }
}
