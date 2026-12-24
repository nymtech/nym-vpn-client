# accountprefetchgates

## Purpose

The `AccountPrefetchGates` Swift module in `nym-vpn-apple/Services` holds the pure, side-effect-free policy layer for the iOS/macOS account onboarding, login, purchase and zk-nym prefetch flows. It decides when the app may prefetch zk-nym tickets, how account summary refreshes are scheduled, how an authentication outcome is classified and routed, how the drawer session reacts to auth, checkout and processing events, when a plan purchase is offered, and how the login processing screen paces its carousel and progress bar. Every gate is a static function on an enum (or a `struct` value type) so it can be unit-tested without a `CredentialsManager`; the only effectful contract is the `AccountProcessing` protocol, which the orchestrator drives and `CredentialsManager` implements. Consumers are `CredentialsManager`, `BackgroundRefreshScheduler`, `AppFeatureViewModel`, `ProcessingAccountViewModel`, `OneClickViewModel`, and the Settings create-account and purchase screens.

## Requirements

### Requirement: NYM-VPN-REQ-00001 — Tunnel and zk-nym prefetch gates are pure predicates over account state
The system SHALL treat the tunnel as active for the `connecting`, `connected`, `disconnecting`, `reasserting`, `restarting`, `offlineReconnect` and `error` statuses and inactive for `disconnected`, `offline`, `unknown` or a `nil` status; SHALL allow a zk-nym prefetch after a summary sync only when the synced summary reports an active account; SHALL plan a background refresh as `skipNoCredential` when no credential is imported, `syncAndPrefetch` when the post-sync account is active, and `syncSummaryOnly` otherwise; and SHALL report a `ZkNymPrefetchResult` as ready only for `sufficientBandwidth`, `fetchedTickets` and `upgradeMode`.
- **Implementation**: `AccountTunnelPrefetchGate::nym-vpn-apple/Services/Sources/AccountPrefetchGates/AccountPrefetchGates.swift`
- **Implementation**: `AccountTunnelPrefetchGate.isTunnelActive::nym-vpn-apple/Services/Sources/AccountPrefetchGates/AccountPrefetchGates.swift`
- **Implementation**: `AccountZkNymPrefetchGate::nym-vpn-apple/Services/Sources/AccountPrefetchGates/AccountPrefetchGates.swift`
- **Implementation**: `AccountZkNymPrefetchGate.shouldPrefetchAfterSummarySync::nym-vpn-apple/Services/Sources/AccountPrefetchGates/AccountPrefetchGates.swift`
- **Implementation**: `AccountZkNymPrefetchGate.postSummarySyncPlan::nym-vpn-apple/Services/Sources/AccountPrefetchGates/AccountPrefetchGates.swift`
- **Implementation**: `ZkNymPrefetchResult::nym-vpn-apple/Services/Sources/AccountPrefetchGates/AccountPrefetchGates.swift`
- **Implementation**: `AccountZkNymPrefetchGate.backgroundRefreshPlan::nym-vpn-apple/Services/Sources/AccountPrefetchGates/AccountPrefetchGates.swift`

#### Scenario: NYM-VPN-SCE-00001 — Network extension tunnel is alive
- **WHEN** `isTunnelActive` is asked about a `TunnelStatus` of `connecting`, `connected`, `disconnecting`, `reasserting`, `restarting`, `offlineReconnect` or `error`
- **THEN** it returns `true` so the app does not start its own account controller

#### Scenario: NYM-VPN-SCE-00002 — Tunnel is down or status is unknown
- **WHEN** `isTunnelActive` is asked about `disconnected`, `offline`, `unknown` or `nil`
- **THEN** it returns `false`

#### Scenario: NYM-VPN-SCE-00003 — Background refresh plan without an imported credential
- **WHEN** the background refresh plan is computed with `isCredentialImported == false`
- **THEN** the plan is `skipNoCredential` regardless of the post-sync active flag

#### Scenario: NYM-VPN-SCE-00004 — Prefetch result readiness
- **WHEN** a `ZkNymPrefetchResult` of `skippedStoreBusy`, `skipped` or `failed` is inspected
- **THEN** `isReady` is `false`, while `sufficientBandwidth`, `fetchedTickets` and `upgradeMode` report `true`

### Requirement: NYM-VPN-REQ-00002 — Account summary refresh is forced when the account is not active and polls on a fixed backoff
The system SHALL force a network refresh of the account summary when the caller requests `force` or the account is not currently active, and SHALL expose a fixed poll delay schedule of 0, 1, 2, 3, 4, 6 and 10 seconds that does not depend on the `untilActive` flag.
- **Implementation**: `AccountSummaryRefreshPolicy::nym-vpn-apple/Services/Sources/AccountPrefetchGates/AccountSummaryRefreshPolicy.swift`
- **Implementation**: `AccountSummaryRefreshPolicy.shouldForceNetworkRefresh::nym-vpn-apple/Services/Sources/AccountPrefetchGates/AccountSummaryRefreshPolicy.swift`
- **Implementation**: `AccountSummaryRefreshPolicy.pollDelays::nym-vpn-apple/Services/Sources/AccountPrefetchGates/AccountSummaryRefreshPolicy.swift`

#### Scenario: NYM-VPN-SCE-00005 — Inactive account without force
- **WHEN** `shouldForceNetworkRefresh` is called with `force: false` and `isAccountActive: false`
- **THEN** it returns `true`

#### Scenario: NYM-VPN-SCE-00006 — Active account without force
- **WHEN** `shouldForceNetworkRefresh` is called with `force: false` and `isAccountActive: true`
- **THEN** it returns `false`

#### Scenario: NYM-VPN-SCE-00007 — Poll schedule is requested
- **WHEN** `pollDelays` is called with either value of `untilActive`
- **THEN** it returns seven durations: `.zero`, 1s, 2s, 3s, 4s, 6s, 10s in that order

