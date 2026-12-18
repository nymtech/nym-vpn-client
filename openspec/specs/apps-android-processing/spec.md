# processing

## Purpose

The `processing` domain is the Android login-processing bottom sheet shown after a user signs in. It drives a timed "setting up" carousel with a four-segment progress bar, waits for the account controller to settle into a state that permits login, shows credentials-loading copy while the backend is still syncing, and then either presents a short welcome phase and routes the user onward or surfaces a failure or timeout via a snackbar. It is composed of `LoginProcessingViewModel` (orchestration), `LoginReadiness` (pure state classification), `ProcessingCopy` (timing constants, copy resources and routing decisions) and `ProcessingComponent` (the Compose UI). It depends on `BackendManager` for the account state flow and `SettingsRepository` for the technical opt-in completion flag, and is hosted by `MainBottomSheet`.

## Requirements

### Requirement: NYM-VPN-REQ-00278 — Account controller states are classified into login readiness outcomes
The system SHALL classify an `AccountControllerState` into exactly one of `Prepared`, `ContinueWaiting` or `Failed`: `ReadyToConnect`, `Decentralised` and `PendingSubscription` are `Prepared`; an `Error` whose reason is `InactiveSubscription` or `AccountStatusNotActive` is `Prepared`; `Syncing` is `ContinueWaiting`; every other `Error` reason, `Offline` and `LoggedOut` are `Failed`. The system SHALL resolve a `Prepared` state that is settled for login into `LoginReadinessWorkResult.Success`, a `Failed` state into `LoginReadinessWorkResult.Failed`, and SHALL return no result for `ContinueWaiting`.
- **Implementation**: `LoginReadiness::nym-vpn-android/app/src/main/java/net/nymtech/nymvpn/ui/screens/main/bottomsheet/processing/LoginReadiness.kt`
- **Implementation**: `LoginReadiness.loginPreparationWaitOutcome::nym-vpn-android/app/src/main/java/net/nymtech/nymvpn/ui/screens/main/bottomsheet/processing/LoginReadiness.kt`
- **Implementation**: `LoginReadiness.resolveReadinessWorkResult::nym-vpn-android/app/src/main/java/net/nymtech/nymvpn/ui/screens/main/bottomsheet/processing/LoginReadiness.kt`
- **Implementation**: `LoginReadinessWorkResult::nym-vpn-android/app/src/main/java/net/nymtech/nymvpn/ui/screens/main/bottomsheet/processing/LoginReadiness.kt`

#### Scenario: NYM-VPN-SCE-00942 — Ready to connect state
- **WHEN** the account state is `ReadyToConnect` or `Decentralised`
- **THEN** the outcome is `Prepared` and the resolved result is `Success` carrying that state

#### Scenario: NYM-VPN-SCE-00943 — Inactive subscription error
- **WHEN** the account state is `Error` with reason `InactiveSubscription` or `AccountStatusNotActive`
- **THEN** the outcome is `Prepared` and the resolved result is `Success` carrying that state

#### Scenario: NYM-VPN-SCE-00944 — Backend is still syncing
- **WHEN** the account state is `Syncing`
- **THEN** the outcome is `ContinueWaiting` and no work result is resolved

#### Scenario: NYM-VPN-SCE-00945 — Offline, logged out or other error
- **WHEN** the account state is `Offline`, `LoggedOut`, or `Error` with any other reason such as `MaxDeviceReached`
- **THEN** the outcome is `Failed` and the resolved result is `Failed` carrying that state

