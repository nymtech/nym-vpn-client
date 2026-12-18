# nym-vpn-api-client

## Purpose

The `nym-vpn-api-client` crate is the typed HTTP client for the NymVPN backend API (`/public/v1/...`). It builds a domain-fronting-capable HTTP client from one or more API URLs, signs account and device JWTs for authorised account, device, zk-nym, free-pass, subscription and usage endpoints, fetches the public gateway directory, well-known network discovery documents, health, geo-IP and zk-nym ticketbook material, and tracks the clock skew between the device and the API server so that JWT timestamps stay valid when the local clock is wrong. It also exposes URL-to-socket-address resolution helpers, the request/response data types, and the account/device signing primitives consumed directly by `nym-gateway-directory`, `nym-vpn-account-controller`, `nym-vpn-network-config`, `nym-vpn-credential-fetcher`, `nym-vpn-lib`, `nym-vpn-lib-types`, `nym-vpn-lib-uniffi`, `nym-diagnostic` and the `test-manager` crate.

## Requirements

### Requirement: NYM-VPN-REQ-00150 — The client is constructed over a fronting-aware HTTP client with a fixed timeout
The system SHALL construct a `VpnApiClient` from a non-empty list of `Url`s and an optional `UserAgent` by building a `nym_http_api_client::Client` through `fronted_http_client` with a 30 second request timeout, SHALL enable the `FrontPolicy::OnRetry` domain-fronting policy only when at least one supplied URL carries front hosts, SHALL create a `SkewManager` whose remote time provider reads the API health endpoint over that same client, SHALL offer `health_endpoint_time_provider` to build that provider over a dedicated client so a `SkewManager` can be shared before any `VpnApiClient` exists, SHALL (behind the default `network-defaults` feature) build from `NymNetworkDetails` via `from_network`, and SHALL wrap any HTTP client construction failure in `VpnApiClientError::CreateVpnApiClient`.
- **Implementation**: `VpnApiClient::nym-vpn-core/crates/nym-vpn-api-client/src/client.rs`
- **Implementation**: `VpnApiClient.new::nym-vpn-core/crates/nym-vpn-api-client/src/client.rs`
- **Implementation**: `VpnApiClient.from_network::nym-vpn-core/crates/nym-vpn-api-client/src/client.rs`
- **Implementation**: `VpnApiClient.health_endpoint_time_provider::nym-vpn-core/crates/nym-vpn-api-client/src/client.rs`
- **Implementation**: `VpnApiClient.with_skew_manager::nym-vpn-core/crates/nym-vpn-api-client/src/client.rs`
- **Implementation**: `VpnApiClient.current_url::nym-vpn-core/crates/nym-vpn-api-client/src/client.rs`
- **Implementation**: `fronted_http_client::nym-vpn-core/crates/nym-vpn-api-client/src/fronted_http_client.rs`
- **Implementation**: `fronted_http_client_builder::nym-vpn-core/crates/nym-vpn-api-client/src/fronted_http_client.rs`

#### Scenario: NYM-VPN-SCE-00515 — URLs without fronts
- **WHEN** `VpnApiClient::new` is called with URLs none of which has front hosts
- **THEN** the underlying client is built without a fronting policy and `current_url()` returns the URL currently selected by the HTTP client

#### Scenario: NYM-VPN-SCE-00516 — At least one URL has fronts
- **WHEN** `VpnApiClient::new` is called and any URL has front hosts
- **THEN** the underlying client is built with `FrontPolicy::OnRetry` so fronts are used only after a direct attempt fails

#### Scenario: NYM-VPN-SCE-00517 — Shared skew manager is injected
- **WHEN** `with_skew_manager` is called with an externally constructed `SkewManager`
- **THEN** the client discards its own skew manager and all subsequent authorised requests read and update the shared skew cache

#### Scenario: NYM-VPN-SCE-00518 — Network details lack VPN API URLs
- **WHEN** `from_network` is called with `NymNetworkDetails` whose `nym_vpn_api_urls` is `None`
- **THEN** construction fails with `VpnApiClientError::CreateVpnApiClient` wrapping a generic request failure

### Requirement: NYM-VPN-REQ-00151 — Network API URL descriptors are converted to HTTP client URLs
The system SHALL convert an `ApiUrl` (a URL string plus optional front host strings) into a `nym_http_api_client::Url`, SHALL prepend `https://` to any string that does not parse as an absolute URL, SHALL return `VpnApiClientError::InvalidUrl` naming the offending string and carrying the text of the underlying parse or URL-construction error as its reason when parsing still fails, and SHALL convert a slice of `ApiUrl`s by applying the same rule to each element and failing on the first error.
- **Implementation**: `api_url_to_url::nym-vpn-core/crates/nym-vpn-api-client/src/fronted_http_client.rs`
- **Implementation**: `api_urls_to_urls::nym-vpn-core/crates/nym-vpn-api-client/src/fronted_http_client.rs`
- **Implementation**: `api_url_to_url_and_domain::nym-vpn-core/crates/nym-vpn-api-client/src/fronted_http_client.rs`

#### Scenario: NYM-VPN-SCE-00519 — Scheme-less URL with fronts
- **WHEN** an `ApiUrl` with url `example.com/api` and front hosts `front1.com`, `front2.com` is converted
- **THEN** the result URL is `https://example.com/api` with two `https://` front URLs, and the reported domain is `example.com`

#### Scenario: NYM-VPN-SCE-00520 — IP-literal URL
- **WHEN** an `ApiUrl` with url `http://127.0.0.1:49675` is converted with `api_url_to_url_and_domain`
- **THEN** the result URL is `http://127.0.0.1:49675/` and the domain is `None`

#### Scenario: NYM-VPN-SCE-00521 — Unparseable URL
- **WHEN** an `ApiUrl` whose url string cannot be parsed even after prepending `https://` is converted
- **THEN** the call returns `VpnApiClientError::InvalidUrl { url, reason }` carrying the original string and the text of the parse error

