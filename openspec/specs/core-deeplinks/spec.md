# core-deeplinks

## Purpose

This domain covers NymVPN's **deeplink handling**: the cross-cutting contract by
which a user — and, cryptographically protected, their account mnemonic — crosses
the boundary between the app and the Nym account website (`nym.com`) over the
single custom URL scheme `nymvpn://`. It defines the URL/scheme contract shared by
all three clients, the `DeeplinkKind`/`DeeplinkClient`/`GetDeeplinkParams`/
`AutologinResponse` type contract exported from `nym-vpn-lib-types`, the daemon
command surface in `nym-vpn-lib` (`get_deeplink`, `get_autologin_deeplink`,
`store_deeplink_account`), the resolution of outbound base URLs from signed
discovery, and the two encrypted handshakes — the ephemeral-X25519 *import* used to
link devices and create accounts, and the PIN-based *autologin handoff* used for
renewals and account management.

It is consumed by the daemon (`nym-vpn-lib`), projected to platforms through the
`nym-vpn-lib-uniffi` bindings and the `nym-vpn-proto` gRPC surface, and received by
the platform apps. The encrypted-handshake internals live in the account controller
(`nym-vpn-account-controller`, see
[`core-nym-vpn-account-controller`](../core-nym-vpn-account-controller/spec.md),
`Deeplink`/`Deeplinks`); the platform receivers are specced in
[`apps-tauri-privy`](../apps-tauri-privy/spec.md),
[`apps-tauri-autologin`](../apps-tauri-autologin/spec.md), and
[`apps-apple-nym-vpn`](../apps-apple-nym-vpn/spec.md). A narrative walkthrough with
diagrams is in `docs/specifications/flows/deeplink-flow.md`.

## Requirements

### Requirement: NYM-VPN-REQ-00480 — A single custom URL scheme is registered on every platform, with verified App Links on Android
The system SHALL register exactly one custom URL scheme, `nymvpn`, on the Apple, Android, and Tauri clients, and the Apple client MUST reject any incoming URL whose scheme is not `nymvpn` before further routing.
The Apple and Tauri clients SHALL NOT rely on Universal Links for the web→app direction: the Apple `associated-domains` entitlement carries only `webcredentials:*.nym.com` (password autofill), not `applinks:`, so `https://nym.com` URLs are never intercepted by the Apple app and its hand-back always returns over the `nymvpn://` custom scheme.
The Android client SHALL additionally register verified App Links (`android:autoVerify="true"`) for `https://nym.com/app/privy/return` and `https://nym.com/app/payment/return`, whose paths MUST match `Constants.APP_LINK_*`. On Android the `nymvpn://auth/privy/privateKey…` and `nymvpn://account/response…` intent-filters are kept only as a legacy hand-back path until the website returns via https.
- **Implementation**: `CFBundleURLSchemes::nym-vpn-apple/NymVPN/Resources/Info.plist`
- **Implementation**: `Constants.appUrlScheme::nym-vpn-apple/ServicesMutual/Sources/Constants/Constants.swift`
- **Implementation**: `intent-filter::nym-vpn-android/app/src/main/AndroidManifest.xml`
- **Implementation**: `plugins.deep-link.schemes::nym-vpn-app/src-tauri/tauri.conf.json`
- **Implementation**: `associated-domains::nym-vpn-apple/NymVPN/NymVPN.entitlements`

#### Scenario: NYM-VPN-SCE-01574 — Non-matching scheme is ignored
- **WHEN** the Apple app is handed a URL whose scheme is not `nymvpn`
- **THEN** the deeplink router returns without routing it (Apple `DeeplinkManager.handleURL` guards on `url.scheme == Constants.appUrlScheme`)

#### Scenario: NYM-VPN-SCE-01575 — The same scheme serves all three clients
- **WHEN** the scheme registrations are compared across platforms
- **THEN** Apple (`Info.plist`), Android (`AndroidManifest.xml`), and Tauri (`tauri.conf.json`) all declare `nymvpn` and no other app-specific custom scheme, and only Android also declares `https` intent-filters for `nym.com`