### Requirement: NYM-VPN-REQ-00279 — Readiness predicates identify settled and inactive-subscription states
The system SHALL report `isReadyToConnect` only for `ReadyToConnect` and `Decentralised`, SHALL report `isInactiveSubscription` for `PendingSubscription` and for `Error` with reason `InactiveSubscription` or `AccountStatusNotActive`, SHALL report `isSettledForLogin` when either predicate holds, SHALL show the welcome phase only for a settled state, SHALL permit login navigation only when both the readiness work and the carousel have finished, and SHALL show credentials copy only when the setup carousel has finished and the account state is `Syncing`.
- **Implementation**: `LoginReadiness.isReadyToConnect::nym-vpn-android/app/src/main/java/net/nymtech/nymvpn/ui/screens/main/bottomsheet/processing/LoginReadiness.kt`
- **Implementation**: `LoginReadiness.isInactiveSubscription::nym-vpn-android/app/src/main/java/net/nymtech/nymvpn/ui/screens/main/bottomsheet/processing/LoginReadiness.kt`
- **Implementation**: `LoginReadiness.isSettledForLogin::nym-vpn-android/app/src/main/java/net/nymtech/nymvpn/ui/screens/main/bottomsheet/processing/LoginReadiness.kt`
- **Implementation**: `LoginReadiness.shouldShowWelcomePhase::nym-vpn-android/app/src/main/java/net/nymtech/nymvpn/ui/screens/main/bottomsheet/processing/LoginReadiness.kt`
- **Implementation**: `LoginReadiness.canAdvanceLoginNavigation::nym-vpn-android/app/src/main/java/net/nymtech/nymvpn/ui/screens/main/bottomsheet/processing/LoginReadiness.kt`
- **Implementation**: `LoginReadiness.shouldShowCredentialsCopy::nym-vpn-android/app/src/main/java/net/nymtech/nymvpn/ui/screens/main/bottomsheet/processing/LoginReadiness.kt`

#### Scenario: NYM-VPN-SCE-00946 — Pending subscription is settled but not ready to connect
- **WHEN** the account state is `PendingSubscription`
- **THEN** `isReadyToConnect` is false, `isInactiveSubscription` is true and `isSettledForLogin` is true

#### Scenario: NYM-VPN-SCE-00947 — Syncing is not settled
- **WHEN** the account state is `Syncing`
- **THEN** `isSettledForLogin` is false and `shouldShowWelcomePhase` is false

#### Scenario: NYM-VPN-SCE-00948 — Credentials copy requires a finished carousel
- **WHEN** the account state is `Syncing` but the setup carousel has not finished
- **THEN** `shouldShowCredentialsCopy` is false

#### Scenario: NYM-VPN-SCE-00949 — Navigation requires both work and carousel
- **WHEN** the readiness work has settled but the carousel has not finished
- **THEN** `canAdvanceLoginNavigation` is false

### Requirement: NYM-VPN-REQ-00280 — Starting processing is idempotent and resets observable state
The system SHALL ignore `startProcessing` while a processing job is active or while the UI phase is `Welcome`, logging the skip reason. Otherwise it SHALL reset the UI phase to `Carousel`, the progress step to 2, the navigation route, failure message and account state to null, `timedOut` and `setupCarouselFinished` to false, and both carousel counters to 0, and SHALL then launch a job that mirrors `BackendManager.stateFlow.accountState` into `accountState`, runs the credentials carousel ticker, and runs the setup carousel and the account readiness work concurrently.
- **Implementation**: `LoginProcessingViewModel::nym-vpn-android/app/src/main/java/net/nymtech/nymvpn/ui/screens/main/bottomsheet/processing/LoginProcessingViewModel.kt`
- **Implementation**: `LoginProcessingViewModel.startProcessing::nym-vpn-android/app/src/main/java/net/nymtech/nymvpn/ui/screens/main/bottomsheet/processing/LoginProcessingViewModel.kt`

#### Scenario: NYM-VPN-SCE-00950 — Fresh start
- **WHEN** `startProcessing` is called with no active job and the phase is `Carousel`
- **THEN** all state flows are reset to their initial values and a processing job is launched

#### Scenario: NYM-VPN-SCE-00951 — Start while a job is active
- **WHEN** `startProcessing` is called while a previous processing job is still running
- **THEN** the call returns without changing any state and logs `LoginProcessingStartSkipped reason=jobActive`

#### Scenario: NYM-VPN-SCE-00952 — Start during the welcome phase
- **WHEN** `startProcessing` is called while the UI phase is `Welcome`
- **THEN** the call returns without changing any state and logs `LoginProcessingStartSkipped reason=welcomePending`

#### Scenario: NYM-VPN-SCE-00953 — Account state is mirrored while processing
- **WHEN** `BackendManager.stateFlow` emits a new account state during processing
- **THEN** the view model's `accountState` flow reflects that value until the processing job ends

