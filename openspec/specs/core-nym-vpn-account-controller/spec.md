# nym-vpn-account-controller

## Purpose

The `nym-vpn-account-controller` crate owns the lifecycle of the user's Nym VPN account inside the daemon: it loads the stored account, device keys and cached account summary, runs a state machine that tracks whether the account is offline, syncing, logged out, ready to connect, decentralised, pending a subscription or in error, and exposes that state to the rest of the client through a watch channel, a broadcast event channel and a command channel. It also installs the correct credential fetcher on the bandwidth controller, lazily connects a signing Nyxd RPC client for decentralised accounts, and implements the encrypted deeplink handshake used to import a mnemonic from external sign-in services. It is consumed by `nym-vpn-lib`'s VPN service, the `nym-vpn-lib-uniffi` bindings, and the crate's own integration tests.

## Requirements

### Requirement: NYM-VPN-REQ-00117 — Controller construction loads persisted state and selects an initial state from connectivity
The system SHALL construct an `AccountController` from an `AccountControllerClients` bundle (a VPN API client and a `NyxdClient`), an `AccountControllerConfig`, a `VpnStorage` implementation, a connectivity monitor, an `AccountControllerChannels` bundle (a bandwidth controller request sender and a `PairingEventSender`) and a cancellation token; SHALL load the stored VPN account and device keys and initialise the WireGuard keys database under `config.data_dir`; SHALL load the cached account summary only when an account is stored and otherwise remove any stale summary; and SHALL enter the `Offline` state when the connectivity monitor reports offline, otherwise enter through `SyncingNetworkState::enter` in `SyncMode::Optimistic`, which yields `LoggedOut` when no account is stored, `Decentralised` when the stored account is in decentralised mode, `Error` when an account is stored without device keys, and otherwise `Syncing` (using a mandatory fetch when no summary is cached).
During construction the system SHALL spawn a task that subscribes to account controller events and, for each pairing event, SHALL store the account through the command channel when the pairing result carries a mnemonic (logging any failure) and SHALL forward the pairing event to the `PairingEventSender`.
- **Implementation**: `AccountController::nym-vpn-core/crates/nym-vpn-account-controller/src/controller.rs`
- **Implementation**: `Error::nym-vpn-core/crates/nym-vpn-account-controller/src/error.rs`
- **Implementation**: `AccountControllerClients::nym-vpn-core/crates/nym-vpn-account-controller/src/controller.rs`
- **Implementation**: `AccountControllerChannels::nym-vpn-core/crates/nym-vpn-account-controller/src/controller.rs`

#### Scenario: NYM-VPN-SCE-00398 — Account stored and device online
- **WHEN** the controller is constructed with a stored account and the connectivity monitor reports the device online
- **THEN** the cached account summary is loaded from storage (a read failure is logged and treated as no cache), a summary fetch task is spawned (optimistic with a 5-second timeout and cache fallback when a summary is cached, mandatory otherwise), and `Syncing` is published as the initial `AccountControllerState`

#### Scenario: NYM-VPN-SCE-00399 — No account stored
- **WHEN** the controller is constructed while the device is online and storage holds no VPN account
- **THEN** any persisted account summary is removed, no cached summary is held in memory, `clear_credential_fetcher` is invoked (a no-op at startup), and the initial state is `LoggedOut`

#### Scenario: NYM-VPN-SCE-00400 — Device offline at startup
- **WHEN** the connectivity monitor reports the device offline during construction
- **THEN** the controller enters the `Offline` state without attempting a network sync

#### Scenario: NYM-VPN-SCE-00401 — Storage cannot be read
- **WHEN** loading the account, device keys or WireGuard keys database fails
- **THEN** construction returns an `Error` (`AccountStore` or `Internal` from the account load, `KeyStore` from the device-key load, or `WireguardKeysStorage` from the database) and no controller is created

#### Scenario: NYM-VPN-SCE-01667 — Pairing event with mnemonic is stored and forwarded
- **WHEN** after construction the controller emits a pairing event whose result is `AccountControllerPairingResult::Mnemonic`
- **THEN** the mnemonic is stored as a `StorableAccount` through the account command sender (a failure is logged), and the pairing event is sent on the `PairingEventSender`

### Requirement: NYM-VPN-REQ-00118 — Controller exposes command, state, event and key-storage handles
The system SHALL expose from a constructed controller an `AccountCommandSender` for issuing commands, an `AccountStateReceiver` for observing the current state, an `AccountControllerEventReceiver` subscribed to the event broadcast, and a clone of the `WireguardKeysDb`, and each handle MUST remain usable after the controller has been moved into its run loop.
- **Implementation**: `AccountController.get_command_sender::nym-vpn-core/crates/nym-vpn-account-controller/src/controller.rs`
- **Implementation**: `AccountController.get_state_receiver::nym-vpn-core/crates/nym-vpn-account-controller/src/controller.rs`
- **Implementation**: `AccountController.subscribe_to_events::nym-vpn-core/crates/nym-vpn-account-controller/src/controller.rs`
- **Implementation**: `AccountController.get_wireguard_keys_storage::nym-vpn-core/crates/nym-vpn-account-controller/src/controller.rs`

#### Scenario: NYM-VPN-SCE-00402 — Caller obtains a command sender
- **WHEN** `get_command_sender` is called
- **THEN** an `AccountCommandSender` wrapping a clone of the unbounded command channel is returned and commands sent through it are delivered to the running state machine

#### Scenario: NYM-VPN-SCE-00403 — Caller obtains a state receiver
- **WHEN** `get_state_receiver` is called
- **THEN** an `AccountStateReceiver` wrapping a clone of the state watch channel is returned and `get_state` yields the initial state chosen at construction

#### Scenario: NYM-VPN-SCE-00404 — Caller subscribes to events before running
- **WHEN** `subscribe_to_events` is called before `run`
- **THEN** the returned receiver observes every `AccountControllerEvent` broadcast after subscription, including `NewState` transitions

### Requirement: NYM-VPN-REQ-00119 — Run loop drives the state machine and publishes transitions
The system SHALL, when `run` is invoked, spawn a task that applies storage operations received on the storage-op channel until that channel closes, and SHALL then loop by delegating to the current state handler; on a `NewState` result it MUST broadcast `AccountControllerEvent::NewState` and replace the value in the state watch channel, on `SameState` it MUST continue with the returned handler, and on `Finished` it MUST close the WireGuard keys database and exit.
- **Implementation**: `AccountController.run::nym-vpn-core/crates/nym-vpn-account-controller/src/controller.rs`

#### Scenario: NYM-VPN-SCE-00405 — State handler transitions to a new state
- **WHEN** the active handler returns `NextAccountControllerState::NewState`
- **THEN** the public `AccountControllerState` is logged, broadcast as `AccountControllerEvent::NewState`, and written to the watch channel so `AccountStateReceiver::get_state` reflects it

#### Scenario: NYM-VPN-SCE-00406 — State handler stays in the same state
- **WHEN** the active handler returns `NextAccountControllerState::SameState`
- **THEN** no event is broadcast and the watch channel value is unchanged

#### Scenario: NYM-VPN-SCE-00407 — State machine finishes
- **WHEN** the active handler returns `NextAccountControllerState::Finished`
- **THEN** the run loop exits, the WireGuard keys database is closed, and the storage task terminates once the storage-op sender is dropped