### Requirement: NYM-VPN-REQ-00152 — Authorised requests carry account and device JWTs and are retried once after time synchronisation
The system SHALL send account-scoped requests with an `Authorization: Bearer <account JWT>` header, SHALL add an `x-device-authorization: Bearer <device JWT>` header when a `Device` is supplied, SHALL compute the JWT `iat` from the skew-corrected remote time when the cached skew is significant and from the device clock otherwise, and, when the response is an `EndpointFailure` whose error text contains `jwt` (case-insensitive), SHALL re-synchronise time and retry the identical request exactly once, returning the retry result only if it succeeds and the original error otherwise.
- **Implementation**: `VpnApiClient.get_account::nym-vpn-core/crates/nym-vpn-api-client/src/client.rs`
- **Implementation**: `VpnApiClient.get_devices::nym-vpn-core/crates/nym-vpn-api-client/src/client.rs`
- **Implementation**: `VpnApiClient.get_active_devices::nym-vpn-core/crates/nym-vpn-api-client/src/client.rs`
- **Implementation**: `VpnApiClient.get_usage::nym-vpn-core/crates/nym-vpn-api-client/src/client.rs`
- **Implementation**: `VpnApiClient.create_subscription::nym-vpn-core/crates/nym-vpn-api-client/src/client.rs`
- **Implementation**: `VpnApiClient.get_authorized::nym-vpn-core/crates/nym-vpn-api-client/src/client.rs`
- **Implementation**: `VpnApiClient.post_authorized::nym-vpn-core/crates/nym-vpn-api-client/src/client.rs`
- **Implementation**: `VpnApiClient.patch_authorized::nym-vpn-core/crates/nym-vpn-api-client/src/client.rs`
- **Implementation**: `VpnApiClient.delete_authorized::nym-vpn-core/crates/nym-vpn-api-client/src/client.rs`
- **Implementation**: `VpnApiClient.remote_time_for_retry::nym-vpn-core/crates/nym-vpn-api-client/src/client.rs`
- **Implementation**: `jwt_error::nym-vpn-core/crates/nym-vpn-api-client/src/client.rs`
- **Implementation**: `parse_date_header::nym-vpn-core/crates/nym-vpn-api-client/src/client.rs`
- **Implementation**: `SkewManager.sync_with_response_timestamp::nym-vpn-core/crates/nym-vpn-api-client/src/skew_manager.rs`

#### Scenario: NYM-VPN-SCE-00522 — Account-only request
- **WHEN** `get_account`, `get_devices`, `get_active_devices`, `get_usage` or `get_subscriptions` is called
- **THEN** a GET to `/public/v1/account/<account id>[/device[/active]|/usage|/subscription]` is sent with only the account bearer token

#### Scenario: NYM-VPN-SCE-00523 — Device-scoped request
- **WHEN** `register_device`, `update_device`, `get_device_zk_nyms`, `request_zk_nym` or `get_account_summary_with_device` is called with a `Device`
- **THEN** the request additionally carries `x-device-authorization: Bearer <device JWT>` signed by the device key pair

#### Scenario: NYM-VPN-SCE-00524 — JWT rejected and Date header present
- **WHEN** the first attempt fails with an `EndpointFailure` mentioning `jwt`, the response has a parseable RFC 2822 `Date` header, and the device-clock request duration is between 0 and 30 seconds inclusive
- **THEN** the skew is derived from that header without any additional network request and the request is retried once with the recomputed JWT

#### Scenario: NYM-VPN-SCE-00525 — JWT rejected and Date header missing or malformed
- **WHEN** the first attempt fails with a `jwt` error and the `Date` header is absent, unparseable, or the request duration is negative or exceeds 30 seconds
- **THEN** the client calls `SkewManager::sync_with_remote_time`, which reuses an unexpired cached skew or otherwise measures remote time via the health endpoint, and retries once; if remote time cannot be obtained the original error is returned without retry

#### Scenario: NYM-VPN-SCE-00526 — Retry also fails
- **WHEN** the single retry after time synchronisation also fails
- **THEN** the error from the first attempt, not the retry, is returned to the caller

### Requirement: NYM-VPN-REQ-00153 — Public directory and discovery endpoints are fetched without authentication
The system SHALL fetch gateway lists and country lists from `/public/v1/directory/gateways[/entry|/exit][/countries]`, SHALL pass minimum-performance query parameters from `GatewayMinPerformance` (defaulting when `None`), SHALL add `show_vpn_only=true` for WireGuard (`GatewayType::Wg`) lookups, SHALL fetch `/public/v1/health`, `/public/v1/.wellknown/envs.json`, `/public/v1/.wellknown/<network>/discovery.json`, `/public/v1/.wellknown/current-env.json` and `/public/v1/geo/ip` without bearer tokens, and SHALL retry gateway, health and zk-nym ticketbook GETs with a constant back-off while well-known and geo-IP GETs are attempted once.
- **Implementation**: `VpnApiClient.get_health::nym-vpn-core/crates/nym-vpn-api-client/src/client.rs`
- **Implementation**: `VpnApiClient.get_wellknown_envs::nym-vpn-core/crates/nym-vpn-api-client/src/client.rs`
- **Implementation**: `VpnApiClient.get_wellknown_current_env::nym-vpn-core/crates/nym-vpn-api-client/src/client.rs`
- **Implementation**: `VpnApiClient.get_geo_ip::nym-vpn-core/crates/nym-vpn-api-client/src/client.rs`
- **Implementation**: `NymVpnHealthResponse::nym-vpn-core/crates/nym-vpn-api-client/src/response.rs`
- **Implementation**: `VpnApiClient.get_gateways_by_type::nym-vpn-core/crates/nym-vpn-api-client/src/client.rs`
- **Implementation**: `VpnApiClient.get_gateway_countries_by_type::nym-vpn-core/crates/nym-vpn-api-client/src/client.rs`
- **Implementation**: `VpnApiClient.get_vpn_gateways::nym-vpn-core/crates/nym-vpn-api-client/src/client.rs`
- **Implementation**: `VpnApiClient.get_entry_gateways::nym-vpn-core/crates/nym-vpn-api-client/src/client.rs`
- **Implementation**: `VpnApiClient.get_exit_gateways::nym-vpn-core/crates/nym-vpn-api-client/src/client.rs`
- **Implementation**: `VpnApiClient.get_wellknown_discovery::nym-vpn-core/crates/nym-vpn-api-client/src/client.rs`
- **Implementation**: `VpnApiClient.get_directory_zk_nyms_ticketbook_aggregated_expiration_date_signatures::nym-vpn-core/crates/nym-vpn-api-client/src/client.rs`
- **Implementation**: `VpnApiClient.get_json_with_retry::nym-vpn-core/crates/nym-vpn-api-client/src/client.rs`
- **Implementation**: `GatewayMinPerformance::nym-vpn-core/crates/nym-vpn-api-client/src/types/gateway.rs`