### Requirement: NYM-VPN-REQ-00281 — The setup carousel advances copy and progress on a fixed schedule
The system SHALL run the setup carousel as: set the carousel index to 0, wait 2 500 ms, set the progress step to 2; then twice: wait 2 500 ms, increment the carousel index, wait 2 000 ms, and set the progress step to `min(2 + index, 4)`; then wait a final 2 500 ms and mark the setup carousel finished. The progress step for a carousel index SHALL be `2 + index` capped at 4, and `carouselDurationMs` SHALL return 10 000 ms (2 500 + 2 × 2 500 + 2 500).
- **Implementation**: `LoginProcessingViewModel.runCarousel::nym-vpn-android/app/src/main/java/net/nymtech/nymvpn/ui/screens/main/bottomsheet/processing/LoginProcessingViewModel.kt`
- **Implementation**: `ProcessingCopy.carouselDurationMs::nym-vpn-android/app/src/main/java/net/nymtech/nymvpn/ui/screens/main/bottomsheet/processing/ProcessingCopy.kt`
- **Implementation**: `ProcessingCopy.loginProgressStepForCarouselIndex::nym-vpn-android/app/src/main/java/net/nymtech/nymvpn/ui/screens/main/bottomsheet/processing/ProcessingCopy.kt`
- **Implementation**: `ProcessingCopy.textAdvancePrecedesStepBarTick::nym-vpn-android/app/src/main/java/net/nymtech/nymvpn/ui/screens/main/bottomsheet/processing/ProcessingCopy.kt`

#### Scenario: NYM-VPN-SCE-00954 — Progress step for each carousel index
- **WHEN** the carousel index is 0, 1 or 2
- **THEN** the progress step is 2, 3 and 4 respectively, and any larger index still yields 4

#### Scenario: NYM-VPN-SCE-00955 — Carousel completes
- **WHEN** the final 2 500 ms dwell after the last index elapses
- **THEN** `setupCarouselFinished` becomes true with the carousel index at 2 and the progress step at 4

#### Scenario: NYM-VPN-SCE-00956 — Text advance precedes the step bar tick
- **WHEN** `textAdvancePrecedesStepBarTick` is evaluated
- **THEN** it returns true because the 2 000 ms step-advance delay exceeds the 1 000 ms step-bar forward pause

### Requirement: NYM-VPN-REQ-00282 — Credentials-loading copy cycles while the backend is syncing after the carousel
The system SHALL, while the setup carousel has finished and the account state is `Syncing`, publish a credentials carousel tick starting at 0 and advancing every 10 000 ms up to a maximum of 1; whenever that condition does not hold it SHALL reset the tick to 0 and re-check every 250 ms. Tick 0 SHALL map to the `account_login_processing_loading_credentials` title and subtitle, and any tick of 1 or more SHALL map to the `account_login_processing_almost_ready` title and subtitle.
- **Implementation**: `LoginProcessingViewModel.runCredentialsCarouselTicks::nym-vpn-android/app/src/main/java/net/nymtech/nymvpn/ui/screens/main/bottomsheet/processing/LoginProcessingViewModel.kt`
- **Implementation**: `ProcessingCopy.credentialsCarouselPairRes::nym-vpn-android/app/src/main/java/net/nymtech/nymvpn/ui/screens/main/bottomsheet/processing/ProcessingCopy.kt`

#### Scenario: NYM-VPN-SCE-00957 — First credentials tick
- **WHEN** the setup carousel has finished and the account state is `Syncing`
- **THEN** the tick is 0 and the copy is "loading credentials" with its subtitle

#### Scenario: NYM-VPN-SCE-00958 — Second and later credentials ticks
- **WHEN** 10 000 ms elapse while the state remains `Syncing`
- **THEN** the tick becomes 1 and the copy is "almost ready" with its subtitle; the tick does not exceed 1 on further intervals

#### Scenario: NYM-VPN-SCE-00959 — Account state leaves Syncing
- **WHEN** the account state changes to any non-`Syncing` state
- **THEN** on the ticker's next loop iteration (immediately if it is in the 250 ms re-check branch, otherwise once the current 10 000 ms interval elapses) the credentials tick is reset to 0

