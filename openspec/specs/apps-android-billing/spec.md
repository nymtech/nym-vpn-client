# billing

## Purpose

The `billing` domain provides in-app subscription purchasing for the Nym VPN Android client. A standalone `billing` Gradle library module defines a flavour-neutral `Billing` interface and a `initBilling` factory whose implementation is selected at build time by the `type` product flavour: the `general` flavour wraps the Google Play Billing client and exposes the `nym.monthly` and `nym.yearly` subscription products, while the `fdroid` and `mock` flavours return an inert implementation that reports billing as unavailable. The app module wraps the library behind a `BillingManager` interface, implemented by the Hilt-injected `NymBillingManager`, which isolates callers (the main activity and the onboarding, auth, plan-selection, and payment view models) from any exception thrown by the underlying store client. Store results are surfaced as a `PurchaseInfo` state flow and a replayed `products` flow; only `hasActiveSubscription()` returns its outcome directly as a `Boolean`.

## Requirements

### Requirement: NYM-VPN-REQ-00022 — Billing implementation is selected by product flavour
The system SHALL expose a single `initBilling(context, applicationScope, ioDispatcher = Dispatchers.IO)` factory returning a `Billing`, and SHALL resolve it per the `type` flavour dimension: the `general` flavour SHALL return a `NymBilling` built on the Google Play Billing client library (declared only as a `generalImplementation` dependency), the `fdroid` flavour SHALL return a `FdroidBilling`, and the `mock` flavour SHALL return a `MockBilling`.
- **Implementation**: `Billing::nym-vpn-android/billing/src/main/java/net/nymtech/billing/Billing.kt`
- **Implementation**: `initBilling::nym-vpn-android/billing/src/general/java/net/nymtech/billing/BillingFactory.kt`
- **Implementation**: `initBilling::nym-vpn-android/billing/src/fdroid/java/net/nymtech/billing/BillingFactory.kt`
- **Implementation**: `initBilling::nym-vpn-android/billing/src/mock/java/net/nymtech/billing/BillingFactory.kt`

#### Scenario: NYM-VPN-SCE-00071 — General (Play Store) flavour is built
- **WHEN** the `general` flavour calls `initBilling` with an application context, scope, and dispatcher
- **THEN** a `NymBilling` is returned whose `isAvailable()` is `true` and whose `uiState` starts as an empty `NymPurchaseInfo` with no `billingInfo` and no purchases

#### Scenario: NYM-VPN-SCE-00072 — F-Droid flavour is built
- **WHEN** the `fdroid` flavour calls `initBilling`
- **THEN** a `FdroidBilling` is returned and the Play Billing client library is not linked into the build

#### Scenario: NYM-VPN-SCE-00073 — Mock flavour is built
- **WHEN** the `mock` flavour calls `initBilling`
- **THEN** a `MockBilling` is returned and the Play Billing client library is not linked into the build

### Requirement: NYM-VPN-REQ-00023 — Non-store flavours are inert and report billing unavailable
The `FdroidBilling` and `MockBilling` implementations SHALL report `isAvailable()` and `isReady()` as `false`, SHALL expose a `uiState` whose `billingInfo` is `null` and whose `billingPurchase` list is empty, SHALL expose a `products` flow that emits a single empty list, SHALL treat `initialize`, `fetchSubscriptions`, and `endConnection` as no-ops, SHALL return `PurchaseFlowResult.Failed("Billing unavailable")` from `launchPurchaseFlow` without launching any UI, and SHALL return `false` from `hasActiveSubscription()` and `hasRenewingSubscription()`.
- **Implementation**: `FdroidBilling::nym-vpn-android/billing/src/fdroid/java/net/nymtech/billing/FdroidBilling.kt`
- **Implementation**: `MockBilling::nym-vpn-android/billing/src/mock/java/net/nymtech/billing/MockBilling.kt`