#### Scenario: NYM-VPN-SCE-00527 — Gateways by type
- **WHEN** `get_gateways_by_type` is called with `GatewayType::MixnetEntry`, `GatewayType::MixnetExit` or `GatewayType::Wg`
- **THEN** the request goes to `/directory/gateways/entry`, `/directory/gateways/exit` or `/directory/gateways?show_vpn_only=true` respectively and any failure is converted from the HTTP client error via `VpnApiClientError::from`

#### Scenario: NYM-VPN-SCE-00528 — Health check
- **WHEN** `get_health` is called and the server responds with `{"status": ..., "timestampUtc": <RFC 3339>}`
- **THEN** the response is decoded into `NymVpnHealthResponse` with `timestamp_utc` parsed as an `OffsetDateTime`

#### Scenario: NYM-VPN-SCE-00529 — Registered networks
- **WHEN** `get_wellknown_envs` is called
- **THEN** the body of `/public/v1/.wellknown/envs.json` is decoded into a `HashSet<String>` of network names, with failures converted from the HTTP client error via `VpnApiClientError::from`

#### Scenario: NYM-VPN-SCE-00530 — Ticketbook material for an epoch
- **WHEN** `get_directory_zk_nyms_ticketbook_aggregated_expiration_date_signatures` is called with an epoch id and a `Date`
- **THEN** the query carries `epoch-id=<id>` and `expiration-date=<YYYY-MM-DD>` and the response type comes from `nym_credential_proxy_requests`

### Requirement: NYM-VPN-REQ-00154 — Account registration and linking build platform-specific request bodies
The system SHALL register an account by POSTing, without bearer tokens and with constant-back-off retry, to `/public/v1/account/apple` or `/public/v1/account/android` a body holding the account address, base58 public key, base64url self-signature over the account id and an `AccountKind` of `privy_secp256k1` when the account is in Privy mode and `user_generated_secp256k1` otherwise, SHALL include `purchase_token` only for Android and omit it from the serialised body when `None`, SHALL report registration failure by converting the underlying HTTP client error into `VpnApiClientError` via `VpnApiClientError::from`, and SHALL link a secondary account by hex-signing the JSON `{"canonical_account_addr":"<id>","public_key_base58":"<pubkey>"}` with the linked account's key and POSTing a `LinkAccountRequestBody` of kind `privy_secp256k1` with the caller's label to `/public/v1/account/<id>/auth-method` under the account JWT, logging and reporting failure by converting the underlying HTTP client error into `VpnApiClientError` via `VpnApiClientError::from`.
- **Implementation**: `AccountKind::nym-vpn-core/crates/nym-vpn-api-client/src/request.rs`
- **Implementation**: `CreateAndroidAccountRequestBody::nym-vpn-core/crates/nym-vpn-api-client/src/request.rs`
- **Implementation**: `CreateAppleAccountRequestBody::nym-vpn-core/crates/nym-vpn-api-client/src/request.rs`
- **Implementation**: `LinkAccountRequestBody::nym-vpn-core/crates/nym-vpn-api-client/src/request.rs`
- **Implementation**: `NymVpnRegisterAccountResponse::nym-vpn-core/crates/nym-vpn-api-client/src/response.rs`
- **Implementation**: `VpnApiClient.register_account::nym-vpn-core/crates/nym-vpn-api-client/src/client.rs`
- **Implementation**: `VpnApiClient.post_account::nym-vpn-core/crates/nym-vpn-api-client/src/client.rs`
- **Implementation**: `VpnApiClient.link_account::nym-vpn-core/crates/nym-vpn-api-client/src/client.rs`

#### Scenario: NYM-VPN-SCE-00531 — Android registration with purchase token
- **WHEN** `register_account` is called with `Platform::Android { purchase_token: Some(token) }`
- **THEN** the JSON body sent to `/account/android` includes `purchase_token`, and when the token is `None` the field is omitted from the serialised body

#### Scenario: NYM-VPN-SCE-00532 — Apple registration
- **WHEN** `register_account` is called with `Platform::Apple`
- **THEN** a `CreateAppleAccountRequestBody` without any purchase token is POSTed to `/account/apple` and the response decodes to `NymVpnRegisterAccountResponse` whose status is `active`

#### Scenario: NYM-VPN-SCE-00533 — Linking fails to sign
- **WHEN** `link_account` cannot produce a signature with the linked account
- **THEN** the call returns `VpnApiClientError::AccountError` without sending a request

