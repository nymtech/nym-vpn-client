# nym-vpn-credential-fetcher

## Purpose

`nym-vpn-credential-fetcher` provides the storage-free fetcher that the external `BandwidthController` (the ecash credential owner from the nym monorepo's `nym-bandwidth-controller` crate) drives to acquire zk-nym ticketbooks and the global signing materials needed to spend them. Its `VpnApiCredentialFetcher` implements the `CredentialFetcher` and `CredentialPublicDataFetcher` traits against the Nym VPN API: it posts zk-nym withdrawal requests, polls until the API finishes issuing them, and unblinds and aggregates the returned wallet shares into an `IssuedTicketBook` — or, when the API instead reports the account in upgrade mode, decodes an upgrade-mode JWT and returns that instead of a ticketbook. This is the emergency/fair-use fallback path, distinct from the separate free-trial access pass described for gateway operators, which is enforced entirely at the gateway and has no counterpart in this crate. The fetcher performs no persistence of the credentials it produces — the `BandwidthController` is the sole writer of ticketbook storage — but keeps its own private SQLite journal of in-flight zk-nym requests so a partially completed issuance can be resumed after a restart instead of abandoned.

This fetcher is installed on the `BandwidthController` by `nym-vpn-account-controller` (bound to one account and device, alongside a `NyxdCredentialFetcher` for decentralised accounts) once the account is ready to connect, and is paused and resumed as the tunnel firewall blocks or allows VPN-API traffic; that installation, replacement, and pause/resume wiring belongs to the account controller and is specified there. This spec covers only the fetcher's own behaviour once installed: how it resumes an interrupted zk-nym request rather than issuing a fresh one, how it paces retries and classifies its errors for the controller, how it caches per-epoch signing material, and how it manages its own request journal. The `nym-vpn-lib` tunnel state machine and mixnet/SOCKS5 client never call this crate directly; they only consume ticketbooks through the `BandwidthController`'s request-sender API.

## Requirements

### Requirement: NYM-VPN-REQ-00415 — The VPN-API fetcher is bound to one account and device and owns a private request journal
The system SHALL construct `VpnApiCredentialFetcher` from a `VpnApiClient`, a specific `VpnAccount` and `Device`, and a data directory, SHALL open (or create) its own pending-request journal under that directory during construction, and SHALL expose no method to change the bound account or device after construction, so a caller whose account or device changes must build and install a replacement fetcher rather than mutate this one.
- **Implementation**: `VpnApiCredentialFetcher::nym-vpn-core/crates/nym-vpn-credential-fetcher/src/fetcher.rs`
- **Implementation**: `VpnApiCredentialFetcher.new::nym-vpn-core/crates/nym-vpn-credential-fetcher/src/fetcher.rs`
- **Implementation**: `PendingCredentialRequestsStorage.init::nym-vpn-core/crates/nym-vpn-credential-fetcher/src/storage/mod.rs`

#### Scenario: NYM-VPN-SCE-01412 — Successful construction
- **WHEN** `VpnApiCredentialFetcher::new` is called with a valid data directory
- **THEN** the pending-request journal is opened (creating the database file if absent, migrations applied), the fetcher's status starts `Running`, and the returned fetcher is bound to the given account and device for its lifetime

#### Scenario: NYM-VPN-SCE-01413 — Journal cannot be opened
- **WHEN** `PendingCredentialRequestsStorage::init` fails, for example because migrations error
- **THEN** `VpnApiCredentialFetcher::new` returns `VpnApiFetcherError::Storage` and no fetcher is constructed

### Requirement: NYM-VPN-REQ-00416 — Pause and resume gate every trait call without ever failing them
The system SHALL wrap every `CredentialFetcher`/`CredentialPublicDataFetcher` call in `run_while_active`, which stalls until the fetcher's status is `Running`, then races the operation against a transition back to `Paused`; if a pause arrives before the operation completes, the in-flight future is dropped and the whole operation restarts once `Running` returns; only the fetcher's `CancellationToken` firing SHALL make a call return early, as `VpnApiFetcherError::Cancelled`, instead of stalling or restarting forever.
- **Implementation**: `VpnApiCredentialFetcher.run_while_active::nym-vpn-core/crates/nym-vpn-credential-fetcher/src/fetcher.rs`
- **Implementation**: `VpnApiCredentialFetcher.wait_for_status::nym-vpn-core/crates/nym-vpn-credential-fetcher/src/fetcher.rs`
- **Implementation**: `VpnApiCredentialFetcher.pause::nym-vpn-core/crates/nym-vpn-credential-fetcher/src/fetcher.rs`
- **Implementation**: `VpnApiCredentialFetcher.resume::nym-vpn-core/crates/nym-vpn-credential-fetcher/src/fetcher.rs`

#### Scenario: NYM-VPN-SCE-01414 — A call arrives while paused
- **WHEN** any trait method is invoked while the status is `Paused`
- **THEN** the operation does not start until `resume()` is called, and then runs from the beginning

#### Scenario: NYM-VPN-SCE-01415 — Pause interrupts in-flight work
- **WHEN** `pause()` is called while an operation started by `run_while_active` is still running
- **THEN** the in-flight future is dropped and the operation is restarted from scratch the next time the status is `Running`

#### Scenario: NYM-VPN-SCE-01416 — Cancellation during a pause or a run
- **WHEN** the fetcher's `CancellationToken` is cancelled while a call is stalled on `Paused` or executing
- **THEN** the call returns `VpnApiFetcherError::Cancelled` instead of continuing to wait or retry

### Requirement: NYM-VPN-REQ-00417 — Ticketbook issuance resumes a matching pending request before creating a new one
The system SHALL, on `fetch_ticketbooks`, first best-effort purge stale journal entries (logging any failure without propagating it), then SHALL check whether a locally journaled request of the requested `TicketType` is now reported by the VPN API as available for download and, if so, finalize that one without issuing a fresh request; only when nothing is resumable SHALL it remove any journaled requests of that type the API now reports as `Error` or `Revoked`, and then create a brand-new zk-nym request.
- **Implementation**: `VpnApiCredentialFetcher.fetch_ticketbooks::nym-vpn-core/crates/nym-vpn-credential-fetcher/src/fetcher.rs`
- **Implementation**: `CredentialRequestTask.request_zk_nym_ticketbook::nym-vpn-core/crates/nym-vpn-credential-fetcher/src/credential_request.rs`
- **Implementation**: `CredentialRequestTask.resumable_request_of_type::nym-vpn-core/crates/nym-vpn-credential-fetcher/src/credential_request.rs`
- **Implementation**: `CredentialRequestTask.failed_requests_of_type::nym-vpn-core/crates/nym-vpn-credential-fetcher/src/credential_request.rs`

#### Scenario: NYM-VPN-SCE-01417 — A resumable request exists
- **WHEN** the journal holds a pending request of the requested type whose id the VPN API now lists as available for download
- **THEN** that request is finalized directly and no new zk-nym request is posted

#### Scenario: NYM-VPN-SCE-01418 — No resumable request, but a failed one is journaled
- **WHEN** no pending request of the requested type is resumable but one is reported `Error` or `Revoked` by the API
- **THEN** the failed entry is removed from the journal before a fresh request is created

#### Scenario: NYM-VPN-SCE-01419 — Stale-request cleanup always runs first
- **WHEN** `fetch_ticketbooks` is called and `clean_up_stale_requests` fails
- **THEN** the failure is logged and issuance proceeds anyway (resumable-check, then request, as above)

### Requirement: NYM-VPN-REQ-00418 — A new zk-nym request is journaled before polling begins
The system SHALL, to create a new request, derive an ecash keypair and the default ecash expiration date, build a withdrawal request and request info for the given `TicketType`, post it to the VPN API, and verify that the response's `ticketbook_type` matches the one requested (failing with `TicketTypeMismatch` otherwise); only after that verification SHALL the request id, expiration date, and request info be written to the pending-request journal, and this write SHALL happen before any polling begins so the request can be resumed even if the process stops immediately afterward.
- **Implementation**: `CredentialRequestTask.construct_zk_nym_request_data::nym-vpn-core/crates/nym-vpn-credential-fetcher/src/credential_request.rs`
- **Implementation**: `CredentialRequestTask.send_request_zk_nym::nym-vpn-core/crates/nym-vpn-credential-fetcher/src/credential_request.rs`
- **Implementation**: `CredentialRequestTask.create_pending_zk_nym_request::nym-vpn-core/crates/nym-vpn-credential-fetcher/src/credential_request.rs`
- **Implementation**: `PendingCredentialRequestsStorage.insert_pending_request::nym-vpn-core/crates/nym-vpn-credential-fetcher/src/storage/mod.rs`

#### Scenario: NYM-VPN-SCE-01420 — Successful post
- **WHEN** the VPN API accepts a new zk-nym request and echoes back the requested ticketbook type
- **THEN** a pending-request row is inserted into the journal before `finalize_zk_nym_request` polls for it

#### Scenario: NYM-VPN-SCE-01421 — Response names a different ticket type
- **WHEN** the VPN API's response carries a `ticketbook_type` other than the one requested
- **THEN** `create_pending_zk_nym_request` fails with `TicketTypeMismatch` and no journal entry is written

### Requirement: NYM-VPN-REQ-00419 — Polling waits at a fixed cadence and times out as a retryable error
The system SHALL, while finalizing a request, call the VPN API for the zk-nym's status every 5 seconds while it remains `Pending`, and SHALL fail with `PollingTimeout { id }` once 60 seconds have elapsed since polling began without the status leaving `Pending`.
- **Implementation**: `CredentialRequestTask.poll_zk_nym::nym-vpn-core/crates/nym-vpn-credential-fetcher/src/credential_request.rs`

#### Scenario: NYM-VPN-SCE-01422 — Status resolves before the timeout
- **WHEN** a poll response reports any status other than `Pending` within 60 seconds
- **THEN** `poll_zk_nym` returns that response immediately without waiting for further polls

#### Scenario: NYM-VPN-SCE-01423 — Status never resolves
- **WHEN** every poll for 60 seconds continues to report `Pending`
- **THEN** `poll_zk_nym` returns `VpnApiFetcherError::PollingTimeout`, which `with_retries` treats as retryable

### Requirement: NYM-VPN-REQ-00420 — Finalization converts VPN-API status into a ticketbook, an upgrade-mode token, or a terminal error
The system SHALL, once polling resolves, map an `Active` status to an unblinded, aggregated `IssuedTicketBook` returned as `NymCredential::Ticketbook` (also confirming the download to the VPN API, whose own failure is logged but does not fail the overall fetch), map `UpgradeMode` to a decoded `NymCredential::UpgradeModeToken` carrying the JWT and its expiration, and map `Revoked`/`Revoking` to `ZkNymRevoked` and `Error` to `IssuanceError`. The system SHALL remove the request from the pending-request journal only once finalization succeeds, and SHALL additionally discard (rather than retry) a pending entry whose finalization fails with `EpochIdMismatch`, since a request naming an epoch the chain has already moved past can never complete.
- **Implementation**: `CredentialRequestTask.download_zk_nym::nym-vpn-core/crates/nym-vpn-credential-fetcher/src/credential_request.rs`
- **Implementation**: `CredentialRequestTask.finalize_zk_nym_request::nym-vpn-core/crates/nym-vpn-credential-fetcher/src/credential_request.rs`
- **Implementation**: `CredentialRequestTask.process_upgrade_mode_response::nym-vpn-core/crates/nym-vpn-credential-fetcher/src/credential_request.rs`
- **Implementation**: `CredentialRequestTask.confirm_zk_nym_downloaded::nym-vpn-core/crates/nym-vpn-credential-fetcher/src/credential_request.rs`

#### Scenario: NYM-VPN-SCE-01424 — Active status yields a ticketbook
- **WHEN** polling resolves to `Active`
- **THEN** the wallet shares are unblinded and aggregated into an `IssuedTicketBook`, the download is confirmed to the VPN API, and the pending entry is removed from the journal

#### Scenario: NYM-VPN-SCE-01425 — Upgrade mode is reported instead of a ticketbook
- **WHEN** polling resolves to `UpgradeMode`
- **THEN** the upgrade-mode JWT is decoded for its expiration and returned as `NymCredential::UpgradeModeToken`; a malformed JWT instead yields `MalformedUpgradeModeJWT`

#### Scenario: NYM-VPN-SCE-01426 — Download confirmation fails after a successful issuance
- **WHEN** `confirm_zk_nym_downloaded` errors after the ticketbook was already built from an `Active` response
- **THEN** the warning is logged, the ticketbook is still returned, and the pending entry is still removed

#### Scenario: NYM-VPN-SCE-01427 — A request can never complete
- **WHEN** finalizing a pending request fails with `EpochIdMismatch`
- **THEN** the pending entry is removed from the journal instead of being left for a future resume attempt

### Requirement: NYM-VPN-REQ-00421 — Ticketbook unblinding and the signing material it needs are cached per epoch
The system SHALL, when unblinding, decode each issuer's partial verification key and verify each returned blinded signature share against it and the account's ecash keypair before aggregating the verified shares against the epoch's master verification key into an `IssuedTicketBook`; it SHALL memoize the master verification key and the partial verification keys per `epoch_id` so repeated or concurrent requests for the same epoch reuse one fetched value instead of re-querying the VPN API, and SHALL reject a per-epoch verification-key response whose own `epoch_id` does not match the one requested as `EpochIdMismatch` without caching it, since a VPN API deployed without epoch support answers with the current epoch regardless of what was asked.
- **Implementation**: `CredentialRequestTask.build_credential::nym-vpn-core/crates/nym-vpn-credential-fetcher/src/credential_request.rs`
- **Implementation**: `CredentialRequestTask.unblind_and_aggregate::nym-vpn-core/crates/nym-vpn-credential-fetcher/src/credential_request.rs`
- **Implementation**: `CachedData.get_master_verification_key::nym-vpn-core/crates/nym-vpn-credential-fetcher/src/cached_data.rs`
- **Implementation**: `CachedData.get_partial_verification_keys::nym-vpn-core/crates/nym-vpn-credential-fetcher/src/cached_data.rs`

#### Scenario: NYM-VPN-SCE-01428 — Second fetch for a known epoch is served from cache
- **WHEN** a master or partial verification key is requested for an `epoch_id` already cached
- **THEN** the cached value is returned and no VPN API call is made

#### Scenario: NYM-VPN-SCE-01429 — API ignores the requested epoch
- **WHEN** the VPN API answers a partial-verification-key request with a different `epoch_id` than requested
- **THEN** `CachedData::get_partial_verification_keys` returns `EpochIdMismatch` and nothing is cached for either epoch

#### Scenario: NYM-VPN-SCE-01430 — A share fails verification
- **WHEN** a blinded signature share cannot be deserialized or fails `issue_verify` against its issuer's key
- **THEN** `unblind_and_aggregate` returns the corresponding cryptographic error and no ticketbook is produced

### Requirement: NYM-VPN-REQ-00422 — Transient failures are retried with capped exponential backoff; answered API errors are terminal
The system SHALL wrap every `CredentialFetcher`/`CredentialPublicDataFetcher` network call in `with_retries`, which retries `Timeout`, `Transport`, and `PollingTimeout` errors with a delay starting at 5 seconds and doubling up to a 60-second cap, retries `UpstreamUnavailable` indefinitely but on a separate fixed 300-second schedule instead of the doubling one (to avoid draining the VPN API's per-device rate-limit bucket during a slow-clearing condition), and returns any other error immediately without retrying. The system SHALL classify a `VpnApiClientError` as `Transport` when the API never answered (no HTTP status), as `ApiStatusCodeError` or `ApiErrorResponse` when it did, and SHALL recognize the fair-usage and upstream-unavailable reference codes in an answered error as `BandwidthExceeded` and `UpstreamUnavailable` respectively ahead of the generic answered-error case.
- **Implementation**: `with_retries::nym-vpn-core/crates/nym-vpn-credential-fetcher/src/utils.rs`
- **Implementation**: `VpnApiFetcherError.is_retryable::nym-vpn-core/crates/nym-vpn-credential-fetcher/src/error.rs`
- **Implementation**: `VpnApiFetcherError.vpn_api_error::nym-vpn-core/crates/nym-vpn-credential-fetcher/src/error.rs`

#### Scenario: NYM-VPN-SCE-01431 — Transient network failure is retried with doubling backoff
- **WHEN** a call fails with `Transport` repeatedly
- **THEN** each retry waits twice as long as the last, starting at 5 seconds, capped at 60 seconds, until it succeeds or a non-retryable error occurs

#### Scenario: NYM-VPN-SCE-01432 — Upstream unavailability is retried on its own slower schedule
- **WHEN** a call fails with `UpstreamUnavailable`
- **THEN** it is retried every 300 seconds rather than following the doubling schedule

#### Scenario: NYM-VPN-SCE-01433 — An answered error without a recognized reference code is terminal
- **WHEN** the VPN API answers with an error status that carries neither the fair-usage nor the upstream-unavailable reference code
- **THEN** `with_retries` returns the resulting `ApiStatusCodeError`/`ApiErrorResponse` immediately without retrying

### Requirement: NYM-VPN-REQ-00423 — The fetcher's error kind lets the controller branch without knowing its concrete error type
The system SHALL implement `FetcherError` for `VpnApiFetcherError`, mapping `Timeout`, `ApiStatusCodeError`, `ApiErrorResponse`, `Transport`, `UpstreamUnavailable`, and `IssuanceError` to `FetcherErrorKind::Api`; `Storage` to `FetcherErrorKind::Storage`; `InconsistentResponse` to `FetcherErrorKind::Unexpected`; `BandwidthExceeded` to `FetcherErrorKind::BandwidthDepleted`; and every remaining variant, including `PollingTimeout`, to `FetcherErrorKind::Other`.
- **Implementation**: `VpnApiFetcherError.kind::nym-vpn-core/crates/nym-vpn-credential-fetcher/src/error.rs`

#### Scenario: NYM-VPN-SCE-01434 — Bandwidth exhaustion is reported distinctly
- **WHEN** a call fails with `BandwidthExceeded`
- **THEN** `kind()` reports `FetcherErrorKind::BandwidthDepleted`, independent of `is_retryable()` reporting `false` for the same error

#### Scenario: NYM-VPN-SCE-01435 — A retryable error still reports the coarse `Other` kind
- **WHEN** a call fails with `PollingTimeout`
- **THEN** `kind()` reports `FetcherErrorKind::Other` even though `is_retryable()` is `true` and `with_retries` will retry it

### Requirement: NYM-VPN-REQ-00424 — Cleanup closes the request journal; reset deletes it
The system SHALL, on `cleanup()` (used for ordinary teardown before the controller drops the fetcher), cancel the fetcher's `CancellationToken` and close the pending-request journal's connection pool without deleting its file; SHALL, on `reset()` (which consumes the fetcher), additionally delete the `pending_credential_requests.db` file from disk after closing the pool and then attempt to delete its SQLite `-wal` and `-shm` sidecar files, skipping any sidecar that does not exist and returning a `CredentialFetcherError` that wraps `VpnApiFetcherError::Storage(PendingCredentialRequestsStorageError::RemoveStorage)` if removing the database file or any existing sidecar fails; and SHALL, in both cases, cause any call currently stalled or executing inside `run_while_active` to return `VpnApiFetcherError::Cancelled` rather than continue.
- **Implementation**: `VpnApiCredentialFetcher.cleanup::nym-vpn-core/crates/nym-vpn-credential-fetcher/src/fetcher.rs`
- **Implementation**: `VpnApiCredentialFetcher.reset::nym-vpn-core/crates/nym-vpn-credential-fetcher/src/fetcher.rs`
- **Implementation**: `PendingCredentialRequestsStorage.close::nym-vpn-core/crates/nym-vpn-credential-fetcher/src/storage/mod.rs`
- **Implementation**: `PendingCredentialRequestsStorage.reset::nym-vpn-core/crates/nym-vpn-credential-fetcher/src/storage/mod.rs`

#### Scenario: NYM-VPN-SCE-01436 — Ordinary teardown keeps the journal file
- **WHEN** `cleanup()` is called
- **THEN** the connection pool is closed, the cancellation token is cancelled, and `pending_credential_requests.db` remains on disk

#### Scenario: NYM-VPN-SCE-01437 — Reset removes the journal entirely
- **WHEN** `reset()` is called
- **THEN** the connection pool is closed and the database file and any existing `-wal` and `-shm` sidecar files are deleted from disk

#### Scenario: NYM-VPN-SCE-01671 — Missing sidecar files do not fail reset
- **WHEN** `reset()` is called and the `-wal` or `-shm` sidecar file does not exist
- **THEN** the missing sidecar is skipped and reset succeeds if every other removal succeeds

#### Scenario: NYM-VPN-SCE-01672 — Failure to remove a sidecar file is reported
- **WHEN** `reset()` is called and removing an existing `-wal` or `-shm` sidecar file fails for a reason other than the file not existing
- **THEN** reset still attempts the remaining sidecar and returns a `CredentialFetcherError` that wraps `PendingCredentialRequestsStorageError::RemoveStorage` carrying the first such error

#### Scenario: NYM-VPN-SCE-01438 — A stalled call is torn down
- **WHEN** a call is stalled inside `run_while_active` (paused or otherwise waiting) when `cleanup()` or `reset()` cancels the token
- **THEN** the call returns `VpnApiFetcherError::Cancelled` instead of hanging

### Requirement: NYM-VPN-REQ-00425 — The pending-request journal is a permissioned, migrated SQLite store that purges stale entries
The system SHALL, on `PendingCredentialRequestsStorage::init`, open (creating if missing) `pending_credential_requests.db` under the fetcher's data directory, run its bundled migrations before returning successfully (closing the pool and failing if a migration errors), and on Unix set owner-only read/write permissions on the file. The system SHALL, on `clean_up_stale_requests`, remove journal rows older than 60 days, and SHALL store each request's `request_info` bincode-serialized (big-endian, varint encoding), skipping and logging (rather than failing the read for) any row whose stored bytes fail to deserialize back into a `PendingCredentialRequest`.
- **Implementation**: `PendingCredentialRequestsStorage.init::nym-vpn-core/crates/nym-vpn-credential-fetcher/src/storage/mod.rs`
- **Implementation**: `PendingCredentialRequestsStorage.clean_up_stale_requests::nym-vpn-core/crates/nym-vpn-credential-fetcher/src/storage/mod.rs`
- **Implementation**: `PendingCredentialRequestsStorage.get_pending_requests::nym-vpn-core/crates/nym-vpn-credential-fetcher/src/storage/mod.rs`
- **Implementation**: `SqliteZkNymRequestsStorageManager.remove_stale::nym-vpn-core/crates/nym-vpn-credential-fetcher/src/storage/sqlite.rs`
- **Implementation**: `PendingCredentialRequest::nym-vpn-core/crates/nym-vpn-credential-fetcher/src/storage/models.rs`

#### Scenario: NYM-VPN-SCE-01439 — Migration fails during initialization
- **WHEN** the bundled migrations fail to apply against a newly opened database
- **THEN** the connection pool is closed and `init` returns a `Migrate` error instead of a usable storage handle

#### Scenario: NYM-VPN-SCE-01440 — A stale row is purged
- **WHEN** `clean_up_stale_requests` runs and a journal row's timestamp is older than 60 days
- **THEN** that row is deleted and the removed count is logged

#### Scenario: NYM-VPN-SCE-01441 — A corrupted row does not block the rest of the read
- **WHEN** `get_pending_requests` encounters a stored row whose `request_info` bytes fail bincode deserialization
- **THEN** that row is dropped with a logged error and every other row is still returned
