# nym-vpn-apple

## Purpose

The `nym-vpn-apple` domain is the native Apple client for Nym VPN. It comprises three executables built from one Xcode workspace: the iOS app (`NymVPN`), the macOS app (`NymVPNDaemon`, which also hosts a menu bar item and drives the `nym-vpnd` daemon over gRPC), and the `NymMixnetTunnel` network extension that runs the Rust `NymVPNLib` UniFFI library inside an `NEPacketTunnelProvider`. The domain also carries the Swift package manifests, Xcode schemes, fastlane lanes, Maestro UI flows, and the `Makefile` that produces the `NymVPNLib` xcframework from `nym-vpn-core/crates/nym-vpn-lib-uniffi`. Feature code lives in the `Home`, `Services`, `ServicesIOS`, `ServicesMacOS`, `ServicesMutual`, `Settings`, `Theme`, and `UIComponents` packages; this spec covers the app entry points, the tunnel extension, and the contracts between them.

## Requirements

### Requirement: NYM-VPN-REQ-00177 — The tunnel extension bootstraps file logging in init and configures the core logger at tunnel start
The `NymMixnetTunnel` extension SHALL, in `PacketTunnelProvider.init`, create a `TunnelActor` and bootstrap `swift-log` with a `FileLogHandler` targeting the `.tunnel` log file. In `DEBUG` builds the handler SHALL additionally multiplex to `OSLogHandler`.
In `startTunnel`, after the mixnet tunnel configuration has been obtained and before the VPN service is set up, the extension SHALL call `initLogger` from `NymVPNLib` with the path of the `.library` log file and with `sentryMonitoring` set to the configuration's `isErrorReportingEnabled`. If the tunnel configuration cannot be obtained, the extension SHALL NOT call `initLogger`.
The log level passed to `initLogger` SHALL be `.debug` when the app is running from a TestFlight sandbox receipt or the app-group `UserDefaults` key `isDebugLogsOn` is true, and `.info` otherwise.
- **Implementation**: `PacketTunnelProvider::nym-vpn-apple/NymMixnetTunnel/PacketTunnelProvider.swift`
- **Implementation**: `PacketTunnelProvider.configureLogger::nym-vpn-apple/NymMixnetTunnel/PacketTunnelProvider.swift`
- **Implementation**: `PacketTunnelProvider.startTunnel::nym-vpn-apple/NymMixnetTunnel/PacketTunnelProvider.swift`

#### Scenario: NYM-VPN-SCE-00607 — Debug logging is requested through the app group
- **WHEN** the extension starts a tunnel whose configuration has `isErrorReportingEnabled == true` and `UserDefaults(suiteName: Constants.groupID)` has `isDebugLogsOn == true`
- **THEN** `initLogger` is called with `logLevel: .debug` and `sentryMonitoring: true`

#### Scenario: NYM-VPN-SCE-00608 — Release build without TestFlight receipt
- **WHEN** the extension starts a tunnel in a non-DEBUG build with no `sandboxReceipt` and `isDebugLogsOn` unset
- **THEN** `initLogger` is called with `logLevel: .info` and the only log handler is the `.tunnel` `FileLogHandler`

#### Scenario: NYM-VPN-SCE-01637 — Error reporting disabled by the user
- **WHEN** the extension starts a tunnel whose configuration has `isErrorReportingEnabled == false`
- **THEN** `initLogger` is called with `sentryMonitoring: false` and the `.library` log file path

### Requirement: NYM-VPN-REQ-00178 — Starting the tunnel requires a saved mixnet configuration and a running service
`PacketTunnelProvider.startTunnel` SHALL attach itself to the `TunnelActor`, read `protocolConfiguration` as an `NETunnelProviderProtocol` and convert it with `asMixnetConfig()`, and SHALL throw `PacketTunnelProviderError.invalidSavedConfiguration` when either step fails. On success it SHALL configure the logger with `configureLogger(isErrorReportingEnabled: mixnetConfig.isErrorReportingEnabled)`, derive a `VpnConfig` via `mixnetConfig.asVpnConfig(tunProvider: self)` (any error propagating unchanged), call `ConfigurationManager.shared.setup()`, create a `NymVpnService` with that `VpnConfig`, the manager's `networkEnv` (falling back to `.newWithMainnetFallback()`), and the provider as event listener, and store it in the `TunnelActor` via `setVpnService`. It SHALL then run the gateway-independence pre-flight, send `connectTunnel` through the actor's command sender (`tunnelActor.withCommandSender`), and wait via `TunnelActor.waitUntilStarted()`.
- **Implementation**: `PacketTunnelProvider.startTunnel::nym-vpn-apple/NymMixnetTunnel/PacketTunnelProvider.swift`
- **Implementation**: `PacketTunnelProvider.setup::nym-vpn-apple/NymMixnetTunnel/PacketTunnelProvider.swift`
- **Implementation**: `PacketTunnelProvider.configureLogger::nym-vpn-apple/NymMixnetTunnel/PacketTunnelProvider.swift`
- **Implementation**: `TunnelActor.waitUntilStarted::nym-vpn-apple/NymMixnetTunnel/TunnelActor.swift`
- **Implementation**: `TunnelActor.setVpnService::nym-vpn-apple/NymMixnetTunnel/TunnelActor.swift`
- **Implementation**: `TunnelActor.withCommandSender::nym-vpn-apple/NymMixnetTunnel/TunnelActor.swift`

#### Scenario: NYM-VPN-SCE-00609 — Protocol configuration cannot be decoded
- **WHEN** `protocolConfiguration` is not an `NETunnelProviderProtocol` or `asMixnetConfig()` returns nil
- **THEN** `startTunnel` logs "Failed to obtain tunnel configuration" and throws `PacketTunnelProviderError.invalidSavedConfiguration` without creating a service

