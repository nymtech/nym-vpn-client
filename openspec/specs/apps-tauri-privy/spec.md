# privy

## Purpose

The `privy` domain of the desktop app (`nym-vpn-app/src/components/privy`) provides the `PrivyButton` React component, the single entry point for social (Privy) login and signup in the welcome flow. Pressing the button asks the daemon for a locale-specific Privy deep link, opens it in the system browser, waits for the app to be re-entered through a `nym-vpn://` deep-link callback, hands the callback URL to the daemon to store the account, and then updates the client store, cache and navigation. It is rendered by both the `Login` and `Signup` welcome screens and depends on the `useDeepLink` and `useToast` hooks, the Tauri `get_deep_link`, `store_deeplink_account` and `get_account_mode` commands, and the `login` i18n namespace.

## Requirements

### Requirement: NYM-VPN-REQ-00270 — PrivyButton is exported and rendered with a caller-supplied label
The `privy` module SHALL export `PrivyButton` as a named export from its `index.ts`, and the component SHALL render an outlined `Button` whose content is the caller-supplied `label` prop followed by an `open_in_new` Material Symbols icon, signalling that the action leaves the app.
- **Implementation**: `PrivyButton::nym-vpn-app/src/components/privy/PrivyButton.tsx`

#### Scenario: NYM-VPN-SCE-00923 — Login screen renders the button
- **WHEN** the welcome `Login` screen mounts `PrivyButton` with `label` set to the translated `login.login-social-button` string
- **THEN** an outlined button is rendered showing that label with the `open_in_new` icon

#### Scenario: NYM-VPN-SCE-00924 — Signup screen renders the button
- **WHEN** the welcome `Signup` screen mounts `PrivyButton` with `label` set to the translated `signup.signup-social-button` string
- **THEN** the same component is rendered with that label, so login and signup share one Privy flow

### Requirement: NYM-VPN-REQ-00271 — Pressing the button opens a locale-specific Privy deep link in the system browser
The component SHALL, on click, invoke the Tauri command `get_deep_link` with `locale` set to the current `i18n.language` and `kind` set to `"Privy"`, and SHALL open the returned URL with the Tauri opener plugin (`openUrl`) so that authentication happens in the user's default browser rather than inside the app.
- **Implementation**: `PrivyButton::nym-vpn-app/src/components/privy/PrivyButton.tsx`

#### Scenario: NYM-VPN-SCE-00925 — Deep link is requested for the active locale
- **WHEN** the button is clicked while the UI language is `fr`
- **THEN** `get_deep_link` is invoked with `{ locale: "fr", kind: "Privy" }` and the resulting URL is passed to `openUrl`

#### Scenario: NYM-VPN-SCE-00926 — Browser is opened before the callback is awaited
- **WHEN** `get_deep_link` resolves
- **THEN** `openUrl` is called immediately and only afterwards does the component begin waiting for the deep-link callback

### Requirement: NYM-VPN-REQ-00272 — The button waits for a deep-link callback with a five-minute timeout
The component SHALL wait for the browser to return control to the app by calling `useDeepLink().startListening(300000)`, which resolves with the first URL delivered by the Tauri deep-link plugin's `onOpenUrl` and rejects with a `DeeplinkTimeout` error if no URL arrives within 300000 milliseconds (5 minutes).
- **Implementation**: `useDeepLink::nym-vpn-app/src/hooks/useDeepLink.ts`

#### Scenario: NYM-VPN-SCE-00927 — Callback URL arrives in time
- **WHEN** the operating system delivers a deep-link URL to the app before the timeout elapses
- **THEN** `startListening` resolves with that URL, the deep-link listener is unregistered, and the login flow continues with the callback URL

#### Scenario: NYM-VPN-SCE-00928 — No callback within five minutes
- **WHEN** 300000 milliseconds pass without any deep-link URL being delivered
- **THEN** `startListening` rejects with a `DeeplinkTimeout` error and the listener is cleaned up

#### Scenario: NYM-VPN-SCE-00929 — Multiple URLs are delivered
- **WHEN** the deep-link plugin delivers an array of several URLs
- **THEN** only the first URL is used and later deliveries are ignored once the listener has been cleaned up

### Requirement: NYM-VPN-REQ-00273 — The callback URL is stored as the account via the daemon
On receiving a callback URL the component SHALL invoke the Tauri command `store_deeplink_account` with `callbackUrl` set to that URL, delegating validation and persistence of the Privy account to the daemon, and SHALL treat a rejection of that command as a login failure.
- **Implementation**: `PrivyButton::nym-vpn-app/src/components/privy/PrivyButton.tsx`

