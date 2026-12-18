# onboarding

## Purpose

The `onboarding` domain is the first-run introduction shown to new users of the Nym VPN client on two platforms. On desktop (`nym-vpn-app`) it is a three-slide Embla carousel (`welcome`, `network`, `around`) reachable at `/hideout/onboarding`, with a dVPN/mixnet variant toggle on the network slide and a "Get started" card that navigates to the welcome route. On Android it is a Compose `HorizontalPager` over the `OnboardingPage` enum (`WELCOME`, `MODES`, `AROUND`, `PLAN`), backed by `OnboardingViewModel`, which optionally initialises Google Play billing to display plan pricing and persists an onboarding-completed flag through `SettingsRepository` when the user finishes. Both platforms share the same interaction contract: previous/next arrow controls that hide at the ends, a dot indicator that reflects the current page, and a tagline that is only shown on the network/modes page and depends on the selected variant.

## Requirements

### Requirement: NYM-VPN-REQ-00250 — Desktop onboarding is a fixed three-slide carousel
The desktop `Onboarding` screen SHALL render exactly three slides in order — `welcome`, `network`, `around` — inside an Embla carousel configured with `duration: 20`, SHALL start on the first slide, and SHALL animate the whole screen in from `opacity: 0, x: -1rem` to `opacity: 1, x: 0` over 0.2 seconds on mount.
- **Implementation**: `Onboarding::nym-vpn-app/src/screens/Onboarding/Onboarding.tsx`

#### Scenario: NYM-VPN-SCE-00866 — Screen is opened
- **WHEN** the router renders the `Onboarding` component at `routes.onboarding` (`/hideout/onboarding`)
- **THEN** the `welcome` slide is selected (`selectedIndex` is 0) and the slides are laid out as `welcome`, `network`, `around` in a single horizontal track

#### Scenario: NYM-VPN-SCE-00867 — Slides content
- **WHEN** the carousel is rendered
- **THEN** the `welcome` slide shows the `Welcome` component, the `network` slide shows `Network` bound to the current `NetworkVariant`, and the `around` slide shows `Around`

### Requirement: NYM-VPN-REQ-00251 — Desktop carousel navigation is driven by the Embla API
The system SHALL expose `selectedIndex`, `scrollSnaps`, and `onDotButtonClick` through the `useDotButton` hook, SHALL populate `scrollSnaps` from `emblaApi.scrollSnapList()` on init and `reInit`, SHALL update `selectedIndex` from `emblaApi.selectedScrollSnap()` on `select` and `reInit`, and SHALL move the carousel via `emblaApi.scrollTo(index)`, `scrollPrev()`, or `scrollNext()` for dot, previous, and next controls respectively.
- **Implementation**: `useDotButton::nym-vpn-app/src/screens/Onboarding/CarouselDotButton.tsx`

#### Scenario: NYM-VPN-SCE-00868 — Embla API is not yet available
- **WHEN** `useDotButton` is called with `emblaApi` undefined
- **THEN** `selectedIndex` is 0, `scrollSnaps` is empty, and calling `onDotButtonClick` is a no-op

#### Scenario: NYM-VPN-SCE-00869 — User clicks a dot indicator
- **WHEN** the dot at position `n` is clicked
- **THEN** `emblaApi.scrollTo(n)` is invoked and, once Embla emits `select`, `selectedIndex` becomes `n`

#### Scenario: NYM-VPN-SCE-00870 — Carousel re-initialises
- **WHEN** Embla emits `reInit`
- **THEN** `scrollSnaps` is recomputed from `scrollSnapList()` and `selectedIndex` is refreshed from `selectedScrollSnap()`

### Requirement: NYM-VPN-REQ-00252 — Previous and next controls hide at the carousel bounds
On both platforms the system SHALL render a previous control on the left and a next control on the right of the dot indicator, SHALL hide (desktop: `invisible`; Android: replaced by a 40dp `Spacer`) the previous control when the current page is the first page, and SHALL hide the next control when the current page is the last page, so the indicator row keeps its layout.
- **Implementation**: `OnboardingNavRow::nym-vpn-android/app/src/main/java/net/nymtech/nymvpn/ui/screens/onboarding/OnboardingScreen.kt`
- **Implementation**: `ArrowButton::nym-vpn-app/src/screens/Onboarding/Onboarding.tsx`

#### Scenario: NYM-VPN-SCE-00871 — First page is shown
- **WHEN** the current page index is 0
- **THEN** the previous control is not visible and the next control is visible