### Requirement: NYM-VPN-REQ-00003 — Prefetch orchestration sequences summary sync before a gated zk-nym prefetch
The system SHALL drive the background refresh through the `AccountProcessing` protocol and the two processing flows through injected async closures, and SHALL implement three async flows: a processing flow that syncs the summary, reads the active flag and prefetches only when active; a post-purchase flow that first syncs the StoreKit subscription payment, returns `didSyncSummary: false` with no prefetch when that sync throws, and otherwise reads the active flag (without a separate summary sync) and prefetches only when active, reporting `didSyncSummary: true`; and a background refresh that returns `skipReason: .noCredential` without any network call when no credential is imported, calls `updateAccountSummary(force: true, untilActive: false)`, returns `skipReason: .inactiveAfterSummarySync` when the account is still inactive, and otherwise prefetches with the supplied timeout.
- **Implementation**: `AccountPrefetchOrchestrator::nym-vpn-apple/Services/Sources/AccountPrefetchGates/AccountPrefetchGates.swift`
- **Implementation**: `AccountPrefetchOrchestrator.ProcessingOutcome::nym-vpn-apple/Services/Sources/AccountPrefetchGates/AccountPrefetchGates.swift`
- **Implementation**: `AccountPrefetchOrchestrator.BackgroundOutcome::nym-vpn-apple/Services/Sources/AccountPrefetchGates/AccountPrefetchGates.swift`
- **Implementation**: `AccountPrefetchOrchestrator.BackgroundSkipReason::nym-vpn-apple/Services/Sources/AccountPrefetchGates/AccountPrefetchGates.swift`
- **Implementation**: `AccountProcessing::nym-vpn-apple/Services/Sources/AccountPrefetchGates/AccountProcessing.swift`
- **Implementation**: `ProcessingFailure::nym-vpn-apple/Services/Sources/AccountPrefetchGates/AccountProcessing.swift`
- **Implementation**: `AccountPrefetchOrchestrator.runProcessingFlow::nym-vpn-apple/Services/Sources/AccountPrefetchGates/AccountPrefetchGates.swift`
- **Implementation**: `AccountPrefetchOrchestrator.runPostPurchaseProcessingFlow::nym-vpn-apple/Services/Sources/AccountPrefetchGates/AccountPrefetchGates.swift`
- **Implementation**: `AccountPrefetchOrchestrator.runBackgroundRefresh::nym-vpn-apple/Services/Sources/AccountPrefetchGates/AccountPrefetchGates.swift`

#### Scenario: NYM-VPN-SCE-00008 — Processing flow with an inactive account
- **WHEN** the processing flow runs and `isAccountActive` returns `false` after `updateAccountSummary`
- **THEN** the outcome is `ProcessingOutcome(didSyncSummary: true, prefetchResult: nil, isAccountActive: false)` and `prefetchZkNyms` is never invoked

#### Scenario: NYM-VPN-SCE-00009 — Post-purchase subscription sync throws
- **WHEN** the post-purchase flow's `syncSubscriptionPayment` closure throws
- **THEN** the outcome is `ProcessingOutcome(didSyncSummary: false, prefetchResult: nil, isAccountActive: false)` and neither the active check nor the prefetch is performed

#### Scenario: NYM-VPN-SCE-00010 — Background refresh without a credential
- **WHEN** the background refresh is run with `isCredentialImported: false`
- **THEN** it returns `BackgroundOutcome(skipReason: .noCredential, didSyncSummary: false, prefetchResult: nil)` without calling the `AccountProcessing` conformer

#### Scenario: NYM-VPN-SCE-00011 — Background refresh with an active account
- **WHEN** the background refresh is run with a credential and the conformer reports an active account after the forced summary update
- **THEN** `prefetchZkNyms(timeout:)` is called with the supplied timeout and the outcome carries `skipReason: nil`, `didSyncSummary: true` and that prefetch result

### Requirement: NYM-VPN-REQ-00004 — Onboarding account preparation waits on typed phases and debounces offline failure
The system SHALL classify an `AccountStatePhase` into a wait outcome: `readyToConnect`, `decentralised`, `upgradeMode`, `pendingSubscription`, `error(.inactiveSubscription)` and `error(.accountStatusNotActive)` are `prepared`; `syncing` and `requestingZkNyms` are `continueWaiting`; `offline` fails with `"offline"`, `loggedOut` fails with `"loggedOut"`, and any other error fails with its user-facing message. It SHALL fail on offline only once the account controller has been offline for at least 5 consecutive seconds, and SHALL poll every 0.25 seconds.
- **Implementation**: `OnboardingAccountPreparationPolicy::nym-vpn-apple/Services/Sources/AccountPrefetchGates/OnboardingAccountPreparationPolicy.swift`
- **Implementation**: `OnboardingAccountPreparationPolicy.waitOutcome::nym-vpn-apple/Services/Sources/AccountPrefetchGates/OnboardingAccountPreparationPolicy.swift`
- **Implementation**: `OnboardingAccountPreparationPolicy.shouldFailOnOffline::nym-vpn-apple/Services/Sources/AccountPrefetchGates/OnboardingAccountPreparationPolicy.swift`
- **Implementation**: `OnboardingAccountPreparationPolicy.userFacingMessage::nym-vpn-apple/Services/Sources/AccountPrefetchGates/OnboardingAccountPreparationPolicy.swift`
- **Implementation**: `AccountPreparationWaitOutcome::nym-vpn-apple/Services/Sources/AccountPrefetchGates/OnboardingAccountPreparationPolicy.swift`
- **Implementation**: `OnboardingAccountPreparationPolicy.AccountStatePhase::nym-vpn-apple/Services/Sources/AccountPrefetchGates/OnboardingAccountPreparationPolicy.swift`

#### Scenario: NYM-VPN-SCE-00012 — Sync finished without an active subscription
- **WHEN** the phase is `pendingSubscription` or `error(.inactiveSubscription)`
- **THEN** the wait outcome is `prepared`, so onboarding proceeds to the purchase step instead of failing

#### Scenario: NYM-VPN-SCE-00013 — Controller is still working
- **WHEN** the phase is `syncing` or `requestingZkNyms`
- **THEN** the wait outcome is `continueWaiting`

#### Scenario: NYM-VPN-SCE-00014 — Offline for less than the debounce window
- **WHEN** `shouldFailOnOffline` is called with `consecutiveOfflineSeconds` of 4.9
- **THEN** it returns `false`; at 5.0 or more it returns `true`