#### Scenario: NYM-VPN-SCE-00610 — Tunnel reaches connected state
- **WHEN** the service emits `.newState(.connected)` after `connectTunnel`
- **THEN** `waitUntilStarted()` returns and `startTunnel` completes successfully

#### Scenario: NYM-VPN-SCE-00611 — Library reports offline without reconnect
- **WHEN** the tunnel state becomes `.offline(reconnect: false)` while `waitUntilStarted()` is pending
- **THEN** `waitUntilStarted()` throws `ErrorReason(.offline).nsError` and `startTunnel` fails

#### Scenario: NYM-VPN-SCE-00612 — Error state during start
- **WHEN** the tunnel state becomes `.error(reason)` while `waitUntilStarted()` is pending
- **THEN** `waitUntilStarted()` ignores the state and keeps waiting for a terminal `.connected` or `.disconnected` state

### Requirement: NYM-VPN-REQ-00179 — The gateway-independence pre-flight can suspend connection until the user consents
Before connecting, `PacketTunnelProvider.ensureGatewayIndependenceAllowsConnect` SHALL, through `TunnelActor.withCommandSender`, enable gateway independence on the command sender and query `getTentativeGateways()`. If the result is not `.needsRelaxedIndependenceCriteria` it SHALL return immediately. If it is and server-family reminders are disabled, it SHALL disable gateway independence and return. If reminders are enabled, it SHALL publish an `.error(.needsRelaxedIndependenceCriteria)` state through the actor and suspend on `TunnelActor.awaitRelaxConsent()` until the app resumes or cancels it. It SHALL then clear the error with `TunnelActor.clearError()`, which sets an error `tunnelState` back to nil.
- **Implementation**: `PacketTunnelProvider.ensureGatewayIndependenceAllowsConnect::nym-vpn-apple/NymMixnetTunnel/PacketTunnelProvider.swift`
- **Implementation**: `TunnelActor.reportNeedsRelaxedIndependence::nym-vpn-apple/NymMixnetTunnel/TunnelActor.swift`
- **Implementation**: `TunnelActor.awaitRelaxConsent::nym-vpn-apple/NymMixnetTunnel/TunnelActor.swift`
- **Implementation**: `TunnelActor.resumeRelaxConsent::nym-vpn-apple/NymMixnetTunnel/TunnelActor.swift`
- **Implementation**: `TunnelActor.cancelRelaxConsent::nym-vpn-apple/NymMixnetTunnel/TunnelActor.swift`
- **Implementation**: `TunnelActor.withCommandSender::nym-vpn-apple/NymMixnetTunnel/TunnelActor.swift`
- **Implementation**: `TunnelActor.clearError::nym-vpn-apple/NymMixnetTunnel/TunnelActor.swift`

#### Scenario: NYM-VPN-SCE-00613 — Strict criteria are satisfiable
- **WHEN** `getTentativeGateways()` returns anything other than `.needsRelaxedIndependenceCriteria`
- **THEN** gateway independence stays enabled and `startTunnel` proceeds to `connectTunnel`

#### Scenario: NYM-VPN-SCE-00614 — Relaxed criteria needed and reminders disabled
- **WHEN** `getTentativeGateways()` returns `.needsRelaxedIndependenceCriteria` and `isServerFamilyRemindersEnabled` is false
- **THEN** `setEnableGatewayIndependence(false)` is sent and the connection proceeds without user interaction

#### Scenario: NYM-VPN-SCE-00615 — Relaxed criteria needed and reminders enabled
- **WHEN** `getTentativeGateways()` returns `.needsRelaxedIndependenceCriteria` and reminders are enabled
- **THEN** the actor sets `tunnelState` to `.error(.needsRelaxedIndependenceCriteria)`, `startTunnel` stays suspended until `resumeRelaxConsent()` releases it, and afterwards `clearError()` sets `tunnelState` back to nil

#### Scenario: NYM-VPN-SCE-00616 — Tunnel is stopped while waiting for consent
- **WHEN** `stopTunnel` runs while `awaitRelaxConsent()` is pending
- **THEN** `cancelRelaxConsent()` resumes the continuation with `CancellationError`, so `startTunnel` unwinds instead of calling `connectTunnel`

### Requirement: NYM-VPN-REQ-00180 — Stopping the tunnel shuts the service down and detaches the provider
`PacketTunnelProvider.stopTunnel` SHALL cancel any pending relax-consent wait, and clear the actor's error state only when the stop reason is `.userInitiated`. Clearing the error state resets `tunnelState` to nil if it is `.error`. It SHALL then call `TunnelActor.shutdownVpnService()` and detach the provider from the actor. `shutdownVpnService()` calls `shutdownAndWait()` on the `NymVpnService` and releases both the service and its command sender held by the actor.
- **Implementation**: `PacketTunnelProvider.stopTunnel::nym-vpn-apple/NymMixnetTunnel/PacketTunnelProvider.swift`
- **Implementation**: `TunnelActor.clearError::nym-vpn-apple/NymMixnetTunnel/TunnelActor.swift`
- **Implementation**: `TunnelActor.setTunnelProvider::nym-vpn-apple/NymMixnetTunnel/TunnelActor.swift`
- **Implementation**: `TunnelActor.shutdownVpnService::nym-vpn-apple/NymMixnetTunnel/TunnelActor.swift`

#### Scenario: NYM-VPN-SCE-00617 — User disconnects
- **WHEN** `stopTunnel(with: .userInitiated)` is called
- **THEN** an `.error` `tunnelState` is reset to nil, the service is shut down, and the actor's `vpnService` and `commandSender` become nil

#### Scenario: NYM-VPN-SCE-00618 — System stops the tunnel after an error
- **WHEN** `stopTunnel` is called with a reason other than `.userInitiated`
- **THEN** the service is shut down and the provider is detached, but the `.error` `tunnelState` is kept for the app to read