#### Scenario: NYM-VPN-SCE-01659 — Android intercepts verified nym.com return URLs
- **WHEN** the browser on Android opens `https://nym.com/app/privy/return` or `https://nym.com/app/payment/return`
- **THEN** the verified App Link intent-filter on `MainActivity` (`android:autoVerify="true"`, host `nym.com`, scheme `https`) delivers the URL to the app instead of the browser

### Requirement: NYM-VPN-REQ-00481 — The inbound URL surface is limited to defined login-return and account/payment-return links
The system SHALL react to inbound `nymvpn://` URLs on two hosts, `auth` and `account`:
`nymvpn://auth/privy/privateKey` (the Privy login private-key hand-back),
`nymvpn://account/response?deeplink_id=…&payload=…` (an encrypted-mnemonic import),
and `nymvpn://account/response` **without** a `deeplink_id` query item (a checkout
completed on the web). On Apple, the presence or absence of `deeplink_id` on the `account`
host MUST be the discriminator between importing a payload and signalling a
subscription re-sync.
On Android, the system SHALL additionally accept the auto-verified https App Links `https://nym.com/app/privy/return` and `https://nym.com/app/payment/return`. The `nymvpn` scheme filters (`auth` with path prefix `/privy/privateKey`, `account` with path prefix `/response`) are kept as a legacy surface.
On Android, every inbound VIEW link MUST be parsed by `AppDeepLinkParser`. A link the parser rejects MUST be dropped without action. A Privy return MUST be routed to `handleDeepLinkAuth`, and a payment return MUST be routed to `handlePaymentReturn`. A link already handled MUST NOT be replayed when the activity is relaunched from recents or restored.
- **Implementation**: `DeeplinkManager.handleURL::nym-vpn-apple/Services/Sources/Services/DeeplinkManager/DeeplinkManager.swift`
- **Implementation**: `MainActivity.handleDeepLink::nym-vpn-android/app/src/main/java/net/nymtech/nymvpn/ui/MainActivity.kt`
- **Implementation**: `MainActivity.captureDeepLink::nym-vpn-android/app/src/main/java/net/nymtech/nymvpn/ui/MainActivity.kt`
- **Implementation**: `intent-filter::nym-vpn-android/app/src/main/AndroidManifest.xml`
- **Implementation**: `AppDeepLinkParser::nym-vpn-android/app/src/main/java/net/nymtech/nymvpn/ui/deeplink/AppDeepLinkParser.kt`

#### Scenario: NYM-VPN-SCE-01576 — Privy private-key callback
- **WHEN** the app receives `nymvpn://auth/privy/privateKey?…` (or, on Android, a Privy return link such as `https://nym.com/app/privy/return`)
- **THEN** it is routed as a login callback (Apple invokes `onPrivyLoginDeeplink` when registered, otherwise stores the deeplink; Android parses it as `AppDeepLink.PrivyReturn` and calls `handleDeepLinkAuth`)

#### Scenario: NYM-VPN-SCE-01577 — Encrypted-mnemonic import callback
- **WHEN** the Apple app receives `nymvpn://account/response` carrying a `deeplink_id` query item
- **THEN** the callback URL is handed to `credentialsManager.storeDeeplink` to decrypt and store/link the account

#### Scenario: NYM-VPN-SCE-01578 — Checkout return without a deeplink id
- **WHEN** the Apple app receives `nymvpn://account/response` with no `deeplink_id`
- **THEN** it treats the URL as a checkout-return signal and triggers a subscription re-sync rather than a payload import (`credentialsManager.handleSubscriptionPayment`)

#### Scenario: NYM-VPN-SCE-01660 — Android payment return
- **WHEN** the Android app receives a link that `AppDeepLinkParser` classifies as `AppDeepLink.PaymentReturn`
- **THEN** it calls `appViewModel.handlePaymentReturn` with the callback URL and navigates to `Route.Main(autoStart = false)`