#### Scenario: NYM-VPN-SCE-00074 — Purchase flow is requested on an inert implementation
- **WHEN** `launchPurchaseFlow(activity, "nym.monthly", userId, trialEligible)` is called on `FdroidBilling` or `MockBilling`
- **THEN** no UI is launched, `uiState` is unchanged, and the call returns `PurchaseFlowResult.Failed("Billing unavailable")`

#### Scenario: NYM-VPN-SCE-00075 — Subscription status is queried on an inert implementation
- **WHEN** `hasActiveSubscription()` is called on `FdroidBilling` or `MockBilling`
- **THEN** the result is `false`

#### Scenario: NYM-VPN-SCE-01623 — Renewing subscription status is queried on an inert implementation
- **WHEN** `hasRenewingSubscription()` is called on `FdroidBilling` or `MockBilling`
- **THEN** the result is `false`

#### Scenario: NYM-VPN-SCE-00076 — Products are collected on an inert implementation
- **WHEN** the `products` flow is collected on `FdroidBilling` or `MockBilling`
- **THEN** exactly one empty list is emitted

### Requirement: NYM-VPN-REQ-00024 — Play Billing connection is established once, reconnects automatically, and refreshes purchases on success
`NymBilling` SHALL build a `BillingClient` from the application context with automatic service reconnection enabled and with pending purchases enabled for prepaid plans and one-time products. `initialize()` SHALL skip with a debug log when the client is already ready, and otherwise SHALL start the connection; on setup completion it SHALL publish the result to `uiState` and, when the response code is `OK`, SHALL launch a purchase refresh on the application scope using the I/O dispatcher. `isReady()` SHALL mirror `BillingClient.isReady`, and `endConnection()` SHALL close the client connection.
- **Implementation**: `NymBilling::nym-vpn-android/billing/src/general/java/net/nymtech/billing/NymBilling.kt`
- **Implementation**: `NymBilling.initialize::nym-vpn-android/billing/src/general/java/net/nymtech/billing/NymBilling.kt`
- **Implementation**: `NymBilling.isReady::nym-vpn-android/billing/src/general/java/net/nymtech/billing/NymBilling.kt`
- **Implementation**: `NymBilling.endConnection::nym-vpn-android/billing/src/general/java/net/nymtech/billing/NymBilling.kt`

#### Scenario: NYM-VPN-SCE-00077 — Initialize is called while already connected
- **WHEN** `initialize()` is called and `BillingClient.isReady` is `true`
- **THEN** no new connection is started and a `BillingInitSkipped reason=already_ready` debug log is emitted

#### Scenario: NYM-VPN-SCE-00078 — Connection setup succeeds
- **WHEN** the Play Billing service reports setup finished with response code `OK`
- **THEN** `uiState.billingInfo.responseCode` becomes `BillingCode.OK` and a background query of owned `SUBS` purchases is launched

#### Scenario: NYM-VPN-SCE-00079 — Connection setup fails
- **WHEN** the Play Billing service reports setup finished with a non-`OK` response code
- **THEN** `uiState.billingInfo.responseCode` reflects the mapped code, a `BillingInitNonOk` warning is logged, and no purchase refresh is launched

#### Scenario: NYM-VPN-SCE-00080 — Service disconnects
- **WHEN** the Play Billing service disconnects
- **THEN** a `BillingServiceDisconnected` warning is logged; `NymBilling` does not call `startConnection` itself from the disconnect callback, and relies on the `BillingClient`'s automatic service reconnection

### Requirement: NYM-VPN-REQ-00025 — Subscription catalogue is fetched for the three Nym products
`fetchSubscriptions()` SHALL return immediately with a debug log when the client is not ready; otherwise it SHALL query product details for the `SUBS` products `nym.monthly` (`ProductId.Monthly`), `ProductId.SixMonths` and `nym.yearly` (`ProductId.Yearly`) on the I/O dispatcher, SHALL publish the query's billing result to `uiState`, SHALL map each returned `ProductDetails` to a `NymProductData` and emit the list on the replayed `products` flow (emitting an empty list when no details are returned), and SHALL log and swallow any exception.
- **Implementation**: `NymBilling.fetchSubscriptions::nym-vpn-android/billing/src/general/java/net/nymtech/billing/NymBilling.kt`