### Requirement: NYM-VPN-REQ-00283 — Account readiness work refreshes, then waits up to 60 seconds for a terminal state
The system SHALL call `BackendManager.refreshAccount()` and log but otherwise ignore any failure, SHALL immediately return the resolved result if the current account state already resolves to `Success` or `Failed`, and otherwise SHALL wait, ignoring the first (current) emission, for the first account state whose outcome is not `ContinueWaiting`, with a 60 000 ms timeout. On timeout, or if the terminal state cannot be resolved, it SHALL return `LoginReadinessWorkResult.TimedOut`.
- **Implementation**: `LoginProcessingViewModel.runAccountReadinessWork::nym-vpn-android/app/src/main/java/net/nymtech/nymvpn/ui/screens/main/bottomsheet/processing/LoginProcessingViewModel.kt`
- **Implementation**: `LoginProcessingViewModel.measureTimedWork::nym-vpn-android/app/src/main/java/net/nymtech/nymvpn/ui/screens/main/bottomsheet/processing/LoginProcessingViewModel.kt`

#### Scenario: NYM-VPN-SCE-00960 — Account already settled
- **WHEN** the account state is `ReadyToConnect` immediately after the refresh
- **THEN** `Success(ReadyToConnect)` is returned without waiting and `LoginProcessingAlreadySettled` is logged

#### Scenario: NYM-VPN-SCE-00961 — Account fails immediately
- **WHEN** the account state is `LoggedOut` immediately after the refresh
- **THEN** `Failed(LoggedOut)` is returned without waiting and `LoginProcessingFailedImmediate` is logged

#### Scenario: NYM-VPN-SCE-00962 — Account settles during the wait
- **WHEN** the state is `Syncing` after the refresh and later emits `Decentralised` within 60 seconds
- **THEN** `Success(Decentralised)` is returned

#### Scenario: NYM-VPN-SCE-00963 — Refresh fails and no terminal state arrives
- **WHEN** `refreshAccount()` throws and the state stays `Syncing` for 60 000 ms
- **THEN** the refresh failure is logged as `AccountRefreshFailed`, `LoginProcessingTimedOut` is logged, and `TimedOut` is returned

### Requirement: NYM-VPN-REQ-00284 — Completion waits for both the carousel and the work, then routes by result
The system SHALL await the readiness work result and the carousel completion before finishing, and SHALL read `SettingsRepository.isTechnicalOptScreenCompleted()` to decide whether the technical opt-in screen is still owed. On `Success` it SHALL switch the UI phase to `Welcome`, set the progress step to 4, wait 2 000 ms, and publish `postLoginRoute`. On `Failed` it SHALL publish the failure message resource for the state and the timeout route. On `TimedOut` it SHALL set `timedOut` to true and publish the timeout route.
- **Implementation**: `LoginProcessingViewModel.finishAfterCarouselAndWork::nym-vpn-android/app/src/main/java/net/nymtech/nymvpn/ui/screens/main/bottomsheet/processing/LoginProcessingViewModel.kt`

#### Scenario: NYM-VPN-SCE-00964 — Successful login
- **WHEN** the work result is `Success(ReadyToConnect)` and the carousel has finished
- **THEN** the phase becomes `Welcome`, the progress step becomes 4, and after 2 000 ms `navigationRoute` is set to the post-login route

#### Scenario: NYM-VPN-SCE-00965 — Failed login
- **WHEN** the work result is `Failed(Error(MaxDeviceReached))`
- **THEN** `failureMessageRes` is `max_devices_reached_title` and `navigationRoute` is the timeout route, with no welcome phase

#### Scenario: NYM-VPN-SCE-00966 — Timed out login
- **WHEN** the work result is `TimedOut`
- **THEN** `timedOut` is true and `navigationRoute` is the timeout route

#### Scenario: NYM-VPN-SCE-00967 — Consuming one-shot events
- **WHEN** `consumeNavigationRoute` or `consumeFailureMessageRes` is called
- **THEN** the corresponding flow is reset to null