### Requirement: NYM-VPN-REQ-00120 — State receiver reports current state and waits for a connectable state
The system SHALL return the latest `AccountControllerState` from the watch channel on `get_state`, SHALL hand out a clone of the underlying watch receiver on `subscribe`, and SHALL provide `wait_for_account_ready_to_connect`, which resolves with success in `ReadyToConnect` or `Decentralised`, keeps waiting through `Syncing` and `PendingSubscription`, and fails immediately with an `AccountControllerError` for `Offline`, `LoggedOut` or `Error` states.
- **Implementation**: `AccountStateReceiver::nym-vpn-core/crates/nym-vpn-account-controller/src/state_receiver.rs`
- **Implementation**: `AccountStateReceiver.get_state::nym-vpn-core/crates/nym-vpn-account-controller/src/state_receiver.rs`
- **Implementation**: `AccountStateReceiver.subscribe::nym-vpn-core/crates/nym-vpn-account-controller/src/state_receiver.rs`
- **Implementation**: `AccountStateReceiver.wait_for_account_ready_to_connect::nym-vpn-core/crates/nym-vpn-account-controller/src/state_receiver.rs`

#### Scenario: NYM-VPN-SCE-00408 — Controller is ready or decentralised
- **WHEN** the wait operation is invoked while the state is `ReadyToConnect` or `Decentralised`
- **THEN** it returns `Ok(())` without waiting

#### Scenario: NYM-VPN-SCE-00409 — Controller is still syncing
- **WHEN** the wait operation is invoked while the state is `Syncing` or `PendingSubscription`
- **THEN** it awaits the next watch-channel change and re-evaluates the new state

#### Scenario: NYM-VPN-SCE-00410 — Controller cannot become ready
- **WHEN** the state is `Offline`, `LoggedOut` or `Error(reason)`
- **THEN** the wait operation returns `AccountControllerError::Offline`, `AccountControllerError::NoAccountStored` or `AccountControllerError::ErrorState(reason)` respectively

#### Scenario: NYM-VPN-SCE-00411 — Watch channel closes while waiting
- **WHEN** the controller drops the watch sender while a caller is waiting through `Syncing`
- **THEN** the wait operation returns `AccountControllerError::Internal` describing the closed receiver

### Requirement: NYM-VPN-REQ-00121 — Controller events are broadcast on a bounded channel with lossy delivery
The system SHALL create the event broadcast channel with a capacity of 10 events, SHALL allow any number of subscribers to be created before or after events are sent, SHALL treat a broadcast with no live receivers as a silent success, and SHALL allow a lagged receiver to resubscribe from the current tail.
- **Implementation**: `AccountControllerEventSender::nym-vpn-core/crates/nym-vpn-account-controller/src/event_sender.rs`
- **Implementation**: `AccountControllerEventSender.new::nym-vpn-core/crates/nym-vpn-account-controller/src/event_sender.rs`
- **Implementation**: `AccountControllerEventSender.subscribe::nym-vpn-core/crates/nym-vpn-account-controller/src/event_sender.rs`
- **Implementation**: `AccountControllerEventSender.broadcast::nym-vpn-core/crates/nym-vpn-account-controller/src/event_sender.rs`
- **Implementation**: `AccountControllerEventReceiver::nym-vpn-core/crates/nym-vpn-account-controller/src/event_sender.rs`
- **Implementation**: `AccountControllerEventReceiver.resubscribe::nym-vpn-core/crates/nym-vpn-account-controller/src/event_sender.rs`

#### Scenario: NYM-VPN-SCE-00412 — Event broadcast with subscribers
- **WHEN** `broadcast` is called while one or more receivers exist
- **THEN** every receiver observes the event via `recv`, `try_recv` or `blocking_recv` and a debug log records the receiver count

#### Scenario: NYM-VPN-SCE-00413 — Event broadcast with no subscribers
- **WHEN** `broadcast` is called and no receiver is alive
- **THEN** the call returns without error and the event is dropped

#### Scenario: NYM-VPN-SCE-00414 — Receiver falls behind by more than the capacity
- **WHEN** more than 10 events are broadcast before a receiver reads them
- **THEN** that receiver's next `recv` reports a lag error and calling `resubscribe` repositions it at the current tail so subsequent events are received

### Requirement: NYM-VPN-REQ-00122 — Deeplinks are created with a fresh keypair and a five-minute lifetime
The system SHALL create each `Deeplink` from `CreateDeeplinkParams` with a random 64-bit identifier, a freshly generated x25519 keypair and an expiry 300 seconds in the future; SHALL build the outbound URL by appending `deeplink_id` and a base58-encoded `pubkey` to the caller's base URL, adding `link_account=0` for `DeeplinkKind::Privy` and `link_account=1` for `DeeplinkKind::PrivyLink`; and SHALL retain created deeplinks in the `Deeplinks` map until they are consumed or pruned as expired.
- **Implementation**: `Deeplink::nym-vpn-core/crates/nym-vpn-account-controller/src/deeplink.rs`
- **Implementation**: `Deeplink.new::nym-vpn-core/crates/nym-vpn-account-controller/src/deeplink.rs`
- **Implementation**: `Deeplink.create_url::nym-vpn-core/crates/nym-vpn-account-controller/src/deeplink.rs`
- **Implementation**: `Deeplink.is_expired::nym-vpn-core/crates/nym-vpn-account-controller/src/deeplink.rs`
- **Implementation**: `Deeplinks::nym-vpn-core/crates/nym-vpn-account-controller/src/deeplink.rs`
- **Implementation**: `Deeplinks.remove_expired::nym-vpn-core/crates/nym-vpn-account-controller/src/deeplink.rs`
- **Implementation**: `CreateDeeplinkParams::nym-vpn-core/crates/nym-vpn-account-controller/src/deeplink.rs`
- **Implementation**: `Deeplinks.create_deeplink::nym-vpn-core/crates/nym-vpn-account-controller/src/deeplink.rs`

#### Scenario: NYM-VPN-SCE-00415 — Privy sign-in deeplink URL
- **WHEN** a deeplink of kind `Privy` is created and `create_url` is called with a base URL
- **THEN** the returned URL carries query parameters `deeplink_id`, `pubkey` and `link_account=0`

#### Scenario: NYM-VPN-SCE-00416 — Privy account-linking deeplink URL
- **WHEN** a deeplink of kind `PrivyLink` is created and `create_url` is called
- **THEN** the returned URL carries `link_account=1` in addition to `deeplink_id` and `pubkey`

#### Scenario: NYM-VPN-SCE-00417 — Deeplink outlives its TTL
- **WHEN** 300 seconds or more have elapsed since creation
- **THEN** `is_expired` returns true and `remove_expired` drops the deeplink from the `Deeplinks` map

#### Scenario: NYM-VPN-SCE-00418 — Name parameter is ignored
- **WHEN** `CreateDeeplinkParams.name` is set to any value
- **THEN** it has no effect on the generated identifier, keypair or URL

### Requirement: NYM-VPN-REQ-00123 — Autologin deeplinks encrypt the mnemonic under a generated PIN
The system SHALL, when producing an autologin URL for a deeplink, generate a 6-character lowercase base58-derived PIN with `1` replaced by `i` and `0` replaced by `o`, derive an AES-256-GCM key from that PIN with PBKDF2-HMAC-SHA512 over 210,000 iterations and a random 16-byte salt, encrypt the mnemonic with a random 12-byte IV, and SHALL append the base58 encoding of `salt || iv || tag || ciphertext` as the `encmn` query parameter, adding a `redirect` parameter when the deeplink kind defines one, and return both the URL and the PIN in an `AutologinResponse`.
- **Implementation**: `Deeplink::nym-vpn-core/crates/nym-vpn-account-controller/src/deeplink.rs`
- **Implementation**: `DeeplinkError::nym-vpn-core/crates/nym-vpn-account-controller/src/deeplink.rs`
- **Implementation**: `Deeplink.create_autologin_url::nym-vpn-core/crates/nym-vpn-account-controller/src/deeplink.rs`