### Requirement: NYM-VPN-REQ-00181 — App messages are JSON-encoded commands answered only for status
`PacketTunnelProvider.handleAppMessage` SHALL decode the payload as a `TunnelProviderMessage` and return nil for undecodable data. For `.status` it SHALL return a `TunnelStateResponse` built from the current tunnel state and JSON-encoded with ISO-8601 dates, and it SHALL return nil when there is no tunnel state. For every setter message it SHALL forward the value to the `NymVpnServiceCommandSender` through `tunnelActor.withCommandSender`, log and swallow any thrown error, and return nil. `.setFrontingModeEnabled(true)` SHALL map to fronting mode `.always` and `false` to `.onRetry`. `.setGatewayIndependence(false)` SHALL additionally wait 1.2 seconds, then resume a pending pre-flight if one exists, otherwise clear the error and send `connectTunnel`.
- **Implementation**: `PacketTunnelProvider.handleAppMessage::nym-vpn-apple/NymMixnetTunnel/PacketTunneProvider+Messaging.swift`
- **Implementation**: `PacketTunnelProvider.runCommand::nym-vpn-apple/NymMixnetTunnel/PacketTunneProvider+Messaging.swift`
- **Implementation**: `PacketTunnelProvider.handleStatusMessage::nym-vpn-apple/NymMixnetTunnel/PacketTunneProvider+Messaging.swift`

#### Scenario: NYM-VPN-SCE-00619 — Undecodable message
- **WHEN** `handleAppMessage` receives bytes that do not decode as `TunnelProviderMessage`
- **THEN** it returns nil and sends no command

#### Scenario: NYM-VPN-SCE-00620 — Custom DNS is set
- **WHEN** the message is `.setCustomDns(["1.1.1.1"])`
- **THEN** `commandSender.setCustomDns(dnsServers: [DnsServer](plainDnsAddresses: ["1.1.1.1"]))` is invoked and the reply is nil

#### Scenario: NYM-VPN-SCE-00621 — Command fails
- **WHEN** a forwarded command throws
- **THEN** the error is logged as "Tunnel command failed" and the message handler still returns nil

#### Scenario: NYM-VPN-SCE-00622 — User accepts relaxed gateway independence during pre-flight
- **WHEN** `.setGatewayIndependence(false)` arrives while `awaitRelaxConsent()` is suspended
- **THEN** independence is disabled on the command sender, the handler sleeps 1.2 s, and `resumeRelaxConsent()` returns true so `startTunnel` continues to `connectTunnel`

#### Scenario: NYM-VPN-SCE-00623 — User accepts relaxed gateway independence after the library errored
- **WHEN** `.setGatewayIndependence(false)` arrives and no pre-flight wait is pending
- **THEN** `resumeRelaxConsent()` returns false, `TunnelActor.clearError()` resets an `.error` `tunnelState` to `nil`, and `connectTunnel` is sent explicitly

#### Scenario: NYM-VPN-SCE-01638 — Status is requested
- **WHEN** the message is `.status` and the tunnel actor has a tunnel state
- **THEN** the reply is the `TunnelStateResponse` for that state, JSON-encoded with ISO-8601 dates

### Requirement: NYM-VPN-REQ-00182 — Status responses project library tunnel state onto the shared TunnelStatus model
The status reply SHALL be nil when the actor has no `tunnelState`. Otherwise `TunnelStatus(from:)` SHALL map `.disconnected` and `.error` to `.disconnected`, `.connecting` to `.connecting`, `.connected` to `.connected`, `.disconnecting` to `.disconnecting`, and `.offline(reconnect:)` to `.offlineReconnect` or `.offline`. The response SHALL carry `retryAttempt`, `tunnelConnectingState`, and `connectionInfoData` while connecting; `connectionInfoData` (entry and exit gateway ids plus tunnel type) while connected; `afterDisconnectAction` while disconnecting (`.reconnect` and `.offline` mapped, `.nothing` and `.error` dropped); and the actor's `lastError` in every case.
- **Implementation**: `PacketTunnelProvider.handleStatusMessage::nym-vpn-apple/NymMixnetTunnel/PacketTunneProvider+Messaging.swift`
- **Implementation**: `TunnelStatus.init::nym-vpn-apple/NymMixnetTunnel/TunnelStatus+Extensions.swift`
- **Implementation**: `AfterDisconnectAction.convert::nym-vpn-apple/NymMixnetTunnel/PacketTunneProvider+Messaging.swift`
- **Implementation**: `TunnelConnectingState.init::nym-vpn-apple/NymMixnetTunnel/PacketTunneProvider+Messaging.swift`

#### Scenario: NYM-VPN-SCE-00624 — Status requested while connecting
- **WHEN** the state is `.connecting(retryAttempt: 2, state: .selectingGateways, tunnelType: .wireguard, connectionData: data)`
- **THEN** the response has `status: .connecting`, `retryAttempt: 2`, `tunnelConnectingState: .selectingGateways`, and `connectionInfoData.tunnelType == .wireguard`

#### Scenario: NYM-VPN-SCE-00625 — Status requested in error state
- **WHEN** the state is `.error(reason)`
- **THEN** the response has `status: .disconnected` and `lastError` equal to `ErrorReason(with: reason)`

#### Scenario: NYM-VPN-SCE-00626 — Status requested while disconnecting for reconnect
- **WHEN** the state is `.disconnecting(afterDisconnect: .reconnect)`
- **THEN** the response has `status: .disconnecting`, `afterDisconnectAction: .reconnect`, and nil `connectionInfoData`

#### Scenario: NYM-VPN-SCE-00627 — Status requested before any state was published
- **WHEN** the actor's `tunnelState` is nil
- **THEN** `handleAppMessage(.status)` returns nil