#### Scenario: NYM-VPN-SCE-00081 — Fetch is requested before the client is ready
- **WHEN** `fetchSubscriptions()` is called and `BillingClient.isReady` is `false`
- **THEN** no query is issued, nothing is emitted on `products`, and a `FetchSubscriptionsSkipped reason=not_ready` debug log is recorded

#### Scenario: NYM-VPN-SCE-00082 — Product details are returned
- **WHEN** the product-details query returns details for `nym.monthly`, `ProductId.SixMonths` and `nym.yearly`
- **THEN** `products` emits a three-element list of `NymProductData` whose `id` values are the Play product ids, and a late collector receives that same list via replay

#### Scenario: NYM-VPN-SCE-00083 — Product query throws
- **WHEN** the product-details query throws an exception
- **THEN** a `FetchSubscriptionsFailed` error is logged, nothing is emitted on `products`, and the exception does not propagate

### Requirement: NYM-VPN-REQ-00026 — Purchase flow is launched with the selected subscription offer and the user's account id
`launchPurchaseFlow(activity, productId, userId, trialEligible)` SHALL reject with a warning and return `PurchaseFlowResult.Failed` when the client is not ready. Otherwise it SHALL query the `SUBS` product details for `productId` on the I/O dispatcher and publish the result to `uiState`. If the response code is not `OK` it SHALL abort with a warning and return `PurchaseFlowResult.Started`. If no product details are returned it SHALL abort with a warning and return `PurchaseFlowResult.Failed`.
It SHALL map every subscription offer that has a non-empty pricing-phase list to a `SubscriptionOffer` (offer token, offer id, and whether any pricing phase is free). It SHALL then pass these offers and `trialEligible` to `SubscriptionOfferSelector.select`. If no offer is selected it SHALL log a `PurchaseFlowNoBasePlan` warning and return `PurchaseFlowResult.Failed`.
Otherwise it SHALL log the selected offer and launch the Play billing flow using the selected offer's token and `userId` as the obfuscated account id. It SHALL publish the launch result to `uiState` and return `PurchaseFlowResult.Started`.
- **Implementation**: `NymBilling.launchPurchaseFlow::nym-vpn-android/billing/src/general/java/net/nymtech/billing/NymBilling.kt`

#### Scenario: NYM-VPN-SCE-00084 — Purchase requested while not ready
- **WHEN** `launchPurchaseFlow` is called and `BillingClient.isReady` is `false`
- **THEN** a `PurchaseFlowRejected reason=not_ready` warning is logged, no billing UI is shown, and `PurchaseFlowResult.Failed` is returned

#### Scenario: NYM-VPN-SCE-00085 — Product has a selectable offer
- **WHEN** the product query returns `OK` with details containing priced offers, and `SubscriptionOfferSelector.select` returns an offer for the given `trialEligible`
- **THEN** the Play billing flow is launched for the selected offer token with the obfuscated account id set to `userId`, `uiState` reflects the launch response code, and `PurchaseFlowResult.Started` is returned

#### Scenario: NYM-VPN-SCE-00086 — Product has no selectable offer
- **WHEN** the product query returns `OK` but `SubscriptionOfferSelector.select` returns no offer from the priced offers
- **THEN** a `PurchaseFlowNoBasePlan` warning is logged, the billing flow is not launched, and `PurchaseFlowResult.Failed` is returned

#### Scenario: NYM-VPN-SCE-00087 — Product query is not OK
- **WHEN** the product query returns a non-`OK` response code
- **THEN** `uiState.billingInfo.responseCode` reflects the mapped code, a `PurchaseFlowProductQueryNonOk` warning is logged, the billing flow is not launched, and `PurchaseFlowResult.Started` is returned