#### Scenario: NYM-VPN-SCE-01661 — Android rejected link
- **WHEN** the Android app receives a VIEW intent whose data `AppDeepLinkParser` rejects
- **THEN** the link is logged as rejected and no handler runs

### Requirement: NYM-VPN-REQ-00482 — Deeplink kinds and clients form a fixed, projected type contract
The system SHALL define `DeeplinkKind` as exactly `Privy`, `PrivyLink`,
`AutologinRenew`, `AutologinView`, `CreateAccount`, and `DeeplinkClient` as exactly
`Mobile`, `Desktop`, `Web`, in `nym-vpn-lib-types`, and SHALL project these types
unchanged to every consuming surface (uniffi for Apple/Android, `ts-rs`/proto for
Tauri). `DeeplinkKind::redirect()` MUST map `AutologinView` to `"account"` and
`AutologinRenew` to `"renew"` and return nothing for the other kinds, and a
`FromStr` MUST accept snake-case, kebab-case, and flattened spellings
case-insensitively. `GetDeeplinkParams` MUST carry `client`, `locale`, `kind`, and
`name`; `AutologinResponse` MUST carry `url` and `pin_code`.
- **Implementation**: `DeeplinkKind::nym-vpn-core/crates/nym-vpn-lib-types/src/account/deeplink.rs`
- **Implementation**: `DeeplinkClient::nym-vpn-core/crates/nym-vpn-lib-types/src/account/deeplink.rs`
- **Implementation**: `DeeplinkKind.redirect::nym-vpn-core/crates/nym-vpn-lib-types/src/account/deeplink.rs`
- **Implementation**: `GetDeeplinkParams::nym-vpn-core/crates/nym-vpn-lib-types/src/account/deeplink.rs`
- **Implementation**: `AutologinResponse::nym-vpn-core/crates/nym-vpn-lib-types/src/account/deeplink.rs`
- **Implementation**: `DeeplinkKind::nym-vpn-app/src-tauri/src/vpnd/deeplink.rs`
- **Implementation**: `NymDeeplinkKind::nym-vpn-apple/ServicesMutual/Sources/ConnectionTypes/NymDeeplinkKind.swift`

#### Scenario: NYM-VPN-SCE-01579 — Autologin kinds define a redirect target
- **WHEN** `redirect()` is called on `AutologinView` or `AutologinRenew`
- **THEN** it returns `"account"` or `"renew"` respectively, and returns `None` for `Privy`, `PrivyLink`, and `CreateAccount`

#### Scenario: NYM-VPN-SCE-01580 — Kind parses from multiple spellings
- **WHEN** `DeeplinkKind::from_str` is given `"privy_link"`, `"privy-link"`, or `"privylink"` in any case
- **THEN** it resolves to `DeeplinkKind::PrivyLink`, and an unknown string yields an error naming the input

#### Scenario: NYM-VPN-SCE-01581 — Types cross the FFI and gRPC boundaries unchanged
- **WHEN** the Tauri `DeeplinkKind` and the Apple `NymDeeplinkKind` are converted to and from the `nym-vpn-lib-types` `DeeplinkKind`
- **THEN** the mapping is total and lossless in both directions

### Requirement: NYM-VPN-REQ-00483 — Outbound base URLs are resolved from signed discovery, not hard-coded
The system SHALL resolve every app→web base URL from the network `discovery` blob's
`account_management` path templates, substituting the request `locale` into the
`{locale}` placeholder, and MUST select the template variant by `DeeplinkClient`:
`Privy`/`PrivyLink` use `privy_{mobile,desktop,web}_url`, `CreateAccount` uses
`pricing_url` (the same for all clients), and `AutologinRenew`/`AutologinView` use
`autologin_{mobile,desktop,web}_url`. When `account_management` data is unavailable
or a path cannot be resolved, the daemon MUST fail the request with a
`DeeplinkError` rather than fall back to a hard-coded host.
- **Implementation**: `AccountManagement::nym-vpn-core/crates/nym-vpn-network-config/src/account_management.rs`
- **Implementation**: `AccountManagement.privy_mobile_url::nym-vpn-core/crates/nym-vpn-network-config/src/account_management.rs`
- **Implementation**: `AccountManagement.autologin_mobile_url::nym-vpn-core/crates/nym-vpn-network-config/src/account_management.rs`
- **Implementation**: `NymVpnServiceInner.handle_get_deeplink::nym-vpn-core/crates/nym-vpn-lib/src/service/vpn_service.rs`