#### Scenario: NYM-VPN-SCE-00419 — Autologin URL is produced
- **WHEN** an autologin URL is requested with a base URL and a mnemonic
- **THEN** the response URL contains an `encmn` parameter and the response carries the 6-character PIN needed to decrypt it

#### Scenario: NYM-VPN-SCE-00420 — Deeplink kind defines a redirect
- **WHEN** the deeplink's `DeeplinkKind` returns a redirect target
- **THEN** the URL also carries a `redirect` query parameter with that value

### Requirement: NYM-VPN-REQ-00124 — Deeplink callback URLs are decrypted into a single-use mnemonic
The system SHALL parse a callback URL, require `deeplink_id` (a valid `u64`) and `payload` query parameters, remove the matching deeplink from the map so it cannot be reused, reject it if expired, base58-decode the payload, require at least 60 bytes, read the first 32 bytes as the sender's x25519 public key and the remainder as `salt(16) || iv(12) || ciphertext`, derive an AES-256-GCM key with HKDF-SHA256 using the 16-byte payload salt as HKDF salt, the x25519 Diffie-Hellman shared secret as input keying material and info `nym-deeplink-v1`, decrypt, require exactly 32 bytes of plaintext, and SHALL return a `DeeplinkMnemonic` holding the BIP-39 mnemonic built from that entropy together with the deeplink's kind.
- **Implementation**: `Deeplinks.derive_mnemonic::nym-vpn-core/crates/nym-vpn-account-controller/src/deeplink.rs`
- **Implementation**: `DeeplinkMnemonic::nym-vpn-core/crates/nym-vpn-account-controller/src/deeplink.rs`
- **Implementation**: `DeeplinkError::nym-vpn-core/crates/nym-vpn-account-controller/src/deeplink.rs`

#### Scenario: NYM-VPN-SCE-00421 — Valid callback for a live deeplink
- **WHEN** the URL names an unexpired deeplink and carries a well-formed encrypted payload
- **THEN** a `DeeplinkMnemonic` with the decrypted mnemonic and the original `DeeplinkKind` is returned and the deeplink is no longer present in the map

#### Scenario: NYM-VPN-SCE-00422 — URL is malformed or missing parameters
- **WHEN** the URL cannot be parsed, lacks `deeplink_id`, has a non-numeric `deeplink_id`, or lacks `payload`
- **THEN** `DeeplinkError::InvalidUrl`, `MissingDeeplinkId`, `InvalidDeeplinkId` or `MissingPayload` is returned respectively

#### Scenario: NYM-VPN-SCE-00423 — Deeplink unknown or expired
- **WHEN** no deeplink matches the identifier, or the matching deeplink has passed its expiry
- **THEN** `DeeplinkError::DeeplinkNotFound(id)` is returned when nothing matches, or `DeeplinkError::DeeplinkExpired(id)` is returned and the expired deeplink has already been removed from the map

#### Scenario: NYM-VPN-SCE-00424 — Payload fails structural or cryptographic checks
- **WHEN** the payload is not base58, is shorter than 60 bytes, has an invalid sender key, fails AES-GCM decryption, or decrypts to other than 32 bytes
- **THEN** `DeeplinkError::InvalidPayload` is returned with a message naming the failed check

### Requirement: NYM-VPN-REQ-00125 — Nyxd RPC client connects lazily and idempotently from a mnemonic
The system SHALL construct a `NyxdClient` for a `Network` without opening a connection, SHALL on `ensure_connected` build the client configuration from the network's Nym network details and connect a `DirectSigningHttpRpcNyxdClient` to the network's `nyxd_url` using the supplied mnemonic, SHALL return immediately when a client is already connected, and SHALL drop the connection on `disconnect` so the next call reconnects.
- **Implementation**: `NyxdClient::nym-vpn-core/crates/nym-vpn-account-controller/src/nyxd_client.rs`
- **Implementation**: `NyxdClient.new::nym-vpn-core/crates/nym-vpn-account-controller/src/nyxd_client.rs`
- **Implementation**: `NyxdClient.ensure_connected::nym-vpn-core/crates/nym-vpn-account-controller/src/nyxd_client.rs`
- **Implementation**: `NyxdClient.disconnect::nym-vpn-core/crates/nym-vpn-account-controller/src/nyxd_client.rs`
- **Implementation**: `NyxdClient.get_account_details::nym-vpn-core/crates/nym-vpn-account-controller/src/nyxd_client.rs`
- **Implementation**: `NyxdClient.account_balance::nym-vpn-core/crates/nym-vpn-account-controller/src/nyxd_client.rs`
- **Implementation**: `NyxdClient.inner_client::nym-vpn-core/crates/nym-vpn-account-controller/src/nyxd_client.rs`

#### Scenario: NYM-VPN-SCE-00425 — First connection with a valid mnemonic
- **WHEN** `ensure_connected` is called on an unconnected client with a parseable mnemonic and valid network details
- **THEN** a signing client is created and held, and account-detail or balance queries use the address derived from that mnemonic

#### Scenario: NYM-VPN-SCE-00426 — Already connected
- **WHEN** `ensure_connected` is called while a client is held
- **THEN** it returns `Ok(())` without creating a new client, regardless of the mnemonic passed

#### Scenario: NYM-VPN-SCE-00427 — Mnemonic or network configuration is invalid
- **WHEN** the mnemonic fails to parse or the network details cannot form a client configuration
- **THEN** `AccountCommandError::InvalidMnemonic` or `AccountCommandError::NyxdConnectionFailure` is returned and no client is held

#### Scenario: NYM-VPN-SCE-00428 — Query fails after connecting
- **WHEN** a balance or account query to the Nyxd endpoint fails
- **THEN** `AccountCommandError::NyxdQueryFailure` carrying the underlying error text is returned

### Requirement: NYM-VPN-REQ-00126 — Credential fetcher installed on the bandwidth controller tracks the account mode
The system SHALL install a `VpnApiCredentialFetcher` on the bandwidth controller for VPN-API accounts and a `NyxdCredentialFetcher` for decentralised accounts, MUST treat a request for the already-installed fetcher as a no-op, MUST refuse with `AccountCommandError::NoAccountStored` when the required stored account (and, for VPN-API, device) is absent, MUST refuse a decentralised fetcher with `AccountCommandError::InsufficientFunds` when the on-chain balance cannot cover one ticketbook of every type, and SHALL remove whichever fetcher is installed on `clear_credential_fetcher`.
- **Implementation**: `SharedAccountState::nym-vpn-core/crates/nym-vpn-account-controller/src/shared_state.rs`
- **Implementation**: `SharedAccountState.use_vpn_api_fetcher::nym-vpn-core/crates/nym-vpn-account-controller/src/shared_state.rs`
- **Implementation**: `SharedAccountState.use_decentralised_fetcher::nym-vpn-core/crates/nym-vpn-account-controller/src/shared_state.rs`
- **Implementation**: `SharedAccountState.clear_credential_fetcher::nym-vpn-core/crates/nym-vpn-account-controller/src/shared_state.rs`
- **Implementation**: `CredentialFetcherInUse::nym-vpn-core/crates/nym-vpn-account-controller/src/shared_state.rs`