### Requirement: NYM-VPN-REQ-00155 — Device lifecycle operations use PATCH for status changes and removal
The system SHALL register a device by POSTing its base58 identity key and base64 self-signature to `/public/v1/account/<id>/device`, SHALL change a device status via PATCH with an `UpdateDeviceRequestBody` whose status serialises as `active`, `inactive` or `delete_me`, and SHALL implement `delete_device` as a PATCH to `delete_me` rather than an HTTP DELETE, while zk-nym download confirmation SHALL use HTTP DELETE on `/device/<key>/zknym/<id>`.
- **Implementation**: `RegisterDeviceRequestBody::nym-vpn-core/crates/nym-vpn-api-client/src/request.rs`
- **Implementation**: `UpdateDeviceRequestBody::nym-vpn-core/crates/nym-vpn-api-client/src/request.rs`
- **Implementation**: `UpdateDeviceRequestStatus::nym-vpn-core/crates/nym-vpn-api-client/src/request.rs`
- **Implementation**: `NymVpnDevice::nym-vpn-core/crates/nym-vpn-api-client/src/response.rs`
- **Implementation**: `NymVpnDevicesResponse::nym-vpn-core/crates/nym-vpn-api-client/src/response.rs`
- **Implementation**: `VpnApiClient.register_device::nym-vpn-core/crates/nym-vpn-api-client/src/client.rs`
- **Implementation**: `VpnApiClient.update_device::nym-vpn-core/crates/nym-vpn-api-client/src/client.rs`
- **Implementation**: `VpnApiClient.delete_device::nym-vpn-core/crates/nym-vpn-api-client/src/client.rs`
- **Implementation**: `VpnApiClient.request_zk_nym::nym-vpn-core/crates/nym-vpn-api-client/src/client.rs`
- **Implementation**: `VpnApiClient.confirm_zk_nym_download_by_id::nym-vpn-core/crates/nym-vpn-api-client/src/client.rs`
- **Implementation**: `RequestZkNymRequestBody::nym-vpn-core/crates/nym-vpn-api-client/src/request.rs`

#### Scenario: NYM-VPN-SCE-00534 — Deleting a device
- **WHEN** `delete_device` is called with an account and a device identity key string
- **THEN** a PATCH with body `{"status":"delete_me"}` is sent to `/account/<id>/device/<key>` using only the account JWT, and a failure is reported as the HTTP client error converted via `VpnApiClientError::from`

#### Scenario: NYM-VPN-SCE-00535 — Requesting a zk-nym
- **WHEN** `request_zk_nym` is called with withdrawal request, ecash public key, expiration date and ticketbook type
- **THEN** the POST body to `/device/<key>/zknym` sets `epochAware: true` and the response decodes to `NymVpnZkNymPost`

#### Scenario: NYM-VPN-SCE-00536 — Confirming a zk-nym download
- **WHEN** `confirm_zk_nym_download_by_id` is called
- **THEN** an HTTP DELETE is sent to `/account/<id>/device/<key>/zknym/<zknym id>` with both account and device JWTs and the response is a `StatusOk`

### Requirement: NYM-VPN-REQ-00156 — Clock skew against the API server is cached, refreshed and invalidated
The system SHALL cache the skew (local time minus remote time) in a `SkewManager` for 4 hours, SHALL serialise concurrent cold-cache refreshes so only one remote time request is made, SHALL measure remote time with an initial attempt plus up to two retries, sleeping 1 second only after an attempt whose request duration is negative or exceeds 30 seconds, and SHALL return `VpnApiClientError::TimeTravelTooMuch` when every attempt was rejected for duration and otherwise the last provider error, SHALL evict the cached skew when elapsed wall-clock time and elapsed monotonic time between two reads differ by more than 5 seconds, SHALL expose synchronous, non-blocking `cached_skew` and `cached_skew_corrected_time` accessors that fall back to the device clock, and SHALL let `force_resync` bypass an unexpired cache.
- **Implementation**: `SkewManager::nym-vpn-core/crates/nym-vpn-api-client/src/skew_manager.rs`
- **Implementation**: `SkewManager.new::nym-vpn-core/crates/nym-vpn-api-client/src/skew_manager.rs`
- **Implementation**: `SkewManager.current_remote_time::nym-vpn-core/crates/nym-vpn-api-client/src/skew_manager.rs`
- **Implementation**: `SkewManager.sync_with_remote_time::nym-vpn-core/crates/nym-vpn-api-client/src/skew_manager.rs`
- **Implementation**: `SkewManager.force_resync::nym-vpn-core/crates/nym-vpn-api-client/src/skew_manager.rs`
- **Implementation**: `SkewManager.get_remote_time::nym-vpn-core/crates/nym-vpn-api-client/src/skew_manager.rs`
- **Implementation**: `SkewManager.device_time::nym-vpn-core/crates/nym-vpn-api-client/src/skew_manager.rs`
- **Implementation**: `SkewManager.cached_skew_corrected_time::nym-vpn-core/crates/nym-vpn-api-client/src/skew_manager.rs`
- **Implementation**: `SkewManager.cached_skew::nym-vpn-core/crates/nym-vpn-api-client/src/skew_manager.rs`
- **Implementation**: `VpnApiClient.get_remote_time::nym-vpn-core/crates/nym-vpn-api-client/src/client.rs`
- **Implementation**: `SkewManager.new_for_testing::nym-vpn-core/crates/nym-vpn-api-client/src/skew_manager.rs`
- **Implementation**: `DeviceTimeProvider::nym-vpn-core/crates/nym-vpn-api-client/src/skew_manager.rs`
- **Implementation**: `RemoteTimeProvider::nym-vpn-core/crates/nym-vpn-api-client/src/skew_manager.rs`

#### Scenario: NYM-VPN-SCE-00537 — Concurrent lookups on a cold cache
- **WHEN** several `current_remote_time` calls race against an empty cache
- **THEN** exactly one `request_remote_time` call is made and all callers receive a result derived from that single measurement

#### Scenario: NYM-VPN-SCE-00538 — Skew is negligible
- **WHEN** the measured remote time differs from the device time by an amount classed as `AlmostSame` or `AcceptableSynced`
- **THEN** the skew is still cached, but `current_remote_time` and `sync_with_remote_time` return `None` so JWTs use the device clock

#### Scenario: NYM-VPN-SCE-00539 — Skew is significant
- **WHEN** the measured skew is classed as `NotSynced` (for example the device clock is 2 hours ahead)
- **THEN** `current_remote_time` returns `Some(VpnApiTime)` and a warning is logged that remote time will be used for JWTs