#### Scenario: NYM-VPN-SCE-01582 — Client selects the URL variant
- **WHEN** a `Privy` deeplink is requested with `DeeplinkClient::Desktop`
- **THEN** the base URL is `privy_desktop_url(locale)`, and `Mobile`/`Web` select the mobile/web variants respectively

#### Scenario: NYM-VPN-SCE-01583 — Create-account uses the pricing page
- **WHEN** a `CreateAccount` deeplink is requested
- **THEN** the base URL is `pricing_url(locale)` regardless of client

#### Scenario: NYM-VPN-SCE-01584 — Missing account-management data fails cleanly
- **WHEN** the network's `account_management` data is absent, or the required path cannot be determined
- **THEN** the daemon returns an `AccountCommandError::DeeplinkError` and no URL is produced

### Requirement: NYM-VPN-REQ-00484 — The daemon owns the deeplink command surface
The system SHALL expose deeplink operations only through the daemon and its
projections: `get_deeplink` (mint an import URL), `get_autologin_deeplink` (mint a
handoff URL plus PIN), and `store_deeplink_account`/`deeplink_store_account`
(consume a callback URL). Apps MUST NOT construct or decrypt deeplinks themselves;
they only request URLs and forward callback URL strings to the daemon.
- **Implementation**: `NymVpnServiceInner.handle_get_deeplink::nym-vpn-core/crates/nym-vpn-lib/src/service/vpn_service.rs`
- **Implementation**: `NymVpnServiceInner.handle_get_autologin_deeplink::nym-vpn-core/crates/nym-vpn-lib/src/service/vpn_service.rs`
- **Implementation**: `NymVpnServiceInner.handle_deeplink_store_account::nym-vpn-core/crates/nym-vpn-lib/src/service/vpn_service.rs`
- **Implementation**: `VpndClient.get_deeplink::nym-vpn-core/crates/nym-vpn-proto/src/rpc_client.rs`
- **Implementation**: `VpndClient.get_autologin_deeplink::nym-vpn-core/crates/nym-vpn-proto/src/rpc_client.rs`
- **Implementation**: `get_autologin_deeplink::nym-vpn-app/src-tauri/src/commands/account.rs`

#### Scenario: NYM-VPN-SCE-01585 — Desktop reaches the surface over gRPC
- **WHEN** the Tauri backend issues `get_autologin_deeplink` or `store_deeplink_account`
- **THEN** the request is forwarded to the daemon over the `nym-vpn-proto` gRPC client and the app never performs the cryptography locally

#### Scenario: NYM-VPN-SCE-01586 — Mobile reaches the surface over uniffi
- **WHEN** the Apple or Android app requests a deeplink or stores a callback
- **THEN** it calls the corresponding `nym-vpn-lib-uniffi` binding, which dispatches to the same daemon handlers