#### Scenario: NYM-VPN-SCE-00015 — Device limit reached
- **WHEN** the phase is `error(.maxDeviceReached)`
- **THEN** the wait outcome is `fail("Max device numbers reached")`

### Requirement: NYM-VPN-REQ-00005 — Authentication completion is classified from the synced summary and routed to purchase or processing
The system SHALL classify an auth completion as `loginReady` when the flow is `login` and the account is active, `registeredActive` when the flow is `createAccount` and the account is active, and `registeredNeedsPurchase` otherwise, after awaiting an account summary update that polls until active only for the `login` flow. Routing SHALL send `login` + `registeredNeedsPurchase` to `startProcessing(.login)` (deferring purchase until processing re-syncs), any other `registeredNeedsPurchase` to `routeToPurchase`, `registeredActive` to `startProcessing(.postPurchase)`, and `loginReady` to `startProcessing(.login)` for the login flow or `startProcessing(.postPurchase)` otherwise. After mnemonic login registration the system SHALL classify via `resolveAfterLoginRegistration`, which awaits a plain summary update with no until-active polling and always classifies as the `login` flow.
- **Implementation**: `AuthCompletionOutcomeResolver::nym-vpn-apple/Services/Sources/AccountPrefetchGates/AuthCompletionOutcomeResolver.swift`
- **Implementation**: `AuthCompletionOutcomeResolver.classify::nym-vpn-apple/Services/Sources/AccountPrefetchGates/AuthCompletionOutcomeResolver.swift`
- **Implementation**: `AuthCompletionRouter::nym-vpn-apple/Services/Sources/AccountPrefetchGates/AuthCompletionRouter.swift`
- **Implementation**: `AuthCompletionRouter.route::nym-vpn-apple/Services/Sources/AccountPrefetchGates/AuthCompletionRouter.swift`
- **Implementation**: `AuthCompletionRoute::nym-vpn-apple/Services/Sources/AccountPrefetchGates/AuthCompletionRouter.swift`
- **Implementation**: `AuthCompletionOutcome::nym-vpn-apple/Services/Sources/AccountPrefetchGates/OnboardingSessionPolicy.swift`
- **Implementation**: `OnboardingSessionPolicy.processingFlow::nym-vpn-apple/Services/Sources/AccountPrefetchGates/OnboardingSessionPolicy.swift`
- **Implementation**: `DrawerSessionPolicy.shouldRouteToPurchase::nym-vpn-apple/Services/Sources/AccountPrefetchGates/OnboardingSessionPolicy.swift`
- **Implementation**: `DrawerSessionPolicy.shouldStartDrawerProcessing::nym-vpn-apple/Services/Sources/AccountPrefetchGates/OnboardingSessionPolicy.swift`
- **Implementation**: `AuthCompletionOutcomeResolver.resolve::nym-vpn-apple/Services/Sources/AccountPrefetchGates/AuthCompletionOutcomeResolver.swift`
- **Implementation**: `AuthCompletionOutcomeResolver.resolveAfterLoginRegistration::nym-vpn-apple/Services/Sources/AccountPrefetchGates/AuthCompletionOutcomeResolver.swift`

#### Scenario: NYM-VPN-SCE-00016 — Login into an active account
- **WHEN** the resolver runs for `flow: .login` and the summary reports an active account
- **THEN** `updateAccountSummary` was awaited with `untilActive == true`, the outcome is `loginReady`, and the router returns `startProcessing(.login)`

#### Scenario: NYM-VPN-SCE-00017 — New account without a subscription
- **WHEN** the resolver runs for `flow: .createAccount` and the account is not active
- **THEN** the outcome is `registeredNeedsPurchase` and the router returns `routeToPurchase`

#### Scenario: NYM-VPN-SCE-00018 — Login into an account the backend still reports inactive
- **WHEN** the router receives `outcome: .registeredNeedsPurchase` with `flow: .login`
- **THEN** it returns `startProcessing(.login)` rather than `routeToPurchase`

#### Scenario: NYM-VPN-SCE-00019 — New account that is already active
- **WHEN** the router receives `outcome: .registeredActive` with `flow: .createAccount`
- **THEN** it returns `startProcessing(.postPurchase)`

### Requirement: NYM-VPN-REQ-00006 — Credential import is promoted to processing only outside an auth handoff and with a usable account token
The system SHALL ignore a non-imported credential; SHALL, while an auth handoff is pending and not completed, return `completeAuthOnImport(flow)` when the handoff completes on credential import and `suppressDuringHandoff` otherwise; and SHALL return `startExternalProcessing` only when no handoff is pending or completed, a non-empty account token is present, and the drawer allows credential promotion. A usable account token SHALL be any non-nil, non-empty string; account registration after import SHALL be required exactly when no usable token is present.
- **Implementation**: `DrawerCredentialImportPolicy::nym-vpn-apple/Services/Sources/AccountPrefetchGates/AuthCompletionRouter.swift`
- **Implementation**: `DrawerCredentialImportAction::nym-vpn-apple/Services/Sources/AccountPrefetchGates/AuthCompletionRouter.swift`
- **Implementation**: `DrawerSessionPolicy::nym-vpn-apple/Services/Sources/AccountPrefetchGates/OnboardingSessionPolicy.swift`
- **Implementation**: `DrawerSessionPolicy.hasUsableAccountToken::nym-vpn-apple/Services/Sources/AccountPrefetchGates/OnboardingSessionPolicy.swift`
- **Implementation**: `DrawerCredentialImportPolicy.action::nym-vpn-apple/Services/Sources/AccountPrefetchGates/AuthCompletionRouter.swift`
- **Implementation**: `DrawerSessionPolicy.shouldStartProcessingOnCredentialImport::nym-vpn-apple/Services/Sources/AccountPrefetchGates/OnboardingSessionPolicy.swift`
- **Implementation**: `DrawerSessionPolicy.shouldRegisterAccountAfterCredentialImport::nym-vpn-apple/Services/Sources/AccountPrefetchGates/OnboardingSessionPolicy.swift`

