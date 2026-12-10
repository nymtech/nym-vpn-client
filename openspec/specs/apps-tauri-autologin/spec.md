# autologin

## Purpose

The `autologin` context in the desktop app (`nym-vpn-app/src/contexts/autologin`) lets account screens hand the user off to the Nym account website already authenticated. It wraps the Tauri `get_autologin_deeplink` command, which the Tauri backend forwards to the daemon as a desktop deeplink request, and presents the returned one-time PIN code and URL in a modal dialog from which the user copies the code and opens the browser. It is mounted once in `App.tsx` inside the router's provider stack and consumed by the account settings screen, the renew button, and the plan selection screen through the `useAutologin` hook.

## Requirements

### Requirement: NYM-VPN-REQ-00014 — Autologin kinds are restricted to the renew and view deeplinks
The system SHALL define `AutologinKind` as the subset of the Tauri `DeeplinkKind` union consisting exactly of `'autologinRenew'` and `'autologinView'`, so that callers cannot request the `privy`, `privyLink`, or `createAccount` deeplinks through the autologin context.
- **Implementation**: `AutologinKind::nym-vpn-app/src/contexts/autologin/context.ts`

#### Scenario: NYM-VPN-SCE-00050 — Caller requests a renew autologin
- **WHEN** a consumer calls `autologin('autologinRenew')`
- **THEN** the call type-checks and the kind `autologinRenew` is forwarded unchanged to the backend

#### Scenario: NYM-VPN-SCE-00051 — Caller requests a view autologin
- **WHEN** a consumer calls `autologin('autologinView')`
- **THEN** the call type-checks and the kind `autologinView` is forwarded unchanged to the backend

#### Scenario: NYM-VPN-SCE-00052 — Caller requests a non-autologin deeplink kind
- **WHEN** a consumer attempts to call `autologin` with `'privy'`, `'privyLink'`, or `'createAccount'`
- **THEN** the call is rejected at compile time because the value is not an `AutologinKind`

### Requirement: NYM-VPN-REQ-00015 — The context exposes a stable two-operation contract
The system SHALL expose an `AutologinContextType` with exactly two members: `autologin(kind: AutologinKind): Promise<void>` and `closeDialog(): void`. The context default value used when no provider is mounted MUST resolve `autologin` immediately without side effects and MUST make `closeDialog` a no-op.
- **Implementation**: `AutologinContextType::nym-vpn-app/src/contexts/autologin/context.ts`
- **Implementation**: `AutologinContext::nym-vpn-app/src/contexts/autologin/context.ts`
- **Implementation**: `useAutologin::nym-vpn-app/src/contexts/autologin/context.ts`

#### Scenario: NYM-VPN-SCE-00053 — Hook is used inside the provider
- **WHEN** a component rendered under `AutologinProvider` calls `useAutologin()`
- **THEN** it receives the provider's memoised `{ autologin, closeDialog }` object

#### Scenario: NYM-VPN-SCE-00054 — Hook is used outside any provider
- **WHEN** a component not rendered under `AutologinProvider` calls `useAutologin().autologin('autologinView')`
- **THEN** the returned promise resolves with no backend call and no dialog is shown

#### Scenario: NYM-VPN-SCE-00055 — Context value identity is stable
- **WHEN** the provider re-renders without a change to the current i18n language, toast `add` function, or translation function
- **THEN** consumers receive the same context object reference as on the previous render

### Requirement: NYM-VPN-REQ-00016 — Requesting an autologin fetches a deeplink from the Tauri backend
The system SHALL, on `autologin(kind)`, invoke the Tauri command `get_autologin_deeplink` with the arguments `{ locale, kind }` where `locale` is the current `i18n.language` of the `account` translation namespace and `kind` is the requested `AutologinKind`, and SHALL await a `TAutologinResponse` of shape `{ url: string; 'pin-code': string }`.
- **Implementation**: `AutologinProvider::nym-vpn-app/src/contexts/autologin/provider.tsx`

#### Scenario: NYM-VPN-SCE-00056 — Backend returns a deeplink
- **WHEN** `autologin('autologinRenew')` is called while the UI language is `fr`
- **THEN** the backend receives `{ locale: 'fr', kind: 'autologinRenew' }` and the response `url` and `pin-code` are stored in provider state

#### Scenario: NYM-VPN-SCE-00057 — UI language changes between calls
- **WHEN** the i18n language changes after the provider mounted and `autologin` is called again
- **THEN** the new language value is sent as `locale` because the callback is rebuilt when `i18n.language` changes

#### Scenario: NYM-VPN-SCE-00058 — Backend forwards the request to the daemon
- **WHEN** the Tauri command `get_autologin_deeplink` is executed
- **THEN** the Tauri backend issues a daemon `get_autologin_deeplink` request with `client: Desktop`, the supplied `locale`, the mapped `kind`, and `name: "default"`, and returns the daemon's URL and PIN code

### Requirement: NYM-VPN-REQ-00017 — A successful response opens the PIN code dialog
The system SHALL, after a successful `get_autologin_deeplink` response, set the dialog's PIN code to `response['pin-code']`, set its URL to `response.url`, and set the dialog open flag to `true`, so that the `PincodeDialog` becomes visible below the provider's children.
- **Implementation**: `AutologinProvider::nym-vpn-app/src/contexts/autologin/provider.tsx`