### Requirement: NYM-VPN-REQ-00183 — The tunnel actor serialises library events and drives NEPacketTunnelProvider reassertion
`TunnelActor` SHALL consume `TunnelEvent.newState` values from an `AsyncStream` fed by `onEvent`. It SHALL set `tunnelProvider.reasserting = true` on `.connecting` and `false` on `.connected` only after the first `.connected` state (`canReassert`). On `.error(reason)` it SHALL, when `canReassert` is set and the reason is not `.needsRelaxedIndependenceCriteria`, call `cancelTunnelWithError(PacketTunnelProviderError.errorState)`, and SHALL publish the error by setting `tunnelState` to `.error(reason)`. On `.disconnecting(.error)` it SHALL schedule the disconnect notification via `NotificationMessages`.
- **Implementation**: `TunnelActor::nym-vpn-apple/NymMixnetTunnel/TunnelActor.swift`
- **Implementation**: `TunnelActor.setCurrentState::nym-vpn-apple/NymMixnetTunnel/TunnelActor.swift`
- **Implementation**: `PacketTunnelProvider.onEvent::nym-vpn-apple/NymMixnetTunnel/PacketTunnelProvider+TunnelStatusListener.swift`

#### Scenario: NYM-VPN-SCE-00628 — Reconnect after an established connection
- **WHEN** the tunnel was previously `.connected` and a `.connecting` state arrives
- **THEN** the provider's `reasserting` flag is set to true, and cleared again when `.connected` arrives

#### Scenario: NYM-VPN-SCE-00629 — Connecting before the first connection
- **WHEN** `.connecting` arrives and no `.connected` state has been seen yet
- **THEN** `reasserting` is not touched

#### Scenario: NYM-VPN-SCE-00630 — Library error after connection
- **WHEN** `.error(reason)` arrives with `canReassert == true` and `reason != .needsRelaxedIndependenceCriteria`
- **THEN** `cancelTunnelWithError(PacketTunnelProviderError.errorState)` is called and `tunnelState` is `.error(reason)`

#### Scenario: NYM-VPN-SCE-00631 — Disconnecting because of an error
- **WHEN** `.disconnecting(afterDisconnect: .error)` arrives
- **THEN** `NotificationMessages.scheduleDisconnectNotification()` is awaited before the state is published

### Requirement: NYM-VPN-REQ-00184 — Library network settings are converted to NetworkExtension settings
`TunnelNetworkSettings.asPacketTunnelNetworkSettings()` SHALL produce an `NEPacketTunnelNetworkSettings` with the tunnel remote address, MTU, DNS settings (servers, search domains, match domains), and IPv4/IPv6 settings. Addresses SHALL be parsed with `IPAddressRange`; IPv4 entries yield address plus subnet mask and IPv6 entries yield address plus prefix length, and entries of the wrong family SHALL be dropped. `.default` routes SHALL map to `NEIPv4Route.default()` / `NEIPv6Route.default()` and `.specific` routes SHALL carry destination, mask or prefix, and gateway; both `includedRoutes` and `excludedRoutes` SHALL be converted this way. `PacketTunnelProvider.setTunnelNetworkSettings(tunnelSettings:)` SHALL apply the result and wrap any failure with `VpnErrorUniFFIBoundary.vpnError(from:)`.
- **Implementation**: `TunnelNetworkSettings.asPacketTunnelNetworkSettings::nym-vpn-apple/NymMixnetTunnel/TunnelSettingsConversions.swift`
- **Implementation**: `Ipv4Settings.asNEIPv4Settings::nym-vpn-apple/NymMixnetTunnel/TunnelSettingsConversions.swift`
- **Implementation**: `Ipv6Settings.asNEIPv6Settings::nym-vpn-apple/NymMixnetTunnel/TunnelSettingsConversions.swift`
- **Implementation**: `Ipv4Route.asNEIPv4Route::nym-vpn-apple/NymMixnetTunnel/TunnelSettingsConversions.swift`
- **Implementation**: `PacketTunnelProvider.setTunnelNetworkSettings::nym-vpn-apple/NymMixnetTunnel/PacketTunnelProvider.swift`

#### Scenario: NYM-VPN-SCE-00632 — IPv4 address with CIDR prefix
- **WHEN** `Ipv4Settings.addresses` contains `"10.0.0.2/24"`
- **THEN** the `NEIPv4Settings` has address `"10.0.0.2"` and subnet mask `"255.255.255.0"`

#### Scenario: NYM-VPN-SCE-00633 — Default route requested
- **WHEN** `includedRoutes` contains `Ipv4Route.default`
- **THEN** `NEIPv4Route.default()` is included in the IPv4 settings

#### Scenario: NYM-VPN-SCE-00634 — Applying settings fails
- **WHEN** `NEPacketTunnelProvider.setTunnelNetworkSettings` throws
- **THEN** the error is logged and rethrown as `VpnErrorUniFFIBoundary.vpnError(from: error)` across the UniFFI boundary