### Requirement: NYM-VPN-REQ-00285 — Post-login and timeout routes depend on subscription state and technical opt-in
The system SHALL route to `Route.SelectPlan` when the settled state is an inactive subscription or `PendingSubscription`; otherwise it SHALL route to `Route.Main` with the `TechOpt` auth route when the technical opt-in screen has not been completed, and to plain `Route.Main` when it has. The timeout route SHALL follow the same technical opt-in rule without any subscription check.
- **Implementation**: `ProcessingCopy.postLoginRoute::nym-vpn-android/app/src/main/java/net/nymtech/nymvpn/ui/screens/main/bottomsheet/processing/ProcessingCopy.kt`
- **Implementation**: `ProcessingCopy.timeoutRoute::nym-vpn-android/app/src/main/java/net/nymtech/nymvpn/ui/screens/main/bottomsheet/processing/ProcessingCopy.kt`

#### Scenario: NYM-VPN-SCE-00968 — Inactive subscription
- **WHEN** the settled state is `PendingSubscription` or `Error(InactiveSubscription)`
- **THEN** the post-login route is `Route.SelectPlan` regardless of the technical opt-in flag

#### Scenario: NYM-VPN-SCE-00969 — Technical opt-in not yet completed
- **WHEN** the settled state is `ReadyToConnect` and the technical opt-in screen has not been completed
- **THEN** the post-login route is `Route.Main` with `authRoute` set to the `TechOpt` route name

#### Scenario: NYM-VPN-SCE-00970 — Technical opt-in completed
- **WHEN** the settled state is `ReadyToConnect` and the technical opt-in screen has been completed
- **THEN** the post-login route is `Route.Main()` with no auth route

#### Scenario: NYM-VPN-SCE-00971 — Timeout route
- **WHEN** the readiness work times out or fails
- **THEN** the route is `Route.Main` with the `TechOpt` auth route if opt-in is not completed, else plain `Route.Main()`

### Requirement: NYM-VPN-REQ-00286 — Processing copy and failure messages are derived from phase and account state
The system SHALL return the `account_payment_welcome` title with no subtitle for the `Welcome` phase. For the `Carousel` phase it SHALL return the `account_login_processing_setting_up` title with the step 2, 3 or 4 subtitle for carousel index 0, 1 or 2 (clamped) while the setup carousel is running; the credentials carousel copy once the carousel has finished and the state is `Syncing`; and the step 4 subtitle otherwise. The failure message SHALL be `max_devices_reached_title` for `Error(MaxDeviceReached)` and `account_generating_error` for every other state.
- **Implementation**: `ProcessingCopy::nym-vpn-android/app/src/main/java/net/nymtech/nymvpn/ui/screens/main/bottomsheet/processing/ProcessingCopy.kt`
- **Implementation**: `LoginProcessingCopy::nym-vpn-android/app/src/main/java/net/nymtech/nymvpn/ui/screens/main/bottomsheet/processing/ProcessingCopy.kt`
- **Implementation**: `ProcessingCopy.processingCopyForPhase::nym-vpn-android/app/src/main/java/net/nymtech/nymvpn/ui/screens/main/bottomsheet/processing/ProcessingCopy.kt`
- **Implementation**: `ProcessingCopy.setupCarouselPairRes::nym-vpn-android/app/src/main/java/net/nymtech/nymvpn/ui/screens/main/bottomsheet/processing/ProcessingCopy.kt`
- **Implementation**: `ProcessingCopy.processingTitleForPhase::nym-vpn-android/app/src/main/java/net/nymtech/nymvpn/ui/screens/main/bottomsheet/processing/ProcessingCopy.kt`
- **Implementation**: `ProcessingCopy.processingTitleForCarouselAccountState::nym-vpn-android/app/src/main/java/net/nymtech/nymvpn/ui/screens/main/bottomsheet/processing/ProcessingCopy.kt`
- **Implementation**: `ProcessingCopy.failureMessageResForState::nym-vpn-android/app/src/main/java/net/nymtech/nymvpn/ui/screens/main/bottomsheet/processing/ProcessingCopy.kt`

#### Scenario: NYM-VPN-SCE-00972 — Welcome phase copy
- **WHEN** the phase is `Welcome`
- **THEN** the title is `account_payment_welcome` and the subtitle is null

