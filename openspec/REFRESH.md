# Specification refresh

The specifications under `openspec/specs/` were generated on 2026-09-15 against develop `fab8d89c7`. This refresh brings them up to date with develop `0ba2866d1`. This file lists what each reviewer needs to check. Delete it when no requirement is left to check: the lists of stale, deleted, not judged, broken, wrong-type and unlinked requirements, and the review findings. The retired numbers and the uncovered code are for reference.

The codex repository holds a copy of the 2026-09-15 text in `openspec/nym-vpn-client/`, so every requirement listed here is out of date there too. Do not correct the codex copy: a codex pull request removes it when this repository starts to push its specifications to codex.

A requirement that changes keeps its number. A requirement whose behaviour is gone is deleted, and its number stays retired. A scenario keeps its number while it describes the same case; a scenario that no longer applies is deleted and its number retired. New scenarios take new numbers from `openspec/ids.lock.json`. Run the checks after each edit:

```sh
python3 openspec/scripts/check_ids.py check
python3 openspec/scripts/check_names.py check
python3 openspec/scripts/gen_index.py check
```

## Where the 500 requirements stand

| State | Requirements | What to do |
|---|---|---|
| Cited code unchanged since 2026-09-15 | 178 | Nothing |
| Cited code changed, and a model judged that the requirement still holds | 184 | Nothing. Spot checks welcome |
| Cited code changed, and a model judged the requirement stale | 75 | Review the rewrite in the diff of the commit "Rewrite the requirements that the current code contradicts" |
| Cited code changed, and a model judged the behaviour gone | 1 | Confirm the deletion |
| A model could not tell from the code it saw | 14 | An owner checks the requirement against the code |
| An Implementation line cites a file or a symbol that develop no longer has | 27 | An owner rewrites or deletes the requirement |
| No Implementation line | 21 | An owner adds the links, or confirms that the behaviour is not implemented |
| An Implementation line names the wrong type, since 2026-09-15 (these 5 are also in a row above) | 5 | An owner corrects the line |
| A rewrite that review found still wrong or incomplete (also in the stale row) | 10 | An owner fixes it before accepting the rewrite. See "Review findings" |
| An unchanged requirement that now contradicts a rewrite (also in rows above) | 7 | An owner rewrites it. See "Review findings" |

The model was `claude-opus-5-5`. For each requirement it read the requirement with its scenarios, the current code around each cited symbol, and the diff of each changed file since `fab8d89c7`. For each stale requirement, a second call to the same model returned the whole block again: title, text, Implementation lines and every scenario. It kept the numbers of the requirement and of each scenario that still describes the same case. `check_ids.py assign` numbered the new scenarios. A script refused any block that changed its number, brought an unknown scenario number, or dropped an Implementation line. Two blocks drop a line on purpose, after a check by hand that the cited symbol was renamed: NYM-VPN-REQ-00201 (`TemporaryBandwidthClient` is gone; the recheck is now `BandwidthMonitor.request_upgrade_mode_recheck`) and NYM-VPN-REQ-00209 (`get_network_compatibility` is now `get_app_compatibility`).

## Stale requirements, rewritten in this refresh

Accept a rewrite by leaving it. Reject it with a review comment, or by restoring the old text in a follow-up commit. The title is the new title; "Why" is the model's reason.

The model saw only the cited code. In 63 of these 75 blocks, at least one scenario is byte-identical to its 2026-09-15 text. Such a scenario can still be wrong where it describes code outside the cited files. For example, NYM-VPN-SCE-00888 (under NYM-VPN-REQ-00257) says that the plan page shows fallback pricing text when no pricing is resolved. `PlanPage` in `OnboardingPageContent.kt` now keeps that text invisible until pricing resolves. Read the unchanged scenarios of each block too.