#### Scenario: NYM-VPN-SCE-00429 — VPN-API fetcher installed with account and device present
- **WHEN** `use_vpn_api_fetcher` is called with a stored account and registered device and no VPN-API fetcher active
- **THEN** a fetcher is built under a child cancellation token, paused first if the firewall is active, installed via `set_credential_fetcher`, and recorded as `CredentialFetcherInUse::VpnApi`

#### Scenario: NYM-VPN-SCE-00430 — Requested fetcher already active
- **WHEN** `use_vpn_api_fetcher` is called while `VpnApi` is active, or `use_decentralised_fetcher` while `Decentralised` is active
- **THEN** the call returns `Ok(())` without contacting the bandwidth controller

#### Scenario: NYM-VPN-SCE-00431 — Decentralised account lacks funds
- **WHEN** `use_decentralised_fetcher` builds a Nyxd fetcher and its balance check reports insufficient funds for all ticketbook types
- **THEN** `AccountCommandError::InsufficientFunds` is returned and the previously installed fetcher remains in place

#### Scenario: NYM-VPN-SCE-00432 — Clearing when nothing is installed
- **WHEN** `clear_credential_fetcher` is called while `CredentialFetcherInUse::None` is recorded
- **THEN** the call returns `Ok(())` without sending `unset_credential_fetcher`

#### Scenario: NYM-VPN-SCE-00433 — Fetcher cannot be built or installed
- **WHEN** `VpnApiCredentialFetcher::new`, `NyxdCredentialFetcher::new`, the ecash seed derivation, the Nyxd `check_balance` call, or `set_credential_fetcher` fails, or `NyxdClient.inner_client` cannot connect
- **THEN** `AccountCommandError::Internal` carrying the underlying error text (or `InvalidMnemonic`/`NyxdConnectionFailure` from the Nyxd client) is returned and `current_credential_fetcher` is left unchanged

### Requirement: NYM-VPN-REQ-00127 — Firewall state pauses and resumes the VPN-API credential fetcher
The system SHALL track whether the VPN-API firewall is active, SHALL pause the installed VPN-API fetcher when the firewall becomes active and resume it when the firewall is lowered, SHALL report whether the flag actually changed, and SHALL leave a decentralised or absent fetcher unaffected.
- **Implementation**: `SharedAccountState.set_firewall_state::nym-vpn-core/crates/nym-vpn-account-controller/src/shared_state.rs`
- **Implementation**: `CredentialFetcherInUse.pause::nym-vpn-core/crates/nym-vpn-account-controller/src/shared_state.rs`
- **Implementation**: `CredentialFetcherInUse.resume::nym-vpn-core/crates/nym-vpn-account-controller/src/shared_state.rs`

#### Scenario: NYM-VPN-SCE-00434 — Firewall raised while VPN-API fetcher active
- **WHEN** `set_firewall_state(true)` is called and the flag was previously false with a `VpnApi` fetcher installed
- **THEN** the fetcher is paused, the flag becomes true, and the call returns true

#### Scenario: NYM-VPN-SCE-00435 — Firewall state unchanged
- **WHEN** `set_firewall_state` is called with the value already recorded
- **THEN** no pause or resume is issued and the call returns false

#### Scenario: NYM-VPN-SCE-00436 — Firewall toggled in decentralised mode
- **WHEN** `set_firewall_state` changes the flag while `Decentralised` or `None` is the active fetcher
- **THEN** the flag is updated and the call returns true but no fetcher is paused or resumed

### Requirement: NYM-VPN-REQ-00128 — Account summary is cached in memory and persisted best-effort
The system SHALL keep the working copy of the `VpnAccountSummary` in shared state, SHALL on `store_summary` replace the in-memory copy and enqueue a `StoreAccountSummary` storage operation, SHALL on `mark_summary_as_stale` set `stale = true` on any held summary and enqueue the same persistence operation, and MUST NOT fail the caller when the storage-op channel rejects the write.
- **Implementation**: `SharedAccountState.store_summary::nym-vpn-core/crates/nym-vpn-account-controller/src/shared_state.rs`
- **Implementation**: `SharedAccountState.mark_summary_as_stale::nym-vpn-core/crates/nym-vpn-account-controller/src/shared_state.rs`

#### Scenario: NYM-VPN-SCE-00437 — New summary fetched from the VPN API
- **WHEN** `store_summary` is called with a freshly fetched summary
- **THEN** the in-memory summary is replaced and a `StoreAccountSummary` operation is sent to the storage task

#### Scenario: NYM-VPN-SCE-00438 — Summary marked stale after a change
- **WHEN** `mark_summary_as_stale` is called while a summary is held
- **THEN** the held summary's `stale` flag is set and the updated summary is enqueued for persistence

#### Scenario: NYM-VPN-SCE-00439 — No summary held
- **WHEN** `mark_summary_as_stale` is called with no summary in memory
- **THEN** nothing is changed and no storage operation is sent

### Requirement: NYM-VPN-REQ-00129 — Controller setup failures are reported through a typed error enum
The system SHALL report construction and storage failures through the crate `Error` enum with variants distinguishing VPN API client setup, account store, key store, account summary store, storage path resolution, WireGuard keys database, ticket-type parsing and internal errors, and SHALL provide `Error::internal` to wrap an arbitrary message as `Error::Internal`.
- **Implementation**: `Error::nym-vpn-core/crates/nym-vpn-account-controller/src/error.rs`
- **Implementation**: `Error.internal::nym-vpn-core/crates/nym-vpn-account-controller/src/error.rs`

#### Scenario: NYM-VPN-SCE-00440 — WireGuard keys database fails to open
- **WHEN** `WireguardKeysDb::init` returns a `KeysDbError` during construction
- **THEN** it is converted into `Error::WireguardKeysStorage` and returned to the caller

#### Scenario: NYM-VPN-SCE-00441 — Internal error constructed from a message
- **WHEN** `Error::internal` is called with any `ToString` value
- **THEN** an `Error::Internal` variant whose display reads `internal error: <message>` is produced

### Requirement: NYM-VPN-REQ-00130 — Command sender turns method calls into request/response commands
The system SHALL, for every public `AccountCommandSender` method, create a `ReturnSender` oneshot pair, send the matching `AccountCommand` variant (read-only queries wrapped in `AccountCommand::Common`) on the unbounded command channel and await the reply; SHALL map a closed command channel or a dropped reply sender to `AccountCommandError::Internal`; SHALL send `RefreshAccountState(_, true)` for `handle_subscription_payment`; SHALL build `CreateDeeplinkParams` from the kind, name and base URL for `get_deeplink` and `get_autologin_deeplink`; and SHALL provide `AccountCommand::return_error` to answer any command variant with a given error.
- **Implementation**: `AccountCommandSender::nym-vpn-core/crates/nym-vpn-account-controller/src/command_sender.rs`
- **Implementation**: `AccountCommandSender.new::nym-vpn-core/crates/nym-vpn-account-controller/src/command_sender.rs`
- **Implementation**: `AccountCommandSender.refresh_account_state::nym-vpn-core/crates/nym-vpn-account-controller/src/command_sender.rs`
- **Implementation**: `AccountCommandSender.handle_subscription_payment::nym-vpn-core/crates/nym-vpn-account-controller/src/command_sender.rs`
- **Implementation**: `AccountCommand::nym-vpn-core/crates/nym-vpn-account-controller/src/commands/dispatch.rs`
- **Implementation**: `AccountCommand.return_error::nym-vpn-core/crates/nym-vpn-account-controller/src/commands/dispatch.rs`
- **Implementation**: `CommonCommand::nym-vpn-core/crates/nym-vpn-account-controller/src/commands/dispatch.rs`
- **Implementation**: `ReturnSender::nym-vpn-core/crates/nym-vpn-account-controller/src/commands/dispatch.rs`