#### Scenario: NYM-VPN-SCE-00872 — Last page is shown
- **WHEN** the current page index equals `pageCount - 1` and `pageCount > 1`
- **THEN** the next control is not visible and the previous control is visible

#### Scenario: NYM-VPN-SCE-00873 — Middle page is shown
- **WHEN** the current page index is strictly between 0 and `pageCount - 1`
- **THEN** both controls are visible and activating them moves one page backward or forward (Android uses `pagerState.animateScrollToPage`)

### Requirement: NYM-VPN-REQ-00253 — Dot indicator reflects the current page
The system SHALL render one dot per page, SHALL mark the dot for the current page as selected (desktop: `aria-current` true and a white background; Android: via `PagerIndicator(pageCount, currentPage)`), and on desktop SHALL label each dot with its 1-based index for accessibility.
- **Implementation**: `useDotButton::nym-vpn-app/src/screens/Onboarding/CarouselDotButton.tsx`
- **Implementation**: `Onboarding::nym-vpn-app/src/screens/Onboarding/Onboarding.tsx`

#### Scenario: NYM-VPN-SCE-00874 — Current page changes
- **WHEN** the carousel or pager settles on page `n`
- **THEN** only the dot at index `n` is rendered in the selected state

#### Scenario: NYM-VPN-SCE-00875 — Desktop dot accessibility
- **WHEN** the desktop dots are rendered for three slides
- **THEN** their `aria-label` values are `"1"`, `"2"`, and `"3"` and exactly one has `aria-current` set to true

### Requirement: NYM-VPN-REQ-00254 — Network variant selection is a two-option toggle
The desktop `VariantToggle` SHALL render a Headless UI `RadioGroup` with exactly two options, `dvpn` (with `GatewayFastIcon`) and `mixnet` (with `MixnetMark`), SHALL default the owning screen's selection to `dvpn`, SHALL animate a shared `onboarding-variant-pill` layout element behind the checked option over 0.3 seconds, and SHALL only be shown while the `network` slide is selected. The Android screen SHALL hold the equivalent selection as `ConnectMode`, defaulting to `ConnectMode.FAST`, and pass it to `OnboardingPageContent` together with an `onSelectedModeChange` callback.
- **Implementation**: `VariantToggle::nym-vpn-app/src/screens/Onboarding/VariantToggle.tsx`
- **Implementation**: `NetworkVariant::nym-vpn-app/src/screens/Onboarding/VariantToggle.tsx`

#### Scenario: NYM-VPN-SCE-00876 — Toggle visibility follows the slide
- **WHEN** the desktop carousel is on the `welcome` or `around` slide
- **THEN** the `VariantToggle` is not rendered; it appears only when `selectedIndex` points to the `network` slide

#### Scenario: NYM-VPN-SCE-00877 — User picks mixnet
- **WHEN** the `mixnet` radio option is chosen
- **THEN** `onChange('mixnet')` is called, the pill moves behind the mixnet option, and the `Network` slide re-renders with `variant="mixnet"`

#### Scenario: NYM-VPN-SCE-00878 — Selection persists across slides
- **WHEN** the user selects `mixnet`, navigates to `around`, and returns to `network`
- **THEN** the toggle still shows `mixnet` checked, because the selection is held in the screen's state rather than the toggle

### Requirement: NYM-VPN-REQ-00255 — Tagline is shown only on the network page and depends on the selected variant
The system SHALL display a tagline in the bottom card only when the current page is the network/modes page, choosing the text by variant (desktop: `network.<variant>.tagline` from the `onboarding` translation namespace; Android: `R.string.onboarding_modes_tagline_mixnet` when `selectedMode == ConnectMode.MIXNET`, otherwise `R.string.onboarding_modes_tagline_dvpn`), and SHALL render an empty/null tagline on every other page.
- **Implementation**: `OnboardingScreen::nym-vpn-android/app/src/main/java/net/nymtech/nymvpn/ui/screens/onboarding/OnboardingScreen.kt`
- **Implementation**: `Onboarding::nym-vpn-app/src/screens/Onboarding/Onboarding.tsx`

#### Scenario: NYM-VPN-SCE-00879 — Network page with dVPN selected
- **WHEN** the current page is `network` (desktop) or `OnboardingPage.MODES` (Android) and the variant is dVPN/`FAST`
- **THEN** the dVPN tagline string is shown under the logo in the bottom card

#### Scenario: NYM-VPN-SCE-00880 — Network page with mixnet selected
- **WHEN** the current page is the network/modes page and the variant is `mixnet`/`ConnectMode.MIXNET`
- **THEN** the mixnet tagline string is shown