| Requirement | Spec | Why |
|---|---|---|
| NYM-VPN-REQ-00023 Non-store flavours are inert and report billing unavailable | `apps-android-billing` | In both inert implementations, `launchPurchaseFlow` now takes a `trialEligible` argument and returns `PurchaseFlowResult.Failed("Billing unavailable")`, so it is no longer a plain no-op. Both classes also gained a `hasRenewingSubscription()` that returns `false`, which the requirement did not cover. |
| NYM-VPN-REQ-00024 Play Billing connection is established once, reconnects automatically, and refreshes purchases on success | `apps-android-billing` | The BillingClient builder now calls `.enableAutoServiceReconnection()`. The requirement text leaves this out, and scenario NYM-VPN-SCE-00080 says no automatic reconnection is attempted, so both are out of date. The skip-when-ready path, publishing the setup result, the refresh on OK, `isReady` and `endConnection` have not changed. |
| NYM-VPN-REQ-00025 Subscription catalogue is fetched for the three Nym products | `apps-android-billing` | The current product-details query asks for three SUBS products: `ProductId.Monthly`, `ProductId.SixMonths` and `ProductId.Yearly`. The requirement names only two. The rest of the described behaviour still matches `fetchSubscriptions()`. |
| NYM-VPN-REQ-00026 Purchase flow is launched with the selected subscription offer and the user's account id | `apps-android-billing` | `launchPurchaseFlow` now takes `trialEligible` and returns a `PurchaseFlowResult`. Instead of using the first priced offer, it maps every priced offer to a `SubscriptionOffer` and lets `SubscriptionOfferSelector.select` choose one. When nothing is selected it logs `PurchaseFlowNoBasePlan` and returns `Failed`. |
| NYM-VPN-REQ-00027 Active subscription is determined from owned Nym products | `apps-android-billing` | hasActiveSubscription now returns Boolean? through queryActiveSubscriptions. It resolves null, not false, when the client is not ready and when the purchases query is not OK. The OK path still resolves true only for a PURCHASED purchase with a recognised Nym product id. |
| NYM-VPN-REQ-00030 Play product details are reduced to display-ready product data | `apps-android-billing` | The free-trial lookup now only considers pricing phases of offers with a non-null offerId, so a zero-priced phase in a base plan without an offerId no longer counts as a trial. The text and scenario 00097 need this condition, and a new scenario covers the base-plan case. |
| NYM-VPN-REQ-00031 App-layer billing manager isolates callers from store exceptions | `apps-android-billing` | `hasActiveSubscription()` now returns `Boolean?` and gives `null` instead of `false` when the library call throws. `launchPurchaseFlow` now takes `trialEligible`, logs it, and returns a `PurchaseFlowResult`, with `PurchaseFlowResult.Failed` on exception. There is also a new `hasRenewingSubscription()` that returns `null` on failure. |
| NYM-VPN-REQ-00032 Billing contract and models are flavour-neutral | `apps-android-billing` | The `Billing` interface changed. `launchPurchaseFlow` now takes a `trialEligible` argument and returns `PurchaseFlowResult`. `hasActiveSubscription` now returns `Boolean?`, and there is a new `hasRenewingSubscription(): Boolean?`. `ProductId` gained a `SixMonths("nym.six_months")` entry, so `fromId` now resolves that string. The other model types and all three scenarios still match the code. |
| NYM-VPN-REQ-00438 The Compose UI reaches VpnCoreController by binding to VpnService, not through any daemon RPC | `apps-android-nym-vpn` | VpnServiceApiImpl.systemBlocksWithoutVpn() no longer delegates to VpnCoreController. It calls a lockdownProbe that VpnService supplies from its own isAlwaysOn and isLockdownEnabled flags. The binding path has not changed, and every other method still forwards to core. |
| NYM-VPN-REQ-00439 VpnService runs as a foreground service whose persistent notification tracks tunnel state | `apps-android-nym-vpn` | The code now has a `released` flag that `VpnCoreController.release()` sets from `onDestroy`. Once it is set, publishState and ConfigChanged handling no longer update the notification, connectLocked returns NotReady without promoting the service, and disconnectLocked skips the tun close and the foreground/notification teardown; the requirement does not mention this condition. |
| NYM-VPN-REQ-00260 The passphrase is loaded from the backend on reveal after device authentication | `apps-android-passphrase` | `PassphraseViewModel` no longer loads the mnemonic in `init`. Now `reveal(cryptoObject)` loads it, and only after `DeviceAuthGate.verify` succeeds. Failures are caught, logged and shown in a snackbar. The new `lock()` method, also called from `onCleared()`, clears the passphrase. `ServiceBackedBackendManager.getMnemonic` has not changed. |
| NYM-VPN-REQ-00261 The passphrase is hidden until the user explicitly reveals it | `apps-android-passphrase` | The reveal state is now `passphrase.isNotEmpty()`. It becomes true only after device authentication, when viewModel.reveal(cryptoObject) fills in the passphrase, and the screen locks again on ON_STOP. The download action was removed, so two export buttons are left (copy and save), not three. |
| NYM-VPN-REQ-00264 Copy hands the space-joined passphrase to the sensitive clipboard helper | `apps-android-passphrase` | The copy handler no longer starts a coroutine or builds a `ClipData.newPlainText(text, text)` clip. It now calls `context.copySensitiveToClipboard(...)` directly with the words joined by a single space, and the excerpts don't show how that extension builds the clip. |
| NYM-VPN-REQ-00287 The processing sheet starts processing, renders the step bar and copy, and navigates on completion | `apps-android-processing` | On completion, the component now chooses how to navigate based on the destination. A `Route.Main` destination goes through `navigateAndForgetToMain` with `autoStart = autoConnect && succeeded`, using the new `autoConnect` parameter. Every other route still uses `navigateAndForget`. The requirement only described plain navigate-and-forget. |
| NYM-VPN-REQ-00177 The tunnel extension bootstraps file logging in init and configures the core logger at tunnel start | `apps-apple-nym-vpn` | `init` still creates the `TunnelActor` and bootstraps swift-log with the `.tunnel` `FileLogHandler` (plus `OSLogHandler` in DEBUG builds). But `initLogger` is now called from `startTunnel` once the tunnel configuration is loaded. It now receives the `.library` log file path instead of the logs directory, and Sentry monitoring follows `mixnetConfig.isErrorReportingEnabled` instead of always being on. |
| NYM-VPN-REQ-00178 Starting the tunnel requires a saved mixnet configuration and a running service | `apps-apple-nym-vpn` | `TunnelActor.lastError` is gone, so `waitUntilStarted()` now ignores `.error` states without recording anything. The offline error is now thrown as `ErrorReason(.offline).nsError`. `startTunnel` now calls `configureLogger(isErrorReportingEnabled:)`, and the service and its command sender are now stored in `TunnelActor` (`setVpnService`, `withCommandSender`). |
| NYM-VPN-REQ-00179 The gateway-independence pre-flight can suspend connection until the user consents | `apps-apple-nym-vpn` | TunnelActor no longer has `lastError`. `reportNeedsRelaxedIndependence()` now sets only `tunnelState`, and `clearError()` now sets an error `tunnelState` back to nil. Scenario 00615 and the error-clearing sentence are updated to match, and the pre-flight now reaches the command sender through `withCommandSender`. |
| NYM-VPN-REQ-00180 Stopping the tunnel shuts the service down and detaches the provider | `apps-apple-nym-vpn` | `TunnelActor` no longer has `lastError`. `clearError()` now resets an `.error` `tunnelState` to nil. The provider no longer holds `vpnService` or `commandSender`: `stopTunnel` calls `tunnelActor.shutdownVpnService()`, which shuts the service down and releases both from the actor. |
| NYM-VPN-REQ-00181 App messages are JSON-encoded commands answered only for status | `apps-apple-nym-vpn` | `.status` now returns a JSON-encoded `TunnelStateResponse` with ISO-8601 dates, not a `TunnelStatusResponse`. Commands now go through `tunnelActor.withCommandSender`, and custom DNS now calls `setCustomDns(dnsServers: [DnsServer](plainDnsAddresses:))`. Error swallowing, the fronting-mode mapping and the gateway-independence follow-up still hold. |
| NYM-VPN-REQ-00183 The tunnel actor serialises library events and drives NEPacketTunnelProvider reassertion | `apps-apple-nym-vpn` | The current code has no `lastError` property. On `.error(reason)` it only cancels the tunnel when that condition applies and sets `tunnelState = .error(reason)`, so the requirement text and scenario NYM-VPN-SCE-00630 must say `tunnelState` instead of `lastError`. |
| NYM-VPN-REQ-00185 The iOS app initialises shared managers and protects the screen when inactive | `apps-apple-nym-vpn` | `initLogger` is now called with `logFilePath` (the logs directory plus `Constants.appLibraryLogFileName`), not `logDir`. Its log level now comes from `ConfigurationManager.shared.debugLevel` (`.debug` or `.info`) instead of a fixed `.debug`; the rest of the requirement and all scenarios still match the code. |
| NYM-VPN-REQ-00369 XPC connections are served to tonic as pre-authenticated transports carrying peer credentials | `apps-apple-xpc` | `Connected` for `XpcConnection` no longer uses unit `ConnectInfo`. It now uses `Option<PeerCredentials>` and returns the stored credentials. The daemon listener attaches `PeerCredentials` to each accepted connection: the user id comes from `effectiveUserIdentifier` and the audit session id from `auditSessionIdentifier`. The stream, the drop guard and the authentication-layer wrapping are unchanged. |
| NYM-VPN-REQ-00114 Outbound connections are established per route with per-platform interface binding | `apps-nym-socks5-proxy` | `serve_socks5` now makes a routing decision for each resolved address and drops the addresses whose decision is `Reject`. `connect_to_target` then picks the default-interface or tunnel binding separately for each remaining address. The requirement still describes one decision for the whole connection that applies to every resolved address. |
| NYM-VPN-REQ-00230 Program arguments are parsed into one subcommand, with the table style taken from the environment | `apps-nym-vpnc` | `ProgramArgs` no longer has a global `--table-style` option. It now holds only the subcommand. The table style comes from the `TABLE_STYLE` environment variable through `TableStyle::from_env`, and the long help gets extra text from `TableStyle::env_help()`. The hidden `GetConfig` subcommand was also removed. |
| NYM-VPN-REQ-00232 Connect and reconnect drive the tunnel through the daemon | `apps-nym-vpnc` | Reconnect now fails when the daemon rejects the request and has its own --wait option. With --wait, the command subscribes to events before it sends the request. A connect that is not accepted prints the current state and returns at once if that state is connected. The wait and offline messages have changed, and the command now fails if the event stream ends early. |
| NYM-VPN-REQ-00246 Network environment is established from the cached network configuration | `apps-nym-vpnd` | `setup_environment` now also passes `NetworkCache::new` a VPN API URL override. It reads the override at compile time from `NYM_VPN_API_URL_OVERRIDE` with `option_env!` and passes none when the variable is unset. The rest of the requirement still holds: the cache lookup, the fetch fallback, the export to the environment, and directory creation in `run_standalone`. |
| NYM-VPN-REQ-00257 Android onboarding resolves plan pricing from Play products and trial eligibility | `apps-onboarding` | Edited by hand after review. The view model now refreshes trial eligibility and awaits it together with `awaitProducts` (5 s timeout), then sets `planPricing` once with `OnboardingPlanPricing.resolve`, which falls back to `FALLBACK`. The Play availability check, `initialize()` and `fetchSubscriptions()` moved into the `awaitProducts` extension in `BillingProducts.kt`. |
| NYM-VPN-REQ-00171 Shared constants pin the cross-layer contracts with the Tauri host and stylesheet | `apps-tauri-nym-vpn` | PROFILES is now ordered ['safest', 'mostPrivate', 'fastest', 'random']. A new event constant, ConflictDetectedEvent = 'conflict-detected', was added to the block marked as declared in src-tauri/src/events.rs. The other cited constants have not changed. |
| NYM-VPN-REQ-00301 The main window is created hidden with an injected environment and stays resident on close | `apps-tauri-src` | `WindowInitEnv` no longer has the `default_quic` flag. It now has `default_bridge_mode`, set from `DEFAULT_BRIDGE_MODE`, so the injected `window._APP` JSON carries a default bridge mode instead of a QUIC flag. Everything else in the requirement and all its scenarios still match the code. |
| NYM-VPN-REQ-00302 Backend state changes are emitted to the frontend as named Tauri events | `apps-tauri-src` | The current code adds a `conflict-detected` event, which `AppHandleEventEmitter.emit_conflict_detected` sends with a `ConflictDetected` payload. The requirement's list of events does not include it. The rest of the requirement still matches the code. |
| NYM-VPN-REQ-00319 The frontend TrayProvider publishes localised labels from the app store | `apps-tauri-tray` | The provider now renders its children inside the `TrayContext` element itself (`<TrayContext value={null}>`) instead of `TrayContext.Provider`. Everything else in the requirement still matches the code. |
| NYM-VPN-REQ-00348 Installing the Windows service excludes it from Windows Error Reporting and configures recovery actions, dependencies, and a system identity | `apps-windows-service` | `install_service` now starts by calling `crate::core_dumps::disable()` to exclude the service from Windows Error Reporting. If that call fails, installation stops with the context "Failed to exclude service from Windows Error Reporting". The rest of the install flow and `get_service_info` have not changed. |
| NYM-VPN-REQ-00381 The desktop/iOS filtering resolver consults the ad-blocker before forwarding upstream | `core-ad-blocker` | `resolve_forward` now answers conflict-detection probe queries (A/CNAME for `nym_conflict::PROBE_DOMAIN`) directly with `nym_conflict::PROBE_ADDR` before it calls `should_block`, whatever the filter state. So the requirement's claim that `should_block` runs on every forwarded query needs this exception. |
| NYM-VPN-REQ-00491 The client selects usable bridge transports from the entry gateway's bridge parameters | `core-bridges` | `get_bridge_params` still picks only the advertised QUIC transport and returns None when the gateway has no bridge parameters. A new function, `bridge_candidates(allow_fallback)`, returns the QUIC bridges plus the gateway's usable TLS and SSH bridges as fallbacks when fallback is allowed, and never treats other advertised types as bridges. So the claim that only QUIC is ever selected is out of date. |
| NYM-VPN-REQ-00492 Entry-gateway selection is restricted to gateways supporting the bridge transport when bridges are used | `core-bridges` | select_entry no longer uses a general bridge-parameter filter. When bridges are used it adds a transport-specific filter: TLS or SSH if the user pinned that transport, QUIC otherwise. Bridges apply only to WireGuard tunnels, and when the bridge filter alone empties the candidate list, selection returns EntryGatewayHasNoBridge. |
| NYM-VPN-REQ-00496 Firewall exceptions cover bridge endpoints and exclude the direct WireGuard entry endpoint for bridge attempts | `core-bridges` | The firewall rules now depend on a per-attempt `use_bridges` flag, not on `bridges_enabled()` plus bridge parameters. The flag is set only for WireGuard tunnels: always with BridgeMode::On, never with Off, and switching on or off at each reconnect with Auto. The endpoints now come from `bridge_endpoints_for(entry_gateway, bridge_fallback)`, and the direct WireGuard entry endpoint is left out only when the attempt uses bridges. |
| NYM-VPN-REQ-00384 Re-enabling is idempotent and self-heals from a finished or errored wrapper | `core-crypto-rpc-proxy` | The re-enable logic itself has not changed. Two things in the scenarios are now wrong: the field `lazy_socks5_handle` is now called `lazy_socks5_task`, and shutdown no longer aborts the task handles. It cancels the shared token and then only awaits them. |
| NYM-VPN-REQ-00480 A single custom URL scheme is registered on every platform, with verified App Links on Android | `core-deeplinks` | The Android manifest now registers verified App Links (`autoVerify="true"`) for `https://nym.com/app/privy/return` and `https://nym.com/app/payment/return`, and it marks the `nymvpn` intent-filters as legacy. So the claim that no client relies on App Links, and that every client rejects non-`nymvpn` schemes, is no longer true for Android. Apple and Tauri still match the old text. |
| NYM-VPN-REQ-00481 The inbound URL surface is limited to defined login-return and account/payment-return links | `core-deeplinks` | Android now also declares two auto-verified https App Links on nym.com (/app/privy/return and /app/payment/return) and keeps the nymvpn scheme only as legacy. Every link goes through AppDeepLinkParser, links it rejects are dropped, PrivyReturn goes to handleDeepLinkAuth and PaymentReturn goes to handlePaymentReturn. Apple's handleURL is unchanged. |
| NYM-VPN-REQ-00488 Platform receivers capture the callback and present the handoff consistently | `core-deeplinks` | On Android, `captureDeepLink` now accepts only `ACTION_VIEW` intents. It ignores relaunches from recents and is skipped when saved state is restored. It parses the link with `AppDeepLinkParser`, drops links that fail to parse, and stores the parsed `AppDeepLink` in `pendingDeepLink`. `fetchAutologin` now checks device auth with `deviceAuthGate.verify` before it can reach `PinReady`. The Apple and Tauri behaviour is unchanged. |
| NYM-VPN-REQ-00397 Connectivity is probed through pluggable ICMP and TCP implementations of a common trait | `core-nym-connection-monitor` | `ProbeError::is_send_failure` was removed. The trait now has `is_timeout`, a required `probe_identifier()` and a default `skip_sentry()`, and `IcmpProbeError` returns true from `skip_sentry` for any `Send` error. The probe implementations and the interface binding are unchanged, so all three scenarios still apply. |
| NYM-VPN-REQ-00399 A mock probe deterministically simulates outcomes for testing the monitor under virtual time | `core-nym-connection-monitor` | `MockProbeError`'s `ProbeError` impl no longer has `is_send_failure`. It now implements `probe_identifier`, which returns `None`, so the text and scenario NYM-VPN-SCE-01357 that mention `is_send_failure` must change. Playback order, the repeating fallback and the cap at the caller's timeout for `Succeed` are unchanged. |
| NYM-VPN-REQ-00087 The gateway cache seeds itself from disk or the builtin snapshot at startup | `core-nym-gateway-directory` | Builtin-seeded entries are no longer backdated by MAX_CACHE_AGE + 1s. They are now stored with no last-updated time (`None`) and always count as stale. A disk-seeded entry whose age cannot be subtracted from now is also stored as `None` (stale) instead of falling back to `now`. |
| NYM-VPN-REQ-00461 Gateways expose composable filters combined for selection | `core-nym-gateway-directory` | `GatewayFilter` now has two more variants, `TlsEnabled` and `SshEnabled`. `matches_filter` matches them by looking for `TlsPlain` or `SshPlain` among the gateway's usable bridge transports. The list of variants in the requirement must include them. The rest still holds. |
| NYM-VPN-REQ-00413 The shared Apple path monitor derives connectivity from NWPathMonitor with a debounced, timeout-bounded initial state | `core-nym-offline-monitor` | On simulator builds (`target_env = "sim"`), `map_network_path_to_connectivity` now maps `Satisfiable`/`Satisfied` paths to `PresumeOnline` instead of to per-family `Status` flags, and the requirement does not mention this. All other described behaviour is unchanged. |
| NYM-VPN-REQ-00117 Controller construction loads persisted state and selects an initial state from connectivity | `core-nym-vpn-account-controller` | `AccountController::new` now takes an `AccountControllerClients` bundle (VPN API client and `NyxdClient`) and an `AccountControllerChannels` bundle (bandwidth controller request sender and a new `PairingEventSender`). It also starts a task that stores mnemonics from pairing results and forwards pairing events. Loading the stored state, choosing the initial state and the error handling are unchanged. |
| NYM-VPN-REQ-00133 Steady states route commands and schedule periodic re-sync | `core-nym-vpn-account-controller` | In LoggedOutState, CreateAccount now starts a mandatory sync only when it succeeds. On failure it sends the error back and stays in the same state, as StoreAccount does. DecentralisedState now handles CancelPairingProcess itself instead of answering it with AccountDecentralised. |
| NYM-VPN-REQ-00135 Account file cleanup removes VPN and mixnet artefacts from the data directory | `core-nym-vpn-account-controller` | The function now deletes the WireGuard keys database (only when the flag is true), the reply-SURB database and the gateway registrations database through `remove_sqlite_database`. That helper also deletes the `-wal` and `-shm` side files, but skips them when the database file exists and could not be deleted. The requirement mentioned neither the side files nor that condition. All three scenarios still hold, and one scenario was added for the skip case. |
| NYM-VPN-REQ-00470 StoreAccount and CreateAccount validate the mnemonic and persist a registered device | `core-nym-vpn-account-controller` | handle_create_account now takes an optional free pass code. When a code is given, it redeems the code through vpn_api_client.redeem_freepass before anything is stored, and a failed redemption returns the error without sending any storage operation. The store-account path and ensure_account_exists_on_chain have not changed. |
| NYM-VPN-REQ-00151 Network API URL descriptors are converted to HTTP client URLs | `core-nym-vpn-api-client` | `VpnApiClientError::InvalidUrl` now has a `reason` field alongside `url`, and it holds the text of the underlying parse or `Url::new` error. The requirement text and scenario NYM-VPN-SCE-00521 only mention `url`. Everything else in the requirement is unchanged. |
| NYM-VPN-REQ-00153 Public directory and discovery endpoints are fetched without authentication | `core-nym-vpn-api-client` | Endpoints, query parameters, missing bearer tokens and retry behaviour still match. But every cited call now maps errors with a single `VpnApiClientError::from`, so the endpoint-specific error variants named in scenarios 00527 and 00529 no longer exist and those scenarios are reworded. |
| NYM-VPN-REQ-00154 Account registration and linking build platform-specific request bodies | `core-nym-vpn-api-client` | `post_account` and `link_account` now turn HTTP client errors into `VpnApiClientError` with `VpnApiClientError::from`, not the dedicated `PostAccount` / `LinkPrivyAccount` variants. The endpoints, retry, AccountKind choice, purchase_token handling, signed linking message and the AccountError on a signing failure are unchanged. |
| NYM-VPN-REQ-00155 Device lifecycle operations use PATCH for status changes and removal | `core-nym-vpn-api-client` | `delete_device` no longer wraps failures in a `VpnApiClientError::DeleteDevice` variant. It now converts the HTTP client error with `.map_err(VpnApiClientError::from)`. Everything else in the requirement still matches the code. |
| NYM-VPN-REQ-00158 URLs are resolved to socket addresses limited to one IPv4 and one IPv6 address | `core-nym-vpn-api-client` | The optional per-family limit parameter was removed. The functions now always return at most the first IPv4 and the first IPv6 address. A missing host or port now returns `InvalidUrl` with a reason instead of `UrlError`, and a resolution failure now returns `DnsResolution { failures }` holding a `DnsResolutionFailure`. |
| NYM-VPN-REQ-00159 Errors wrap the HTTP failure and expose structured backend errors | `core-nym-vpn-api-client` | The per-endpoint variants (GetAccount, RegisterDevice, RequestZkNym, GetHealth and the others) were removed. Every HTTP failure now goes into a single `VpnApiClientError::HttpClient(Box<HttpClientError>)` variant, which `From<HttpClientError>` creates. `http_client_error()`, the `TryFrom`/`extract_error_response` behaviour, the shape of `NymErrorResponse` and the three code ID constants have not changed. |
| NYM-VPN-REQ-00163 Resolver overrides pre-resolve API and front domains in parallel | `core-nym-vpn-api-client` | `from_urls` now calls `url_to_socket_addr(&url)` without the `(1, 1)` per-family limit. It collects the per-domain failure records into `VpnApiClientError::DnsResolution { failures }` instead of `HostnamesResolutionError { hostnames }`, and any other resolution error is returned unchanged. |
| NYM-VPN-REQ-00164 Remaining account, free-pass, subscription and zk-nym endpoints map to fixed paths and authorization | `core-nym-vpn-api-client` | Paths, response types, bodies and authorization still match the code. But every cited endpoint now converts errors with `.map_err(VpnApiClientError::from)` instead of its own variant, so the variant names (ApplyFreepass, GetDeviceZkNyms, …) no longer describe the code. |
| NYM-VPN-REQ-00424 Cleanup closes the request journal; reset deletes it | `core-nym-vpn-credential-fetcher` | `PendingCredentialRequestsStorage.reset` now also removes the SQLite `-wal` and `-shm` sidecar files after deleting the `.db` file. It skips any that don't exist and returns `RemoveStorage` if any other removal fails. The cleanup path and the token cancellation are unchanged. |
| NYM-VPN-REQ-00194 Sentry is initialised only when a DSN is configured | `core-nym-vpn-lib` | The diff removes the `EXCLUDED_ERRORS` list and the `before_send` hook, so transient connectivity errors are no longer downgraded to `Debug`. The rest still matches the code: how the DSN is resolved, the `None` result with its diagnostic, PII disabled, the anonymised user id and the `os_version` tag. |
| NYM-VPN-REQ-00196 Gateway client is repointed when the network environment changes | `core-nym-vpn-lib` | update_caches_for_network no longer clears the gateway or topology cache and no longer takes a topology handle. It now passes a caller-supplied min_gateway_performance to GatewayConfig::new and only replaces the gateway client. |
| NYM-VPN-REQ-00200 Bandwidth query errors and top-up failures decide whether the tunnel is torn down | `core-nym-vpn-lib` | The DeprecatedTopUpWireguard variant was removed from SpecificGatewayError, and is_no_retry now matches only TopUpWireguard, so scenario NYM-VPN-SCE-00694 must stop naming the deprecated variant. The rest of the requirement still matches the excerpts. The diff was cut off, so the logic for failed checks in a row could not be checked and is left as it was. |
| NYM-VPN-REQ-00201 Upgrade mode status from the gateway controls whether a zk-nym top-up is attempted | `core-nym-vpn-lib` | The query no longer adjusts any check interval because DepletionRate was removed. handle_bandwidth_query now updates the leg's estimate in SystemBandwidthMonitor and computes needs_top_up from entry_meets_target()/exit_meets_target(). TemporaryBandwidthClient was removed, and rechecks now go straight through the leg's bandwidth client in BandwidthMonitor.request_upgrade_mode_recheck. The upgrade-mode branching itself is unchanged. |
| NYM-VPN-REQ-00476 The bandwidth monitor wires one independent metadata client per gateway leg, bound to that gateway's own tunnel-private address | `core-nym-vpn-lib` | The deprecated authenticator path and the `TemporaryBandwidthClient` Deprecated/Latest selection were removed. `construct_bandwidth_client(bind_ip, signal_channel, gateway)` now always builds a `MetadataClient`, so there is no longer a per-leg check of the version or probe data. The entry and exit legs still get separate clients, bind IPs and TunUp receivers. |
| NYM-VPN-REQ-00204 RpcClient connects to the daemon over the platform IPC socket | `core-nym-vpn-proto` | On Linux, `RpcClient::new` now returns `Error::NoAuthenticationAgent` when the inner io::Error wraps `nym_ipc::client::NoAuthenticationAgent`, and this check runs before the permission-denied check. The Linux `AuthenticationRequired` message now also mentions a password prompt. |
| NYM-VPN-REQ-00208 Structured settings are converted to proto request messages | `core-nym-vpn-proto` | `set_custom_dns` now takes a `Vec<DnsServer>` and builds the request with `proto::DnsServerList::from`. It no longer maps `IpAddr` values into a `proto::IpAddrList`. `set_network` and `set_fronting_mode` still work as described. |
| NYM-VPN-REQ-00209 Read-only daemon queries decode compatibility, flag and list payloads | `core-nym-vpn-proto` | `get_network_compatibility` was renamed to `get_app_compatibility`. It now returns `AppCompatibility::from(response)` for the whole response, so an absent payload is no longer kept as `None`. `get_default_dns` now decodes into `Vec<DnsServer>` instead of `Vec<IpAddr>`, and conversion failures still map to `Error::InvalidResponse`. |
| NYM-VPN-REQ-00211 Failures are normalised into a single Error enum | `core-nym-vpn-proto` | The `Error` enum now has a Linux-only `NoAuthenticationAgent` variant. `RpcClient::new` returns it when the connect error comes from `nym_ipc::client::NoAuthenticationAgent`, and it checks for this before the PermissionDenied check. The requirement's list of five variants is therefore incomplete. The existing scenarios still match the code. |
| NYM-VPN-REQ-00212 Platform-specific RPCs are compiled only for their targets | `core-nym-vpn-proto` | `is_split_tunnel_supported` used to be compiled only for Linux, macOS and Windows. It is now compiled for every target except Android and iOS. The compile conditions of all the other methods still match the requirement. |
| NYM-VPN-REQ-00331 Android computes tunnel networks for VpnService routes | `core-tunnel-provider` | With LAN bypass on, `compute_tunnel_networks` no longer goes through `nym_firewall_config::keep_on_tunnel_after_lan_bypass()`. It now adds back two single-host networks built from `nym_network_defaults::WG_TUN_DEVICE_IP_ADDRESS_V4` and `WG_TUN_DEVICE_IP_ADDRESS_V6`, which the code comment gives as 10.1.0.1 / fc01::1. The text and scenario 01127 are reworded to match; nothing else changed. |
| NYM-VPN-REQ-00335 Connecting resolves API hosts, applies backoff, selects bridge use and bounds reconnect attempts | `core-tunnel-state-machine` | On reconnect, `bridge_mode` now decides whether the next attempt uses bridges: Auto flips the choice, On always uses bridges and Off never does. Gateways are also discarded when the next attempt switches to bridges, and `reconnect_decision` now takes a pinned-gateways input. The backoff and the desktop resolve and firewall flow are unchanged. |
| NYM-VPN-REQ-00336 The tunnel monitor establishes the tunnel in ordered phases and reports progress | `core-tunnel-state-machine` | `RegistrationFailed` now names the exit gateway when the error is `RegistrationClientError::ExitGatewayRegisterLp`, and the entry gateway for any other error. The clock-skew resync also stops when the attempt is cancelled. The other phases still match the code. |
| NYM-VPN-REQ-00338 Gateway pairs are selected continuously according to settings, blacklist and independence rules | `core-tunnel-state-machine` | An Auto entry or exit with no usable location now falls back to random ordering and sends a FallbackToRandomEntry/FallbackToRandomExit event instead of returning NeedsDeviceLocation. US locations are no longer compared per region, the blacklist skips pinned gateways, and bridges use a separate use_bridges flag that picks the filter from transport_preference and can return the new EntryGatewayHasNoBridge error. |
| NYM-VPN-REQ-00343 WireGuard and mixnet tunnels are started in the platform-appropriate mode with bridge and mobile handling | `core-tunnel-state-machine` | In both the TunTun and Netstack paths, the exit peer is no longer configured with `AllowedIps::All`. It now gets `AllowedIps::Specific(allowed_ips(&tunnel_constants))`, a list built from the tunnel constants, so the claim that "the exit peer allows all" is wrong. |
| NYM-VPN-REQ-00479 The Error state accepts Block and settings updates without reconnecting | `core-tunnel-state-machine` | The ErrorState SetTunnelSettings handler now also calls `update_default_dns_servers(None)` when the default DNS setting changes, and the requirement's list of handler steps leaves this out. Everything else in the requirement still matches the code, and no field triggers a reconnect. |
| NYM-VPN-REQ-00433 Client WireGuard keypairs are generated per gateway, cached with a randomized TTL, and can be bulk-invalidated | `core-wireguard-tunnel` | `random_keys()` now passes `rand::rng()` to `WireguardKeys::generate_new`, which only requires `R: CryptoRng`, instead of `rand::rngs::OsRng`. The claim that keys come "via the OS CSPRNG" is no longer accurate. Caching, expiry, the TTL, ephemeral expiry and bulk clearing are unchanged. |

