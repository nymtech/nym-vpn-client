# passphrase

## Purpose

The `passphrase` domain is the Android account-passphrase screen in the Nym VPN client. It loads the user's 24-word account mnemonic from the backend, keeps it hidden behind a reveal button that is gated by device authentication (biometric or device credential) where available, and once revealed offers three export actions (save to the Android credential manager, download to a user-chosen text file, copy to the clipboard). The user must tick an acknowledgement checkbox before the Continue button will pop the screen off the navigation stack. The screen is reached via the `Route.Passphrase` destination registered in `MainActivity` and reacts to a navigation-bar info event by showing an explanatory modal.

## Requirements

### Requirement: NYM-VPN-REQ-00260 — The passphrase is loaded from the backend on view-model creation
The system SHALL construct a `PassphraseViewModel` with an injected `BackendManager`, SHALL expose the passphrase as a `StateFlow<List<String>>` that starts empty, and SHALL launch a coroutine in the view-model scope on initialisation that calls `BackendManager.getMnemonic()` and emits the resulting word list into that flow.
- **Implementation**: `PassphraseViewModel::nym-vpn-android/app/src/main/java/net/nymtech/nymvpn/ui/screens/account/passphrase/PassphraseViewModel.kt`
- **Implementation**: `ServiceBackedBackendManager.getMnemonic::nym-vpn-android/app/src/main/java/net/nymtech/nymvpn/manager/backend/ServiceBackedBackendManager.kt`

#### Scenario: NYM-VPN-SCE-00894 — View model is created
- **WHEN** the view model is instantiated by Hilt
- **THEN** `passphrase` initially emits an empty list and a background load of the mnemonic begins immediately

#### Scenario: NYM-VPN-SCE-00895 — Backend returns the mnemonic
- **WHEN** `BackendManager.getMnemonic()` returns a list of words
- **THEN** `passphrase` emits exactly that list and the screen collecting it re-renders

#### Scenario: NYM-VPN-SCE-00896 — Service-backed backend splits the stored mnemonic
- **WHEN** the `ServiceBackedBackendManager` implementation is used
- **THEN** the mnemonic is obtained from the service API's `getStoredMnemonic()` and split on single spaces into individual words

#### Scenario: NYM-VPN-SCE-00897 — Backend call fails
- **WHEN** `BackendManager.getMnemonic()` throws
- **THEN** the exception is not caught in `PassphraseViewModel`, `passphrase` remains an empty list, and the exception propagates out of `viewModelScope.launch` (a `withTimeout` expiry in `VpnServiceConnectionManager.awaitApi` is a `CancellationException` and is dropped silently)

### Requirement: NYM-VPN-REQ-00261 — The passphrase is hidden until the user explicitly reveals it
The system SHALL render the passphrase card in a hidden state on entry, SHALL show only a "show" button in place of the words while hidden, and SHALL display the words as a three-column numbered grid (index starting at 1) once the reveal state is set.
- **Implementation**: `PassphraseScreen::nym-vpn-android/app/src/main/java/net/nymtech/nymvpn/ui/screens/account/passphrase/PassphraseScreen.kt`

#### Scenario: NYM-VPN-SCE-00898 — Screen is first displayed
- **WHEN** the passphrase screen is composed
- **THEN** `show` is false, the card renders the show button, and neither the export actions nor the acknowledgement checkbox and Continue button are visible

#### Scenario: NYM-VPN-SCE-00899 — Reveal state becomes true
- **WHEN** `show` transitions to true
- **THEN** the card renders each word preceded by its one-based position, the three export action buttons appear, and the acknowledgement checkbox and Continue button appear below them

### Requirement: NYM-VPN-REQ-00262 — Revealing the passphrase is gated by device authentication when possible
The system SHALL, when the show button is pressed, request device authentication through `DeviceAuthHelper.authenticate` using a prompt built with the passphrase title and description strings, SHALL reveal the passphrase on successful authentication, SHALL also reveal the passphrase when the helper reports authentication as unavailable, and SHALL leave the passphrase hidden when authentication reports an error (including user cancellation). The system SHALL pass no `onFailed` handler, so a failed biometric attempt leaves the prompt open and the passphrase hidden.
- **Implementation**: `PassphraseScreen::nym-vpn-android/app/src/main/java/net/nymtech/nymvpn/ui/screens/account/passphrase/PassphraseScreen.kt`
- **Implementation**: `DeviceAuthHelper.authenticate::nym-vpn-android/app/src/main/java/net/nymtech/nymvpn/util/DeviceAuthHelper.kt`

#### Scenario: NYM-VPN-SCE-00900 — Device authentication succeeds
- **WHEN** the user passes the biometric or device-credential prompt
- **THEN** `onAuthenticated` fires and the reveal state is set to true