#### Scenario: NYM-VPN-SCE-00881 — Any other page
- **WHEN** the current page is not the network/modes page
- **THEN** the desktop tagline is the empty string (the 5-unit-high paragraph is still reserved) and the Android `tagline` passed to `OnboardingBottomCard` is `null`

### Requirement: NYM-VPN-REQ-00256 — Completing or closing onboarding navigates out of the flow
On desktop the system SHALL navigate to `routes.root` (`/home`) when the close button is pressed and to `routes.welcome` when "Get started" is pressed, using `useAnimatedNavigate`, without recording any completion state. On Android the system SHALL, when "Get started" is pressed, first call `OnboardingViewModel.onOnboardingCompleted()` — which persists `SettingsRepository.setOnboardingCompleted(true)` — and then navigate to `Route.Main()` with `navigateAndForget` so the onboarding screen is removed from the back stack.
- **Implementation**: `OnboardingViewModel.onOnboardingCompleted::nym-vpn-android/app/src/main/java/net/nymtech/nymvpn/ui/screens/onboarding/OnboardingViewModel.kt`
- **Implementation**: `OnboardingScreen::nym-vpn-android/app/src/main/java/net/nymtech/nymvpn/ui/screens/onboarding/OnboardingScreen.kt`
- **Implementation**: `Onboarding::nym-vpn-app/src/screens/Onboarding/Onboarding.tsx`

#### Scenario: NYM-VPN-SCE-00882 — Desktop close button
- **WHEN** the top-right close `ButtonIconNew` is clicked on any slide
- **THEN** the app navigates to `/home` and no persistent flag is written

#### Scenario: NYM-VPN-SCE-00883 — Desktop Get started
- **WHEN** the "Get started" `Button` in the `InteractiveCard` is clicked
- **THEN** the app navigates to `routes.welcome`

#### Scenario: NYM-VPN-SCE-00884 — Android Get started
- **WHEN** `OnboardingBottomCard.onGetStartedClick` fires
- **THEN** `setOnboardingCompleted(true)` completes before `navigateAndForget(Route.Main())` is called, in a single coroutine on the composable's scope

### Requirement: NYM-VPN-REQ-00257 — Android onboarding resolves plan pricing from Play products and trial eligibility
On initialisation the `OnboardingViewModel` SHALL call `trialEligibilityRepository.refresh(viewModelScope)`, then concurrently await `billingManager.awaitProducts` with a timeout of 5 seconds and the first `TrialEligibility.Resolved` emitted by `trialEligibilityRepository.state`. Once both have resolved it SHALL set `planPricing` exactly once to `OnboardingPlanPricing.resolve(products, eligibility.eligible)`.
`awaitProducts` SHALL return an empty list at once when `isPlayBillingSupported()` is false, that is when `isAvailable()` is false or `BuildConfig.APPLICATION_ID` differs from `Constants.APP_ID`. Otherwise it SHALL call `initialize()`, wait for a `uiState` in which `isReady()` is true, call `fetchSubscriptions()` and return the first `products` emission, or an empty list when the timeout expires.
It SHALL expose `planPricing` as a `StateFlow<OnboardingPlanPricing?>` backed by a `MutableStateFlow` whose initial value is `null`. The value SHALL remain `null` until pricing and eligibility have resolved.
- **Implementation**: `OnboardingViewModel::nym-vpn-android/app/src/main/java/net/nymtech/nymvpn/ui/screens/onboarding/OnboardingViewModel.kt`
- **Implementation**: `awaitProducts::nym-vpn-android/app/src/main/java/net/nymtech/nymvpn/manager/billing/BillingProducts.kt`
- **Implementation**: `isPlayBillingSupported::nym-vpn-android/app/src/main/java/net/nymtech/nymvpn/manager/billing/BillingProducts.kt`

#### Scenario: NYM-VPN-SCE-01648 — Pricing pending until products and eligibility resolve
- **WHEN** the `OnboardingViewModel` has been created and either `awaitProducts` has not returned or `trialEligibilityRepository.state` has not yet emitted a `TrialEligibility.Resolved`
- **THEN** `planPricing` is `null`

#### Scenario: NYM-VPN-SCE-01649 — Pricing resolved once
- **WHEN** `awaitProducts(5.seconds)` returns and `trialEligibilityRepository.state` emits a `TrialEligibility.Resolved`
- **THEN** `planPricing` is set once to `OnboardingPlanPricing.resolve(products, eligibility.eligible)`