## Requirements deleted because the behaviour is gone

| Requirement | Spec | Why |
|---|---|---|
| NYM-VPN-REQ-00265 Download writes the passphrase to a user-chosen text file | `apps-android-passphrase` | The diff removes the file-saver launcher, the ACTION_CREATE_DOCUMENT intent and the onDownloadClick parameter. PassphraseActions now gets only the copy and save callbacks, so the download-to-file behaviour no longer exists. |

## Retired scenario numbers

| Requirement | Scenarios |
|---|---|
| NYM-VPN-REQ-00164 | NYM-VPN-SCE-00566 |
| NYM-VPN-REQ-00194 | NYM-VPN-SCE-00670 |
| NYM-VPN-REQ-00209 | NYM-VPN-SCE-00720 |
| NYM-VPN-REQ-00230 | NYM-VPN-SCE-00799 |
| NYM-VPN-REQ-00265 | NYM-VPN-SCE-00910, NYM-VPN-SCE-00911, NYM-VPN-SCE-00912 |
| NYM-VPN-REQ-00476 | NYM-VPN-SCE-01566 |

## Review findings

Three reviewers read the rewrites against the code after the model run. Paths are relative to the repository root.

### Fixed by hand after review

| Requirement | Change |
|---|---|
| NYM-VPN-REQ-00257 | Covers `awaitProducts` and `isPlayBillingSupported`, with Implementation lines. NYM-VPN-SCE-00885 and NYM-VPN-SCE-00886 keep their numbers with new outcomes. NYM-VPN-SCE-00888 describes the invisible subtitle |
| NYM-VPN-REQ-00181 | NYM-VPN-SCE-00623 names `TunnelActor.clearError()`, not the removed `lastError` |
| NYM-VPN-REQ-00114 | NYM-VPN-SCE-01640 names `RoutingDecision::VpnTunnelInterface` |
| NYM-VPN-REQ-00027 | Lists `nym.six_months` |
| NYM-VPN-REQ-00264 | Implementation line for `copySensitiveToClipboard` |
| NYM-VPN-REQ-00369 | Implementation lines for `PeerCredentials` and `ListenerDelegate` |
| NYM-VPN-REQ-00439 | `connectLocked` returns `NotReady` only after the `VpnService.prepare` checks (also NYM-VPN-SCE-01630) |
| NYM-VPN-REQ-00424 | The fetcher's `reset()` returns a `CredentialFetcherError` that wraps `RemoveStorage` (also NYM-VPN-SCE-01672) |
| NYM-VPN-REQ-00196 | `replace_gateway_client` clears the cached gateways when the performance thresholds change (also NYM-VPN-SCE-00674) |
| NYM-VPN-REQ-00496 | Cites `bridge_endpoints_for`; the firewall clauses apply on desktop only |
| NYM-VPN-REQ-00481, NYM-VPN-REQ-00488 | Implementation line for `AppDeepLinkParser`; NYM-VPN-REQ-00481 no longer says "exactly two hosts" |