### Requirement: NYM-VPN-REQ-00485 — Device linking imports a mnemonic via a single-use, expiring X25519 handshake
The system SHALL, for an import deeplink, create a `Deeplink` with a random 64-bit
`deeplink_id`, a freshly generated x25519 keypair, and a 300-second lifetime, held
single-use in the `Deeplinks` map, and SHALL build the outbound URL by appending
`deeplink_id`, a base58-encoded `pubkey`, and `link_account=0` for `Privy` or
`link_account=1` for `PrivyLink` (none for `CreateAccount`). On the callback, the
system SHALL read the website's ephemeral public key from the first 32 bytes of the
base58-decoded `payload`, perform x25519 ECDH, derive an AES-256-GCM key with
HKDF-SHA256 over the payload `salt` and the info string `"nym-deeplink-v1"`,
decrypt the `CipherPacket` (`salt‖iv‖ciphertext+tag`) to 32 bytes of entropy, and
reconstruct a BIP-39 mnemonic. The lookup MUST fail if the `deeplink_id` is unknown
or the deeplink has expired, and MUST consume the deeplink so it cannot be replayed.
- **Implementation**: `Deeplink.create_url::nym-vpn-core/crates/nym-vpn-account-controller/src/deeplink.rs`
- **Implementation**: `Deeplinks.derive_mnemonic::nym-vpn-core/crates/nym-vpn-account-controller/src/deeplink.rs`
- **Implementation**: `CipherPacket.decrypt::nym-vpn-core/crates/nym-vpn-account-controller/src/deeplink.rs`

#### Scenario: NYM-VPN-SCE-01587 — Import URL carries the one-time public key
- **WHEN** a `Privy` deeplink URL is minted
- **THEN** it carries `deeplink_id`, a base58 `pubkey`, and `link_account=0` (a `PrivyLink` deeplink carries `link_account=1`)

#### Scenario: NYM-VPN-SCE-01588 — Expired or unknown callback is rejected
- **WHEN** a callback URL references a `deeplink_id` that is not in the map or whose 300-second TTL has elapsed
- **THEN** `derive_mnemonic` returns a `DeeplinkError` and no mnemonic is imported

#### Scenario: NYM-VPN-SCE-01589 — Callback payload is decrypted to a mnemonic
- **WHEN** a callback URL with a valid `deeplink_id` and a well-formed `payload` is processed
- **THEN** ECDH + HKDF-SHA256(`"nym-deeplink-v1"`) + AES-256-GCM yields 32 bytes of entropy that reconstruct a BIP-39 mnemonic, and the deeplink is removed from the map

### Requirement: NYM-VPN-REQ-00489 — The import deeplink return window is bounded by a 300-second TTL
The system SHALL stamp every import `Deeplink` at creation with an expiry `Instant`
set 300 seconds (`TTL_SECS = 300`, five minutes) in the future, and MUST treat the
deeplink as expired once the current instant reaches or passes that expiry. A
callback whose `deeplink_id` resolves to an expired deeplink MUST be rejected with
`DeeplinkError::DeeplinkExpired` and MUST NOT import a mnemonic, so a `payload` that
arrives after the window has closed cannot be redeemed. Expired deeplinks MUST be
prunable from the `Deeplinks` map independently of a callback (`remove_expired`), so
an unredeemed deeplink does not linger past its TTL. The TTL is fixed for all import
kinds (`Privy`, `PrivyLink`, `CreateAccount`) and is measured from URL creation, not
from when the browser is opened. The desktop callback listener SHALL bound its own
wait with a matching five-minute timeout, surfacing `DeeplinkTimeout` rather than
waiting indefinitely for a return that can no longer be redeemed.
- **Implementation**: `Deeplink.TTL_SECS::nym-vpn-core/crates/nym-vpn-account-controller/src/deeplink.rs`
- **Implementation**: `Deeplink.new::nym-vpn-core/crates/nym-vpn-account-controller/src/deeplink.rs`
- **Implementation**: `Deeplink.is_expired::nym-vpn-core/crates/nym-vpn-account-controller/src/deeplink.rs`
- **Implementation**: `Deeplinks.derive_mnemonic::nym-vpn-core/crates/nym-vpn-account-controller/src/deeplink.rs`
- **Implementation**: `Deeplinks.remove_expired::nym-vpn-core/crates/nym-vpn-account-controller/src/deeplink.rs`
- **Implementation**: `DeeplinkTimeout::nym-vpn-app/src/errors/DeeplinkTimeout.ts`
- **Implementation**: `useDeepLink::nym-vpn-app/src/hooks/useDeepLink.ts`