#### Scenario: NYM-VPN-SCE-00540 — Device sleeps or clock jumps during measurement
- **WHEN** every attempt of `get_remote_time` observes a negative request duration or one longer than 30 seconds
- **THEN** after the initial attempt and two retries the call returns `VpnApiClientError::TimeTravelTooMuch`

#### Scenario: NYM-VPN-SCE-00541 — System clock is stepped
- **WHEN** two successive `cached_skew` reads observe the wall clock moving by an hour while almost no monotonic time elapsed
- **THEN** the cached skew is invalidated and `cached_skew` returns `None` without contacting the remote time provider

### Requirement: NYM-VPN-REQ-00157 — JWTs are signed in the NymVPN-specific ES256K or ECDSA format
The system SHALL produce a three-part base64url JWT whose header is `{"alg":"ES256K","typ":"JWT"}` for a secp256k1 wallet and `{"alg":"ECDSA","typ":"JWT"}` for an ed25519 key pair, whose payload has `iat` set to the supplied Unix time, `exp` fixed at 30, `sub` set to the Cosmos account address (secp256k1) or the base58 device public key (ed25519), and `pubkey` set to the base58 account public key only for secp256k1, and SHALL sign the `header.payload` string directly for secp256k1 and its SHA-256 digest for ed25519, matching the JavaScript reference implementation byte for byte.
- **Implementation**: `Jwt::nym-vpn-core/crates/nym-vpn-api-client/src/jwt.rs`
- **Implementation**: `JwtHeader::nym-vpn-core/crates/nym-vpn-api-client/src/jwt.rs`
- **Implementation**: `JwtPayload::nym-vpn-core/crates/nym-vpn-api-client/src/jwt.rs`
- **Implementation**: `Jwt.new_secp256k1_with_now::nym-vpn-core/crates/nym-vpn-api-client/src/jwt.rs`
- **Implementation**: `Jwt.new_secp256k1_synced::nym-vpn-core/crates/nym-vpn-api-client/src/jwt.rs`
- **Implementation**: `Jwt.new_ecdsa_with_now::nym-vpn-core/crates/nym-vpn-api-client/src/jwt.rs`
- **Implementation**: `Jwt.new_ecdsa_synced::nym-vpn-core/crates/nym-vpn-api-client/src/jwt.rs`

#### Scenario: NYM-VPN-SCE-00542 — Account JWT at a fixed time
- **WHEN** `Jwt::new_secp256k1_with_now` is called with the reference test wallet and `now = 1722535718`
- **THEN** the header, payload and signature segments equal the recorded JavaScript snapshot `eyJhbGciOiJFUzI1NksiLCJ0eXAiOiJKV1QifQ.eyJleHAiOjMwLCJpYXQiOjE3MjI1MzU3MTgsInB1YmtleSI6...`

#### Scenario: NYM-VPN-SCE-00543 — Device JWT omits pubkey
- **WHEN** `Jwt::new_ecdsa_with_now` is called with an ed25519 key pair
- **THEN** the serialised payload contains `exp`, `iat` and `sub` but no `pubkey` field

#### Scenario: NYM-VPN-SCE-00544 — JWT issued with synchronised time
- **WHEN** `new_secp256k1_synced` or `new_ecdsa_synced` is called with a `VpnApiTime`
- **THEN** `iat` is the estimated remote Unix time rather than the device clock

### Requirement: NYM-VPN-REQ-00158 — URLs are resolved to socket addresses limited to one IPv4 and one IPv6 address
The system SHALL resolve the host of a URL through `HickoryDnsResolver` and pair the returned IPs with the URL's explicit or scheme-default port. It SHALL return `VpnApiClientError::InvalidUrl` with a reason of "missing port" or "missing hostname" when the URL has no known port or no host. It SHALL return `VpnApiClientError::InvalidUrl` with the parse error as reason when a string does not parse as a URL. It SHALL return `VpnApiClientError::DnsResolution` whose `failures` hold a `DnsResolutionFailure` naming the hostname when resolution fails. It SHALL prepend `https://` to a bare domain. It SHALL return at most the first IPv4 and the first IPv6 address in resolver order, IPv4 first.
- **Implementation**: `url_to_socket_addr::nym-vpn-core/crates/nym-vpn-api-client/src/resolve_host.rs`
- **Implementation**: `str_to_socket_addr::nym-vpn-core/crates/nym-vpn-api-client/src/resolve_host.rs`
- **Implementation**: `domain_to_socket_addr::nym-vpn-core/crates/nym-vpn-api-client/src/resolve_host.rs`

#### Scenario: NYM-VPN-SCE-00545 — Limited resolution
- **WHEN** `str_to_socket_addr("https://microsoft.com")` is called
- **THEN** the result holds exactly one IPv4 and one IPv6 socket address, both on port 443

#### Scenario: NYM-VPN-SCE-00546 — Bare domain
- **WHEN** `domain_to_socket_addr("example.com")` is called
- **THEN** the domain is treated as `https://example.com` and resolved on port 443

#### Scenario: NYM-VPN-SCE-00547 — Resolution fails
- **WHEN** the DNS resolver returns an error for the hostname
- **THEN** the call returns `VpnApiClientError::DnsResolution { failures }` where `failures` holds one `DnsResolutionFailure { hostname, source }`

### Requirement: NYM-VPN-REQ-00159 — Errors wrap the HTTP failure and expose structured backend errors
The system SHALL report every endpoint HTTP failure as the single `VpnApiClientError::HttpClient` variant, which boxes the underlying `HttpClientError` and is built from it by a `From<HttpClientError>` conversion. The system SHALL expose that inner error through `http_client_error()`. The system SHALL convert an `EndpointFailure` whose body is JSON of the form `{"message", "messageId", "codeReferenceId", "status"}` into a `NymErrorResponse` via `TryFrom<VpnApiClientError>`, returning the original error when no structured body is present. The system SHALL publish the backend code identifiers `UNREGISTER_NON_EXISTENT_DEVICE_CODE_ID`, `FAIR_USAGE_DEPLETED_CODE_ID` and `UPSTREAM_UNAVAILABLE_CODE_ID` as constants for callers to match on.
- **Implementation**: `VpnApiClientError::nym-vpn-core/crates/nym-vpn-api-client/src/error.rs`
- **Implementation**: `VpnApiClientError.http_client_error::nym-vpn-core/crates/nym-vpn-api-client/src/error.rs`
- **Implementation**: `NymErrorResponse::nym-vpn-core/crates/nym-vpn-api-client/src/response.rs`
- **Implementation**: `extract_error_response::nym-vpn-core/crates/nym-vpn-api-client/src/response.rs`