### Requirement: NYM-VPN-REQ-00027 — Active subscription is determined from owned Nym products
`hasActiveSubscription()` SHALL resolve `null` without querying when the client is not ready. Otherwise it SHALL query owned `SUBS` purchases and publish the result and purchases to `uiState`. When the response code is `OK`, it SHALL resolve `true` only when at least one purchase is in the `PURCHASED` state and contains a product id that `ProductId.fromId` recognises (`nym.monthly`, `nym.six_months` or `nym.yearly`), and `false` otherwise. When the response code is not `OK`, it SHALL log a `HasActiveSubscriptionNonOk` warning and resolve `null`.
- **Implementation**: `NymBilling.hasActiveSubscription::nym-vpn-android/billing/src/general/java/net/nymtech/billing/NymBilling.kt`
- **Implementation**: `NymBilling.queryActiveSubscriptions::nym-vpn-android/billing/src/general/java/net/nymtech/billing/NymBilling.kt`

#### Scenario: NYM-VPN-SCE-00088 — A purchased Nym subscription exists
- **WHEN** the purchases query returns `OK` and includes a `PURCHASED` purchase whose products contain `nym.yearly`
- **THEN** the call resolves `true`

#### Scenario: NYM-VPN-SCE-00089 — Only a pending or foreign purchase exists
- **WHEN** the purchases query returns `OK` but every purchase is either `PENDING` or contains only product ids not in `ProductId`
- **THEN** the call resolves `false`

#### Scenario: NYM-VPN-SCE-00090 — Purchases query is not OK
- **WHEN** the purchases query returns a non-`OK` response code
- **THEN** a `HasActiveSubscriptionNonOk` warning is logged and the call resolves `null`

#### Scenario: NYM-VPN-SCE-01624 — Billing client is not ready
- **WHEN** `hasActiveSubscription()` is called while the billing client is not ready
- **THEN** no purchases query is made and the call resolves `null`

### Requirement: NYM-VPN-REQ-00028 — Purchases are refreshed and unacknowledged purchases are acknowledged after connection
After a successful connection, `NymBilling` SHALL query owned `SUBS` purchases, publish the result and purchases to `uiState`, and then, on the I/O dispatcher, SHALL acknowledge every purchase that is in the `PURCHASED` state and not yet acknowledged, publishing each acknowledgement result to `uiState` and logging (without propagating) any failure.
- **Implementation**: `NymBilling.refreshPurchases::nym-vpn-android/billing/src/general/java/net/nymtech/billing/NymBilling.kt`
- **Implementation**: `NymBilling.safeAcknowledgeIfNeeded::nym-vpn-android/billing/src/general/java/net/nymtech/billing/NymBilling.kt`

#### Scenario: NYM-VPN-SCE-00091 — Refresh returns an unacknowledged purchase
- **WHEN** the post-connection purchases query returns `OK` with a `PURCHASED` purchase whose `isAcknowledged` is `false`
- **THEN** an acknowledge request is sent with that purchase token and `uiState` is updated with the acknowledgement's response code

#### Scenario: NYM-VPN-SCE-00092 — Refresh returns only acknowledged purchases
- **WHEN** every returned purchase is already acknowledged or is not in the `PURCHASED` state
- **THEN** no acknowledge request is sent and `uiState` carries the refreshed purchase list

#### Scenario: NYM-VPN-SCE-00093 — Acknowledgement throws
- **WHEN** issuing an acknowledge request throws
- **THEN** an `AcknowledgePurchaseFailed` error is logged and remaining purchases are still processed

