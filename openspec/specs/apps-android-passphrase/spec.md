# passphrase

## Purpose

The `passphrase` domain is the Android account-passphrase screen in the Nym VPN client. It loads the user's 24-word account mnemonic from the backend, keeps it hidden behind a reveal button that is gated by device authentication (biometric or device credential) where available, and once revealed offers three export actions (save to the Android credential manager, download to a user-chosen text file, copy to the clipboard). The user must tick an acknowledgement checkbox before the Continue button will pop the screen off the navigation stack. The screen is reached via the `Route.Passphrase` destination registered in `MainActivity` and reacts to a navigation-bar info event by showing an explanatory modal.

## Requirements

### Requirement: NYM-VPN-REQ-00260 — The passphrase is loaded from the backend on reveal after device authentication
The system SHALL construct a `PassphraseViewModel` with an injected `BackendManager` and `DeviceAuthGate`, SHALL expose the passphrase as a `StateFlow<List<String>>` that starts empty, and SHALL NOT load the mnemonic when the view model is created.
When `reveal(cryptoObject)` is called, the system SHALL cancel any previous reveal job and launch a coroutine in the view-model scope that first calls `DeviceAuthGate.verify(cryptoObject)`; if verification fails it SHALL show the `device_auth_error` snackbar message and SHALL NOT call `BackendManager.getMnemonic()`.
If verification succeeds, the system SHALL call `BackendManager.getMnemonic()` and emit the resulting word list into the passphrase flow; if that call fails, the system SHALL catch the failure, log it, show the `device_auth_error` snackbar message, and leave the passphrase flow unchanged.
When `lock()` is called, and when the view model is cleared, the system SHALL cancel any running reveal job and reset the passphrase to an empty list.
- **Implementation**: `PassphraseViewModel::nym-vpn-android/app/src/main/java/net/nymtech/nymvpn/ui/screens/account/passphrase/PassphraseViewModel.kt`
- **Implementation**: `ServiceBackedBackendManager.getMnemonic::nym-vpn-android/app/src/main/java/net/nymtech/nymvpn/manager/backend/ServiceBackedBackendManager.kt`
- **Implementation**: `DeviceAuthGate::nym-vpn-android/app/src/main/java/net/nymtech/nymvpn/manager/deviceauth/DeviceAuthGate.kt`

#### Scenario: NYM-VPN-SCE-00894 — View model is created
- **WHEN** the view model is instantiated by Hilt
- **THEN** `passphrase` initially emits an empty list and no load of the mnemonic begins until `reveal` is called

#### Scenario: NYM-VPN-SCE-00895 — Backend returns the mnemonic
- **WHEN** `reveal` is called, `DeviceAuthGate.verify` succeeds, and `BackendManager.getMnemonic()` returns a list of words
- **THEN** `passphrase` emits exactly that list and the screen collecting it re-renders

#### Scenario: NYM-VPN-SCE-00896 — Service-backed backend splits the stored mnemonic
- **WHEN** the `ServiceBackedBackendManager` implementation is used
- **THEN** the mnemonic is obtained from the service API's `getStoredMnemonic()` and split on single spaces into individual words

#### Scenario: NYM-VPN-SCE-00897 — Backend call fails
- **WHEN** `DeviceAuthGate.verify` succeeds and `BackendManager.getMnemonic()` throws
- **THEN** the failure is caught in `PassphraseViewModel` and logged, the `device_auth_error` snackbar message is shown, and `passphrase` is not updated

#### Scenario: NYM-VPN-SCE-01631 — Device authentication fails
- **WHEN** `reveal` is called and `DeviceAuthGate.verify` returns false
- **THEN** the `device_auth_error` snackbar message is shown, `BackendManager.getMnemonic()` is not called, and `passphrase` is not updated

#### Scenario: NYM-VPN-SCE-01632 — Passphrase is locked
- **WHEN** `lock()` is called or the view model is cleared
- **THEN** any running reveal job is cancelled and `passphrase` emits an empty list

#### Scenario: NYM-VPN-SCE-01633 — Reveal is called again while a reveal is running
- **WHEN** `reveal` is called while an earlier reveal job is still running
- **THEN** the earlier job is cancelled and a new reveal job starts

### Requirement: NYM-VPN-REQ-00261 — The passphrase is hidden until the user explicitly reveals it
The system SHALL render the passphrase card in a hidden state on entry, SHALL show only a "show" button in place of the words while hidden, and SHALL display the words as a three-column numbered grid (index starting at 1) once the reveal state is set.
The reveal state SHALL be derived from the passphrase being non-empty. Pressing the show button SHALL request device authentication (`DeviceAuthAction.REVEAL_PASSPHRASE`), and the passphrase SHALL be loaded through `viewModel.reveal(cryptoObject)` only after authentication succeeds. The system SHALL lock the passphrase again (`viewModel.lock()`) when the screen receives the ON_STOP lifecycle event.
- **Implementation**: `PassphraseScreen::nym-vpn-android/app/src/main/java/net/nymtech/nymvpn/ui/screens/account/passphrase/PassphraseScreen.kt`