#### Scenario: NYM-VPN-SCE-00020 — Privy retry completes on import
- **WHEN** the credential becomes imported while `pendingAuthFlow` is `.login`, `authHandoffCompleted` is `false` and `authHandoffCompletesOnCredentialImport` is `true`
- **THEN** the action is `completeAuthOnImport(.login)`

#### Scenario: NYM-VPN-SCE-00021 — Import during an ordinary handoff
- **WHEN** the credential becomes imported while a handoff is pending, not completed, and does not complete on credential import
- **THEN** the action is `suppressDuringHandoff`

#### Scenario: NYM-VPN-SCE-00022 — External import with a token
- **WHEN** the credential becomes imported with `pendingAuthFlow: nil`, `authHandoffCompleted: false`, `hasAccountToken: true` and `drawerAllowsCredentialPromotion: true`
- **THEN** the action is `startExternalProcessing`

#### Scenario: NYM-VPN-SCE-00023 — Deeplink import without a VPN API token
- **WHEN** `hasUsableAccountToken` is given `nil` or `""`
- **THEN** it returns `false`, and account registration after credential import is required

### Requirement: NYM-VPN-REQ-00007 — The session reducer tracks the auth handoff and is idempotent on completion
The system SHALL reduce `authWillBegin` by recording the pending flow and its `completesOnCredentialImport` flag, clearing completion and the last outcome; SHALL reduce `authHandoffCancelled` by clearing all handoff state; SHALL reduce `authDeeplinkProcessingStarted` by marking the handoff completed with no `authRoute` or drawer command; SHALL reduce `authCompleted` into a routed `authRoute` exactly once, returning the context unchanged if the handoff is already completed; and SHALL reduce `credentialRemoved` by clearing `pendingAuthFlow`, `authHandoffCompleted`, `authHandoffCompletesOnCredentialImport`, `isPurchaseFlowActive` and `userDismissedCheckout` (leaving `lastAuthCompletionOutcome` and `pendingPlanPurchaseAfterOptIns` untouched), emitting `resetToWelcomeOnCredentialLoss` and `cancelProcessing: true`.
- **Implementation**: `AppSessionReducer::nym-vpn-apple/Services/Sources/AccountPrefetchGates/AppSessionReducer.swift`
- **Implementation**: `AppSessionReducer.authHandoffCancelled::nym-vpn-apple/Services/Sources/AccountPrefetchGates/AppSessionReducer.swift`
- **Implementation**: `AppSessionReducer.credentialRemoved::nym-vpn-apple/Services/Sources/AccountPrefetchGates/AppSessionReducer.swift`
- **Implementation**: `SessionEvent::nym-vpn-apple/Services/Sources/AccountPrefetchGates/AppSessionReducer.swift`
- **Implementation**: `AppSessionContext::nym-vpn-apple/Services/Sources/AccountPrefetchGates/AppSessionReducer.swift`
- **Implementation**: `AppSessionReducerResult::nym-vpn-apple/Services/Sources/AccountPrefetchGates/AppSessionReducer.swift`
- **Implementation**: `AppSessionReducer.reduce::nym-vpn-apple/Services/Sources/AccountPrefetchGates/AppSessionReducer.swift`
- **Implementation**: `AppSessionReducer.authWillBegin::nym-vpn-apple/Services/Sources/AccountPrefetchGates/AppSessionReducer.swift`
- **Implementation**: `AppSessionReducer.authDeeplinkProcessingStarted::nym-vpn-apple/Services/Sources/AccountPrefetchGates/AppSessionReducer.swift`
- **Implementation**: `AppSessionReducer.authCompleted::nym-vpn-apple/Services/Sources/AccountPrefetchGates/AppSessionReducer.swift`

#### Scenario: NYM-VPN-SCE-00024 — Auth completes for the first time
- **WHEN** `authCompleted(outcome: .registeredNeedsPurchase, flow: .createAccount)` is reduced on a context with `authHandoffCompleted == false`
- **THEN** the result context has `authHandoffCompleted == true`, `pendingAuthFlow == nil`, `lastAuthCompletionOutcome == .registeredNeedsPurchase`, and `authRoute == .routeToPurchase`

#### Scenario: NYM-VPN-SCE-00025 — Duplicate auth completion
- **WHEN** `authCompleted` is reduced on a context whose `authHandoffCompleted` is already `true`
- **THEN** the result carries the unchanged context and `authRoute == nil`

#### Scenario: NYM-VPN-SCE-00026 — Deeplink processing takes over routing
- **WHEN** `authDeeplinkProcessingStarted` is reduced
- **THEN** `authHandoffCompleted` becomes `true`, `pendingAuthFlow` becomes `nil`, and the result has `drawerCommand == .none` and no `authRoute`

#### Scenario: NYM-VPN-SCE-00027 — Credential is removed mid-session
- **WHEN** `credentialRemoved` is reduced on a context with `isPurchaseFlowActive == true`
- **THEN** the result context has `isPurchaseFlowActive == false` and `userDismissedCheckout == false`, `drawerCommand == .resetToWelcomeOnCredentialLoss` and `cancelProcessing == true`