### Requirement: NYM-VPN-REQ-00185 — The iOS app initialises shared managers and protects the screen when inactive
`NymVPNApp` SHALL call `initLogger` from `NymVPNLib` with `logFilePath` set to the shared logs directory with `Constants.appLibraryLogFileName` appended, `logLevel` set from `ConfigurationManager.shared.debugLevel` (`.debug` maps to `.debug`, `.info` maps to `.info`) and `sentryMonitoring: false`. It SHALL bootstrap `swift-log` to an `.app` `FileLogHandler` (multiplexed with `StreamLogHandler.standardOutput` in `DEBUG` builds), call `ThemeConfiguration.setup()`, and then asynchronously run `ConfigurationManager.shared.setup()` followed by the `CredentialsManager`, `FeatureFlagsManager`, `GatewayManager`, `NotificationsManager`, `SentryManager`, and `Migrations` singletons, scheduling `BackgroundRefreshScheduler.scheduleAppRefresh()` on iOS. On iOS it SHALL register a `.backgroundTask(.appRefresh(BackgroundRefreshScheduler.appRefreshIdentifier))` handler that awaits `BackgroundRefreshScheduler.runRefresh()`. It SHALL overlay a `LogoView` whenever the scene phase is `.background` or `.inactive` and remove it on `.active`, SHALL mark `AppSettings.isSmallScreen` when the screen is at most 375x667 points, and on entering the background SHALL shut down credential controllers and schedule a background refresh.
- **Implementation**: `NymVPNApp::nym-vpn-apple/NymVPN/NymVPNApp.swift`
- **Implementation**: `NymVPNApp.setup::nym-vpn-apple/NymVPN/NymVPNApp.swift`
- **Implementation**: `NymVPNApp.configureSecureScreen::nym-vpn-apple/NymVPN/NymVPNApp.swift`
- **Implementation**: `NymVPNApp.configureScreenSize::nym-vpn-apple/NymVPN/NymVPNApp.swift`

#### Scenario: NYM-VPN-SCE-00635 — App moves to the background
- **WHEN** `scenePhase` changes to `.background`
- **THEN** the secure `LogoView` overlay is shown without animation, `credentialsManager.shutdownControllers()` runs, and an app refresh task is scheduled

#### Scenario: NYM-VPN-SCE-00636 — App returns to the foreground
- **WHEN** `scenePhase` changes to `.active`
- **THEN** the secure overlay is hidden

#### Scenario: NYM-VPN-SCE-00637 — Small device detected
- **WHEN** the current screen bounds are 375x667 or smaller and `isSmallScreen` is not already true
- **THEN** `appSettings.isSmallScreen` is set to true

### Requirement: NYM-VPN-REQ-00186 — Incoming URLs are routed through the deeplink manager
`NymVPNApp` SHALL, on `onOpenURL`, first ask `WebCheckoutReturnPolicy.shouldDismissOnDeeplink(url:)` and dismiss active web checkout sessions when it returns true; otherwise, when the URL scheme equals `Constants.appUrlScheme`, it SHALL clear the in-app Safari URL. In all cases it SHALL then pass the URL to `DeeplinkManager.handle(url:)`. Privy login callbacks SHALL be forwarded to `AppFeatureViewModel.beginPrivyLoginProcessing`. On macOS, `NymVPNDaemonApp` SHALL pass every opened URL straight to `DeeplinkManager.handle(url:)`. Navigation controllers on iOS SHALL allow the interactive swipe-back gesture only while more than one view controller is on the stack. Both apps SHALL set `externalLinkManager.deeplinkHandler` so URLs intercepted by the in-app Safari are forwarded to `DeeplinkManager.handleURL`.
- **Implementation**: `NymVPNApp::nym-vpn-apple/NymVPN/NymVPNApp.swift`
- **Implementation**: `UINavigationController.gestureRecognizerShouldBegin::nym-vpn-apple/NymVPN/UINavigationController+SwipeBack.swift`
- **Implementation**: `NymVPNDaemonApp::nym-vpn-apple/NymVPNDaemon/NymVPNDaemonApp.swift`

#### Scenario: NYM-VPN-SCE-00638 — Web checkout return link
- **WHEN** an opened URL satisfies `WebCheckoutReturnPolicy.shouldDismissOnDeeplink`
- **THEN** `externalLinkManager.dismissActiveWebCheckoutSessions()` is called before the deeplink manager handles the URL

#### Scenario: NYM-VPN-SCE-00639 — App-scheme link while in-app Safari is open
- **WHEN** an opened URL uses `Constants.appUrlScheme` and is not a checkout return
- **THEN** `externalLinkManager.inAppSafariURL` is set to nil and the URL is handed to `DeeplinkManager.handle`

#### Scenario: NYM-VPN-SCE-00640 — Swipe back on the root screen
- **WHEN** the navigation stack holds a single view controller
- **THEN** `gestureRecognizerShouldBegin` returns false and the pop gesture does not start

### Requirement: NYM-VPN-REQ-00187 — The macOS app honours the configured app mode for dock, menu bar, and termination
`NymVPNDaemonApp` and `AppDelegate` SHALL derive the activation policy from `AppSettings.appMode` at launch and whenever it changes, SHALL insert the `MenuBarExtra` when the mode is `.menubarOnly` or `.both` and remove it for `.dockOnly`, SHALL return `true` from `applicationShouldTerminateAfterLastWindowClosed` only in `.dockOnly` mode, and SHALL allow `applicationShouldTerminate` to proceed only when `shouldTerminate` has been set (by the Quit Apple event, the menu bar Quit item, the quit modal, or the main window disappearing after `AutoUpdater.didPrepareForQuit`); because a plain window close does not set `shouldTerminate`, closing the last window never terminates the process on its own. Cmd-Q in the main window SHALL present `QuitAppModal` instead of quitting. Reopening the app with no visible windows SHALL bring the main window to the front.
- **Implementation**: `NymVPNDaemonApp::nym-vpn-apple/NymVPNDaemon/NymVPNDaemonApp.swift`
- **Implementation**: `NymVPNDaemonApp.configureApp::nym-vpn-apple/NymVPNDaemon/NymVPNDaemonApp.swift`
- **Implementation**: `NymVPNDaemonApp.quitApp::nym-vpn-apple/NymVPNDaemon/NymVPNDaemonApp.swift`
- **Implementation**: `AppDelegate.applicationShouldTerminateAfterLastWindowClosed::nym-vpn-apple/NymVPNDaemon/AppDelegate.swift`
- **Implementation**: `AppDelegate.applicationShouldTerminate::nym-vpn-apple/NymVPNDaemon/AppDelegate.swift`
- **Implementation**: `AppDelegate.configureActivationPolicy::nym-vpn-apple/NymVPNDaemon/AppDelegate.swift`
- **Implementation**: `AppDelegate.applicationShouldHandleReopen::nym-vpn-apple/NymVPNDaemon/AppDelegate.swift`