### Rewrites that are still wrong or incomplete

An owner fixes these before the rewrite is accepted.

| Requirement | Finding | Evidence |
|---|---|---|
| NYM-VPN-REQ-00343 | The text still says "when `bridges_enabled`" and "10 s connect timeout". The code uses `bridge_mode`, and QUIC gets 5 s when TLS or SSH candidates exist, then 10 s. NYM-VPN-SCE-01173 names `enable_bridges`. NYM-VPN-SCE-01174 (unchanged) says a missing bridge is retried with no reason: in mode On the state machine goes to Error with `EntryGatewayHasNoBridge`, and in mode Auto it reconnects without bridges | `nym-vpn-core/crates/nym-vpn-lib/src/tunnel_state_machine/tunnel/transports/mod.rs:12-14`, `nym-vpn-core/crates/nym-vpn-lib/src/tunnel_state_machine/tunnel/bridge_redial.rs:57-81`, `nym-vpn-core/crates/nym-vpn-lib/src/tunnel_state_machine/tunnel/gateway_provider/selector.rs:321-350`, `nym-vpn-core/crates/nym-vpn-lib/src/tunnel_state_machine/states/connecting_state.rs:839-869` |
| NYM-VPN-REQ-00335 | With entry and exit both pinned, `reconnect_decision` never aborts or resets the gateways, so NYM-VPN-SCE-01142 and NYM-VPN-SCE-01143 are false for pinned pairs. The Auto re-entry after `EntryGatewayHasNoBridge` is missing | `nym-vpn-core/crates/nym-vpn-lib/src/tunnel_state_machine/states/connecting_state.rs:1251-1258` |
| NYM-VPN-REQ-00491 | "SHALL prefer QUIC" leaves out `transport_preference`: a TLS or SSH pin drops QUIC, so NYM-VPN-SCE-01602 is false when a pin is set | `nym-vpn-core/crates/nym-vpn-lib/src/tunnel_state_machine/tunnel/transports/transport_preference.rs:14-31`, `nym-vpn-core/crates/nym-vpn-lib/src/tunnel_state_machine/tunnel/bridge_redial.rs:141` |
| NYM-VPN-REQ-00496 | The Auto case with no bridge on the entry gateway is missing | `nym-vpn-core/crates/nym-vpn-lib/src/tunnel_state_machine/states/connecting_state.rs:839-869` |
| NYM-VPN-REQ-00338 | Exit ordering falls back to the device location only when `exclude_user_country` is set; otherwise, with no entry location, the exit is random and `FallbackToRandomExit` is sent | `nym-vpn-core/crates/nym-vpn-lib/src/tunnel_state_machine/tunnel/gateway_provider/selector.rs:216-231` |
| NYM-VPN-REQ-00133 | Two exceptions are missing: in OfflineState `CreateAccount(_, Some(_))` returns Offline, and DecentralisedState handles `VpnApiFirewallUp` and `VpnApiFirewallDown` | `nym-vpn-core/crates/nym-vpn-account-controller/src/state_machine/offline_state.rs:51`, `decentralised_state.rs:99-106` |
| NYM-VPN-SCE-00909 (NYM-VPN-REQ-00264) | The UI cannot reach this case: the copy button exists only while the passphrase is shown | `nym-vpn-android/app/src/main/java/net/nymtech/nymvpn/ui/screens/account/passphrase/PassphraseScreen.kt:71,154` |
| NYM-VPN-SCE-00085, NYM-VPN-SCE-00086 (NYM-VPN-REQ-00026) | Kept their numbers although the case is now "the selector returns no offer" and the log event is `PurchaseFlowNoBasePlan`. The old case is a sub-case of the new one, so keeping the numbers is a judgement call | `nym-vpn-android/billing/src/general/java/net/nymtech/billing/NymBilling.kt:183-197` |
| NYM-VPN-SCE-01673, NYM-VPN-SCE-01675 | Describe the same case under NYM-VPN-REQ-00204 and NYM-VPN-REQ-00211. Keep one | |