### Requirement: NYM-VPN-REQ-00008 — The session reducer drives the purchase lifecycle and honours a checkout dismiss ledger
The system SHALL begin a plan purchase only when no purchase flow is active, setting `isPurchaseFlowActive`, clearing `userDismissedCheckout`, emitting `stageOneClickForCheckout` and `pushPlanPurchase`; SHALL on `checkoutCompleted` clear the dismiss ledger and, if a purchase was active, clear it and emit `commitOneClick`; SHALL on `checkoutDismissed` return the context unchanged when no purchase is active and otherwise clear `isPurchaseFlowActive`, set `userDismissedCheckout`, emit `applyPostPurchaseDismissDestination` and show dismissed feedback only when a credential is imported and the account is inactive; SHALL on `processingFinished` route to `setTechnicalOptIns` (remembering a pending purchase) when the welcome screen has not been shown, otherwise begin a purchase when one is needed and not suppressed by the ledger, else `setOneClick`; SHALL on `processingFailed` emit `applyPostPurchaseDismissDestination` with `cancelProcessing: true`; and SHALL on `technicalOptInsContinued` clear `pendingPlanPurchaseAfterOptIns`, emit `setWelcome` when no credential is imported, otherwise begin the remembered purchase unless the dismiss ledger suppresses it, else emit `setOneClick`.
- **Implementation**: `AppSessionReducer.requestPlanPurchase::nym-vpn-apple/Services/Sources/AccountPrefetchGates/AppSessionReducer.swift`
- **Implementation**: `AppSessionReducer.checkoutCompleted::nym-vpn-apple/Services/Sources/AccountPrefetchGates/AppSessionReducer.swift`
- **Implementation**: `AppSessionReducer.processingFailed::nym-vpn-apple/Services/Sources/AccountPrefetchGates/AppSessionReducer.swift`
- **Implementation**: `DrawerSessionCommand::nym-vpn-apple/Services/Sources/AccountPrefetchGates/AppSessionReducer.swift`
- **Implementation**: `NavigationIntent::nym-vpn-apple/Services/Sources/AccountPrefetchGates/AppSessionReducer.swift`
- **Implementation**: `AppSessionEnvironment::nym-vpn-apple/Services/Sources/AccountPrefetchGates/AppSessionReducer.swift`
- **Implementation**: `CheckoutDismissPolicy::nym-vpn-apple/Services/Sources/AccountPrefetchGates/CheckoutDismissPolicy.swift`
- **Implementation**: `CheckoutDismissPolicy.shouldSuppressAutoPlanPurchase::nym-vpn-apple/Services/Sources/AccountPrefetchGates/CheckoutDismissPolicy.swift`
- **Implementation**: `CheckoutDismissPolicy.shouldClearDismissLedger::nym-vpn-apple/Services/Sources/AccountPrefetchGates/CheckoutDismissPolicy.swift`
- **Implementation**: `DrawerSessionPolicy.shouldBeginPlanPurchaseTransition::nym-vpn-apple/Services/Sources/AccountPrefetchGates/OnboardingSessionPolicy.swift`
- **Implementation**: `AppSessionReducer.checkoutDismissed::nym-vpn-apple/Services/Sources/AccountPrefetchGates/AppSessionReducer.swift`
- **Implementation**: `AppSessionReducer.processingFinished::nym-vpn-apple/Services/Sources/AccountPrefetchGates/AppSessionReducer.swift`
- **Implementation**: `AppSessionReducer.technicalOptInsContinued::nym-vpn-apple/Services/Sources/AccountPrefetchGates/AppSessionReducer.swift`

#### Scenario: NYM-VPN-SCE-00028 — Purchase requested while none is active
- **WHEN** `requestPlanPurchase` is reduced with `isPurchaseFlowActive == false`
- **THEN** the result context has `isPurchaseFlowActive == true` and `userDismissedCheckout == false`, `drawerCommand == .stageOneClickForCheckout` and `navigationIntent == .pushPlanPurchase`

#### Scenario: NYM-VPN-SCE-00029 — Purchase requested while one is already active
- **WHEN** `requestPlanPurchase` is reduced with `isPurchaseFlowActive == true`
- **THEN** the context is returned unchanged with `drawerCommand == .none` and no navigation intent

#### Scenario: NYM-VPN-SCE-00030 — User dismisses checkout with an inactive account
- **WHEN** `checkoutDismissed` is reduced with `isPurchaseFlowActive == true` and an environment of `isCredentialImported: true, isAccountActive: false`
- **THEN** `userDismissedCheckout` becomes `true`, `drawerCommand == .applyPostPurchaseDismissDestination` and `showCheckoutDismissedFeedback == true`

#### Scenario: NYM-VPN-SCE-00031 — Processing finishes after the user already dismissed checkout
- **WHEN** `processingFinished` is reduced with `userDismissedCheckout == true`, `welcomeScreenDidDisplay == true` and an environment that would otherwise require a purchase
- **THEN** the auto-purchase is suppressed and the result is `drawerCommand == .setOneClick`

### Requirement: NYM-VPN-REQ-00009 — Plan purchase is offered only when the account is not effectively active
The system SHALL treat an account as effectively active when the backend flag is active, or when a summary exists and its `validUntil` lies in the future (`validUntil > now`). After login processing it SHALL not offer a purchase when the auth outcome was `loginReady`, the last summary fetch failed, no summary exists, or the account is effectively active; after non-login processing it SHALL offer a purchase only when the account is not effectively active and the auth outcome was `registeredNeedsPurchase`. On connect it SHALL not offer a purchase while registration is in flight or the last summary fetch failed, and otherwise only when the account is not effectively active.
- **Implementation**: `LoginSessionPolicy::nym-vpn-apple/Services/Sources/AccountPrefetchGates/LoginSessionPolicy.swift`
- **Implementation**: `LoginSessionPolicy.validUntilIsFuture::nym-vpn-apple/Services/Sources/AccountPrefetchGates/LoginSessionPolicy.swift`
- **Implementation**: `DrawerSessionPolicy.shouldOfferPlanPurchaseAfterAuth::nym-vpn-apple/Services/Sources/AccountPrefetchGates/OnboardingSessionPolicy.swift`
- **Implementation**: `ConnectPlanPurchaseGatePolicy::nym-vpn-apple/Services/Sources/AccountPrefetchGates/ConnectPlanPurchaseGatePolicy.swift`
- **Implementation**: `LoginSessionPolicy.isEffectivelyActive::nym-vpn-apple/Services/Sources/AccountPrefetchGates/LoginSessionPolicy.swift`
- **Implementation**: `DrawerSessionPolicy.shouldOfferPlanPurchaseAfterProcessing::nym-vpn-apple/Services/Sources/AccountPrefetchGates/OnboardingSessionPolicy.swift`
- **Implementation**: `ConnectPlanPurchaseGatePolicy.shouldOfferPlanPurchaseOnConnect::nym-vpn-apple/Services/Sources/AccountPrefetchGates/ConnectPlanPurchaseGatePolicy.swift`

#### Scenario: NYM-VPN-SCE-00032 — Backend flag is stale but validUntil is in the future
- **WHEN** the effective-activity check runs with `isAccountActive: false`, `hasAccountSummary: true` and `validUntilIsFuture: true`
- **THEN** the account is treated as active and no purchase is offered after processing or on connect