#### Scenario: NYM-VPN-SCE-00930 — Daemon accepts the callback
- **WHEN** `store_deeplink_account` resolves for the received callback URL
- **THEN** the component proceeds to navigation and store updates

#### Scenario: NYM-VPN-SCE-00931 — Daemon rejects the callback
- **WHEN** `store_deeplink_account` rejects with a backend error
- **THEN** the error is logged with the prefix `Privy login error: ` and the generic login-failure toast is shown

### Requirement: NYM-VPN-REQ-00274 — Successful login navigates according to technical opt-in state
After the account is stored the component SHALL navigate to `routes.technicalOptin` when the store's `technicalOptinSeen` flag is false, and to `routes.root` otherwise.
- **Implementation**: `PrivyButton::nym-vpn-app/src/components/privy/PrivyButton.tsx`

#### Scenario: NYM-VPN-SCE-00932 — First-time user has not seen the technical opt-in
- **WHEN** login succeeds and `technicalOptinSeen` is `false`
- **THEN** the app navigates to the technical opt-in route

#### Scenario: NYM-VPN-SCE-00933 — Returning user has already seen the technical opt-in
- **WHEN** login succeeds and `technicalOptinSeen` is `true`
- **THEN** the app navigates to the root route

### Requirement: NYM-VPN-REQ-00275 — Successful login refreshes client account state
After navigating, the component SHALL dispatch `set-account` with `stored: true`, SHALL invoke `get_account_mode` and dispatch `set-account-mode` with the returned mode, SHALL delete the `cache-account-id` and `cache-device-id` entries from `CCache`, and SHALL dispatch `reset-error` so any previous account error is cleared.
- **Implementation**: `PrivyButton::nym-vpn-app/src/components/privy/PrivyButton.tsx`

#### Scenario: NYM-VPN-SCE-00934 — Account mode is refreshed from the daemon
- **WHEN** `store_deeplink_account` has succeeded
- **THEN** `get_account_mode` is invoked and its result is stored via a `set-account-mode` dispatch

#### Scenario: NYM-VPN-SCE-00935 — Stale identity caches are invalidated
- **WHEN** the account has been stored
- **THEN** both `cache-account-id` and `cache-device-id` are removed from `CCache` so the next read fetches fresh values

#### Scenario: NYM-VPN-SCE-00936 — Previous error state is cleared
- **WHEN** all post-login updates complete
- **THEN** a `reset-error` action is dispatched

### Requirement: NYM-VPN-REQ-00276 — Failures are reported through toasts distinguished by cause
The component SHALL catch any error raised after the browser is opened, SHALL log it to the console, and SHALL show an error toast whose title is the `login` namespace key `privy.error.timeout` when the error is an instance of `DeeplinkTimeout` and `privy.error.login` for any other error.
- **Implementation**: `PrivyButton::nym-vpn-app/src/components/privy/PrivyButton.tsx`

#### Scenario: NYM-VPN-SCE-00937 — Login times out
- **WHEN** the awaited flow rejects with a `DeeplinkTimeout`
- **THEN** an error toast titled with `privy.error.timeout` ("Login timed out" in English) is added

#### Scenario: NYM-VPN-SCE-00938 — Any other failure
- **WHEN** the awaited flow rejects with an error that is not a `DeeplinkTimeout`, such as a daemon rejection of `store_deeplink_account`
- **THEN** an error toast titled with `privy.error.login` ("Failed to login using social account" in English) is added

### Requirement: NYM-VPN-REQ-00277 — The button reflects an in-flight login
The component SHALL set its `loading` state to true when clicked, and SHALL reset it to false in a `finally` block attached to the `try` that begins once the browser has been opened — so `loading` is cleared whenever `startListening` or `store_deeplink_account` fails, but a rejection of the initial `get_deep_link` call (before the `try` begins) is not caught, leaving `loading` `true` indefinitely and producing no error log or toast.
- **Implementation**: `PrivyButton::nym-vpn-app/src/components/privy/PrivyButton.tsx`

#### Scenario: NYM-VPN-SCE-00939 — Login in progress
- **WHEN** the button has been clicked and the deep-link callback has not yet arrived
- **THEN** the button is rendered in its loading state

#### Scenario: NYM-VPN-SCE-00940 — Login finished
- **WHEN** the flow resolves successfully, or rejects with an error from `startListening` or `store_deeplink_account`
- **THEN** the button's loading state is cleared

#### Scenario: NYM-VPN-SCE-00941 — The initial deep-link request fails
- **WHEN** the `get_deep_link` invocation itself rejects, before the browser has been opened
- **THEN** the rejection is uncaught, no toast is shown, and the button's loading state remains true indefinitely