### Unchanged requirements that now contradict a rewrite

These were not rewritten: their cited code did not change, their links are broken, or the model could not judge them. Each one now disagrees with a rewritten requirement next to it.

| Requirement | Contradicts | Finding |
|---|---|---|
| NYM-VPN-REQ-00262 | NYM-VPN-REQ-00260, NYM-VPN-REQ-00261 | `DeviceAuthHelper.kt` is gone. With no `FragmentActivity`, or when authentication is unavailable, nothing is revealed (NYM-VPN-SCE-00901 and NYM-VPN-SCE-00903 say the passphrase is revealed). Rewrite around `rememberDeviceAuth` and `DeviceAuthAction.REVEAL_PASSPHRASE` (`DeviceAuth.kt:56-74`) |
| NYM-VPN-REQ-00182 | NYM-VPN-REQ-00181 | The status reply is now `TunnelStateResponse`, not `TunnelStatus`, and `lastError` is gone. NYM-VPN-SCE-01638 under NYM-VPN-REQ-00181 overlaps its subject |
| NYM-VPN-REQ-00113 | NYM-VPN-REQ-00114 | Still one routing decision for the whole connection; the code decides for each resolved address |
| NYM-VPN-REQ-00490 | NYM-VPN-REQ-00496 | Cites `TunnelSettings.bridges_enabled` and `SetEnableBridges`; the code has `BridgeMode` and `SetBridgeMode` |
| NYM-VPN-REQ-00494 | NYM-VPN-REQ-00343 | Still says 10 s and cites `BridgeConn.try_connect`; the code is `try_connect_parallel` in `bridge_redial.rs:63` |
| NYM-VPN-REQ-00150 | NYM-VPN-REQ-00159 | `VpnApiClientError::CreateVpnApiClient` is gone; construction failures become `HttpClient` |
| NYM-VPN-REQ-00233 | NYM-VPN-REQ-00232 | Confirmed stale: the code prints `Waiting for the tunnel to disconnect...` and fails with "Event stream ended before the tunnel disconnected" (`nym-vpn-core/crates/nym-vpnc/src/main.rs:334-379`) |

### Not settled by review

- NYM-VPN-SCE-00907: popping the passphrase screen now calls `lock()` on `ON_STOP`. Whether that changes `showSheet` before the screen is removed depends on the navigation lifecycle at runtime.
- NYM-VPN-REQ-00495: `bridge_redial.rs:166-200` now redials a closed transport instead of tearing the tunnel down. Its unchanged scenarios were not checked against this.
- NYM-VPN-SCE-01659 depends on Android App Link verification, and the AmneziaWG claim in NYM-VPN-REQ-00491 depends on the external nym-bridges crate.
- `NymBilling.hasRenewingSubscription` has no requirement.

## Requirements the model could not judge

An owner checks each one against the code.