#### Scenario: NYM-VPN-SCE-00033 — Login processing without any summary
- **WHEN** the post-processing purchase gate runs with `processingKind: .login` and `hasAccountSummary: false`
- **THEN** it returns `false`

#### Scenario: NYM-VPN-SCE-00034 — Create-account processing on an inactive account
- **WHEN** the post-processing purchase gate runs with `processingKind: .postPurchase`, `authOutcome: .registeredNeedsPurchase`, `isAccountActive: false` and no future `validUntil`
- **THEN** it returns `true`

#### Scenario: NYM-VPN-SCE-00035 — Connect while registration is in flight
- **WHEN** the connect purchase gate runs with `isAccountRegistrationInFlight: true`
- **THEN** it returns `false` regardless of the account flags

### Requirement: NYM-VPN-REQ-00010 — Onboarding progress is monotonic and processing screens gate navigation on readiness
The system SHALL map onboarding phases to progress steps `creatingMnemonic` = 1, `registeringAccount` = 2, `iapPurchaseRequired` = 3, and `processingPayment`, `prefetchingZkNyms`, `ready` = 4; SHALL allow a transition only when the target step is greater than or equal to the current step and the current phase is not `ready`; and SHALL let a processing screen advance navigation only once account preparation completed and, when a carousel is required, the text animation has finished.
- **Implementation**: `OnboardingPhase::nym-vpn-apple/Services/Sources/AccountPrefetchGates/OnboardingSessionPolicy.swift`
- **Implementation**: `OnboardingSessionPolicy::nym-vpn-apple/Services/Sources/AccountPrefetchGates/OnboardingSessionPolicy.swift`
- **Implementation**: `OnboardingSessionPolicy.progressStep::nym-vpn-apple/Services/Sources/AccountPrefetchGates/OnboardingSessionPolicy.swift`
- **Implementation**: `OnboardingSessionPolicy.canTransition::nym-vpn-apple/Services/Sources/AccountPrefetchGates/OnboardingSessionPolicy.swift`
- **Implementation**: `ProcessingAccountReadiness::nym-vpn-apple/Services/Sources/AccountPrefetchGates/AccountPrefetchGates.swift`
- **Implementation**: `ProcessingAccountReadiness.canAdvanceNavigation::nym-vpn-apple/Services/Sources/AccountPrefetchGates/AccountPrefetchGates.swift`

#### Scenario: NYM-VPN-SCE-00036 — Forward transition
- **WHEN** `canTransition(from: .registeringAccount, to: .iapPurchaseRequired)` is evaluated
- **THEN** it returns `true`

#### Scenario: NYM-VPN-SCE-00037 — Backward transition
- **WHEN** `canTransition(from: .iapPurchaseRequired, to: .creatingMnemonic)` is evaluated
- **THEN** it returns `false`

#### Scenario: NYM-VPN-SCE-00038 — Leaving the ready phase
- **WHEN** `canTransition(from: .ready, to: .ready)` is evaluated
- **THEN** it returns `false` because `ready` is terminal

#### Scenario: NYM-VPN-SCE-00039 — Account prepared but carousel still animating
- **WHEN** readiness is evaluated with `didCompleteAccountPrep: true`, `didFinishAnimatingText: false` and `requiresCarousel: true`
- **THEN** navigation may not advance; with `requiresCarousel: false` it may

### Requirement: NYM-VPN-REQ-00011 — Login processing UI paces a three-step setup carousel in lockstep with the progress bar
The system SHALL expose three setup carousel pairs (step-2, step-3 and step-4 subtitles under the `processingAccount.login.settingUp` title) and two credentials pairs (loading-credentials and almost-ready); SHALL compute the setup carousel minimum duration as the 3.0 s initial dwell plus 3.0 s per additional pair plus a 3.5 s final dwell (12.5 s for three pairs); SHALL advance text and step bar on the same tick; SHALL map the setup carousel index to progress steps 1 through 3 and report step 4 only after the setup carousel finished and the flow is prefetching, awaiting advance or has reached the prefetch phase; SHALL map `AccountStatePhase.syncing` to the `syncing` display phase, `requestingZkNyms` to `prefetching`, and every other phase to none; SHALL show credentials copy only after the setup carousel finished, while syncing or prefetching, and not when static copy or the final message is shown; and SHALL hide the onboarding progress bar when static copy is used. Once the setup carousel has finished without any prefetch flag the progress step SHALL be 3. `credentialsCopyKeys` SHALL return nil until the setup carousel finished, the almost-ready title/subtitle keys while prefetching or holding prefetch copy through advance, the loading-credentials keys while syncing, and nil otherwise; credentials copy SHALL also be shown while prefetch copy is held through advance. The post-purchase processing UI SHALL use progress step 4, require no carousel, and the `processingAccount.awaitingConfirmation.title`/`.subtitle` keys.
- **Implementation**: `LoginProcessingUI::nym-vpn-apple/Services/Sources/AccountPrefetchGates/ProcessingUIPolicy.swift`
- **Implementation**: `LoginProcessingUI.setupCarouselPairs::nym-vpn-apple/Services/Sources/AccountPrefetchGates/ProcessingUIPolicy.swift`
- **Implementation**: `LoginProcessingUI.credentialsCarouselPairs::nym-vpn-apple/Services/Sources/AccountPrefetchGates/ProcessingUIPolicy.swift`
- **Implementation**: `LoginProcessingCarouselTimingPolicy::nym-vpn-apple/Services/Sources/AccountPrefetchGates/ProcessingUIPolicy.swift`
- **Implementation**: `LoginProcessingCarouselTimingPolicy.setupCarouselMinimumDurationSeconds::nym-vpn-apple/Services/Sources/AccountPrefetchGates/ProcessingUIPolicy.swift`
- **Implementation**: `LoginProcessingCarouselTimingPolicy.textAdvanceSyncsWithStepBarTick::nym-vpn-apple/Services/Sources/AccountPrefetchGates/ProcessingUIPolicy.swift`
- **Implementation**: `LoginProcessingBackendPhasePolicy::nym-vpn-apple/Services/Sources/AccountPrefetchGates/ProcessingUIPolicy.swift`
- **Implementation**: `LoginProcessingProgressPolicy::nym-vpn-apple/Services/Sources/AccountPrefetchGates/ProcessingUIPolicy.swift`
- **Implementation**: `LoginProcessingProgressPolicy.setupProgressStep::nym-vpn-apple/Services/Sources/AccountPrefetchGates/ProcessingUIPolicy.swift`
- **Implementation**: `LoginProcessingCarouselVisibilityPolicy::nym-vpn-apple/Services/Sources/AccountPrefetchGates/ProcessingUIPolicy.swift`
- **Implementation**: `PostPurchaseProcessingUI::nym-vpn-apple/Services/Sources/AccountPrefetchGates/ProcessingUIPolicy.swift`
- **Implementation**: `ProcessingUIPolicy::nym-vpn-apple/Services/Sources/AccountPrefetchGates/ProcessingUIPolicy.swift`
- **Implementation**: `ProcessingUIPolicy.showsOnboardingProgressBar::nym-vpn-apple/Services/Sources/AccountPrefetchGates/ProcessingUIPolicy.swift`
- **Implementation**: `LoginProcessingProgressPolicy.progressStep::nym-vpn-apple/Services/Sources/AccountPrefetchGates/ProcessingUIPolicy.swift`
- **Implementation**: `LoginProcessingProgressPolicy.credentialsCopyKeys::nym-vpn-apple/Services/Sources/AccountPrefetchGates/ProcessingUIPolicy.swift`
- **Implementation**: `LoginProcessingBackendPhasePolicy.displayPhase::nym-vpn-apple/Services/Sources/AccountPrefetchGates/ProcessingUIPolicy.swift`
- **Implementation**: `LoginProcessingCarouselVisibilityPolicy.showsCredentialsCopy::nym-vpn-apple/Services/Sources/AccountPrefetchGates/ProcessingUIPolicy.swift`