#### Scenario: NYM-VPN-SCE-01596 — Deeplink is stamped with a five-minute expiry at creation
- **WHEN** a `Deeplink` is created for an import request
- **THEN** its expiry `Instant` is set 300 seconds ahead and `is_expired` returns false until that instant is reached

#### Scenario: NYM-VPN-SCE-01597 — A callback after the TTL is rejected
- **WHEN** a callback URL references a `deeplink_id` whose deeplink was created more than 300 seconds earlier
- **THEN** `derive_mnemonic` returns `DeeplinkError::DeeplinkExpired`, no mnemonic is imported, and the deeplink is not resurrected

#### Scenario: NYM-VPN-SCE-01598 — Unredeemed deeplinks are pruned at their TTL
- **WHEN** `remove_expired` runs and a stored deeplink has passed its expiry `Instant`
- **THEN** that deeplink is dropped from the `Deeplinks` map without waiting for a callback

#### Scenario: NYM-VPN-SCE-01599 — Desktop listener stops waiting at the same window
- **WHEN** the desktop app opens an import URL and no callback arrives within the five-minute timeout
- **THEN** the `useDeepLink` listener rejects with `DeeplinkTimeout`, matching the daemon-side TTL rather than waiting past it

### Requirement: NYM-VPN-REQ-00486 — Import dispatch stores or links the account by kind
The system SHALL, after deriving a mnemonic from a callback, store the account for
`DeeplinkKind::Privy` and `DeeplinkKind::CreateAccount`, link the account for
`DeeplinkKind::PrivyLink`, and reject `AutologinRenew`/`AutologinView` on the import
path with a `DeeplinkError`.
- **Implementation**: `NymVpnServiceInner.handle_deeplink_store_account::nym-vpn-core/crates/nym-vpn-lib/src/service/vpn_service.rs`

#### Scenario: NYM-VPN-SCE-01590 — Sign-in and sign-up store the account
- **WHEN** a mnemonic is derived for kind `Privy` or `CreateAccount`
- **THEN** the daemon stores it as the device account

#### Scenario: NYM-VPN-SCE-01591 — Linking uses the link path
- **WHEN** a mnemonic is derived for kind `PrivyLink`
- **THEN** the daemon links the account to the existing one rather than replacing it

### Requirement: NYM-VPN-REQ-00487 — Autologin handoff encrypts the mnemonic under a generated PIN
The system SHALL, for an autologin handoff, generate a 6-character PIN (random
bytes → base58 → first 6 characters, lowercased, with `1` replaced by `i` and `0`
by `o`), derive an AES-256-GCM key from the PIN with PBKDF2-HMAC-SHA512 over 210,000
iterations and a random 16-byte salt, encrypt the mnemonic with a random 12-byte IV,
append `encmn = base58(salt‖iv‖tag‖ciphertext)` and a `redirect` parameter from
`DeeplinkKind::redirect()` to the URL, and return both the URL and the PIN in an
`AutologinResponse`. The mnemonic MUST NOT appear in the URL in any other form, and
the handoff has no `nymvpn://` return leg — the user completes account management in
the browser.
- **Implementation**: `Deeplink.create_autologin_url::nym-vpn-core/crates/nym-vpn-account-controller/src/deeplink.rs`
- **Implementation**: `PinCode::nym-vpn-core/crates/nym-vpn-account-controller/src/deeplink.rs`
- **Implementation**: `NymVpnServiceInner.handle_get_autologin_deeplink::nym-vpn-core/crates/nym-vpn-lib/src/service/vpn_service.rs`

#### Scenario: NYM-VPN-SCE-01592 — Handoff URL carries the encrypted mnemonic and a redirect
- **WHEN** an `AutologinView` handoff is requested
- **THEN** the URL carries an `encmn` parameter and `redirect=account`, and the response also returns the 6-character PIN (an `AutologinRenew` request yields `redirect=renew`)