#### Scenario: NYM-VPN-SCE-00885 — Billing unavailable or non-Play build
- **WHEN** `billingManager.isAvailable()` is false or the application id differs from `Constants.APP_ID`
- **THEN** `awaitProducts` returns an empty list without calling `initialize()` or `fetchSubscriptions()`, and once eligibility resolves `planPricing` is set to `OnboardingPlanPricing.FALLBACK`

#### Scenario: NYM-VPN-SCE-00886 — Billing becomes ready
- **WHEN** Play billing is supported and `uiState` reaches a state in which `isReady()` is true within the timeout
- **THEN** `fetchSubscriptions()` is called once, and the first `products` emission is the product list that `planPricing` is resolved from

#### Scenario: NYM-VPN-SCE-00887 — Pricing shown on the plan page
- **WHEN** `OnboardingScreen` collects a non-null `planPricing` and the pager is on `OnboardingPage.PLAN`
- **THEN** the pricing is passed to `OnboardingPageContent` and a `PlanGlowBackground` of four radial `GlowCircle`s (peak alpha 0.5, primary colour) is drawn behind the pager

#### Scenario: NYM-VPN-SCE-00888 — Pricing unavailable on the plan page
- **WHEN** the pager is on `OnboardingPage.PLAN` and the collected `planPricing` is `null`
- **THEN** `PlanPage` reserves the subtitle space with an invisible copy built from `OnboardingPlanPricing.FALLBACK`, shows no pricing text and exposes no semantics for it, and fades the subtitle in when `planPricing` becomes non-null

### Requirement: NYM-VPN-REQ-00258 — Android pager renders the OnboardingPage sequence
The Android `OnboardingScreen` SHALL default its page list to `OnboardingPage.entries` in enum order (`WELCOME`, `MODES`, `AROUND`, `PLAN`), SHALL start on page 0, SHALL render each page through `OnboardingPageContent`, and SHALL accept an alternative `pages` list (as used by `PreviewOnboardingPlanSlide` with `listOf(OnboardingPage.PLAN)`) so the nav row, indicator, and glow background all derive from that list's size and contents.
- **Implementation**: `OnboardingScreen::nym-vpn-android/app/src/main/java/net/nymtech/nymvpn/ui/screens/onboarding/OnboardingScreen.kt`
- **Implementation**: `PlanGlowBackground::nym-vpn-android/app/src/main/java/net/nymtech/nymvpn/ui/screens/onboarding/OnboardingScreen.kt`
- **Implementation**: `GlowCircle::nym-vpn-android/app/src/main/java/net/nymtech/nymvpn/ui/screens/onboarding/OnboardingScreen.kt`

#### Scenario: NYM-VPN-SCE-00889 — Default launch
- **WHEN** `OnboardingScreen` is composed without a `pages` argument
- **THEN** the pager has four pages, `WELCOME` is shown first, and the `PlanGlowBackground` is absent

#### Scenario: NYM-VPN-SCE-00890 — Single-page preview
- **WHEN** `pages` is `listOf(OnboardingPage.PLAN)`
- **THEN** the pager has one page, both arrow controls are hidden, the indicator shows one dot, and `PlanGlowBackground` is drawn

### Requirement: NYM-VPN-REQ-00259 — Welcome slide noise line is a deterministic looping SVG animation
The desktop `NoiseLine` component SHALL render a 514x39 SVG marked `aria-hidden` containing five `<g class="noise-line-state">` groups, each a run of rects 13 units high placed in one of three vertical slots, and SHALL stagger the groups' `animationDelay` by 0.2 seconds per state index so that the CSS `.noise-line-state` animation shows exactly one state at a time across a 1 second loop.
- **Implementation**: `NoiseLine::nym-vpn-app/src/screens/Onboarding/NoiseLine.tsx`

#### Scenario: NYM-VPN-SCE-00891 — Component is rendered
- **WHEN** `NoiseLine` mounts inside the `Welcome` slide
- **THEN** five state groups exist with `animationDelay` values `0s`, `0.2s`, `0.4s`, `0.6s`, and `0.8s`

#### Scenario: NYM-VPN-SCE-00892 — Assistive technology
- **WHEN** a screen reader traverses the welcome slide
- **THEN** the noise line SVG is skipped because it carries `aria-hidden="true"` and no text content

#### Scenario: NYM-VPN-SCE-00893 — Reduced motion preference
- **WHEN** the viewer's `prefers-reduced-motion` media query is `reduce`
- **THEN** the `.noise-line-state` animation is set to `none` and only the first state group is shown at `opacity: 1`, so the noise line renders as a static frame