#### Scenario: NYM-VPN-SCE-00548 — Structured backend error
- **WHEN** a request fails with an `EndpointFailure` whose body parses as `NymErrorResponse`
- **THEN** `NymErrorResponse::try_from(err)` returns `Ok` with `message` and `status` populated and `message_id`/`code_reference_id` set when present in the body

#### Scenario: NYM-VPN-SCE-00549 — Non-HTTP error
- **WHEN** `http_client_error()` is called on `VpnApiClientError::TimeTravelTooMuch` or `InvalidUrl`
- **THEN** it returns `None` and `NymErrorResponse::try_from` returns `Err` with the original error

#### Scenario: NYM-VPN-SCE-00550 — Fair usage depleted
- **WHEN** a zk-nym request fails and the structured error's `code_reference_id` equals `FAIR_USAGE_DEPLETED_CODE_ID`
- **THEN** callers can tell the depleted-allowance condition apart from other zk-nym request failures by comparing against the exported constant

### Requirement: NYM-VPN-REQ-00160 — Account summary and gateway response types derive client-facing state
The system SHALL decode camelCase account summary JSON into `NymVpnAccountSummaryResponse` (with `fairUsage.usedGB`, `fairUsage.limitGB` and an optional `dataUnavailable` flag defaulting to false), SHALL flatten it with an optional `activeDevice` into `NymVpnAccountSummaryWithDeviceResponse` whose helpers report account activity, subscription activity, pending subscription, bandwidth limit, used bandwidth and remaining devices, SHALL decode unknown subscription kinds into `NymVpnSubscriptionKind::Other(String)`, and SHALL classify a directory gateway as fully operational only when its last probe is under 60 minutes old and the probe outcome shows connectivity and routing for the requested role.
- **Implementation**: `NymVpnAccountSummaryResponse::nym-vpn-core/crates/nym-vpn-api-client/src/response.rs`
- **Implementation**: `NymVpnAccountSummaryWithDeviceResponse::nym-vpn-core/crates/nym-vpn-api-client/src/response.rs`
- **Implementation**: `NymVpnAccountSummaryWithDeviceResponse.account_active::nym-vpn-core/crates/nym-vpn-api-client/src/response.rs`
- **Implementation**: `NymVpnAccountSummaryWithDeviceResponse.subscription_pending::nym-vpn-core/crates/nym-vpn-api-client/src/response.rs`
- **Implementation**: `NymVpnAccountSummaryWithDeviceResponse.remaining_devices::nym-vpn-core/crates/nym-vpn-api-client/src/response.rs`
- **Implementation**: `NymVpnAccountSummaryFairUsage::nym-vpn-core/crates/nym-vpn-api-client/src/response.rs`
- **Implementation**: `NymVpnAccountSummarySubscription::nym-vpn-core/crates/nym-vpn-api-client/src/response.rs`
- **Implementation**: `NymVpnAccountStatusResponse::nym-vpn-core/crates/nym-vpn-api-client/src/response.rs`
- **Implementation**: `NetworkCompatibility::nym-vpn-core/crates/nym-vpn-api-client/src/network_compatibility.rs`
- **Implementation**: `NymVpnSubscriptionKind::nym-vpn-core/crates/nym-vpn-api-client/src/response.rs`
- **Implementation**: `NymDirectoryGateway.is_fully_operational_entry::nym-vpn-core/crates/nym-vpn-api-client/src/response.rs`
- **Implementation**: `NymDirectoryGateway.is_fully_operational_exit::nym-vpn-core/crates/nym-vpn-api-client/src/response.rs`
- **Implementation**: `Probe.is_recently_updated::nym-vpn-core/crates/nym-vpn-api-client/src/response.rs`
- **Implementation**: `ProbeOutcome.is_fully_operational_exit::nym-vpn-core/crates/nym-vpn-api-client/src/response.rs`

#### Scenario: NYM-VPN-SCE-00551 — Pending subscription
- **WHEN** the summary has `subscription.isActive == false` and `subscription.pending` is present
- **THEN** `subscription_pending()` returns true and `subscription_active()` returns false

#### Scenario: NYM-VPN-SCE-00552 — Older API without dataUnavailable
- **WHEN** the `fairUsage` object omits `dataUnavailable`
- **THEN** `data_unavailable` deserialises as false and `bandwidth_limit()`/`used_bandwidth()` return `limitGB`/`usedGB`

#### Scenario: NYM-VPN-SCE-00553 — Unknown subscription kind
- **WHEN** a subscription's `kind` is `"nine_months"`
- **THEN** it deserialises to `NymVpnSubscriptionKind::Other("nine_months")` while `"six_months"` deserialises to `SixMonths`

#### Scenario: NYM-VPN-SCE-00554 — Stale gateway probe
- **WHEN** a `NymDirectoryGateway` has a `last_probe` older than 60 minutes
- **THEN** `is_fully_operational_entry()` and `is_fully_operational_exit()` return false regardless of the probe outcome

#### Scenario: NYM-VPN-SCE-00555 — Minimum supported app versions
- **WHEN** a discovery document's `system_configuration.min_supported_app_versions` is present
- **THEN** it deserialises directly as `NetworkCompatibility` with `core`, `ios`, `macos`, `tauri` and `android` version strings (a `From<NetworkCompatibilityResponse>` conversion is also provided) and displays as `core: .., ios: .., macos: .., tauri: .., android: ..`