#### Scenario: NYM-VPN-SCE-00898 — Screen is first displayed
- **WHEN** the passphrase screen is composed and the passphrase has not yet been revealed
- **THEN** the passphrase is empty so `show` is false, the card renders the show button, and neither the export actions nor the acknowledgement checkbox and Continue button are visible

#### Scenario: NYM-VPN-SCE-00899 — Reveal state becomes true
- **WHEN** device authentication succeeds and `viewModel.reveal` fills in the passphrase, so `show` becomes true
- **THEN** the card renders each word preceded by its one-based position, the two export action buttons (copy and save) appear, and the acknowledgement checkbox and Continue button appear below them

#### Scenario: NYM-VPN-SCE-01634 — Screen is stopped after reveal
- **WHEN** the passphrase has been revealed and the screen receives the ON_STOP lifecycle event
- **THEN** `viewModel.lock()` is called, so the passphrase is hidden again

### Requirement: NYM-VPN-REQ-00262 — Revealing the passphrase is gated by device authentication when possible
The system SHALL, when the show button is pressed, call `request(DeviceAuthAction.REVEAL_PASSPHRASE)` on the `DeviceAuth` returned by `rememberDeviceAuth`, which authenticates through `DeviceAuthViewModel.authenticate` with the passphrase title and description strings. On API 30 and later the prompt is key-bound through the crypto object from `DeviceAuthGate.createCryptoObject()`; below API 30 `createCryptoObject()` returns null, the prompt runs without a crypto object, and `DeviceAuthGate.verify` checks a time-bound keystore key instead. In both paths `DeviceAuthGate.verify` SHALL succeed before the passphrase is revealed. The system SHALL reveal the passphrase only on `DeviceAuthResult.Success`, by passing its crypto object to `viewModel.reveal`. When no screen lock is set, or the result is `NotSetUp`, the system SHALL show the screen-lock setup prompt and keep the passphrase hidden; on `Cancelled` it SHALL do nothing; on `Unavailable` or `Error` it SHALL show the `device_auth_error` snackbar message and keep the passphrase hidden. A request made while another is in progress SHALL be ignored.
- **Implementation**: `PassphraseScreen::nym-vpn-android/app/src/main/java/net/nymtech/nymvpn/ui/screens/account/passphrase/PassphraseScreen.kt`
- **Implementation**: `rememberDeviceAuth::nym-vpn-android/app/src/main/java/net/nymtech/nymvpn/ui/common/deviceauth/DeviceAuth.kt`

#### Scenario: NYM-VPN-SCE-00900 — Device authentication succeeds
- **WHEN** the user passes the biometric or device-credential prompt
- **THEN** the `onAuthenticated` callback calls `viewModel.reveal` with the returned crypto object

#### Scenario: NYM-VPN-SCE-00901 — Device authentication is unavailable or not set up
- **WHEN** no screen lock is set or authentication returns `NotSetUp`, or authentication returns `Unavailable` or `Error`
- **THEN** the screen-lock setup prompt is shown in the first case and the `device_auth_error` snackbar message in the second, and the passphrase stays hidden

#### Scenario: NYM-VPN-SCE-00902 — User cancels the prompt
- **WHEN** authentication returns `Cancelled`
- **THEN** nothing is shown and the passphrase remains hidden

#### Scenario: NYM-VPN-SCE-00903 — Host context is not a FragmentActivity
- **WHEN** the context cannot be resolved to a `FragmentActivity`
- **THEN** a warning is logged, no authentication is attempted, and the passphrase stays hidden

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

### Requirement: NYM-VPN-REQ-00264 — Copy hands the space-joined passphrase to the sensitive clipboard helper
The system SHALL, on the copy action, join the passphrase words with a single space and pass the resulting text to the `copySensitiveToClipboard` extension on the current context. It SHALL do this synchronously, without launching a coroutine.
- **Implementation**: `PassphraseScreen::nym-vpn-android/app/src/main/java/net/nymtech/nymvpn/ui/screens/account/passphrase/PassphraseScreen.kt`
- **Implementation**: `copySensitiveToClipboard::nym-vpn-android/app/src/main/java/net/nymtech/nymvpn/util/extensions/ClipboardExtensions.kt`

#### Scenario: NYM-VPN-SCE-00908 — Copy is pressed with a loaded passphrase
- **WHEN** the user presses copy and the passphrase is `["smoke", "fire", "water"]`
- **THEN** `copySensitiveToClipboard` is called with the text `smoke fire water`

#### Scenario: NYM-VPN-SCE-00909 — Copy is pressed before the passphrase has loaded
- **WHEN** the copy action is invoked while `passphrase` is still an empty list
- **THEN** `copySensitiveToClipboard` is called with an empty string, without error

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