#### Scenario: NYM-VPN-SCE-00040 — Minimum carousel duration
- **WHEN** `setupCarouselMinimumDurationSeconds` is computed for the three setup pairs
- **THEN** it returns 12.5 seconds and `textAdvanceSyncsWithStepBarTick` is `true`

#### Scenario: NYM-VPN-SCE-00041 — Prefetch begins before the carousel finishes
- **WHEN** the progress step is computed with `setupCarouselIndex: 1`, `didFinishSetupCarousel: false` and `isPrefetching: true`
- **THEN** it returns 2, not 4

#### Scenario: NYM-VPN-SCE-00042 — Carousel finished and prefetch reached
- **WHEN** the progress step is computed with `didFinishSetupCarousel: true` and `hasReachedPrefetchPhase: true`
- **THEN** it returns 4, and `credentialsCopyKeys` yields the almost-ready title and subtitle keys while prefetching

#### Scenario: NYM-VPN-SCE-00043 — Static copy in use
- **WHEN** `showsOnboardingProgressBar(usesStaticCopy: true)` or `showsCredentialsCopy(usesStaticCopy: true, ...)` is evaluated
- **THEN** both return `false`

### Requirement: NYM-VPN-REQ-00012 — Purchase transition, purchase-screen chrome and Santa QA helpers are fixed constants and predicates
The system SHALL route a checkout dismissal only while a purchase flow is active; SHALL defer checkout navigation until the drawer content is nil, never stage `oneClick` as pending during the checkout hide, never cancel processing before the hide, cancel it after the hide only when a processing drawer was showing, hide drawer chrome only while a purchase is active and the drawer is hidden, and expose a 500 ms post-hide push delay and 0.35 s push animation; SHALL on the Settings purchase screen hide the onboarding progress bar and show the purchase panel when the screen is purchase-only or once text animation finished and the account registered; SHALL refresh the account summary after an environment change whenever a credential is imported and show a registration retry on an IAP alert only for registration failures; SHALL return a TestFlight-specific or Xcode-sandbox StoreKit guidance message; and SHALL expose a 44 pt header row, 100x27 pt logo and a pinned drawer height clamped to at least 0.
- **Implementation**: `PostPurchaseProcessingDismissPolicy.shouldRouteCheckoutDismissed::nym-vpn-apple/Services/Sources/AccountPrefetchGates/PostPurchaseProcessingDismissPolicy.swift`
- **Implementation**: `PurchaseTransitionPolicy::nym-vpn-apple/Services/Sources/AccountPrefetchGates/PurchaseTransitionPolicy.swift`
- **Implementation**: `PurchaseTransitionPolicy.shouldDeferNavigationUntilDrawerHidden::nym-vpn-apple/Services/Sources/AccountPrefetchGates/PurchaseTransitionPolicy.swift`
- **Implementation**: `PurchasePresentationPolicy.showsPurchasePanel::nym-vpn-apple/Services/Sources/AccountPrefetchGates/PurchasePresentationPolicy.swift`
- **Implementation**: `EnvironmentChangeIAPPolicy.shouldRefreshSummaryAfterEnvironmentChange::nym-vpn-apple/Services/Sources/AccountPrefetchGates/EnvironmentChangeIAPPolicy.swift`
- **Implementation**: `IAPFeedbackPolicy.showsRegistrationRetryOnAlert::nym-vpn-apple/Services/Sources/AccountPrefetchGates/IAPFeedbackPolicy.swift`
- **Implementation**: `SantaStoreKitEnvironmentPolicy.guidanceMessage::nym-vpn-apple/Services/Sources/AccountPrefetchGates/SantaStoreKitEnvironmentPolicy.swift`
- **Implementation**: `AuthCarouselLayoutPolicy.pinnedDrawerHeight::nym-vpn-apple/Services/Sources/AccountPrefetchGates/AuthCarouselLayoutPolicy.swift`

#### Scenario: NYM-VPN-SCE-00044 — Drawer still visible when checkout is requested
- **WHEN** `shouldDeferNavigationUntilDrawerHidden(drawerContentIsNil: false)` is evaluated
- **THEN** it returns `true`, and with `drawerContentIsNil: true` it returns `false`