#### Scenario: NYM-VPN-SCE-00973 — Setup carousel copy
- **WHEN** the phase is `Carousel`, the carousel is unfinished and the carousel index is 1
- **THEN** the title is `account_login_processing_setting_up` and the subtitle is the step 3 subtitle

#### Scenario: NYM-VPN-SCE-00974 — Carousel finished with a non-syncing state
- **WHEN** the phase is `Carousel`, the carousel has finished and the account state is not `Syncing`
- **THEN** the copy is the setting-up title with the step 4 subtitle

#### Scenario: NYM-VPN-SCE-00975 — Title by account state during the carousel
- **WHEN** `processingTitleForCarouselAccountState` is given `Syncing`
- **THEN** it returns `account_login_processing_loading_credentials`; any other state returns `account_login_processing_setting_up`

### Requirement: NYM-VPN-REQ-00287 — The processing sheet starts processing, renders the step bar and copy, and navigates on completion
The `ProcessingComponent` SHALL call `startProcessing` once on first composition, and when a navigation route is published it SHALL show a snackbar with the failure message resource if one is set (then consume it), show an `account_generating_error` snackbar if `timedOut` is true, consume the route, invoke `onProcessingComplete`, and navigate to the route forgetting the back stack. When the route is `Route.Main`, it SHALL navigate via `navigateAndForgetToMain` with `autoStart` set to true only when the `autoConnect` parameter (default false) is true and processing succeeded (not timed out and no failure message). Any other route SHALL be navigated to via `navigateAndForget`.
The content SHALL be given a fixed height of 320 dp, or the dp equivalent of `authSheetMinHeightPx` when a positive value is supplied, SHALL render a four-segment step bar that, after an 800 ms initial delay, fills up to step 2 with a 1 300 ms pause per segment and thereafter fills forward one segment per 1 000 ms toward the target step without ever moving backwards, and SHALL cross-fade the title and subtitle whenever the derived copy changes.
- **Implementation**: `ProcessingComponent::nym-vpn-android/app/src/main/java/net/nymtech/nymvpn/ui/screens/main/bottomsheet/processing/ProcessingComponent.kt`
- **Implementation**: `ProcessingComponentContent::nym-vpn-android/app/src/main/java/net/nymtech/nymvpn/ui/screens/main/bottomsheet/processing/ProcessingComponent.kt`
- **Implementation**: `LoginProcessingStepBar::nym-vpn-android/app/src/main/java/net/nymtech/nymvpn/ui/screens/main/bottomsheet/processing/ProcessingComponent.kt`
- **Implementation**: `LoginProcessingStepSegment::nym-vpn-android/app/src/main/java/net/nymtech/nymvpn/ui/screens/main/bottomsheet/processing/ProcessingComponent.kt`

#### Scenario: NYM-VPN-SCE-00976 — Sheet is first shown
- **WHEN** `ProcessingComponent` enters composition
- **THEN** `startProcessing` is invoked exactly once and the step bar begins its initial fill after 800 ms

#### Scenario: NYM-VPN-SCE-00977 — Failure route is published
- **WHEN** `navigationRoute` is non-null and `failureMessageRes` is set
- **THEN** a snackbar with that message is shown, the message and route are consumed, `onProcessingComplete` is called and the app navigates to the route, with `autoStart` false if the route is `Route.Main`

#### Scenario: NYM-VPN-SCE-00978 — Timeout route is published
- **WHEN** `navigationRoute` is non-null and `timedOut` is true
- **THEN** an `account_generating_error` snackbar is shown before navigating

#### Scenario: NYM-VPN-SCE-00979 — Target step decreases
- **WHEN** the target step is lower than or equal to the currently displayed step
- **THEN** the step bar does not change the displayed step

#### Scenario: NYM-VPN-SCE-01635 — Successful main route with auto-connect
- **WHEN** `navigationRoute` is a `Route.Main`, `timedOut` is false, `failureMessageRes` is null and `autoConnect` is true
- **THEN** the app navigates via `navigateAndForgetToMain` to the route with `autoStart` set to true

#### Scenario: NYM-VPN-SCE-01636 — Non-main route is published
- **WHEN** `navigationRoute` is non-null and is not a `Route.Main`
- **THEN** the app navigates to the route via `navigateAndForget`