#### Scenario: NYM-VPN-SCE-00442 — Command answered by the running controller
- **WHEN** `get_account_summary` is called while the run loop is alive
- **THEN** `CommonCommand::GetAccountSummary` is sent and the method resolves with the `Result<Option<VpnAccountSummary>, AccountCommandError>` the state handler placed in the `ReturnSender`

#### Scenario: NYM-VPN-SCE-00443 — Controller has exited
- **WHEN** any command method is called after the command receiver has been dropped
- **THEN** the send fails and the method returns `AccountCommandError::Internal`

#### Scenario: NYM-VPN-SCE-00444 — Subscription payment forces a fresh sync
- **WHEN** `handle_subscription_payment` is called
- **THEN** `AccountCommand::RefreshAccountState(_, true)` is sent so the controller re-fetches the summary in mandatory mode instead of trusting the cache

### Requirement: NYM-VPN-REQ-00131 — Every state handler reacts to shutdown, connectivity and firewall commands
The system SHALL, in every state handler, return `NextAccountControllerState::Finished` when the controller cancellation token is cancelled; SHALL transition from any online state to `OfflineState` when the connectivity monitor reports offline; SHALL transition from `OfflineState` to `SyncingNetworkState` in `SyncMode::Optimistic` when connectivity is restored; SHALL answer `VpnApiFirewallUp` and `VpnApiFirewallDown` in every state with `Ok(())` after calling `set_firewall_state`; and in `SyncingNetworkState`, `SyncingLocalState` and `ErrorState` MUST re-enter `SyncingNetworkState` in `SyncMode::Optimistic` when `VpnApiFirewallDown` actually lowers the flag, while `VpnApiFirewallUp` in either syncing state MUST cancel the in-flight sync task.
- **Implementation**: `AccountControllerStateHandler::nym-vpn-core/crates/nym-vpn-account-controller/src/state_machine/mod.rs`
- **Implementation**: `NextAccountControllerState::nym-vpn-core/crates/nym-vpn-account-controller/src/state_machine/mod.rs`
- **Implementation**: `PrivateAccountControllerState::nym-vpn-core/crates/nym-vpn-account-controller/src/state_machine/mod.rs`
- **Implementation**: `OfflineState::nym-vpn-core/crates/nym-vpn-account-controller/src/state_machine/offline_state.rs`

#### Scenario: NYM-VPN-SCE-00445 — Shutdown requested
- **WHEN** the cancellation token passed to `AccountController::new` is cancelled while any state handler is awaiting events
- **THEN** the handler returns `Finished` and the run loop exits

#### Scenario: NYM-VPN-SCE-00446 — Connectivity lost while ready
- **WHEN** the connectivity monitor yields an offline report in `ReadyState`
- **THEN** the handler returns `NewState(OfflineState)` and `AccountControllerState::Offline` is published

#### Scenario: NYM-VPN-SCE-00447 — Connectivity restored
- **WHEN** the connectivity monitor yields an online report in `OfflineState`
- **THEN** the handler enters `SyncingNetworkState` with `SyncMode::Optimistic`

#### Scenario: NYM-VPN-SCE-00448 — Firewall lowered during a sync
- **WHEN** `VpnApiFirewallDown` arrives in `SyncingNetworkState` and `set_firewall_state(false)` returns true
- **THEN** `Ok(())` is replied and a fresh `SyncingNetworkState` in optimistic mode is entered

### Requirement: NYM-VPN-REQ-00132 — Syncing fetches the account summary and validates it locally
The system SHALL, on `SyncingNetworkState::enter`, go to `LoggedOutState` when no account is stored, to `DecentralisedState` when the account mode is decentralised, to `ErrorState` with an `Internal` reason when device keys are missing, and otherwise spawn a fetch of `get_account_summary_with_device` using `SyncMode::Mandatory` whenever no summary is cached; in `Optimistic` mode the fetch SHALL race a 5-second timeout and any failure SHALL fall back to the cached summary, while in `Mandatory` mode a failure SHALL enter `ErrorState` with `ApiFailure` (or `AccountStatusNotActive { status: "unregistered" }` when the API answers `access_denied`/`Account not found`); a fetched summary SHALL be stored via `store_summary` before handing off to `SyncingLocalState`. `SyncingLocalState::enter` SHALL re-enter a mandatory network sync when no summary is cached or the cached summary is older than 24 hours, and otherwise SHALL check, in order: inactive account → `ErrorState(AccountStatusNotActive)`, pending subscription → `PendingSubscriptionState`, inactive subscription → `ErrorState(InactiveSubscription)`, device not active with `remaining_devices == 0` → `ErrorState(MaxDeviceReached)`, no fair usage left → `ErrorState(BandwidthExceeded)`, device not active otherwise → register the device (failure → `ErrorState(ApiFailure)`, success → mark `is_device_active`, decrement `remaining_devices` and `store_summary`), and all checks passing → `ReadyState`.
- **Implementation**: `SyncingNetworkState::nym-vpn-core/crates/nym-vpn-account-controller/src/state_machine/syncing_state/network_state.rs`
- **Implementation**: `SyncingNetworkState.enter::nym-vpn-core/crates/nym-vpn-account-controller/src/state_machine/syncing_state/network_state.rs`
- **Implementation**: `SyncingLocalState::nym-vpn-core/crates/nym-vpn-account-controller/src/state_machine/syncing_state/local_state.rs`
- **Implementation**: `SyncingLocalState.enter::nym-vpn-core/crates/nym-vpn-account-controller/src/state_machine/syncing_state/local_state.rs`
- **Implementation**: `SyncMode::nym-vpn-core/crates/nym-vpn-account-controller/src/state_machine/syncing_state/mod.rs`

#### Scenario: NYM-VPN-SCE-00449 — Optimistic fetch times out
- **WHEN** a summary is cached and the VPN API does not answer within 5 seconds in `SyncMode::Optimistic`
- **THEN** a warning is logged, the cached summary is kept, and `SyncingLocalState` runs its checks on it

#### Scenario: NYM-VPN-SCE-00450 — Mandatory fetch fails
- **WHEN** no summary is cached (or the mode is `Mandatory`) and the VPN API request fails
- **THEN** `ErrorState` is entered with `AccountControllerErrorStateReason::ApiFailure` whose context is `SYNCING_NETWORK_STATE`

#### Scenario: NYM-VPN-SCE-00451 — Cached summary older than a day
- **WHEN** `SyncingLocalState::enter` finds a summary whose `is_stale(24h)` is true
- **THEN** it returns to `SyncingNetworkState` in `SyncMode::Mandatory` without running the local checks

#### Scenario: NYM-VPN-SCE-00452 — Device registered during local check
- **WHEN** the summary shows the device inactive, `remaining_devices > 0` and fair usage left, and `register_device` succeeds
- **THEN** the summary is updated with `is_device_active = true` and `remaining_devices - 1`, persisted via `store_summary`, and `ReadyState` is entered

#### Scenario: NYM-VPN-SCE-00453 — Subscription pending
- **WHEN** the summary reports an active account whose subscription is pending
- **THEN** `PendingSubscriptionState` is entered and `AccountControllerState::PendingSubscription` is published