#### Scenario: NYM-VPN-SCE-00045 — Purchase-only Settings screen
- **WHEN** `showsOnboardingProgressBar(isPurchaseOnly: true, ...)` and `showsPurchasePanel(isPurchaseOnly: true, ...)` are evaluated
- **THEN** the progress bar is hidden and the purchase panel is shown regardless of the other flags

### Requirement: NYM-VPN-REQ-00013 — IAP feedback, post-purchase, environment-change and web checkout policies are deterministic
The system SHALL require a user alert for every `IAPCheckoutResult` other than `success`, mapping `userCancelled`, `pending` and `failed` to the localisation keys `purchasePlan.paymentCancelledAlert`, `purchasePlan.paymentPendingAlert` and `purchasePlan.paymentFailedAlert`; SHALL show the incomplete-subscription banner and checkout-dismissed feedback only when a credential is imported and the account is inactive; SHALL complete post-purchase navigation only when the subscription synced and the account is active; SHALL keep authenticated users on the dashboard after a purchase dismiss (`oneClick` when the welcome screen was shown, otherwise `technicalOptIns`) and send only guests to `welcome`; SHALL treat an account token as purchase-ready only when it is a valid UUID string, re-registering the account after an environment change when a credential is imported but no purchase-ready token exists for the target environment; SHALL dismiss web checkout on a `nymvpn://account/response` deeplink only when it carries no `deeplink_id` query item; and SHALL offer web checkout from the iOS dashboard purchase chooser but never on the Settings subscription page.
- **Implementation**: `IAPFeedbackPolicy::nym-vpn-apple/Services/Sources/AccountPrefetchGates/IAPFeedbackPolicy.swift`
- **Implementation**: `IAPFeedbackPolicy.requiresUserAlert::nym-vpn-apple/Services/Sources/AccountPrefetchGates/IAPFeedbackPolicy.swift`
- **Implementation**: `IAPFeedbackPolicy.alertLocalizationKey::nym-vpn-apple/Services/Sources/AccountPrefetchGates/IAPFeedbackPolicy.swift`
- **Implementation**: `IAPCheckoutResult::nym-vpn-apple/Services/Sources/AccountPrefetchGates/IAPFeedbackPolicy.swift`
- **Implementation**: `PostPurchaseProcessingPolicy::nym-vpn-apple/Services/Sources/AccountPrefetchGates/EnvironmentChangeIAPPolicy.swift`
- **Implementation**: `EnvironmentChangeIAPPolicy::nym-vpn-apple/Services/Sources/AccountPrefetchGates/EnvironmentChangeIAPPolicy.swift`
- **Implementation**: `EnvironmentChangeIAPPolicy.hasPurchaseReadyToken::nym-vpn-apple/Services/Sources/AccountPrefetchGates/EnvironmentChangeIAPPolicy.swift`
- **Implementation**: `PostPurchaseDrawerDestination::nym-vpn-apple/Services/Sources/AccountPrefetchGates/OnboardingSessionPolicy.swift`
- **Implementation**: `WebCheckoutReturnPolicy::nym-vpn-apple/Services/Sources/AccountPrefetchGates/WebCheckoutReturnPolicy.swift`
- **Implementation**: `WebCheckoutReturnPolicy.shouldDismissOnDeeplink::nym-vpn-apple/Services/Sources/AccountPrefetchGates/WebCheckoutReturnPolicy.swift`
- **Implementation**: `WebPurchasePresentationPolicy::nym-vpn-apple/Services/Sources/AccountPrefetchGates/WebPurchasePresentationPolicy.swift`
- **Implementation**: `DrawerSessionPolicy.drawerDestinationAfterPurchaseDismiss::nym-vpn-apple/Services/Sources/AccountPrefetchGates/OnboardingSessionPolicy.swift`
- **Implementation**: `IAPFeedbackPolicy.shouldShowIncompleteSubscriptionBanner::nym-vpn-apple/Services/Sources/AccountPrefetchGates/IAPFeedbackPolicy.swift`
- **Implementation**: `IAPFeedbackPolicy.shouldShowCheckoutDismissedFeedback::nym-vpn-apple/Services/Sources/AccountPrefetchGates/IAPFeedbackPolicy.swift`
- **Implementation**: `PostPurchaseProcessingPolicy.shouldCompleteNavigation::nym-vpn-apple/Services/Sources/AccountPrefetchGates/EnvironmentChangeIAPPolicy.swift`
- **Implementation**: `EnvironmentChangeIAPPolicy.shouldReRegisterAccountAfterEnvironmentChange::nym-vpn-apple/Services/Sources/AccountPrefetchGates/EnvironmentChangeIAPPolicy.swift`
- **Implementation**: `WebPurchasePresentationPolicy.showsWebInDashboardPurchaseChoice::nym-vpn-apple/Services/Sources/AccountPrefetchGates/WebPurchasePresentationPolicy.swift`
- **Implementation**: `WebPurchasePresentationPolicy.showsWebOnSubscriptionPage::nym-vpn-apple/Services/Sources/AccountPrefetchGates/WebPurchasePresentationPolicy.swift`

#### Scenario: NYM-VPN-SCE-00046 — StoreKit purchase is pending
- **WHEN** the IAP result is `pending`
- **THEN** `requiresUserAlert` is `true` and the alert key is `purchasePlan.paymentPendingAlert`

#### Scenario: NYM-VPN-SCE-00047 — Authenticated user dismisses the purchase sheet
- **WHEN** the post-dismiss drawer destination is computed with `isCredentialImported: true` and `welcomeScreenDidDisplay: false`
- **THEN** it is `technicalOptIns`, never `welcome`

#### Scenario: NYM-VPN-SCE-00048 — Environment switch with a non-UUID token
- **WHEN** the environment-change policy is evaluated with `isCredentialImported: true` and `tokenForTargetEnv: "not-a-uuid"`
- **THEN** `hasPurchaseReadyToken` is `false` and account re-registration is required

#### Scenario: NYM-VPN-SCE-00049 — Web checkout return deeplink
- **WHEN** `shouldDismissOnDeeplink(url:)` receives `nymvpn://account/response` without a `deeplink_id` query item
- **THEN** it returns `true`; the same URL with `?deeplink_id=abc`, a different host or path, or a non-`nymvpn` scheme returns `false`