#### Scenario: NYM-VPN-SCE-01593 — PIN is required to recover the mnemonic
- **WHEN** the website receives the handoff URL
- **THEN** it can only recover the mnemonic by re-deriving the PBKDF2-HMAC-SHA512 key from the user-entered PIN and the embedded salt

### Requirement: NYM-VPN-REQ-00488 — Platform receivers capture the callback and present the handoff consistently
The system SHALL, on each platform, capture the `nymvpn://` callback and forward it
to the daemon for import, and present the autologin PIN and URL for handoff: Apple
routes through `DeeplinkManager` and runs the iOS Privy leg inside an ephemeral
`ASWebAuthenticationSession`; Android captures the intent in `MainActivity`
(`captureDeepLink` → `pendingDeepLink` → `consumeDeepLinkIfAny` once the navigation
graph is ready, plus `onNewIntent`) and surfaces autologin as
`AutologinState.PinReady`; Tauri listens with `useDeepLink`'s `onOpenUrl` (with a
`DeeplinkTimeout`) and presents the handoff via `AutologinProvider`'s PIN dialog.
On Android, `captureDeepLink` SHALL accept only `ACTION_VIEW` intents, SHALL ignore intents relaunched from recents (`FLAG_ACTIVITY_LAUNCHED_FROM_HISTORY`), SHALL NOT be invoked from `onCreate` when restoring saved instance state, and SHALL parse the link with `AppDeepLinkParser`, rejecting links that do not parse and holding the parsed `AppDeepLink` in `pendingDeepLink`.
On Android, `fetchAutologin` SHALL first verify device authentication via `deviceAuthGate.verify(cryptoObject)` and SHALL set `AutologinState.Error(kind)` instead of requesting the autologin deeplink when verification fails.
- **Implementation**: `ExternalLinkManager.presentPrivyAuthSession::nym-vpn-apple/Services/Sources/Services/ExternalLinkManager/ExternalLinkManager.swift`
- **Implementation**: `AppViewModel.fetchAutologin::nym-vpn-android/app/src/main/java/net/nymtech/nymvpn/ui/AppViewModel.kt`
- **Implementation**: `MainActivity.captureDeepLink::nym-vpn-android/app/src/main/java/net/nymtech/nymvpn/ui/MainActivity.kt`
- **Implementation**: `useDeepLink::nym-vpn-app/src/hooks/useDeepLink.ts`
- **Implementation**: `AutologinProvider::nym-vpn-app/src/contexts/autologin/provider.tsx`
- **Implementation**: `AppDeepLinkParser::nym-vpn-android/app/src/main/java/net/nymtech/nymvpn/ui/deeplink/AppDeepLinkParser.kt`

#### Scenario: NYM-VPN-SCE-01594 — Android defers a callback until the nav graph is ready
- **WHEN** a `nymvpn://` `ACTION_VIEW` intent arrives before the `NavController` is set
- **THEN** the link is parsed by `AppDeepLinkParser`, held as an `AppDeepLink` in `pendingDeepLink`, and consumed once navigation is ready, and `onNewIntent` re-captures when the app is already running

#### Scenario: NYM-VPN-SCE-01595 — Tauri import round-trip times out
- **WHEN** the desktop app opens a Privy import URL and no callback arrives within the timeout
- **THEN** `useDeepLink` rejects with `DeeplinkTimeout` and the login attempt is abandoned cleanly

#### Scenario: NYM-VPN-SCE-01662 — Android ignores replayed or unparseable deep links
- **WHEN** the activity is relaunched from recents, restored from saved state, or receives a link that `AppDeepLinkParser` cannot parse
- **THEN** no `AppDeepLink` is stored in `pendingDeepLink` and no deep link is handled

#### Scenario: NYM-VPN-SCE-01663 — Android autologin fails device authentication
- **WHEN** `fetchAutologin` is called and `deviceAuthGate.verify(cryptoObject)` returns false
- **THEN** `autologinState` becomes `AutologinState.Error(kind)` and no autologin deeplink is requested