### Requirement: NYM-VPN-REQ-00133 — Steady states route commands and schedule periodic re-sync
The system SHALL install the VPN-API credential fetcher on `ReadyState::enter` (logging, not propagating, a failure) and clear it on `ErrorState::enter` and `LoggedOutState::enter`; SHALL re-enter `SyncingNetworkState` in `SyncMode::Optimistic` after 60 minutes in `ReadyState` and after 2 minutes in `ErrorState` or `PendingSubscriptionState`, re-entering the same state instead when the firewall is active; in `ReadyState`, `ErrorState`, `PendingSubscriptionState` and both syncing states SHALL answer `CreateAccount`/`StoreAccount` with `ExistingAccount`, `AccountBalance`/`ObtainTicketbooks` with `AccountNotDecentralised`, `RefreshAccountState(force)` with `Ok(())` followed (unless the firewall is active) by `mark_summary_as_stale` and a mandatory sync when `force` is true or an optimistic sync otherwise, a successful `ForgetAccount` with `LoggedOutState`, and a successful `ResetDeviceIdentity` with a mandatory sync; in `LoggedOutState` SHALL follow a successful `CreateAccount` and a successful `StoreAccount` with a mandatory sync (replying with the error and remaining in `LoggedOutState` when either fails), answer `ForgetAccount`/`RotateKeys`/`ResetDeviceIdentity` with `Ok(())`, identity and summary getters with `Ok(None)`, and account-requiring commands with `NoAccountStored`; in `OfflineState` SHALL handle `CreateAccount`, `StoreAccount`, `RotateKeys`, local getters and deeplink commands and answer every network-requiring command with `AccountCommandError::Offline`; and in `DecentralisedState` SHALL handle `ForgetAccount`, `RotateKeys`, `AccountBalance`, `ObtainTicketbooks`, `CancelPairingProcess`, local getters and deeplink commands and answer everything else with `AccountDecentralised`.
- **Implementation**: `ReadyState::nym-vpn-core/crates/nym-vpn-account-controller/src/state_machine/ready_state.rs`
- **Implementation**: `ReadyState.enter::nym-vpn-core/crates/nym-vpn-account-controller/src/state_machine/ready_state.rs`
- **Implementation**: `ErrorState::nym-vpn-core/crates/nym-vpn-account-controller/src/state_machine/error_state.rs`
- **Implementation**: `ErrorState.enter::nym-vpn-core/crates/nym-vpn-account-controller/src/state_machine/error_state.rs`
- **Implementation**: `PendingSubscriptionState::nym-vpn-core/crates/nym-vpn-account-controller/src/state_machine/pending_subscription_state.rs`
- **Implementation**: `LoggedOutState::nym-vpn-core/crates/nym-vpn-account-controller/src/state_machine/logged_out_state.rs`
- **Implementation**: `LoggedOutState.enter::nym-vpn-core/crates/nym-vpn-account-controller/src/state_machine/logged_out_state.rs`
- **Implementation**: `DecentralisedState::nym-vpn-core/crates/nym-vpn-account-controller/src/state_machine/decentralised_state.rs`

#### Scenario: NYM-VPN-SCE-00454 — Hourly refresh in ready state
- **WHEN** 60 minutes elapse in `ReadyState` with the firewall inactive
- **THEN** `SyncingNetworkState` is entered in `SyncMode::Optimistic` and `Syncing` is published

#### Scenario: NYM-VPN-SCE-00455 — Timer fires while firewalled
- **WHEN** the refresh timer fires in `ReadyState`, `ErrorState` or `PendingSubscriptionState` while `firewall_active` is true
- **THEN** the same state is re-entered with a fresh timer and no network sync is started

#### Scenario: NYM-VPN-SCE-00456 — Forced refresh from ready
- **WHEN** `RefreshAccountState(_, true)` arrives in `ReadyState` with the firewall inactive
- **THEN** `Ok(())` is replied, the cached summary is marked stale and `SyncingNetworkState` is entered in `SyncMode::Mandatory`

#### Scenario: NYM-VPN-SCE-00457 — Forget account fails in error state
- **WHEN** `ForgetAccount` fails in `ErrorState` or `PendingSubscriptionState`
- **THEN** the error is replied and an optimistic `SyncingNetworkState` is entered (whereas the same failure in `ReadyState` or a syncing state keeps the current state)

#### Scenario: NYM-VPN-SCE-00458 — Store account while logged out
- **WHEN** `StoreAccount` succeeds in `LoggedOutState`
- **THEN** `Ok(())` is replied and `SyncingNetworkState` is entered in `SyncMode::Mandatory`

#### Scenario: NYM-VPN-SCE-01668 — Create account fails while logged out
- **WHEN** `CreateAccount` fails in `LoggedOutState`
- **THEN** the error is replied and the controller remains in `LoggedOutState` without starting a sync

#### Scenario: NYM-VPN-SCE-00459 — Network command while offline
- **WHEN** `RefreshAccountState`, `RegisterAccount`, `ForgetAccount`, `LinkAccount`, `AccountBalance`, `ObtainTicketbooks`, `ResetDeviceIdentity`, `GetUsage`, `GetDevices` or `GetActiveDevices` arrives in `OfflineState`
- **THEN** the command is answered with `AccountCommandError::Offline` and the state is unchanged

#### Scenario: NYM-VPN-SCE-00460 — VPN-API command in decentralised mode
- **WHEN** `CreateAccount`, `StoreAccount`, `RegisterAccount`, `LinkAccount`, `ResetDeviceIdentity`, `RefreshAccountState`, `GetDeviceIdentity`, `GetUsage`, `GetDevices` or `GetActiveDevices` arrives in `DecentralisedState`
- **THEN** the command is answered with `AccountCommandError::AccountDecentralised` via `AccountCommand::return_error`

### Requirement: NYM-VPN-REQ-00134 — Storage task executes account storage operations
The system SHALL, for each `AccountStorageOp` received by the storage task, perform: `GetStoredAccount` → load the stored account and reply; `StoreAccount` → `init_keys(None)`, load the resulting device keys, store the account and reply with the `Device`; `ForgetAccount` → remove the account and device keys, attempt to remove the cached summary (logging but not propagating its failure) and reply; `ResetKeys(seed)` → `reset_keys(seed)`, reload the device keys and reply with the `Device`; `StoreAccountSummary` and `RemoveAccountSummary` → persist or remove the summary best-effort, logging a warning on failure with no reply; and SHALL map storage errors to `Error::AccountStore`, `Error::KeyStore` or `Error::AccountSummaryStore` according to the store touched.
- **Implementation**: `AccountStorage::nym-vpn-core/crates/nym-vpn-account-controller/src/storage/account.rs`
- **Implementation**: `AccountStorage.handle_storage_op::nym-vpn-core/crates/nym-vpn-account-controller/src/storage/account.rs`
- **Implementation**: `AccountStorageOp::nym-vpn-core/crates/nym-vpn-account-controller/src/storage/account.rs`

#### Scenario: NYM-VPN-SCE-00461 — Account stored through the storage task
- **WHEN** `AccountStorageOp::StoreAccount(return_tx, account)` is received
- **THEN** device keys are initialised, loaded, the account is stored, and `Ok(Device)` is sent on `return_tx`; a key-store failure yields `Err(Error::KeyStore)` and a missing key pair right after init yields `Err(Error::Internal)`

#### Scenario: NYM-VPN-SCE-00462 — Summary persistence fails
- **WHEN** `AccountStorageOp::StoreAccountSummary` is received and `store_summary` on the backing store fails
- **THEN** a warning is logged and the task continues without surfacing the error