### Requirement: NYM-VPN-REQ-00161 — Accounts are derived from a mnemonic and classify remote time skew
The system SHALL build a `VpnAccount` from a BIP-39 mnemonic and a `VpnAccountMode` (`Api`, `Decentralised` or `Privy`) by deriving a `DirectSecp256k1HdWallet` with prefix `n`, taking its first account as the Cosmos account id, base58-encoding that account's secp256k1 public key, and base64url-encoding a raw signature over the account id string as `signature_base64`, SHALL fail with `AccountError::NoAccounts` when the wallet yields no account, SHALL generate new accounts with a 24-word mnemonic in `Api` mode, SHALL derive the ecash key pair seed from the Cosmos derivation path with an empty password, SHALL expose `sign` returning a hex-encoded secp256k1 signature, and SHALL classify a `VpnApiTime` (local time minus RTT-corrected remote time) as `AlmostSame` below 2 seconds absolute skew, `AcceptableSynced` below 60 seconds and `NotSynced` otherwise.
- **Implementation**: `VpnAccount::nym-vpn-core/crates/nym-vpn-api-client/src/types/account.rs`
- **Implementation**: `VpnAccount.new::nym-vpn-core/crates/nym-vpn-api-client/src/types/account.rs`
- **Implementation**: `VpnAccount.generate_new::nym-vpn-core/crates/nym-vpn-api-client/src/types/account.rs`
- **Implementation**: `VpnAccount.derive_from_wallet::nym-vpn-core/crates/nym-vpn-api-client/src/types/account.rs`
- **Implementation**: `VpnAccount.sign::nym-vpn-core/crates/nym-vpn-api-client/src/types/account.rs`
- **Implementation**: `VpnAccount.ecash_keypair_seed::nym-vpn-core/crates/nym-vpn-api-client/src/types/account.rs`
- **Implementation**: `VpnAccountMode::nym-vpn-core/crates/nym-vpn-api-client/src/types/account.rs`
- **Implementation**: `VpnApiTime::nym-vpn-core/crates/nym-vpn-api-client/src/types/account.rs`
- **Implementation**: `VpnApiTime.from_remote_timestamp::nym-vpn-core/crates/nym-vpn-api-client/src/types/account.rs`
- **Implementation**: `VpnApiTime.is_synced::nym-vpn-core/crates/nym-vpn-api-client/src/types/account.rs`
- **Implementation**: `VpnApiTimeSynced::nym-vpn-core/crates/nym-vpn-api-client/src/types/account.rs`

#### Scenario: NYM-VPN-SCE-00556 — Account from the reference mnemonic
- **WHEN** `VpnAccount::new` is called with the mnemonic `range mystery picture decline ...` and `VpnAccountMode::Api`
- **THEN** `id()` returns `n1sslaag27wfydyrvyua72hg5e0vteglxrs8nw3c` and `mode().is_api()` is true

#### Scenario: NYM-VPN-SCE-00557 — Remote time estimated from a round trip
- **WHEN** `VpnApiTime::from_remote_timestamp(before, remote, after)` is called
- **THEN** `estimated_remote_time` is `remote + (after - before) / 2`, `local_time` is `after`, and `local_time_ahead_skew()` is `after - estimated_remote_time`

#### Scenario: NYM-VPN-SCE-00558 — Skew classification thresholds
- **WHEN** the absolute skew is 1 s, 30 s or 2 h
- **THEN** `is_synced()` returns `AlmostSame`, `AcceptableSynced` and `NotSynced` respectively, and only `NotSynced` reports `is_not_synced()`

### Requirement: NYM-VPN-REQ-00162 — Devices sign with an ed25519 key over a SHA-256 digest
The system SHALL represent a `Device` as a shared `ed25519::KeyPair` constructed from `ed25519::KeyPair` or `Arc<ed25519::KeyPair>`, SHALL expose the public key as the device identity key, SHALL sign arbitrary messages by hashing them with SHA-256 and signing the digest, producing a `DeviceSignature` convertible to raw 64 bytes, base64url or standard base64, SHALL provide `sign_identity_key` signing the base58 identity key string, and SHALL map `DeviceStatus::{Active, Inactive, DeleteMe}` one-to-one onto `UpdateDeviceRequestStatus`.
- **Implementation**: `Device::nym-vpn-core/crates/nym-vpn-api-client/src/types/device.rs`
- **Implementation**: `Device.identity_key::nym-vpn-core/crates/nym-vpn-api-client/src/types/device.rs`
- **Implementation**: `Device.sign::nym-vpn-core/crates/nym-vpn-api-client/src/types/device.rs`
- **Implementation**: `Device.sign_identity_key::nym-vpn-core/crates/nym-vpn-api-client/src/types/device.rs`
- **Implementation**: `DeviceStatus::nym-vpn-core/crates/nym-vpn-api-client/src/types/device.rs`
- **Implementation**: `DeviceSignature::nym-vpn-core/crates/nym-vpn-api-client/src/types/device.rs`
- **Implementation**: `DeviceSignature.to_base64_string::nym-vpn-core/crates/nym-vpn-api-client/src/types/device.rs`

#### Scenario: NYM-VPN-SCE-00559 — Identity key self-signature
- **WHEN** `sign_identity_key().to_base64_string()` is called on the device with identity key `FJDUECYAeosXhNGjxf8w5MJM7N2DfDwQznvWwTxJz6ft`
- **THEN** the result is `W5Zv1QhG37Al0QQH/9tqOmv1MU9IjfWP1xDq116GGSu/1Z6cnAW0sOyfrIiqdEleUKJB9wC/HjcsifaogymWAw==`

#### Scenario: NYM-VPN-SCE-00560 — Status mapping
- **WHEN** `UpdateDeviceRequestStatus::from(DeviceStatus::DeleteMe)` is evaluated
- **THEN** the result serialises as `delete_me`