### Requirement: NYM-VPN-REQ-00029 — Store results and purchase updates are mapped to flavour-neutral models
The system SHALL translate every Play `BillingResult` into a `NymPurchaseInfo` whose `billingInfo.responseCode` is the corresponding `BillingCode` (`OK`, `USER_CANCELED`, `SERVICE_UNAVAILABLE`, `BILLING_UNAVAILABLE`, `ITEM_UNAVAILABLE`, `DEVELOPER_ERROR`, `ERROR`, `ITEM_ALREADY_OWNED`, `ITEM_NOT_OWNED`, `FEATURE_NOT_SUPPORTED`, `SERVICE_DISCONNECTED`, `NETWORK_ERROR`, otherwise `UNKNOWN`) and whose `debugMessage` is the store's debug message, SHALL translate each Play `Purchase` into a `BillingPurchase` carrying the purchase token and a `PurchaseState` of `PURCHASED`, `PENDING`, `UNSPECIFIED_STATE`, or `UNKNOWN`, and SHALL apply this mapping to asynchronous purchase updates delivered by the store, logging a warning when the update's response code is not `OK`.
- **Implementation**: `toInfo::nym-vpn-android/billing/src/general/java/net/nymtech/billing/Mappers.kt`
- **Implementation**: `toBillingPurchase::nym-vpn-android/billing/src/general/java/net/nymtech/billing/Mappers.kt`
- **Implementation**: `NymBilling.purchasesUpdatedListener::nym-vpn-android/billing/src/general/java/net/nymtech/billing/NymBilling.kt`

#### Scenario: NYM-VPN-SCE-00094 — Store reports an unrecognised response code
- **WHEN** a `BillingResult` carries a response code outside the enumerated Play codes
- **THEN** the resulting `billingInfo.responseCode` is `BillingCode.UNKNOWN`

#### Scenario: NYM-VPN-SCE-00095 — User cancels the purchase UI
- **WHEN** the store delivers a purchase update with response code `USER_CANCELED` and no purchases
- **THEN** `uiState` becomes a `NymPurchaseInfo` with `responseCode` `USER_CANCELED` and an empty `billingPurchase` list, and a `PurchasesUpdatedNonOk` warning is logged

#### Scenario: NYM-VPN-SCE-00096 — Store delivers a completed purchase
- **WHEN** the store delivers a purchase update with response code `OK` and one `PURCHASED` purchase
- **THEN** `uiState.billingPurchase` contains one `BillingPurchase` with `state` `PURCHASED` and the purchase's token

### Requirement: NYM-VPN-REQ-00030 — Play product details are reduced to display-ready product data
The system SHALL map a Play `ProductDetails` to a `NymProductData` whose `price` is the one-time-purchase formatted price if present, else the formatted price of the paid recurring phase, else an empty string; whose `priceAmountMicros` and `priceCurrencyCode` come from the first pricing phase with a positive price and `INFINITE_RECURRING` recurrence (falling back to the last positively priced phase); and whose `freeTrialDays` is derived from the ISO-8601 billing period (years x 365, months x 30, weeks x 7, plus days) of the first zero-priced phase among offers with a non-null `offerId`, or `null` when no such trial phase exists or the total is zero.
Zero-priced phases of offers without an `offerId` (base plans) SHALL NOT be treated as a free trial.
- **Implementation**: `NymProductData::nym-vpn-android/billing/src/general/java/net/nymtech/billing/model/NymProductData.kt`
- **Implementation**: `NymProductData.from::nym-vpn-android/billing/src/general/java/net/nymtech/billing/model/NymProductData.kt`

#### Scenario: NYM-VPN-SCE-00097 — Subscription with a one-week free trial
- **WHEN** a product's offer with a non-null `offerId` includes a phase with `priceAmountMicros == 0` and billing period `P1W` followed by a positively priced infinite-recurring phase
- **THEN** the mapped `freeTrialDays` is `7` and `price` is the recurring phase's formatted price

#### Scenario: NYM-VPN-SCE-00098 — Subscription without a trial
- **WHEN** no pricing phase has a zero price
- **THEN** the mapped `freeTrialDays` is `null`

#### Scenario: NYM-VPN-SCE-00099 — Product has no offers
- **WHEN** `subscriptionOfferDetails` is `null` and there is no one-time purchase offer
- **THEN** `price` is an empty string and `priceAmountMicros` and `priceCurrencyCode` are `null`