#### Scenario: NYM-VPN-SCE-00901 — Device authentication is unavailable
- **WHEN** `DeviceAuthHelper` reports an `UnavailableReason` such as `NONE_ENROLLED` or `NO_HARDWARE`
- **THEN** the passphrase is revealed without a prompt

#### Scenario: NYM-VPN-SCE-00902 — User cancels or the prompt errors
- **WHEN** the prompt invokes `onError` with any error code
- **THEN** the reveal state is unchanged and the passphrase remains hidden

#### Scenario: NYM-VPN-SCE-00903 — Host context is not a FragmentActivity
- **WHEN** the composition's `LocalContext` cannot be cast to `FragmentActivity`
- **THEN** the authentication step is skipped and the passphrase is revealed directly

#### Scenario: NYM-VPN-SCE-00904 — Biometric attempt fails without error
- **WHEN** `BiometricPrompt` reports `onAuthenticationFailed` (e.g. an unrecognised fingerprint)
- **THEN** no callback runs on the screen, the prompt remains open, and the reveal state is unchanged

### Requirement: NYM-VPN-REQ-00263 — The reveal state is reported to the host through onBackButtonVisibilityChange
The system SHALL invoke `onBackButtonVisibilityChange` from a `LaunchedEffect` keyed on the reveal state, passing `true` when the passphrase is shown and `false` when it is hidden; `MainActivity` SHALL store the value in `hideBackButtonInNavBar` and pass it to `NavBar(hideBackButton = …)`, which uses it only as a recomposition key, so the navigation-bar back button remains visible for the passphrase route.
- **Implementation**: `PassphraseScreen::nym-vpn-android/app/src/main/java/net/nymtech/nymvpn/ui/screens/account/passphrase/PassphraseScreen.kt`

#### Scenario: NYM-VPN-SCE-00905 — Passphrase becomes visible
- **WHEN** `show` changes to true
- **THEN** `onBackButtonVisibilityChange(true)` is invoked, `MainActivity` sets `hideBackButtonInNavBar = true`, and the nav bar still renders `NavBarState.WithBack` for the passphrase route

#### Scenario: NYM-VPN-SCE-00906 — Screen composed in hidden state
- **WHEN** the screen is first composed with `show` false
- **THEN** `onBackButtonVisibilityChange(false)` is invoked

#### Scenario: NYM-VPN-SCE-00907 — Screen is popped after reveal
- **WHEN** the user presses Continue after the passphrase has been revealed and the destination is popped
- **THEN** no `onBackButtonVisibilityChange(false)` call is made and `hideBackButtonInNavBar` in `MainActivity` remains `true`

### Requirement: NYM-VPN-REQ-00264 — Copy places the space-joined passphrase on the clipboard
The system SHALL, on the copy action, launch a coroutine that joins the passphrase words with a single space and sets a plain-text clip entry via `ClipData.newPlainText(text, text)`, so the joined passphrase is used as both the clip label and the clip text.
- **Implementation**: `PassphraseScreen::nym-vpn-android/app/src/main/java/net/nymtech/nymvpn/ui/screens/account/passphrase/PassphraseScreen.kt`

#### Scenario: NYM-VPN-SCE-00908 — Copy is pressed with a loaded passphrase
- **WHEN** the user presses copy and the passphrase is `["smoke", "fire", "water"]`
- **THEN** the clipboard receives the plain text `smoke fire water`

#### Scenario: NYM-VPN-SCE-00909 — Copy is pressed before the passphrase has loaded
- **WHEN** the user presses copy while `passphrase` is still an empty list
- **THEN** an empty string is placed on the clipboard without error

### Requirement: NYM-VPN-REQ-00265 — Download writes the passphrase to a user-chosen text file
The system SHALL, on the download action, launch an `ACTION_CREATE_DOCUMENT` intent of MIME type `text/plain` with the suggested filename `nym-passphrase.txt`, and on a `RESULT_OK` result SHALL write the passphrase joined with the Kotlin default separator (comma and space) to the returned URI, logging and swallowing any write failure.
- **Implementation**: `PassphraseScreen::nym-vpn-android/app/src/main/java/net/nymtech/nymvpn/ui/screens/account/passphrase/PassphraseScreen.kt`

#### Scenario: NYM-VPN-SCE-00910 — User picks a destination
- **WHEN** the document picker returns `RESULT_OK` with a URI
- **THEN** the words are written to that URI as `word1, word2, word3, ...` and the stream is closed

#### Scenario: NYM-VPN-SCE-00911 — User cancels the picker
- **WHEN** the document picker returns a result code other than `RESULT_OK`, or no URI
- **THEN** nothing is written and no error is surfaced