#### Scenario: NYM-VPN-SCE-00641 — Menu bar only mode
- **WHEN** `appMode` is `.menubarOnly`
- **THEN** the menu bar extra is inserted and closing the last window does not terminate the app

#### Scenario: NYM-VPN-SCE-00642 — Dock only mode
- **WHEN** `appMode` is `.dockOnly`
- **THEN** the menu bar extra is removed and `applicationShouldTerminateAfterLastWindowClosed` returns true

#### Scenario: NYM-VPN-SCE-00643 — Cmd-Q pressed in the main window
- **WHEN** the user triggers the `quit.NymVPN` command
- **THEN** `QuitAppModal` is displayed and `NSApplication.terminate` is not called until the user picks Quit

#### Scenario: NYM-VPN-SCE-00644 — Termination requested without the quit flag
- **WHEN** `applicationShouldTerminate` is asked while `shouldTerminate == false`
- **THEN** it returns `.terminateCancel`

### Requirement: NYM-VPN-REQ-00188 — The macOS menu bar item reflects tunnel status and offers connect/disconnect
The menu bar image SHALL be `menubarConnected` for `.connected`; `menubarConnecting` for `.connecting`, `.reasserting`, and `.restarting`; `menubarError` for `.error`; and `menubarDisconnected` for `.disconnected`, `.disconnecting`, `.offline`, `.offlineReconnect`, and `.unknown`. The image SHALL be a 25x18 template image. The menu SHALL show a connect/disconnect action derived from `ConnectButtonState(tunnelStatus:isCredentialImported:)` (rendered as static text when not actionable), entry and exit hop names only while connected, an Open App item bound to `o`, and a Quit item.
- **Implementation**: `NymVPNDaemonApp.updateImageName::nym-vpn-apple/NymVPNDaemon/NymVPNDaemonApp.swift`
- **Implementation**: `NymVPNDaemonApp.menuBarExtraView::nym-vpn-apple/NymVPNDaemon/NymVPNDaemonApp.swift`
- **Implementation**: `NymVPNDaemonApp.connectDisconnectButton::nym-vpn-apple/NymVPNDaemon/NymVPNDaemonApp.swift`
- **Implementation**: `NymVPNDaemonApp.connectionDetails::nym-vpn-apple/NymVPNDaemon/NymVPNDaemonApp.swift`

#### Scenario: NYM-VPN-SCE-00645 — Tunnel connects
- **WHEN** `connectionManager.currentTunnelStatus` changes to `.connected`
- **THEN** the menu bar image becomes `menubarConnected` and the menu lists the localized status plus entry and exit hop country names

#### Scenario: NYM-VPN-SCE-00646 — Tunnel is reasserting
- **WHEN** `currentTunnelStatus` changes to `.reasserting`
- **THEN** the menu bar image becomes `menubarConnecting`

#### Scenario: NYM-VPN-SCE-00647 — Tunnel is in error
- **WHEN** `currentTunnelStatus` changes to `.error`
- **THEN** the menu bar image becomes `menubarError` and no hop details are shown

#### Scenario: NYM-VPN-SCE-00648 — Connect action chosen from the menu bar
- **WHEN** the connect button state is actionable and the user selects it
- **THEN** `connectionManager.connectDisconnect()` is invoked on the main actor

### Requirement: NYM-VPN-REQ-00189 — The quit modal offers close-window, quit, and cancel outcomes
`QuitAppModal` SHALL render inside a `ModalOverlayView` that does not dismiss on overlay tap, and SHALL present three buttons: Close Window (dismiss and run `closeAction`), Quit (dismiss and run `quitAction`), and Cancel (dismiss only). In `NymVPNDaemonApp` the close action SHALL dismiss the `NymVPN` window and the quit action SHALL set `appDelegate.shouldTerminate = true` before calling `NSApplication.shared.terminate`.
- **Implementation**: `QuitAppModal::nym-vpn-apple/NymVPNDaemon/QuitAppModal.swift`
- **Implementation**: `QuitAppModal.closeWindow::nym-vpn-apple/NymVPNDaemon/QuitAppModal.swift`
- **Implementation**: `QuitAppModal.quitButton::nym-vpn-apple/NymVPNDaemon/QuitAppModal.swift`
- **Implementation**: `QuitAppModal.cancelButton::nym-vpn-apple/NymVPNDaemon/QuitAppModal.swift`
- **Implementation**: `NymVPNDaemonApp.closeWindow::nym-vpn-apple/NymVPNDaemon/NymVPNDaemonApp.swift`

#### Scenario: NYM-VPN-SCE-00649 — User chooses Close Window
- **WHEN** the Close Window button is tapped
- **THEN** `isDisplayed` becomes false, the main window is dismissed, and the process keeps running (menu bar item remains if enabled)

#### Scenario: NYM-VPN-SCE-00650 — User chooses Quit
- **WHEN** the Quit button is tapped
- **THEN** `isDisplayed` becomes false, `shouldTerminate` is set, and the application terminates

#### Scenario: NYM-VPN-SCE-00651 — User taps outside the modal
- **WHEN** the overlay behind the modal is tapped
- **THEN** the modal stays visible because `dismissOnOverlayTap` is false