#### Scenario: NYM-VPN-SCE-00059 — Dialog displays the returned code
- **WHEN** the backend responds with `{ url: 'https://example/login?x', 'pin-code': '482913' }`
- **THEN** the dialog opens and renders the digits `4 8 2 9 1 3` separated by dot glyphs

#### Scenario: NYM-VPN-SCE-00060 — A second autologin replaces the first
- **WHEN** `autologin` succeeds a second time while the dialog is already open
- **THEN** the dialog remains open and shows the new PIN code and URL from the latest response

### Requirement: NYM-VPN-REQ-00018 — A failed deeplink request is reported by toast and leaves the dialog closed
The system SHALL catch any rejection from `get_autologin_deeplink`, log `Failed to get autologin deeplink` with the error to the console, and add an error toast whose title and description are both the `errors` namespace key `autologin.initialization-error`. The system MUST NOT open the dialog or modify the stored PIN code or URL on failure, and the returned promise SHALL resolve rather than reject.
- **Implementation**: `AutologinProvider::nym-vpn-app/src/contexts/autologin/provider.tsx`

#### Scenario: NYM-VPN-SCE-00061 — Backend command rejects
- **WHEN** the Tauri command throws a `TBackendError`
- **THEN** an error toast with the `autologin.initialization-error` message is shown and the dialog stays closed

#### Scenario: NYM-VPN-SCE-00062 — Caller awaits a failed autologin
- **WHEN** a consumer awaits `autologin('autologinView')` and the backend call fails
- **THEN** the awaited promise resolves normally so the consumer can clear its own loading state without a try/catch

#### Scenario: NYM-VPN-SCE-00063 — Previous dialog data survives a failure
- **WHEN** a request fails after an earlier request had succeeded
- **THEN** the previously stored PIN code and URL are unchanged and the dialog's open flag is not altered by the failing call

### Requirement: NYM-VPN-REQ-00019 — The PIN code dialog copies the code and opens the browser in one action
The `PincodeDialog` SHALL render a lock icon, the `account` namespace strings `autologin.title` and `autologin.description`, the PIN code digits, and a single primary button labelled `autologin.copy-code`. Activating that button MUST first copy the PIN code to the system clipboard via the shared `useClipboard` hook and then open the deeplink URL with the Tauri opener plugin.
- **Implementation**: `PincodeDialog::nym-vpn-app/src/contexts/autologin/PincodeDialog.tsx`

#### Scenario: NYM-VPN-SCE-00064 — User presses the copy button
- **WHEN** the user activates the copy-code button while the dialog shows code `482913` and URL `https://example/login?x`
- **THEN** `482913` is written to the clipboard and `https://example/login?x` is opened in the system browser

#### Scenario: NYM-VPN-SCE-00065 — Dialog is not open
- **WHEN** the provider's open flag is `false`
- **THEN** no dialog content is shown and the copy button cannot be activated

### Requirement: NYM-VPN-REQ-00020 — The dialog is closable from the dialog itself and from consumers
The system SHALL close the PIN code dialog when the user activates the dialog's close icon button or dismisses the dialog via its `onClose` handler, and SHALL also close it when a consumer calls the context's `closeDialog()` function. Closing MUST only clear the open flag; the last PIN code and URL SHALL remain in state.
- **Implementation**: `AutologinProvider::nym-vpn-app/src/contexts/autologin/provider.tsx`

#### Scenario: NYM-VPN-SCE-00066 — User dismisses the dialog
- **WHEN** the user clicks the close icon or triggers the dialog's `onClose`
- **THEN** the open flag becomes `false` and the dialog disappears

#### Scenario: NYM-VPN-SCE-00067 — Consumer closes the dialog after a deeplink callback
- **WHEN** a consumer such as the renew button or plan selection screen receives its deeplink callback and calls `closeDialog()`
- **THEN** the dialog closes without requiring a user action

#### Scenario: NYM-VPN-SCE-00068 — Dialog reopens with the previous code
- **WHEN** `closeDialog()` is called and no further `autologin` request has completed
- **THEN** the stored PIN code and URL still hold the last successful response values

### Requirement: NYM-VPN-REQ-00021 — The provider is mounted once above the router
The system SHALL mount a single `AutologinProvider` in `App.tsx` wrapping `RouterProvider`, so that every routed screen shares one dialog instance and one set of PIN code state, and SHALL render the `PincodeDialog` as a sibling after the provider's children.
- **Implementation**: `AutologinProvider::nym-vpn-app/src/contexts/autologin/provider.tsx`
- **Implementation**: `App::nym-vpn-app/src/App.tsx`

#### Scenario: NYM-VPN-SCE-00069 — Multiple screens use the hook
- **WHEN** the account settings screen, the renew button, and the plan selection screen each call `useAutologin()`
- **THEN** they all operate on the same dialog and the same stored code and URL

#### Scenario: NYM-VPN-SCE-00070 — Provider is rendered
- **WHEN** `AutologinProvider` renders its children
- **THEN** the `PincodeDialog` is rendered exactly once immediately after them, bound to the provider's `pinCode`, `url`, `open`, and `setOpen` state