#### Scenario: NYM-VPN-SCE-01625 — Zero-priced phase in a base plan without offerId
- **WHEN** the only zero-priced pricing phase belongs to an offer whose `offerId` is `null`
- **THEN** the mapped `freeTrialDays` is `null`

### Requirement: NYM-VPN-REQ-00031 — App-layer billing manager isolates callers from store exceptions
The app SHALL expose a `BillingManager` interface mirroring `Billing`, implemented by the Hilt-injected `NymBillingManager`, which SHALL construct the library `Billing` once via `initBilling` using the application context, application scope, and I/O dispatcher qualifiers, SHALL forward `uiState`, `products`, `isAvailable()`, and `isReady()` directly, SHALL wrap `initialize`, `fetchSubscriptions`, `launchPurchaseFlow`, `endConnection`, `hasActiveSubscription`, and `hasRenewingSubscription` in `runCatching` so that any thrown exception is logged under the `app-billing` tag and not rethrown.
`launchPurchaseFlow(activity, productId, userId, trialEligible)` SHALL return the library's `PurchaseFlowResult`, and SHALL return `PurchaseFlowResult.Failed` carrying the exception message (or "Purchase flow failed" when the message is absent) when the underlying call throws.
`hasActiveSubscription()` and `hasRenewingSubscription()` SHALL return `Boolean?` and SHALL return `null` when the underlying call throws.
- **Implementation**: `BillingManager::nym-vpn-android/app/src/main/java/net/nymtech/nymvpn/manager/billing/BillingManager.kt`
- **Implementation**: `NymBillingManager::nym-vpn-android/app/src/main/java/net/nymtech/nymvpn/manager/billing/NymBillingManager.kt`
- **Implementation**: `NymBillingManager.initialize::nym-vpn-android/app/src/main/java/net/nymtech/nymvpn/manager/billing/NymBillingManager.kt`
- **Implementation**: `NymBillingManager.launchPurchaseFlow::nym-vpn-android/app/src/main/java/net/nymtech/nymvpn/manager/billing/NymBillingManager.kt`
- **Implementation**: `NymBillingManager.hasActiveSubscription::nym-vpn-android/app/src/main/java/net/nymtech/nymvpn/manager/billing/NymBillingManager.kt`
- **Implementation**: `NymBillingManager.hasRenewingSubscription::nym-vpn-android/app/src/main/java/net/nymtech/nymvpn/manager/billing/NymBillingManager.kt`

#### Scenario: NYM-VPN-SCE-00100 — Underlying initialize throws
- **WHEN** `NymBillingManager.initialize()` is called and the library `Billing.initialize()` throws
- **THEN** a `BillingInitializeFailed` error is logged with the exception and the call returns normally

#### Scenario: NYM-VPN-SCE-00101 — Underlying subscription check throws
- **WHEN** `NymBillingManager.hasActiveSubscription()` is called and the library call throws
- **THEN** a `BillingHasActiveSubscriptionFailed` error is logged and the manager returns `null`

#### Scenario: NYM-VPN-SCE-00102 — Purchase flow is delegated
- **WHEN** `NymBillingManager.launchPurchaseFlow(activity, "nym.yearly", userId, trialEligible)` is called on the `general` flavour
- **THEN** a `BillingPurchaseFlowRequested productId=nym.yearly trialEligible=<value>` info log is emitted, the call is forwarded unchanged to `NymBilling.launchPurchaseFlow`, and its `PurchaseFlowResult` is returned

#### Scenario: NYM-VPN-SCE-00103 — State flows are shared with view models
- **WHEN** a view model such as `PaymentViewModel` or `SelectPlanViewModel` collects `BillingManager.uiState` or `BillingManager.products`
- **THEN** it observes the very same flow instances exposed by the library `Billing`, with no additional buffering or transformation