### Requirement: NYM-VPN-REQ-00190 — NymVPNLib is produced from the UniFFI crate as a Swift binary package
The `Makefile` SHALL build the `NymVPNLibUniffi.xcframework` from `nym-vpn-core/crates/nym-vpn-lib-uniffi` for iOS (`build-ios`), macOS (`build-mac`, with `ARCH` selecting `x86_64`, `arm64`, or the default fat slice), or both (`build-universal`, the default target). The universal build SHALL merge the macOS and iOS static libraries with `xcodebuild -create-xcframework`, copy the generated Swift sources into `Sources/NymVPNLib/ios` and `Sources/NymVPNLib/macos`, and install `NymVPNLib-Package.swift.template` as the package manifest, which declares platforms iOS 17 and macOS 14 and a `NymVPNLib` target depending on the `NymVPNLibUniffi` binary target. The macOS package step SHALL also copy the `nym-vpnd`, `nym-socks5-proxy`, `nym-diagnostic`, and `nym-setup` binaries from `nym-vpn-core/upload/mac` into `NymVPND/`, marking them executable and failing when any is absent. The universal build SHALL rename each copied Swift source to `<name>-ios.swift` or `<name>-macos.swift` and wrap its contents in `#if os(iOS)` / `#if os(macOS)` so both platform bindings compile in one target.
- **Implementation**: `build-universal::nym-vpn-apple/Makefile`
- **Implementation**: `build-mac-package::nym-vpn-apple/Makefile`
- **Implementation**: `build-ios-package::nym-vpn-apple/Makefile`
- **Implementation**: `NymVPNLib-Package.swift.template::nym-vpn-apple/NymVPNLib-Package.swift.template`

#### Scenario: NYM-VPN-SCE-00652 — Default make invocation
- **WHEN** `make` is run in `nym-vpn-apple` with no target
- **THEN** `build-universal` runs, producing `NymVPNLib/NymVPNLibUniffi.xcframework` containing both macOS and iOS slices plus a `Package.swift` copied from the template

#### Scenario: NYM-VPN-SCE-00653 — macOS-only build for Apple silicon
- **WHEN** `make build-mac ARCH=arm64` is run
- **THEN** `ARCH=arm64` is forwarded to `nym-vpn-core/macOS.mk build-all`, the resulting `NymVPNLib` package is copied to `macos/NymVPNLib` and then moved to `NymVPNLib`, replacing any previous universal package

#### Scenario: NYM-VPN-SCE-00654 — Swift package consumption
- **WHEN** an app target depends on the generated `NymVPNLib` package
- **THEN** it links the `NymVPNLibUniffi` binary target and requires deployment targets of at least iOS 17 or macOS 14

### Requirement: NYM-VPN-REQ-00440 — The PKG preinstall script tears down every prior daemon registration before the new payload lands
The PKG installer's preinstall script SHALL redirect its own output to `/var/log/nym-vpnd/preinstall.log`, then remove any daemon left behind by a legacy DMG-based install: if `/Library/LaunchDaemons/net.nymtech.vpn.helper.plist` exists it SHALL `launchctl unload` it and delete the file, and if `/Library/PrivilegedHelperTools/net.nymtech.vpn.helper` exists it SHALL delete that privileged helper binary. It SHALL also best-effort `launchctl bootout` and `launchctl disable` the `SMAppService`-registered daemon (`system/net.nymtech.vpn.helper`), tolerating failure on both calls, before sleeping one second. Finally it SHALL invoke `prepare-restart` on whichever `nym-setup` binary is present at the old (`NymVPN.app/Contents/MacOS/nym-setup`) or new (`NymVPN.app/Contents/Library/LaunchDaemons/NymVPND.app/Contents/MacOS/nym-setup`) bundle path, discarding output and tolerating failure on either.
- **Implementation**: `file::nym-vpn-apple/Installer/Scripts/preinstall`

#### Scenario: NYM-VPN-SCE-01480 — Upgrading over a DMG-era installation
- **WHEN** the preinstall script runs and finds `/Library/LaunchDaemons/net.nymtech.vpn.helper.plist` and `/Library/PrivilegedHelperTools/net.nymtech.vpn.helper` on disk
- **THEN** it unloads and deletes the legacy plist and deletes the legacy privileged helper before continuing

#### Scenario: NYM-VPN-SCE-01481 — Upgrading over an SMAppService-registered installation
- **WHEN** the preinstall script runs and the daemon was previously registered via `SMAppService`
- **THEN** it calls `sudo launchctl bootout system/net.nymtech.vpn.helper` and `sudo launchctl disable system/net.nymtech.vpn.helper`, logging but not aborting on failure, then sleeps one second before continuing

#### Scenario: NYM-VPN-SCE-01482 — Neither legacy nym-setup binary is present
- **WHEN** neither the old nor the new `nym-setup` path exists on disk
- **THEN** the script logs no `prepare-restart` failure for that binary and preinstall still completes successfully

### Requirement: NYM-VPN-REQ-00441 — nym-setup's prepare-restart subcommand is currently a no-op placeholder
`nym-setup`'s `prepare-restart` CLI subcommand SHALL be accepted and dispatched by `main()` but SHALL currently perform no action and always return `Ok(())`; the firewall-locking and graceful-shutdown behavior described for this command in project design notes is not yet implemented in `nym-setup`.
- **Implementation**: `main::nym-vpn-core/crates/nym-setup/src/main.rs`

#### Scenario: NYM-VPN-SCE-01483 — preinstall invokes prepare-restart
- **WHEN** the preinstall script runs `nym-setup prepare-restart` against a running installation
- **THEN** the process exits successfully having taken no action, so any firewall-lock or daemon-shutdown coordination for the upgrade must currently come from elsewhere