#### Scenario: NYM-VPN-SCE-00463 — Forget account with unremovable summary
- **WHEN** `AccountStorageOp::ForgetAccount` is received and removing the summary fails after account and keys were removed
- **THEN** the failure is logged and `Ok(())` is still sent on the return channel

### Requirement: NYM-VPN-REQ-00135 — Account file cleanup removes VPN and mixnet artefacts from the data directory
The system SHALL, in `remove_files_for_account(data_dir, remove_wireguard_keys_db)`, delete the private and public device key files and the identity and encryption key pairs and ack key derived via `StoragePaths::new_from_dir`, and SHALL delete as SQLite databases the reply-SURB database and the gateway registrations database derived via `StoragePaths::new_from_dir`, plus the WireGuard keys database only when `remove_wireguard_keys_db` is true. For each SQLite database the system SHALL delete the database file first and then its `-wal` and `-shm` files. It SHALL NOT attempt to delete the `-wal` and `-shm` files when the database file exists but could not be removed. The system SHALL skip missing files, log (not return) other removal failures, additionally delete corrupted reply-SURB backups whose file name starts with the reply-SURB database name or ends with `.corrupted`, log every file left in the directory, and SHALL return `Error::StoragePaths` when storage paths cannot be derived or `Error::Internal` when the directory cannot be read.
- **Implementation**: `remove_files_for_account::nym-vpn-core/crates/nym-vpn-account-controller/src/storage/cleanup.rs`
- **Implementation**: `remove_sqlite_database::nym-vpn-core/crates/nym-vpn-account-controller/src/storage/cleanup.rs`

#### Scenario: NYM-VPN-SCE-00464 — Cleanup keeps the WireGuard keys database
- **WHEN** `remove_files_for_account` is called with `remove_wireguard_keys_db = false`
- **THEN** the device key files and mixnet artefacts are removed but the file named `DB_NAME` is not touched

#### Scenario: NYM-VPN-SCE-00465 — File already absent
- **WHEN** a listed file does not exist
- **THEN** the `NotFound` error is logged at debug level and cleanup continues to the next file

#### Scenario: NYM-VPN-SCE-00466 — Data directory unreadable
- **WHEN** `tokio::fs::read_dir(data_dir)` fails while listing leftover files
- **THEN** `Error::Internal` is returned

#### Scenario: NYM-VPN-SCE-01669 — SQLite database file cannot be removed
- **WHEN** a SQLite database file to be removed exists but its removal fails with an error other than `NotFound`
- **THEN** the failure is logged, the database's `-wal` and `-shm` files are not removed, and cleanup continues

### Requirement: NYM-VPN-REQ-00470 — StoreAccount and CreateAccount validate the mnemonic and persist a registered device
The system SHALL, in `handle_store_account`, convert the incoming `StorableAccount` to a `VpnAccount` (a parse failure yields `AccountCommandError::InvalidMnemonic`), SHALL, when the account's mode is decentralised, require via `ensure_account_exists_on_chain` that a `NyxdClient.get_account_details` lookup for the mnemonic succeeds and yields a base account (otherwise returning `AccountCommandError::AccountDoesntExistOnChain`) before persisting anything, and SHALL, in both `handle_store_account` and `handle_create_account` (which first generates a fresh mnemonic via `VpnAccount::generate_new`), send `AccountStorageOp::StoreAccount` and update `SharedAccountState.vpn_api_account` and `SharedAccountState.device` from the `Device` the storage task returns.
When `handle_create_account` is given an optional free pass code, the system SHALL redeem it via `vpn_api_client.redeem_freepass` for the newly generated account before sending any storage operation, and SHALL return the redemption error without storing the account if the redemption fails.
- **Implementation**: `ensure_account_exists_on_chain::nym-vpn-core/crates/nym-vpn-account-controller/src/commands/handler.rs`
- **Implementation**: `handle_store_account::nym-vpn-core/crates/nym-vpn-account-controller/src/commands/handler.rs`
- **Implementation**: `handle_create_account::nym-vpn-core/crates/nym-vpn-account-controller/src/commands/handler.rs`

#### Scenario: NYM-VPN-SCE-01547 — Decentralised account is not found on chain
- **WHEN** `handle_store_account` is called with a decentralised-mode account whose mnemonic has no corresponding on-chain account (or one whose account response cannot yield a base account)
- **THEN** `ensure_account_exists_on_chain` returns `AccountCommandError::AccountDoesntExistOnChain` and no storage operation is sent

#### Scenario: NYM-VPN-SCE-01548 — Valid account is stored
- **WHEN** `handle_store_account` is called with a mnemonic that parses and, if decentralised, exists on chain
- **THEN** `AccountStorageOp::StoreAccount` is sent, and on success `SharedAccountState.vpn_api_account` and `SharedAccountState.device` are populated from the returned `Device`

#### Scenario: NYM-VPN-SCE-01549 — A brand-new account is created
- **WHEN** `handle_create_account` is called without a free pass code, or with one that is redeemed successfully
- **THEN** a fresh mnemonic is generated with `VpnAccount::generate_new`, stored via the same `AccountStorageOp::StoreAccount` path, and the shared state is updated identically to a stored account

#### Scenario: NYM-VPN-SCE-01670 — Free pass redemption fails during account creation
- **WHEN** `handle_create_account` is called with a free pass code and `vpn_api_client.redeem_freepass` returns an error
- **THEN** the error is returned, no `AccountStorageOp::StoreAccount` is sent, and `SharedAccountState.vpn_api_account` and `SharedAccountState.device` are not updated

### Requirement: NYM-VPN-REQ-00471 — ForgetAccount tears down device registration, keys, files and bandwidth state before clearing storage
The system SHALL, in `handle_forget_account`, first attempt `handle_unregister_device` (logging, not propagating, its failure — except that a server response carrying `UNREGISTER_NON_EXISTENT_DEVICE_CODE_ID` is treated as success rather than an error), then clear the WireGuard keys storage (a failure here returns `AccountCommandError::Storage` and aborts before any further step), then call `remove_files_for_account(data_dir, false)` capturing but not yet returning a failure, then reset the bandwidth controller command channel, then send `AccountStorageOp::ForgetAccount` followed by `AccountStorageOp::RemoveAccountSummary`, then clear `vpn_api_account`, `device` and `vpn_account_summary` in shared state and disconnect the `NyxdClient`, and only at the end SHALL surface the captured file-removal failure, if any, as `AccountCommandError::Storage`.
- **Implementation**: `handle_forget_account::nym-vpn-core/crates/nym-vpn-account-controller/src/commands/handler.rs`
- **Implementation**: `handle_unregister_device::nym-vpn-core/crates/nym-vpn-account-controller/src/commands/handler.rs`

#### Scenario: NYM-VPN-SCE-01550 — Device was already removed server-side
- **WHEN** `handle_unregister_device` calls `update_device(.., DeviceStatus::DeleteMe)` and the API responds with `code_reference_id` equal to `UNREGISTER_NON_EXISTENT_DEVICE_CODE_ID`
- **THEN** unregistration is treated as successful and `handle_forget_account` proceeds to clear keys and storage

#### Scenario: NYM-VPN-SCE-01551 — Unregistering the device fails for another reason
- **WHEN** `handle_unregister_device` fails with any other error
- **THEN** the error is logged, not returned, and `handle_forget_account` still proceeds to clear the WireGuard keys storage and the rest of the teardown

#### Scenario: NYM-VPN-SCE-01552 — WireGuard key clearing fails
- **WHEN** `clear_keys` on the WireGuard keys storage fails during `handle_forget_account`
- **THEN** `AccountCommandError::Storage` is returned immediately and neither the file cleanup, the bandwidth reset nor the storage removal steps run