#### Scenario: NYM-VPN-SCE-01626 — Underlying purchase flow throws
- **WHEN** `NymBillingManager.launchPurchaseFlow(...)` is called and the library call throws
- **THEN** a `BillingPurchaseFlowFailed productId=<id>` error is logged and the manager returns `PurchaseFlowResult.Failed` with the exception message, or "Purchase flow failed" if the exception has no message

#### Scenario: NYM-VPN-SCE-01627 — Underlying renewing subscription check throws
- **WHEN** `NymBillingManager.hasRenewingSubscription()` is called and the library call throws
- **THEN** a `BillingHasRenewingSubscriptionFailed` error is logged and the manager returns `null`

### Requirement: NYM-VPN-REQ-00032 — Billing contract and models are flavour-neutral
The `Billing` interface SHALL be declared in the flavour-independent `main` source set and SHALL expose `isAvailable()`, `isReady()`, `uiState: StateFlow<PurchaseInfo>`, `products: Flow<List<ProductData>>`, `initialize()`, `fetchSubscriptions()`, `suspend launchPurchaseFlow(activity, productId, userId, trialEligible): PurchaseFlowResult`, `endConnection()`, `suspend hasActiveSubscription(): Boolean?`, and `suspend hasRenewingSubscription(): Boolean?`, referencing only `main`-set model types: `PurchaseInfo` (a nullable `billingInfo` and a `billingPurchase` list), `BillingInfo` (a `BillingCode` `responseCode` and a `debugMessage` that defaults to the empty string), `BillingPurchase` (`state: PurchaseState` and `token`), `ProductData` (`id`, `name`, `price`, and nullable `freeTrialDays`, `priceAmountMicros`, `priceCurrencyCode`), `PurchaseFlowResult`, and the `ProductId` enum whose `fromId` SHALL resolve `nym.monthly` to `Monthly`, `nym.six_months` to `SixMonths`, `nym.yearly` to `Yearly`, and any other string to `null`.
- **Implementation**: `Billing::nym-vpn-android/billing/src/main/java/net/nymtech/billing/Billing.kt`
- **Implementation**: `PurchaseInfo::nym-vpn-android/billing/src/main/java/net/nymtech/billing/model/PurchaseInfo.kt`
- **Implementation**: `BillingInfo::nym-vpn-android/billing/src/main/java/net/nymtech/billing/model/BillingInfo.kt`
- **Implementation**: `BillingPurchase::nym-vpn-android/billing/src/main/java/net/nymtech/billing/model/BillingPurchase.kt`
- **Implementation**: `ProductData::nym-vpn-android/billing/src/main/java/net/nymtech/billing/model/ProductData.kt`
- **Implementation**: `ProductId::nym-vpn-android/billing/src/main/java/net/nymtech/billing/model/ProductId.kt`
- **Implementation**: `ProductId.fromId::nym-vpn-android/billing/src/main/java/net/nymtech/billing/model/ProductId.kt`
- **Implementation**: `BillingCode::nym-vpn-android/billing/src/main/java/net/nymtech/billing/model/BillingCode.kt`
- **Implementation**: `PurchaseState::nym-vpn-android/billing/src/main/java/net/nymtech/billing/model/PurchaseState.kt`

#### Scenario: NYM-VPN-SCE-00104 — Known product id is resolved
- **WHEN** `ProductId.fromId("nym.yearly")` is called
- **THEN** the result is `ProductId.Yearly`

#### Scenario: NYM-VPN-SCE-00105 — Unknown product id is resolved
- **WHEN** `ProductId.fromId("nym.weekly")` is called
- **THEN** the result is `null`

#### Scenario: NYM-VPN-SCE-00106 — Billing info omits a debug message
- **WHEN** a `BillingInfo` implementation overrides only `responseCode`
- **THEN** its `debugMessage` is the empty string

#### Scenario: NYM-VPN-SCE-01628 — Six-month product id is resolved
- **WHEN** `ProductId.fromId("nym.six_months")` is called
- **THEN** the result is `ProductId.SixMonths`