### Requirement: NYM-VPN-REQ-00442 — nym-setup registers nym-vpnd as a root LaunchDaemon bound to the app bundle
`nym-setup`'s `install-service` subcommand SHALL call `macos::install_service`, which SHALL resolve the co-located `nym-vpnd` binary via `service_binary_path` (the executable directory of the running `nym-setup` process, joined with the platform-appropriate `nym-vpnd` filename), build a `LaunchDaemonConfig` labeled `net.nymtech.vpn.daemon` running that binary with arguments `-v run-as-service`, register the Mach service `net.nymtech.vpn.daemon`, run as user `root` with `RunAtLoad` and `KeepAlive` both true, a soft file-descriptor limit of 1024, and `AssociatedBundleIdentifiers` set to `net.nymtech.vpn`. It SHALL first best-effort unload any existing daemon at `/Library/LaunchDaemons/net.nymtech.vpn.daemon.plist` (ignoring failure), then write the new plist to that path with `plist::to_file_xml`, and finally load it with `launchctl load -w`, returning an error if `launchctl`'s stderr is non-empty.
- **Implementation**: `install_service::nym-vpn-core/crates/nym-setup/src/macos.rs`
- **Implementation**: `service_binary_path::nym-vpn-core/crates/nym-setup/src/service_binary.rs`
- **Implementation**: `load_launch_daemon::nym-vpn-core/crates/nym-setup/src/macos.rs`
- **Implementation**: `unload_launch_daemon::nym-vpn-core/crates/nym-setup/src/macos.rs`

#### Scenario: NYM-VPN-SCE-01484 — Fresh install writes and loads the daemon plist
- **WHEN** `install_service()` runs with no existing `/Library/LaunchDaemons/net.nymtech.vpn.daemon.plist`
- **THEN** the unload attempt fails silently, a new plist is written to that path describing `net.nymtech.vpn.daemon`, and `launchctl load -w` succeeds with empty stderr

#### Scenario: NYM-VPN-SCE-01485 — Reinstall replaces a running daemon registration
- **WHEN** `install_service()` runs while `net.nymtech.vpn.daemon` is already loaded
- **THEN** the existing registration is unloaded first so the freshly written plist can be loaded without a duplicate-label conflict

#### Scenario: NYM-VPN-SCE-01486 — launchctl reports an error on load
- **WHEN** `launchctl load -w` produces non-empty stderr
- **THEN** `load_launch_daemon` returns `Err("Launchd failed to load config")` and `install_service` fails

### Requirement: NYM-VPN-REQ-00443 — The PKG postinstall script finalizes daemon registration and relaunches the app for the console user
The PKG installer's postinstall script SHALL redirect its own output to `/var/log/nym-vpnd/postinstall.log`, run `nym-setup install-service` from the newly installed bundle path (`NymVPN.app/Contents/Library/LaunchDaemons/NymVPND.app/Contents/MacOS/nym-setup`), then determine the console user via `stat -f%Su /dev/console`. When that user exists and is neither `root` nor `_mbsetupuser`, it SHALL resolve their UID and launch `NymVPN.app` in their GUI session with `launchctl asuser <uid> sudo -u <user> open -a`. When no real console user owns the session (a headless CLI install), it SHALL skip launching the app entirely.
- **Implementation**: `file::nym-vpn-apple/Installer/Scripts/postinstall`

#### Scenario: NYM-VPN-SCE-01487 — Interactive install from Finder
- **WHEN** postinstall runs with a logged-in console user
- **THEN** `install-service` registers the daemon and `NymVPN.app` is opened in that user's session via `launchctl asuser`

#### Scenario: NYM-VPN-SCE-01488 — Headless install over SSH
- **WHEN** postinstall runs with the console owned by `root` or `_mbsetupuser` (no interactive user)
- **THEN** the daemon is still installed but the app launch step is skipped

### Requirement: NYM-VPN-REQ-00444 — The macOS PKG build restricts install location, enforces a minimum OS version, and requires the app to be closed
The macOS release workflow SHALL build the PKG with `pkgbuild --root` over the staged `NymVPN.app`, a non-relocatable, non-version-checked component plist (`BundleIsRelocatable` and `BundleIsVersionChecked` forced to `NO`), and the `Installer/Scripts` directory as its install scripts, then synthesize a `Distribution` XML with `productbuild --synthesize` and edit it with `xmlstarlet` to: restrict install domains to `enable_localSystem` only (`enable_anywhere` and `enable_currentUserHome` both false, so the package cannot land outside `/Applications`); add an `installation-check` JavaScript that compares `system.version.ProductVersion` against the app's `LSMinimumSystemVersion` and raises a `Fatal` result with an explicit "Unsupported macOS version" message when the running OS is older; and add a `pkg-ref` with a `must-close` `app` entry for bundle id `net.nymtech.vpn`, prompting the user to quit NymVPN before the installer proceeds. The final package SHALL be produced via `productbuild --distribution` and signed separately with `productsign` to avoid a keychain-password prompt during `productbuild` itself.
- **Implementation**: `file::.github/workflows/build-nym-vpn-app-macos.yml`

#### Scenario: NYM-VPN-SCE-01489 — Installing on an unsupported macOS version
- **WHEN** the installer's `installCheck()` runs on a system whose `ProductVersion` is below the app's `LSMinimumSystemVersion`
- **THEN** the installer reports a fatal "Unsupported macOS version" error and does not proceed

#### Scenario: NYM-VPN-SCE-01490 — Attempting to install to a non-system volume or home directory
- **WHEN** the user tries to target an external volume or `~/Applications` in the macOS Installer UI
- **THEN** the destination is rejected because `enable_anywhere` and `enable_currentUserHome` are both false in the synthesized `Distribution` XML

#### Scenario: NYM-VPN-SCE-01491 — NymVPN is still running when the PKG is launched
- **WHEN** the installer detects the running `net.nymtech.vpn` app via its `must-close` `pkg-ref`
- **THEN** the user is prompted to quit NymVPN before installation can continue