#### Scenario: NYM-VPN-SCE-01553 — File cleanup fails but the rest of teardown completes
- **WHEN** `remove_files_for_account` fails after the device was unregistered and keys cleared
- **THEN** the bandwidth controller is still reset, the account and summary are still removed from storage, in-memory state is still cleared and the Nyxd client is still disconnected, and only afterwards does `handle_forget_account` return `AccountCommandError::Storage` naming the file-removal failure

### Requirement: NYM-VPN-REQ-00472 — RegisterAccount and LinkAccount extend or attach an account without changing local storage
The system SHALL, in `handle_register_account` (used by mobile in-app purchase flows), convert the given `StorableAccount` to a `VpnAccount` and call `vpn_api_client.register_account(account, platform)`, returning its `account_token` as `RegisterAccountResponse` without storing anything locally; and SHALL, in `handle_link_account`, call `vpn_api_client.link_account` only when the supplied account is Privy-mode and `SharedAccountState.vpn_api_account` is already a stored API-mode account, otherwise returning `AccountCommandError::NoAccountStored` without contacting the API.
- **Implementation**: `handle_register_account::nym-vpn-core/crates/nym-vpn-account-controller/src/commands/handler.rs`
- **Implementation**: `handle_link_account::nym-vpn-core/crates/nym-vpn-account-controller/src/commands/handler.rs`

#### Scenario: NYM-VPN-SCE-01554 — Mobile IAP registers an account
- **WHEN** `handle_register_account` is called with a parseable mnemonic and a `Platform`
- **THEN** the API's `account_token` is returned and no `AccountStorageOp` is sent

#### Scenario: NYM-VPN-SCE-01555 — Linking requires an existing API account
- **WHEN** `handle_link_account` is called while no account is stored, or the stored account is not API-mode, or the account to link is not Privy-mode
- **THEN** `AccountCommandError::NoAccountStored` is returned and `vpn_api_client.link_account` is never called

#### Scenario: NYM-VPN-SCE-01556 — Linking succeeds
- **WHEN** `handle_link_account` is called with a Privy-mode account to link while an API-mode account is stored
- **THEN** `vpn_api_client.link_account` is called with the current account and the Privy account and success is returned

### Requirement: NYM-VPN-REQ-00473 — ResetDeviceIdentity invalidates the cached summary and fetcher; RotateKeys only rotates WireGuard keys
The system SHALL, in `handle_reset_device_identity`, send `AccountStorageOp::ResetKeys(seed)`, update `SharedAccountState.device` from the returned `Device`, call `mark_summary_as_stale` on the cached summary, and call `clear_credential_fetcher` so a fetcher bound to the old device identity is dropped and rebuilt later; and SHALL, in `handle_rotate_keys`, only clear the WireGuard keys storage, leaving the cached summary, the installed credential fetcher and the stored device identity untouched.
- **Implementation**: `handle_reset_device_identity::nym-vpn-core/crates/nym-vpn-account-controller/src/commands/handler.rs`
- **Implementation**: `handle_rotate_keys::nym-vpn-core/crates/nym-vpn-account-controller/src/commands/handler.rs`

#### Scenario: NYM-VPN-SCE-01557 — Device identity is reset
- **WHEN** `handle_reset_device_identity` succeeds
- **THEN** the cached account summary is marked stale, any installed credential fetcher is cleared, and `SharedAccountState.device` reflects the newly reset keys

#### Scenario: NYM-VPN-SCE-01558 — WireGuard keys are rotated without resetting device identity
- **WHEN** `handle_rotate_keys` is called
- **THEN** only the WireGuard keys storage is cleared — no storage op is sent, the cached summary is not marked stale, and no credential fetcher is cleared

### Requirement: NYM-VPN-REQ-00474 — Canonical account identity resolution and PrivyLink deeplinks depend on the stored account mode
The system SHALL, in `handle_get_canonical_account_identity`, return the stored account's own `id()` directly for `VpnAccountMode::Api` and `VpnAccountMode::Decentralised`, but for `VpnAccountMode::Privy` SHALL instead call `vpn_api_client.get_canonical_account_identity` and return its `canonical_account_addr`, failing with `AccountCommandError::NoAccountStored` when no account is stored; and SHALL, in `handle_get_deeplink`, refuse to create a `DeeplinkKind::PrivyLink` deeplink unless the stored account is API-mode, returning `AccountCommandError::DeeplinkError` otherwise.
- **Implementation**: `handle_get_canonical_account_identity::nym-vpn-core/crates/nym-vpn-account-controller/src/commands/common_handler.rs`
- **Implementation**: `handle_get_deeplink::nym-vpn-core/crates/nym-vpn-account-controller/src/commands/common_handler.rs`

#### Scenario: NYM-VPN-SCE-01559 — Privy account resolves its canonical identity through the API
- **WHEN** `handle_get_canonical_account_identity` is called while the stored account is Privy-mode
- **THEN** `vpn_api_client.get_canonical_account_identity` is called and its `canonical_account_addr` is returned

#### Scenario: NYM-VPN-SCE-01560 — API or decentralised account resolves locally
- **WHEN** `handle_get_canonical_account_identity` is called while the stored account is API-mode or decentralised-mode
- **THEN** the account's own `id()` is returned directly and the VPN API is not contacted

#### Scenario: NYM-VPN-SCE-01561 — PrivyLink deeplink requested without an API account
- **WHEN** `handle_get_deeplink` is called with `DeeplinkKind::PrivyLink` while no account is stored or the stored account is not API-mode
- **THEN** `AccountCommandError::DeeplinkError` is returned and no `Deeplink` is created

### Requirement: NYM-VPN-REQ-00475 — Decentralised ticketbook acquisition installs and unconditionally clears the Nyxd fetcher
The system SHALL, in `handle_obtain_ticketbooks`, install the decentralised credential fetcher via `use_decentralised_fetcher`, await `bandwidth_control_command_tx.wait_for_ticketbooks` for every `AvailableTicketbooks::ticketbook_types()`, map a wait failure to `AccountCommandError::ZkNymAcquisitionFailure`, and SHALL call `clear_credential_fetcher` unconditionally after the wait regardless of its outcome; and SHALL, in `handle_account_balance`, require a stored account (otherwise `AccountCommandError::NoAccountStored`) before querying `NyxdClient.account_balance` with its mnemonic.
- **Implementation**: `handle_obtain_ticketbooks::nym-vpn-core/crates/nym-vpn-account-controller/src/commands/decentralised_zknym_handler.rs`
- **Implementation**: `handle_account_balance::nym-vpn-core/crates/nym-vpn-account-controller/src/commands/decentralised_zknym_handler.rs`

#### Scenario: NYM-VPN-SCE-01562 — Ticketbook acquisition succeeds
- **WHEN** `handle_obtain_ticketbooks` waits successfully for every ticketbook type
- **THEN** the decentralised fetcher is cleared afterward and `Ok(())` is returned

#### Scenario: NYM-VPN-SCE-01563 — Ticketbook acquisition fails
- **WHEN** the wait for ticketbooks fails
- **THEN** `AccountCommandError::ZkNymAcquisitionFailure` is returned, but the decentralised fetcher is still cleared before returning

#### Scenario: NYM-VPN-SCE-01564 — Balance requested with no account stored
- **WHEN** `handle_account_balance` is called while `SharedAccountState.vpn_api_account` is `None`
- **THEN** `AccountCommandError::NoAccountStored` is returned and `NyxdClient.account_balance` is never called