#### Scenario: NYM-VPN-SCE-00912 — Writing to the URI fails
- **WHEN** opening or writing the output stream throws
- **THEN** the exception is logged via Timber with the message "Failed to write passphrase to file." and the user is not shown an error

### Requirement: NYM-VPN-REQ-00266 — Save stores the passphrase in the Android credential manager
The system SHALL, on the save action, join the passphrase words with a single space and submit a `CreatePasswordRequest` with id `nym-passphrase` to `CredentialManager`, logging and swallowing any failure.
- **Implementation**: `PassphraseScreen::nym-vpn-android/app/src/main/java/net/nymtech/nymvpn/ui/screens/account/passphrase/PassphraseScreen.kt`
- **Implementation**: `savePasswordToManager::nym-vpn-android/app/src/main/java/net/nymtech/nymvpn/util/extensions/ContextExtensions.kt`

#### Scenario: NYM-VPN-SCE-00913 — Credential manager accepts the request
- **WHEN** the user presses save and the credential provider completes the request
- **THEN** a password credential with id `nym-passphrase` and the space-joined words is stored

#### Scenario: NYM-VPN-SCE-00914 — Credential manager rejects or is unavailable
- **WHEN** `createCredential` throws
- **THEN** the exception is logged at debug level and the screen state is unchanged

### Requirement: NYM-VPN-REQ-00267 — Continue requires explicit acknowledgement and pops the screen
The system SHALL show, once the passphrase is revealed, a checkbox labelled with the "I have saved these 24 words" acknowledgement and a Continue button; SHALL render the button at half opacity and ignore presses while the checkbox is unchecked; and SHALL call `safePopBackStack` on the navigation controller when Continue is pressed with the checkbox checked. Tapping the checkbox row SHALL toggle the checkbox.
- **Implementation**: `PassphraseScreen::nym-vpn-android/app/src/main/java/net/nymtech/nymvpn/ui/screens/account/passphrase/PassphraseScreen.kt`

#### Scenario: NYM-VPN-SCE-00915 — Continue pressed before acknowledgement
- **WHEN** the checkbox is unchecked and the user presses Continue
- **THEN** no navigation occurs and the button stays at 50% primary colour

#### Scenario: NYM-VPN-SCE-00916 — Continue pressed after acknowledgement
- **WHEN** the checkbox is checked and the user presses Continue
- **THEN** the current destination is popped from the back stack

#### Scenario: NYM-VPN-SCE-00917 — Row tap toggles acknowledgement
- **WHEN** the user taps anywhere on the checkbox row
- **THEN** the checked state flips

### Requirement: NYM-VPN-REQ-00268 — The navigation-bar info event opens the passphrase info modal
The system SHALL observe the `navBarEvent` passed by the host, SHALL show the `PassphraseInfo` dialog when the event is `NavBarEvent.PassphraseInfoClicked`, SHALL call `onNavBarEventConsume` immediately so the event is not replayed, and SHALL hide the dialog when it is dismissed.
- **Implementation**: `PassphraseScreen::nym-vpn-android/app/src/main/java/net/nymtech/nymvpn/ui/screens/account/passphrase/PassphraseScreen.kt`

#### Scenario: NYM-VPN-SCE-00918 — Info event arrives
- **WHEN** `navBarEvent` becomes `PassphraseInfoClicked`
- **THEN** the info modal is shown and the consume callback is invoked

#### Scenario: NYM-VPN-SCE-00919 — Modal is dismissed
- **WHEN** the user presses Done or dismisses the dialog
- **THEN** the modal is hidden and the screen state is otherwise unchanged

#### Scenario: NYM-VPN-SCE-00920 — Unrelated or null event
- **WHEN** `navBarEvent` is null or a different event
- **THEN** the modal visibility is unchanged and the consume callback is not invoked

### Requirement: NYM-VPN-REQ-00269 — A light/dark preview renders the revealed screen with sample words
The system SHALL provide an internal Compose preview that renders the stateless `PassphraseScreen` overload inside `NymVPNTheme` with a fixed 24-word sample list, `show` set to true, and no-op callbacks, for both light and dark modes.
- **Implementation**: `PreviewPassphraseScreen::nym-vpn-android/app/src/main/java/net/nymtech/nymvpn/ui/screens/account/passphrase/PassphraseScreen.kt`

#### Scenario: NYM-VPN-SCE-00921 — Preview is rendered
- **WHEN** the preview is built in Android Studio
- **THEN** the revealed card, export actions, checkbox and Continue button are displayed with the 24 sample words

#### Scenario: NYM-VPN-SCE-00922 — Preview callbacks are invoked
- **WHEN** any action in the preview is pressed
- **THEN** nothing happens, because every callback is an empty lambda