| Requirement | Spec | Why |
|---|---|---|
| NYM-VPN-REQ-00189 The quit modal offers close-window, quit, and cancel outcomes | `apps-apple-nym-vpn` | The modal part still matches: dismissOnOverlayTap is false, and the three buttons run closeAction, quitAction or nothing after hiding the modal. In NymVPNDaemonApp, quitApp() no longer sets appDelegate.shouldTerminate and calls NSApplication.shared.terminate itself; it now calls appDelegate.quitApp(), whose body is not shown. The body of NymVPNDaemonApp.closeWindow() is also missing from the excerpt. So I cannot tell whether the required close and quit behaviour is still the same. |
| NYM-VPN-REQ-00233 Disconnect optionally waits for the tunnel to settle | `apps-nym-vpnc` | Neither the excerpt nor the diff shows the current body of Command::disconnect. The excerpt stops partway through connect(), and the diff is cut off after wait_until_connected. The dispatch `Command::Disconnect { wait } => Self::disconnect(rpc_client.await?, wait)` is unchanged. But this commit rewrote connect and reconnect in the same file: they now subscribe before acting and print new messages. disconnect may have changed the same way (printed text, when the state is read, error or stream-end handling), and the text given does not show it. |
| NYM-VPN-REQ-00234 Status reports the tunnel state and can stream changes | `apps-nym-vpnc` | The excerpts never show the body of Command.status, and the diff is cut off before that part of main.rs. The only visible related code is the dispatch, which is unchanged apart from now awaiting the RPC client inside execute: `Command::Status { listen } => Self::status(rpc_client.await?, listen).await`. Nearby functions (connect, reconnect, wait_until_connected) were rewritten, so status may have changed as well. The shown text is not enough to check the State: output, the NewState and ConfigChanged handling, the JSON error context, or that stream errors are ignored. |
| NYM-VPN-REQ-00373 Requests are validated before dispatch and domain errors map to matching gRPC status codes | `apps-nym-vpnd` | Most of the required behaviour still holds. The seed length check and the listen-port range check still run before dispatch and return invalid_argument. SetNetworkError::NetworkNotFound still maps to not_found. Socks5Error::GatewayNotSupported and InvalidConfig still map to failed_precondition, and LazySocks5Error to internal. A failed run_diagnostic report conversion still maps to internal. What changed: reset_device_identity now maps reply errors through a new helper, `account_command_status("Failed to reset device identity", err)`, not a plain Status::internal. That helper's definition is in the cut part of the diff. It may now map account errors to codes other than internal, which would contradict "every other domain error to internal", but the provided text doesn't show this. Separately, set_geo_exclusion_listen_port maps reply errors to invalid_argument, not internal. Those lines are unchanged by the diff, so this mismatch already existed when the spec was written. More context is needed to decide. |
| NYM-VPN-REQ-00304 Sentry monitoring is opt-in, DSN-gated and downgrades known noise | `apps-tauri-src` | The requirement text still matches: DSN gating, send_default_pii false, both sample rates at 1.0, a one-second shutdown timeout, server name "nym", the excluded-message downgrade and the scope tags are all unchanged. The diff mostly moves to the builder style, but it also removes `enable_logs: true` and nothing in the new chain sets it again. Scenario NYM-VPN-SCE-01039 says tracing events are sent as Sentry logs. That may depend on this flag, and the excerpts don't show the tracing layer setup or the default value of the option. So I can't tell whether log forwarding still works. |
| NYM-VPN-REQ-00385 Exit gateway selection prefers the VPN's connected gateway when it supports SOCKS5 | `core-crypto-rpc-proxy` | The shown parts of handle_socks5_location and socks5_lookup still match the requirement. With the tunnel Connected, the code checks the SOCKS5 probe score and falls back to nr_address plus can_connect, then uses the VPN's gateway. Otherwise it calls find_best_socks5_gateway with residential/exit filters. But handle_socks5_location now takes no exit_point, so the Random/Auto bypass would sit in the caller, which is not shown. The excerpt for handle_enable_socks5 shows only the command dispatch, not the function body, so the GatewayNotSupported rejection for a missing nr_address can't be checked. The diff is cut off before these parts. |
| NYM-VPN-REQ-00390 An optional local HTTP RPC proxy fronts the SOCKS5 listener for clients that cannot use SOCKS5 directly | `core-crypto-rpc-proxy` | `HttpRpc.start` no longer receives an `Arc<LazySocks5>`. It now takes a plain `socks5_address: SocketAddr` and builds `socks5h://{socks5_address}`, and the `LazySocks5` import was removed. The requirement says the proxy is the `LazySocks5` public listen address. That is still true only if the caller passes in that address, and the caller is not in the excerpts. The rest of the requirement matches what is shown: the listener bind, the socks5h client, and the 400 response for a missing or invalid `p`. The excerpts end before the 502 "Proxy error" branch, the header filtering, and the body of `extract_target_url`. The diff does not change any of them, but they could not be read. |
| NYM-VPN-REQ-00483 Outbound base URLs are resolved from signed discovery, not hard-coded | `core-deeplinks` | AccountManagement still builds every privy/pricing/autologin URL from discovery path templates, replacing {locale} and returning Option<Url>, so that part holds. The behaviour that matters most is in NymVpnServiceInner.handle_get_deeplink: choosing the variant by DeeplinkClient, using pricing_url for CreateAccount, and returning DeeplinkError when data is missing. The excerpt shows only the command dispatch, not the function body, and the diff is cut off before any change to it would appear. GetAutologinDeeplink now takes a ClientRequest and has its own handler (handle_get_autologin_deeplink), which may bear on the autologin path, but the selection logic can't be checked from these texts. |
| NYM-VPN-REQ-00486 Import dispatch stores or links the account by kind | `core-deeplinks` | The excerpt only shows the command dispatch calling handle_deeplink_store_account(request.params, request.client), not the function body. The diff is cut off before any change to that handler. So the excerpts don't show whether Privy and CreateAccount still store the account, whether PrivyLink still links it, or whether AutologinRenew/AutologinView are still rejected with a DeeplinkError. |
| NYM-VPN-REQ-00132 Syncing fetches the account summary and validates it locally | `core-nym-vpn-account-controller` | Most of the requirement still holds. Entering SyncingNetworkState still goes to LoggedOut, Decentralised or Internal error as stated, and still forces Mandatory when no summary is cached. The 5s OPTIMISTIC_SYNC_TIMEOUT, the 24h SUMMARY_STALE_AFTER and the mandatory re-sync in SyncingLocalState are unchanged. The diff only adds skip_sentry to the timeout warning (still a warning) and new command handlers. However, the explicit check `error_response.status == "access_denied" && error_response.message == "Account not found"` was replaced by `error_response.is_account_not_found()`, and the comment "Use UUID when it will be available" was removed in the same change. That method's body isn't shown, so I can't tell whether the condition the requirement names (access_denied / Account not found) is still what triggers AccountStatusNotActive { status: "unregistered" }. |
| NYM-VPN-REQ-00150 The client is constructed over a fronting-aware HTTP client with a fixed timeout | `core-nym-vpn-api-client` | The 30 s timeout, OnRetry fronting only when a URL has fronts, the shared-client skew manager, health_endpoint_time_provider, with_skew_manager and current_url are all unchanged. The diff removes the explicit `.map_err(VpnApiClientError::CreateVpnApiClient)` wrapping in fronted_http_client/fronted_http_client_builder and in from_network, and relies on `?` / `.into()` instead. The conversion from HttpClientError to VpnApiClientError (error.rs) is not in the excerpts, so I can't tell whether build failures still end up in CreateVpnApiClient or in a different variant. |
| NYM-VPN-REQ-00332 The state machine is spawned with settings and publishes every state transition | `core-tunnel-state-machine` | The visible parts still match: TunnelConstants::default() uses WG_TUN_DEVICE_IP_ADDRESS_V4 and WG_METADATA_PORT, and OfflineState::enter with reconnect=false resets the DNS and firewall and allows networking, so no block is applied. DisconnectedState still returns PrivateTunnelState::Disconnected. The excerpts do not show the spawn/constructor logic that picks the first state from connectivity, the start-up ad-blocker check, the publish loop (log, statistics, TunnelEvent::NewState) or the DiagnosticsSuggested streak logic. The mod.rs diff is cut after about 27,000 characters and adds features (conflict detection, default DNS, ConflictDetected) that could affect start-up or publishing, so I cannot check those claims. |
| NYM-VPN-REQ-00342 Internal errors are mapped to public error-state reasons or trigger a retry | `core-tunnel-state-machine` | The diff adds a new GatewayProviderError::EntryGatewayHasNoBridge variant ("selected entry gateways do not offer a bridge"). The requirement mentions it in neither the mapped-reason list nor the no-reason (retry) list. The excerpts don't show the code that converts errors to ErrorStateReason, so I can't tell whether the new variant maps to a reason (a new mapping the requirement doesn't state) or retries. The requirement's list of mappings says it only "include[s]" them, so the omission alone doesn't make it stale. The other cited files show no change to the error mapping: the route_handler diff only adds own-interface tracking, and the tunnel, account and DNS error types match the requirement. |
| NYM-VPN-REQ-00432 Tun devices are created and their file descriptors are handed to the engine per platform | `core-wireguard-tunnel` | The excerpts don't include the bodies of create_wireguard_device or create_tun_device, only call sites. The create_wireguard_device call passes a third argument, Some(entry private_ipv4), that the requirement doesn't describe, and its effect can't be seen. The diff is cut off before any part that might touch these functions. DupFd::dup_fd still matches the requirement (libc::dup plus making sure O_NONBLOCK is set), but the main platform-specific behaviour (enable_routing(false), set_ipv6_addr after the device is created, close_fd_on_drop(false) on iOS) can't be checked. |

## Requirements with broken Implementation lines

An Implementation line names a symbol and a file, as `Symbol::path`. A line is broken when develop `0ba2866d1` no longer has the file, or the file no longer has the symbol.

### Commits that broke Implementation lines

One requirement has lines broken by two commits, so the Requirements column adds up to 28 for 27 requirements.

| Commit | Lines | Requirements |
|---|---|---|
| 02a171675 Shut down SOCKS5 tasks gracefully instead of aborting them (#6854) | 10 | 4 |
| 8c5c90625 Cherry-pick of the 2026.13 changes to develop (#6645) | 8 | 1 |
| c89a42a79 Update hickory to 0.26.4 and exclude Quad9 in France (#7246) | 7 | 5 |
| 547af3603 remove authenticator use (#7396) | 5 | 2 |
| f32007a95 Add nym-vpnc auto-completion for macOS, deb, arch (#6735) | 2 | 1 |
| c27295a6c nym-vpnc facelift (#7335) | 2 | 1 |
| b5695ad76 Add an auto/on/off bridge mode (#6733) | 2 | 2 |
| b0e87ed92 Add a SetBridgeMode gRPC call so apps can select auto, on or off (#6843) | 2 | 2 |
| f069e0e1e [Android] Lock screen check updates (#6504) | 1 | 1 |
| 3961b790e Send the core tunnel state to the app and derive status and error from it (#6857) | 1 | 1 |
| 88e65aeb3 Remove cargo-swift (#6816) | 1 | 1 |
| 7491c657b Geo-exclusion: Decide the route for each resolved IP address individually (#6705) | 1 | 1 |
| d59b58d08 Reconnect the bridge quietly when the phone wakes up, instead of leaving it dead (#7090) | 1 | 1 |
| 53b53c9ce Refine logging system (#6679) | 1 | 1 |
| 9b1a918cb Avoid using `tracing_appender::rolling::never` which panics on error (#6674) | 1 | 1 |
| 9f3f51c5c Count bandwidth usage locally and fetch remote gateway quota less frequently... (#6803) | 1 | 1 |
| 9d960c611 Zero WireGuard configuration buffers (#7069) | 1 | 1 |
| 275ab7d32 Only reject unregistered accounts at mobile login (#7225) | 1 | 1 |

### Each requirement (27 requirements: 24 lines cite a gone file, 24 a gone symbol)

Against nym-vpn-client develop `0ba2866d1`, from the specs as generated on 2026-09-15 (develop `fab8d89c7`). "Last change" is the newest commit since `fab8d89c7` that deleted or renamed the file, or that added or removed the symbol in it. "Found now in" searches the last part of the symbol only (for `Type.member`, the member), so a type that is gone can still show "too common". It lists the files on develop outside `openspec/` that hold the symbol name as a word, when there are 5 or fewer, and "nowhere" when there are none; "too common" when there are more, or the name is shorter than 4 characters. A file-level line (`file::`, or the file name as the symbol) checks the file only.

#### NYM-VPN-REQ-00262 (apps-android-passphrase)

Revealing the passphrase is gated by device authentication when possible

| State | Implementation line | Last change | Found now in |
|---|---|---|---|
| file gone | `DeviceAuthHelper.authenticate::nym-vpn-android/app/src/main/java/net/nymtech/nymvpn/util/DeviceAuthHelper.kt` | f069e0e1e [Android] Lock screen check updates (#6504) | too common |

#### NYM-VPN-REQ-00182 (apps-apple-nym-vpn)

Status responses project library tunnel state onto the shared TunnelStatus model

| State | Implementation line | Last change | Found now in |
|---|---|---|---|
| file gone | `TunnelStatus.init::nym-vpn-apple/NymMixnetTunnel/TunnelStatus+Extensions.swift` | 3961b790e Send the core tunnel state to the app and derive status and error from it (#6857) | too common |

#### NYM-VPN-REQ-00190 (apps-apple-nym-vpn)

NymVPNLib is produced from the UniFFI crate as a Swift binary package

| State | Implementation line | Last change | Found now in |
|---|---|---|---|
| file gone | `NymVPNLib-Package.swift.template::nym-vpn-apple/NymVPNLib-Package.swift.template` | 88e65aeb3 Remove cargo-swift (#6816) | too common |

#### NYM-VPN-REQ-00113 (apps-nym-socks5-proxy)

Route decision selects default interface, VPN tunnel, or rejection

| State | Implementation line | Last change | Found now in |
|---|---|---|---|
| symbol gone | `decide_route_for_addrs::nym-vpn-core/crates/nym-socks5-proxy/src/routing/mod.rs` | 7491c657b Geo-exclusion: Decide the route for each resolved IP address individually (#6705) | nowhere |

#### NYM-VPN-REQ-00231 (apps-nym-vpnc)

Commands are dispatched with or without a daemon RPC client

| State | Implementation line | Last change | Found now in |
|---|---|---|---|
| symbol gone | `Command.needs_rpc_client::nym-vpn-core/crates/nym-vpnc/src/main.rs` | f32007a95 Add nym-vpnc auto-completion for macOS, deb, arch (#6735) | nowhere |
| symbol gone | `Command.execute_no_rpc_client::nym-vpn-core/crates/nym-vpnc/src/main.rs` | f32007a95 Add nym-vpnc auto-completion for macOS, deb, arch (#6735) | nowhere |

#### NYM-VPN-REQ-00235 (apps-nym-vpnc)

Info and get-config expose daemon metadata

| State | Implementation line | Last change | Found now in |
|---|---|---|---|
| symbol gone | `or_not_set::nym-vpn-core/crates/nym-vpnc/src/main.rs` | c27295a6c nym-vpnc facelift (#7335) | nowhere |
| symbol gone | `Command.get_config::nym-vpn-core/crates/nym-vpnc/src/main.rs` | c27295a6c nym-vpnc facelift (#7335) | too common |

#### NYM-VPN-REQ-00490 (core-bridges)

Bridges are gated by an enable flag on WireGuard tunnels

| State | Implementation line | Last change | Found now in |
|---|---|---|---|
| symbol gone | `TunnelSettings.bridges_enabled::nym-vpn-core/crates/nym-vpn-lib/src/tunnel_state_machine/mod.rs` | b5695ad76 Add an auto/on/off bridge mode (#6733) | nowhere |
| symbol gone | `SetEnableBridges::nym-vpn-core/crates/nym-vpn-proto/proto/nym_vpn_service.proto` | b0e87ed92 Add a SetBridgeMode gRPC call so apps can select auto, on or off (#6843) | `nym-vpn-core/CHANGELOG.md` |

#### NYM-VPN-REQ-00494 (core-bridges)

The bridge transport connection is established with a bounded timeout and tunnel-bypassed socket

| State | Implementation line | Last change | Found now in |
|---|---|---|---|
| symbol gone | `BridgeConn.try_connect::nym-vpn-core/crates/nym-vpn-lib/src/tunnel_state_machine/tunnel_monitor.rs` | d59b58d08 Reconnect the bridge quietly when the phone wakes up, instead of leaving it dead (#7090) | nowhere |

#### NYM-VPN-REQ-00386 (core-crypto-rpc-proxy)

The SOCKS5 mixnet client is a separate, lazily-initialized identity

| State | Implementation line | Last change | Found now in |
|---|---|---|---|
| file gone | `LazySocks5.ensure_backend_started::nym-vpn-core/crates/nym-vpn-lib/src/service/socks5/lazy_socks5.rs` | 02a171675 Shut down SOCKS5 tasks gracefully instead of aborting them (#6854) | `nym-vpn-core/crates/nym-vpn-lib/src/service/socks5/lazy_socks5/backend.rs` |
| file gone | `LazySocks5.build_mixnet_client::nym-vpn-core/crates/nym-vpn-lib/src/service/socks5/lazy_socks5.rs` | 02a171675 Shut down SOCKS5 tasks gracefully instead of aborting them (#6854) | `nym-vpn-core/crates/nym-diagnostic/src/diagnostic/registration/five_hop.rs`, `nym-vpn-core/crates/nym-vpn-lib/src/service/socks5/lazy_socks5/backend.rs` |
| file gone | `LazySocks5.select_random_network_requester::nym-vpn-core/crates/nym-vpn-lib/src/service/socks5/lazy_socks5.rs` | 02a171675 Shut down SOCKS5 tasks gracefully instead of aborting them (#6854) | `nym-vpn-core/crates/nym-vpn-lib/src/service/socks5/lazy_socks5/backend.rs` |

#### NYM-VPN-REQ-00387 (core-crypto-rpc-proxy)

Inbound connections are routed via the existing dVPN tunnel or a fresh mixnet tunnel by tunnel state

| State | Implementation line | Last change | Found now in |
|---|---|---|---|
| file gone | `LazySocks5.run::nym-vpn-core/crates/nym-vpn-lib/src/service/socks5/lazy_socks5.rs` | 02a171675 Shut down SOCKS5 tasks gracefully instead of aborting them (#6854) | too common |
| file gone | `LazySocks5.route_via_existing_tunnel::nym-vpn-core/crates/nym-vpn-lib/src/service/socks5/lazy_socks5.rs` | 02a171675 Shut down SOCKS5 tasks gracefully instead of aborting them (#6854) | `nym-vpn-core/crates/nym-vpn-lib/src/service/socks5/lazy_socks5/connection.rs`, `nym-vpn-core/crates/nym-vpn-lib/src/service/socks5/lazy_socks5/mod.rs` |
| file gone | `LazySocks5.route_via_new_tunnel::nym-vpn-core/crates/nym-vpn-lib/src/service/socks5/lazy_socks5.rs` | 02a171675 Shut down SOCKS5 tasks gracefully instead of aborting them (#6854) | `nym-vpn-core/crates/nym-vpn-lib/src/service/socks5/lazy_socks5/connection.rs`, `nym-vpn-core/crates/nym-vpn-lib/src/service/socks5/lazy_socks5/mod.rs` |

#### NYM-VPN-REQ-00388 (core-crypto-rpc-proxy)

The mixnet backend shuts down to conserve bandwidth when idle or when the dVPN tunnel can carry the traffic

| State | Implementation line | Last change | Found now in |
|---|---|---|---|
| file gone | `LazySocks5.monitor_idle_timeout::nym-vpn-core/crates/nym-vpn-lib/src/service/socks5/lazy_socks5.rs` | 02a171675 Shut down SOCKS5 tasks gracefully instead of aborting them (#6854) | nowhere |
| file gone | `LazySocks5.monitor_tunnel_state::nym-vpn-core/crates/nym-vpn-lib/src/service/socks5/lazy_socks5.rs` | 02a171675 Shut down SOCKS5 tasks gracefully instead of aborting them (#6854) | nowhere |

#### NYM-VPN-REQ-00389 (core-crypto-rpc-proxy)

The active Network Requester rotates periodically without disrupting in-flight connections

| State | Implementation line | Last change | Found now in |
|---|---|---|---|
| file gone | `LazySocks5.monitor_network_requester_rotation::nym-vpn-core/crates/nym-vpn-lib/src/service/socks5/lazy_socks5.rs` | 02a171675 Shut down SOCKS5 tasks gracefully instead of aborting them (#6854) | nowhere |
| file gone | `LazySocks5.rotate_network_requester::nym-vpn-core/crates/nym-vpn-lib/src/service/socks5/lazy_socks5.rs` | 02a171675 Shut down SOCKS5 tasks gracefully instead of aborting them (#6854) | `nym-vpn-core/crates/nym-vpn-lib/src/service/socks5/lazy_socks5/backend.rs`, `nym-vpn-core/crates/nym-vpn-lib/src/service/socks5/lazy_socks5/mod.rs` |

#### NYM-VPN-REQ-00406 (core-nym-diagnostic)

The register command performs a real dVPN registration over the mixnet or LP, spending a credential from an on-disk database

| State | Implementation line | Last change | Found now in |
|---|---|---|---|
| file gone | `MixnetClientRegistration.register_with_mixnet_client::nym-vpn-core/crates/nym-diagnostic/src/diagnostic/registration/mixnet_client.rs` | 547af3603 remove authenticator use (#7396) | nowhere |
| file gone | `LpClientRegistration.register_with_lp::nym-vpn-core/crates/nym-diagnostic/src/diagnostic/registration/lp_client.rs` | 547af3603 remove authenticator use (#7396) | `nym-vpn-core/crates/nym-diagnostic/src/diagnostic/registration/mod.rs`, `nym-vpn-core/crates/nym-diagnostic/src/diagnostic/registration/two_hop.rs` |
| file gone | `setup_registration::nym-vpn-core/crates/nym-diagnostic/src/diagnostic/registration/lp_client.rs` | 547af3603 remove authenticator use (#7396) | `nym-vpn-core/crates/nym-diagnostic/src/diagnostic/registration/two_hop.rs` |

#### NYM-VPN-REQ-00422 (core-nym-vpn-credential-fetcher)

Transient failures are retried with capped exponential backoff; answered API errors are terminal

| State | Implementation line | Last change | Found now in |
|---|---|---|---|
| symbol gone | `VpnApiFetcherError.vpn_api_error::nym-vpn-core/crates/nym-vpn-credential-fetcher/src/error.rs` | 275ab7d32 Only reject unregistered accounts at mobile login (#7225) | renamed to `from_vpn_api_error` in the same file |

#### NYM-VPN-REQ-00192 (core-nym-vpn-lib)

The tracing subscriber is assembled from logging options

| State | Implementation line | Last change | Found now in |
|---|---|---|---|
| symbol gone | `FileAppender::nym-vpn-core/crates/nym-vpn-lib/src/logging.rs` | 53b53c9ce Refine logging system (#6679) | nowhere |

#### NYM-VPN-REQ-00193 (core-nym-vpn-lib)

The log file can be cleared on demand while the subscriber keeps running

| State | Implementation line | Last change | Found now in |
|---|---|---|---|
| symbol gone | `FileAppender.refresh::nym-vpn-core/crates/nym-vpn-lib/src/logging.rs` | 9b1a918cb Avoid using `tracing_appender::rolling::never` which panics on error (#6674) | too common |

#### NYM-VPN-REQ-00197 (core-nym-vpn-lib)

Metadata-path health records dual-leg bandwidth success and gates probe teardown

| State | Implementation line | Last change | Found now in |
|---|---|---|---|
| file gone | `MetadataPathHealth::nym-vpn-core/crates/nym-vpn-lib/src/tunnel_health.rs` | 8c5c90625 Cherry-pick of the 2026.13 changes to develop (#6645) | nowhere |
| file gone | `MetadataPathHealth.new::nym-vpn-core/crates/nym-vpn-lib/src/tunnel_health.rs` | 8c5c90625 Cherry-pick of the 2026.13 changes to develop (#6645) | too common |
| file gone | `MetadataPathHealth.record_success::nym-vpn-core/crates/nym-vpn-lib/src/tunnel_health.rs` | 8c5c90625 Cherry-pick of the 2026.13 changes to develop (#6645) | nowhere |
| file gone | `MetadataPathHealth.clear_health::nym-vpn-core/crates/nym-vpn-lib/src/tunnel_health.rs` | 8c5c90625 Cherry-pick of the 2026.13 changes to develop (#6645) | nowhere |
| file gone | `MetadataPathHealth.is_recently_healthy::nym-vpn-core/crates/nym-vpn-lib/src/tunnel_health.rs` | 8c5c90625 Cherry-pick of the 2026.13 changes to develop (#6645) | nowhere |
| file gone | `update_metadata_path_health::nym-vpn-core/crates/nym-vpn-lib/src/tunnel_health.rs` | 8c5c90625 Cherry-pick of the 2026.13 changes to develop (#6645) | nowhere |
| file gone | `should_defer_probe_teardown::nym-vpn-core/crates/nym-vpn-lib/src/tunnel_health.rs` | 8c5c90625 Cherry-pick of the 2026.13 changes to develop (#6645) | nowhere |
| file gone | `should_treat_metadata_as_connect_viable::nym-vpn-core/crates/nym-vpn-lib/src/tunnel_health.rs` | 8c5c90625 Cherry-pick of the 2026.13 changes to develop (#6645) | nowhere |

#### NYM-VPN-REQ-00198 (core-nym-vpn-lib)

The bandwidth monitor selects a metadata or legacy authenticator client per gateway

| State | Implementation line | Last change | Found now in |
|---|---|---|---|
| symbol gone | `TemporaryBandwidthClient::nym-vpn-core/crates/nym-vpn-lib/src/bandwidth_monitor.rs` | 547af3603 remove authenticator use (#7396) | nowhere |
| symbol gone | `BandwidthMonitor.is_using_latest_client::nym-vpn-core/crates/nym-vpn-lib/src/bandwidth_monitor.rs` | 547af3603 remove authenticator use (#7396) | nowhere |

#### NYM-VPN-REQ-00199 (core-nym-vpn-lib)

The bandwidth check interval adapts to the observed depletion rate

| State | Implementation line | Last change | Found now in |
|---|---|---|---|
| symbol gone | `DepletionRate::nym-vpn-core/crates/nym-vpn-lib/src/bandwidth_monitor.rs` | 9f3f51c5c Count bandwidth usage locally and fetch remote gateway quota less frequently... (#6803) | nowhere |

#### NYM-VPN-REQ-00202 (core-nym-vpn-lib)

Crate-level defaults and helpers are fixed constants

| State | Implementation line | Last change | Found now in |
|---|---|---|---|
| symbol gone | `DEFAULT_DNS_SERVERS_CONFIG::nym-vpn-core/crates/nym-vpn-lib/src/lib.rs` | c89a42a79 Update hickory to 0.26.4 and exclude Quad9 in France (#7246) | nowhere |

#### NYM-VPN-REQ-00207 (core-nym-vpn-proto)

Boolean daemon settings are forwarded as bare booleans

| State | Implementation line | Last change | Found now in |
|---|---|---|---|
| symbol gone | `RpcClient.set_enable_bridges::nym-vpn-core/crates/nym-vpn-proto/src/rpc_client.rs` | b0e87ed92 Add a SetBridgeMode gRPC call so apps can select auto, on or off (#6843) | nowhere |

#### NYM-VPN-REQ-00497 (core-secure-dns)

Default internal DNS uses DoH/DoT over Cloudflare and Quad9, IPv4 only

| State | Implementation line | Last change | Found now in |
|---|---|---|---|
| symbol gone | `DEFAULT_DNS_SERVERS_CONFIG::nym-vpn-core/crates/nym-vpn-lib/src/lib.rs` | c89a42a79 Update hickory to 0.26.4 and exclude Quad9 in France (#7246) | nowhere |

#### NYM-VPN-REQ-00498 (core-secure-dns)

Resolver configuration selects default or user-provided DNS servers

| State | Implementation line | Last change | Found now in |
|---|---|---|---|
| symbol gone | `TunnelSettings.resolver_config::nym-vpn-core/crates/nym-vpn-lib/src/tunnel_state_machine/mod.rs` | c89a42a79 Update hickory to 0.26.4 and exclude Quad9 in France (#7246) | too common |

#### NYM-VPN-REQ-00500 (core-secure-dns)

Internal DNS and resolved API endpoints are permitted through the firewall during connection setup

| State | Implementation line | Last change | Found now in |
|---|---|---|---|
| symbol gone | `TunnelSettings.allowed_default_dns_endpoints::nym-vpn-core/crates/nym-vpn-lib/src/tunnel_state_machine/mod.rs` | c89a42a79 Update hickory to 0.26.4 and exclude Quad9 in France (#7246) | `nym-vpn-core/crates/nym-vpn-lib/src/tunnel_state_machine/dns_options_resolver.rs`, `nym-vpn-core/crates/nym-vpn-lib/src/tunnel_state_machine/states/connecting_state.rs` |

#### NYM-VPN-REQ-00334 (core-tunnel-state-machine)

Settings changes are diffed and only reconnect-affecting fields restart the tunnel

| State | Implementation line | Last change | Found now in |
|---|---|---|---|
| symbol gone | `TunnelSettings.bridges_enabled::nym-vpn-core/crates/nym-vpn-lib/src/tunnel_state_machine/mod.rs` | b5695ad76 Add an auto/on/off bridge mode (#6733) | nowhere |

#### NYM-VPN-REQ-00340 (core-tunnel-state-machine)

Each state owns the desktop firewall policy, DNS configuration and routes

| State | Implementation line | Last change | Found now in |
|---|---|---|---|
| symbol gone | `TunnelSettings.resolver_config::nym-vpn-core/crates/nym-vpn-lib/src/tunnel_state_machine/mod.rs` | c89a42a79 Update hickory to 0.26.4 and exclude Quad9 in France (#7246) | too common |
| symbol gone | `TunnelSettings.allowed_dns_endpoints::nym-vpn-core/crates/nym-vpn-lib/src/tunnel_state_machine/mod.rs` | c89a42a79 Update hickory to 0.26.4 and exclude Quad9 in France (#7246) | `nym-vpn-core/crates/nym-vpn-lib/src/tunnel_state_machine/dns_options_resolver.rs`, `nym-vpn-core/crates/nym-vpn-lib/src/tunnel_state_machine/states/connected_state.rs` |
| symbol gone | `TunnelSettings.allowed_default_dns_endpoints::nym-vpn-core/crates/nym-vpn-lib/src/tunnel_state_machine/mod.rs` | c89a42a79 Update hickory to 0.26.4 and exclude Quad9 in France (#7246) | `nym-vpn-core/crates/nym-vpn-lib/src/tunnel_state_machine/dns_options_resolver.rs`, `nym-vpn-core/crates/nym-vpn-lib/src/tunnel_state_machine/states/connecting_state.rs` |

#### NYM-VPN-REQ-00427 (core-wireguard-tunnel)

Interface and peer configuration is encoded as a WireGuard UAPI text blob

| State | Implementation line | Last change | Found now in |
|---|---|---|---|
| symbol gone | `UapiConfigBuilder::into_bytes::nym-vpn-core/crates/nym-wg-go/src/uapi.rs` | 9d960c611 Zero WireGuard configuration buffers (#7069) | too common |

## Implementation lines with a wrong type name

After the rewrite, a stricter check looked in the cited file for a definition of both the type and the member of each Implementation line. It found every broken line above again, and 10 more lines in 5 requirements. These lines were already wrong on 2026-09-15: the member is in the cited file, but under another type name. The first check matched the member name only. Of these requirements, the model judged 3 as holding and could not judge 2.

| Requirement | Spec | Type and member in the line | Fix |
|---|---|---|---|
| NYM-VPN-REQ-00483 | `core-deeplinks` | `NymVpnServiceInner.handle_get_deeplink` | the method is on `NymVpnService` |
| NYM-VPN-REQ-00484 | `core-deeplinks` | `NymVpnServiceInner.handle_get_deeplink` | the method is on `NymVpnService` |
| NYM-VPN-REQ-00484 | `core-deeplinks` | `NymVpnServiceInner.handle_get_autologin_deeplink` | the method is on `NymVpnService` |
| NYM-VPN-REQ-00484 | `core-deeplinks` | `NymVpnServiceInner.handle_deeplink_store_account` | the method is on `NymVpnService` |
| NYM-VPN-REQ-00484 | `core-deeplinks` | `VpndClient.get_deeplink` | the method is on `RpcClient` |
| NYM-VPN-REQ-00484 | `core-deeplinks` | `VpndClient.get_autologin_deeplink` | the method is on `RpcClient` |
| NYM-VPN-REQ-00486 | `core-deeplinks` | `NymVpnServiceInner.handle_deeplink_store_account` | the method is on `NymVpnService` |
| NYM-VPN-REQ-00487 | `core-deeplinks` | `NymVpnServiceInner.handle_get_autologin_deeplink` | the method is on `NymVpnService` |
| NYM-VPN-REQ-00495 | `core-bridges` | `UdpForwarder` | `tunnel/transports/mod.rs` imports `UdpForwarder` from a crate outside this repository |
| NYM-VPN-REQ-00495 | `core-bridges` | `WireguardTunnelData.effective_entry_endpoint` | the method is on `ConnectionData` |

## Requirements with no Implementation line

NYM-VPN-REQ-00136 (apps-android-nym-vpn), NYM-VPN-REQ-00137 (apps-android-nym-vpn), NYM-VPN-REQ-00138 (apps-android-nym-vpn), NYM-VPN-REQ-00139 (apps-android-nym-vpn), NYM-VPN-REQ-00140 (apps-android-nym-vpn), NYM-VPN-REQ-00141 (apps-android-nym-vpn), NYM-VPN-REQ-00142 (apps-android-nym-vpn), NYM-VPN-REQ-00143 (apps-android-nym-vpn), NYM-VPN-REQ-00144 (apps-android-nym-vpn), NYM-VPN-REQ-00145 (apps-android-nym-vpn), NYM-VPN-REQ-00146 (apps-android-nym-vpn), NYM-VPN-REQ-00147 (apps-android-nym-vpn), NYM-VPN-REQ-00148 (apps-android-nym-vpn), NYM-VPN-REQ-00149 (apps-android-nym-vpn), NYM-VPN-REQ-00165 (apps-tauri-nym-vpn), NYM-VPN-REQ-00166 (apps-tauri-nym-vpn), NYM-VPN-REQ-00169 (apps-tauri-nym-vpn), NYM-VPN-REQ-00173 (apps-tauri-nym-vpn), NYM-VPN-REQ-00174 (apps-tauri-nym-vpn), NYM-VPN-REQ-00175 (apps-tauri-nym-vpn), NYM-VPN-REQ-00203 (core-nym-vpn-proto)

## Code that no specification covers

Six code units are new since 2026-09-15: `nym-vpn-core/crates/nym-authorization-service`, `nym-conflict`, `nym-nm-vpn-plugin`, `nym-qr-pairing-requests`, `nym-secure-enclave`, and `nym-vpn-android/qrscanner`.

Twelve core crates have no requirement here, but the branch `feature/openspec` (2026-07) has a specification for each: `nym-apple-network`, `nym-common`, `nym-dbus`, `nym-file-updater`, `nym-firewall-config`, `nym-ifconfig`, `nym-macos`, `nym-platform-metadata`, `nym-statistics`, `nym-statistics-api-client`, `nym-windows`, `uniffi-bindgen`. Those specifications use title slugs, not numbers, and are older than these.