### Requirement: NYM-VPN-REQ-00163 — Resolver overrides pre-resolve API and front domains in parallel
The system SHALL build `ResolverOverrides` from a slice of `Url`s by collecting each URL and its front URLs into a deduplicated set, skipping (with a warning) any URL without a domain, resolving every remaining URL concurrently via `url_to_socket_addr`, SHALL return unchanged any resolution error other than `VpnApiClientError::DnsResolution`, SHALL fail with `VpnApiClientError::DnsResolution { failures }` carrying the per-domain failure records (each with a `hostname`) of every domain that failed when at least one resolution fails with `DnsResolution`, SHALL build from `ApiUrl`s by first converting them with `api_urls_to_urls`, and SHALL expose `extend`, `is_empty`, `domains`, `addresses`, `all_addresses` and `addr_map` over the resulting domain-to-socket-address map.
- **Implementation**: `ResolverOverrides::nym-vpn-core/crates/nym-vpn-api-client/src/types/resolver_overrides.rs`
- **Implementation**: `ResolverOverrides.from_urls::nym-vpn-core/crates/nym-vpn-api-client/src/types/resolver_overrides.rs`
- **Implementation**: `ResolverOverrides.from_api_urls::nym-vpn-core/crates/nym-vpn-api-client/src/types/resolver_overrides.rs`
- **Implementation**: `ResolverOverrides.extend::nym-vpn-core/crates/nym-vpn-api-client/src/types/resolver_overrides.rs`
- **Implementation**: `ResolverOverrides.addr_map::nym-vpn-core/crates/nym-vpn-api-client/src/types/resolver_overrides.rs`

#### Scenario: NYM-VPN-SCE-00561 — URL with a front
- **WHEN** `from_urls` is called with `https://nymvpn.com` and `https://validator.nymtech.net` fronted by `https://example.com`
- **THEN** three domains are resolved and `domains()` has length 3

#### Scenario: NYM-VPN-SCE-00562 — One front fails to resolve
- **WHEN** one of the URLs has a front host whose DNS lookup fails
- **THEN** the call returns `DnsResolution` whose `failures` hostnames are exactly the failing domain

#### Scenario: NYM-VPN-SCE-00563 — Empty input
- **WHEN** `from_urls` is called with no URLs
- **THEN** it returns `Ok` and `is_empty()` is true

### Requirement: NYM-VPN-REQ-00164 — Remaining account, free-pass, subscription and zk-nym endpoints map to fixed paths and authorization
The system SHALL serve the following account-JWT endpoints under `/public/v1/account/<id>`: GET `/summary` -> `NymVpnAccountSummaryResponse`, GET `/canonical` -> `NymVpnCanonicalAccountIdentityResponse`, GET `/device/<key>` -> `NymVpnDevice` without a device JWT, GET `/freepass` -> `NymVpnSubscriptionsResponse`, POST `/freepass` with `{"code": <code>}` -> `NymVpnSubscription`, GET `/subscription/active` -> `NymVpnSubscriptionResponse`, and POST `/subscription` -> `NymVpnSubscription` whose body is the placeholder `{"valid_from_utc":"todo","subscription_kind":"one_month"}`; and SHALL serve the device-JWT endpoints GET `/device/<key>/summary` -> `NymVpnAccountSummaryWithDeviceResponse`, GET `/device/<key>/zknym/available` -> `NymVpnZkNymResponse` and GET `/device/<key>/zknym/<id>` -> `NymVpnZkNym`.
Failures of these endpoints SHALL be converted from the underlying `HttpClientError` with the generic `VpnApiClientError::from` conversion rather than mapped to a per-endpoint error variant.
- **Implementation**: `VpnApiClient.get_account_summary::nym-vpn-core/crates/nym-vpn-api-client/src/client.rs`
- **Implementation**: `VpnApiClient.get_account_summary_with_device::nym-vpn-core/crates/nym-vpn-api-client/src/client.rs`
- **Implementation**: `VpnApiClient.get_canonical_account_identity::nym-vpn-core/crates/nym-vpn-api-client/src/client.rs`
- **Implementation**: `VpnApiClient.get_device_by_id::nym-vpn-core/crates/nym-vpn-api-client/src/client.rs`
- **Implementation**: `VpnApiClient.get_zk_nyms_available_for_download::nym-vpn-core/crates/nym-vpn-api-client/src/client.rs`
- **Implementation**: `VpnApiClient.get_zk_nym_by_id::nym-vpn-core/crates/nym-vpn-api-client/src/client.rs`
- **Implementation**: `VpnApiClient.get_free_passes::nym-vpn-core/crates/nym-vpn-api-client/src/client.rs`
- **Implementation**: `VpnApiClient.apply_freepass::nym-vpn-core/crates/nym-vpn-api-client/src/client.rs`
- **Implementation**: `VpnApiClient.get_subscriptions::nym-vpn-core/crates/nym-vpn-api-client/src/client.rs`
- **Implementation**: `VpnApiClient.get_active_subscriptions::nym-vpn-core/crates/nym-vpn-api-client/src/client.rs`
- **Implementation**: `VpnApiClient.create_subscription::nym-vpn-core/crates/nym-vpn-api-client/src/client.rs`
- **Implementation**: `ApplyFreepassRequestBody::nym-vpn-core/crates/nym-vpn-api-client/src/request.rs`
- **Implementation**: `CreateSubscriptionRequestBody::nym-vpn-core/crates/nym-vpn-api-client/src/request.rs`

#### Scenario: NYM-VPN-SCE-00564 — Applying a free pass
- **WHEN** `apply_freepass(account, "ABC123")` is called
- **THEN** a POST with body `{"code":"ABC123"}` is sent to `/public/v1/account/<id>/freepass` under the account JWT and a failure is converted from the `HttpClientError` via `VpnApiClientError::from`

#### Scenario: NYM-VPN-SCE-00565 — Device lookup without device JWT
- **WHEN** `get_device_by_id` is called with a `Device`
- **THEN** the GET to `/public/v1/account/<id>/device/<key>` carries only the account bearer token, not `x-device-authorization`
