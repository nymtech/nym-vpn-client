package net.nymtech.vpn.backend.controller

import android.content.Intent
import android.os.UserManager
import java.io.File
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.NonCancellable
import kotlinx.coroutines.flow.MutableSharedFlow
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeoutOrNull
import net.nymtech.vpn.backend.Tunnel
import net.nymtech.vpn.config.CoreVpnConfigRepository
import net.nymtech.vpn.config.CoreVpnConfigUpdate
import net.nymtech.vpn.model.VpnServiceEvent
import net.nymtech.vpn.model.config.ConfigResult
import net.nymtech.vpn.model.config.CoreVpnConfig
import net.nymtech.vpn.model.config.LocalVpnPrefs
import net.nymtech.vpn.model.connect.ConnectInitRequest
import net.nymtech.vpn.model.connect.ConnectResult
import net.nymtech.vpn.backend.service.VpnService
import net.nymtech.vpn.model.VpnServiceEvent.*
import net.nymtech.vpn.model.config.CoreAppConfigProvider
import net.nymtech.vpn.util.CommandErrorMapper
import net.nymtech.vpn.util.extensions.asTunnelState
import nym_vpn_lib.LogLevel
import nym_vpn_lib.NoHandle
import nym_vpn_lib.NymEnvironment
import nym_vpn_lib.NymVpnService
import nym_vpn_lib.NymVpnServiceCommandException
import nym_vpn_lib.NymVpnServiceCommandSender
import nym_vpn_lib.VpnConfig
import nym_vpn_lib.initLogger
import nym_vpn_lib_types.ApiRoute
import nym_vpn_lib_types.DnsServer
import nym_vpn_lib_types.EntryPoint
import nym_vpn_lib_types.ExitPoint
import nym_vpn_lib_types.FrontingMode
import nym_vpn_lib_types.MixnetEvent
import nym_vpn_lib_types.PlainDnsProtocol
import nym_vpn_lib_types.TunnelEvent
import nym_vpn_lib_types.TunnelState
import nym_vpn_lib_types.UserAgent
import nym_vpn_lib_types.VpnServiceConfig
import timber.log.Timber

class VpnCoreController(
	private val service: VpnService,
	private val events: MutableSharedFlow<VpnServiceEvent>,
	private val foreground: VpnForegroundController,
	private val tun: VpnTunController,
	private val appConfigProvider: CoreAppConfigProvider,
) {
	companion object {
		private const val TAG = "core-vpn"
		private const val CORE_LOG_FILE = "libnymvpn.log"
		private const val CORE_DISCONNECT_TIMEOUT_MS = 10_000L
		private const val CORE_STATE_POLL_MS = 250L

		/** The level the core logger started with. The logger is set once per process, so this outlives a service restart. */
		@Volatile
		private var debugLogAtInit: Boolean? = null
	}

	private val configRepo: CoreVpnConfigRepository by lazy(LazyThreadSafetyMode.NONE) {
		CoreVpnConfigRepository(service.applicationContext)
	}

	private val coreMutex = Mutex()
	private val initialized = CompletableDeferred<Unit>()

	@Volatile
	var state: Tunnel.State = Tunnel.State.Down
		private set

	@Volatile
	var currentEntry: EntryPoint? = null
		private set

	@Volatile
	var currentExit: ExitPoint? = null

	private var lastRetryAttempt: UInt? = null

	// Wake-up signal only: can lag behind the core, so decisions use queryCoreState().
	private val coreTunnelState = MutableStateFlow<TunnelState?>(null)

	// Guards released so no Android side effect runs once release() returns.
	private val releaseLock = Any()
	private var released = false

	@get:Synchronized
	@set:Synchronized
	private var nymEnvironment: NymEnvironment? = null

	@get:Synchronized
	@set:Synchronized
	private var nymVpnService: NymVpnService? = null

	@get:Synchronized
	@set:Synchronized
	private var commandSender: NymVpnServiceCommandSender? = null

	suspend fun ensureReadyForManagementBestEffort() = coreMutex.withLock {
		runCatching {
			val prefs = configRepo.getLocalPrefs()
			ensureCoreInitialized(
				network = prefs.network,
				enableDebugLog = prefs.debugLog,
				sentry = prefs.sentry,
				userAgent = appConfigProvider.getUserAgent(),
				useMainnetFallback = false,
			)
		}.onFailure { Timber.tag(TAG).w(it, "ensureReadyForManagement failed") }
	}

	suspend fun init(req: ConnectInitRequest): ConnectResult = coreMutex.withLock {
		runCatching {
			val prefs = configRepo.getLocalPrefs()
			ensureCoreInitialized(
				network = prefs.network,
				enableDebugLog = prefs.debugLog,
				sentry = prefs.sentry,
				userAgent = appConfigProvider.getUserAgent(),
				useMainnetFallback = false,
			)
			req.mixnetParamConfig?.let { mixnetParamConfig ->
				requireCoreSender { it.setMixnetTrafficConfig(mixnetParamConfig) }
			}
			syncLocalTunSettings(prefs)
			ConnectResult.Ok
		}.getOrElse { t ->
			Timber.tag(TAG).e(t, "InitCoreFailed")
			ConnectResult.Failed("Init failed", t::class.java.name)
		}
	}

	suspend fun getConfig(): CoreVpnConfig {
		val prefs = configRepo.getLocalPrefs()
		val rustConfig = requireCoreSender { it.getConfig() }
		return rustConfig.asCoreVpnConfig(prefs, debugLogAtInit)
	}

	suspend fun applyUpdate(patch: CoreVpnConfigUpdate): ConfigResult = applyUpdates(listOf(patch))

	suspend fun applyUpdates(patches: List<CoreVpnConfigUpdate>): ConfigResult = coreMutex.withLock {
		runCatching {
			patches.forEach { applyUpdateLocked(it) }
			ConfigResult.Ok(getConfig())
		}.getOrElse { t ->
			Timber.tag(TAG).e(t, "ApplyPatchesFailed")
			ConfigResult.Failed("Apply patches failed", t::class.java.name)
		}
	}

	suspend fun connect(): ConnectResult = coreMutex.withLock { connectLocked() }
	suspend fun disconnect(): ConnectResult = coreMutex.withLock { disconnectLocked() }
	suspend fun reconnect(): ConnectResult = coreMutex.withLock { reconnectLocked() }

	suspend fun connectLocked(): ConnectResult {
		// prepare() throws IllegalStateException when a system always-on (lockdown) VPN profile is active.
		val prepareIntent = runCatching { android.net.VpnService.prepare(service) }.getOrElse { t ->
			Timber.tag(TAG).w(t, "VpnPrepareFailed")
			return ConnectResult.Failed("VPN unavailable: blocked by system", t::class.java.name)
		}
		if (prepareIntent != null) {
			return ConnectResult.PermissionRequired("VPN permission not granted")
		}

		synchronized(releaseLock) {
			if (released) return ConnectResult.NotReady("Service released")
			foreground.promoteMinimal("connect")
		}

		runCatching {
			val prefs = configRepo.getLocalPrefs()
			ensureCoreInitialized(
				network = prefs.network,
				enableDebugLog = prefs.debugLog,
				sentry = prefs.sentry,
				userAgent = appConfigProvider.getUserAgent(),
				useMainnetFallback = false,
			)
			syncLocalTunSettings(prefs)
		}.onFailure { t ->
			Timber.tag(TAG).e(t, "CoreInitFailed")
			return ConnectResult.Failed("Failed to init core", t::class.java.name)
		}

		return runCatching {
			publishState(Tunnel.State.InitializingClient)
			requireCoreSender { it.connectTunnel() }
			publishState(Tunnel.State.EstablishingConnection)
			ConnectResult.Ok
		}.getOrElse { t ->
			Timber.tag(TAG).e(t, "ConnectFailed")
			publishState(Tunnel.State.Down)
			ConnectResult.Failed("Connect failed", t::class.java.name)
		}
	}

	// disconnectTunnel() only requests the disconnect; the core rejects forgetAccount() until Disconnected.
	suspend fun disconnectLocked(): ConnectResult = runCatching {
		// NonCancellable: a cancelled caller must not skip the local teardown below.
		if (initialized.isCompleted) {
			withContext(NonCancellable) {
				requireCoreSender { it.disconnectTunnel() }
				awaitCoreDisconnected()
			}
		}

		// A destroyed service must not touch the network binding or notification shared with its replacement.
		synchronized(releaseLock) {
			if (!released) {
				tun.closeInterfaceSafely()
				publishState(Tunnel.State.Down)

				foreground.stopForegroundSafely()
				foreground.cancelForegroundNotificationSafely()
			}
		}

		ConnectResult.Ok
	}.getOrElse { t ->
		Timber.tag(TAG).e(t, "DisconnectFailed")
		ConnectResult.Failed("Disconnect failed", t::class.java.name)
	}

	// Offline(reconnect = false) only becomes Disconnected once connectivity returns.
	private suspend fun awaitCoreDisconnected() {
		awaitCoreState("disconnect") { it is TunnelState.Disconnected || (it is TunnelState.Offline && !it.reconnect) }
	}

	suspend fun awaitCoreNotDisconnecting() {
		if (!initialized.isCompleted) return
		awaitCoreState("disconnecting") { it != null && it !is TunnelState.Disconnecting }
	}

	// getTunnelState() reads the state machine directly; pushed events can lag behind it.
	private suspend fun awaitCoreState(reason: String, done: (TunnelState?) -> Boolean) {
		val reached = withTimeoutOrNull(CORE_DISCONNECT_TIMEOUT_MS) {
			while (!done(queryCoreState())) {
				val seen = coreTunnelState.value
				withTimeoutOrNull(CORE_STATE_POLL_MS) { coreTunnelState.first { it !== seen } }
			}
		}
		if (reached == null) {
			Timber.tag(TAG).w("CoreStateAwaitTimeout reason=%s state=%s", reason, coreTunnelState.value?.let { it::class.java.simpleName })
		}
	}

	private suspend fun queryCoreState(): TunnelState? = try {
		requireCoreSender { it.getTunnelState() }
	} catch (e: CancellationException) {
		throw e
	} catch (e: Exception) {
		Timber.tag(TAG).w("GetTunnelStateFailed %s", e::class.java.simpleName)
		null
	}

	suspend fun reconnectLocked(): ConnectResult = runCatching {
		val wasReconnected = requireCoreSender { it.reconnectTunnel() }

		if (wasReconnected) {
			Timber.tag(TAG).i("Reconnect: reconnectTunnel() triggered successfully")
		} else {
			Timber.tag(TAG).i("Reconnect: tunnel was down, ignoring restart request")
		}

		ConnectResult.Ok
	}.getOrElse { t ->
		Timber.tag(TAG).e(t, "ReconnectFailed")
		ConnectResult.Failed("Reconnect failed", t::class.java.name)
	}

	// Publish Down first: the app keeps the last state it received across a service restart.
	fun release() = synchronized(releaseLock) {
		publishState(Tunnel.State.Down)
		released = true
	}

	suspend fun disconnectCore() = coreMutex.withLock { tryWithCoreSender { it.disconnectTunnel() } }

	suspend fun disconnectBestEffort(reason: String) {
		coreMutex.withLock {
			runCatching { disconnectLocked() }
				.onFailure { Timber.tag(TAG).w(it, "disconnectBestEffort failed reason=%s", reason) }
		}
	}

	fun onTunnelEvent(event: TunnelEvent) {
		if (event is TunnelEvent.NewState) coreTunnelState.value = event.v1
		synchronized(releaseLock) {
			if (released) return
			when (event) {
				is TunnelEvent.NewState -> handleTunnelState(event)
				is TunnelEvent.MixnetState -> handleMixnetEvent(event)
				is TunnelEvent.ApiRoutesChanged -> (coreTunnelState.value as? TunnelState.Connecting)?.let { connecting ->
					// one line is shown, for the more indirect of the two clients
					val route = maxOf(event.v1.vpnApi, event.v1.nymApi)
					events.tryEmit(ConnectingRoute(route.takeIf { it != ApiRoute.DIRECT }, connecting.tunnelType))
				}
				is TunnelEvent.AccountState -> events.tryEmit(AccountStateChanged(event.v1))
				is TunnelEvent.ConfigChanged -> {
					currentEntry = event.v1.entryPoint
					currentExit = event.v1.exitPoint
					events.tryEmit(Log("TunnelEvent config_changed"))
					service.updateForegroundNotification(state, lastRetryAttempt)
				}
				is TunnelEvent.DiagnosticsSuggested -> events.tryEmit(Log("TunnelEvent diagnostics_suggested"))
				is TunnelEvent.ConflictDetected -> events.tryEmit(Log("TunnelEvent conflict_detected: ${event.v1}"))
				is TunnelEvent.Pairing -> events.tryEmit(Pairing(event.v1.sessionId, event.v1.result))
			}
		}
	}

	private fun handleTunnelState(event: TunnelEvent.NewState) {
		val coarse = event.asTunnelState()
		Timber.tag(TAG).d("handleTunnelState raw=%s coarse=%s", event.v1, coarse)
		if (coarse != state) publishState(coarse)

		when (val ts = event.v1) {
			is TunnelState.Connecting ->
				events.tryEmit(EstablishConnection(ts.state, ts.connectionData))

			is TunnelState.Connected ->
				events.tryEmit(Connected(ts.connectionData))

			is TunnelState.Error ->
				events.tryEmit(FatalError(ts.v1))

			else -> Unit
		}

		lastRetryAttempt = (event.v1 as? TunnelState.Connecting)?.retryAttempt
		service.updateForegroundNotification(coarse, lastRetryAttempt)
	}

	private fun handleMixnetEvent(event: TunnelEvent.MixnetState) {
		when (val mx = event.v1) {
			is MixnetEvent.Connection ->
				events.tryEmit(MixnetConnectionEvent(mx.v1))

			else ->
				events.tryEmit(Log("MixnetEvent=${mx::class.java.simpleName}"))
		}
	}

	private fun publishState(newState: Tunnel.State) = synchronized(releaseLock) {
		if (released) return
		state = newState
		events.tryEmit(StateChanged(newState))
		service.updateForegroundNotification(newState)
	}

	suspend fun <T> requireCoreSender(block: suspend (NymVpnServiceCommandSender) -> T): T {
		initialized.await()
		val sender = commandSender ?: throw NymVpnServiceCommandException(noHandle = NoHandle)
		return block(sender)
	}

	suspend fun <T> tryWithCoreSender(block: suspend (NymVpnServiceCommandSender) -> T): T? {
		if (!initialized.isCompleted) return null
		val sender = commandSender ?: return null
		return runCatching { block(sender) }.getOrNull()
	}

	// Only the mapped error is logged, as the error text can contain user input.
	suspend fun <E, R> withCoreSenderResult(errors: CommandErrorMapper<E>, failed: (E) -> R, block: suspend (NymVpnServiceCommandSender) -> R): R = try {
		requireCoreSender(block)
	} catch (e: CancellationException) {
		throw e
	} catch (e: NymVpnServiceCommandException) {
		val error = errors.fromErrorChain(runCatching { e.errorChain() }.getOrDefault(""))
		Timber.tag(TAG).w("Command failed: %s", error)
		failed(error)
	} catch (e: Exception) {
		Timber.tag(TAG).w("Command failed: %s", e::class.java.simpleName)
		failed(errors.unknown)
	}

	private suspend fun ensureCoreInitialized(network: Tunnel.Environment, enableDebugLog: Boolean, sentry: Boolean, userAgent: UserAgent, useMainnetFallback: Boolean) {
		if (initialized.isCompleted && commandSender != null && nymEnvironment != null && nymVpnService != null) return

		val userManager = service.getSystemService(UserManager::class.java)
		if (userManager?.isUserUnlocked == false) {
			Timber.tag(TAG).w("Device locked (Direct Boot phase). Aborting initialization to prevent mainnet fallback.")
			throw IllegalStateException("Device is locked. CE storage is inaccessible.")
		}

		val storagePath = service.filesDir.absolutePath
		val logDir = "$storagePath${File.separator}logs"
		val level = if (enableDebugLog) LogLevel.DEBUG else LogLevel.INFO
		val serviceLogFile = "$logDir${File.separator}$CORE_LOG_FILE"
		// Leftover from the old log location
		runCatching { File(storagePath, CORE_LOG_FILE).delete() }
		initLogger(serviceLogFile, level, sentryMonitoring = sentry)
		if (debugLogAtInit == null) debugLogAtInit = enableDebugLog

		val env =
			if (useMainnetFallback) {
				NymEnvironment.newWithMainnetFallback()
			} else {
				runCatching {
					NymEnvironment.newWithCacheDir(storagePath, network.networkName(), userAgent)
				}.getOrElse {
					Timber.tag(TAG).e(it, "Environment creation failed. Falling back to mainnet.")
					NymEnvironment.newWithMainnetFallback()
				}
			}

		nymEnvironment = env

		// The vpn service persists its own configuration to disk (config.json under configDir)
		// and loads it on startup, so no tunnel settings need to be passed in here - see
		// `VPNConfig` in nym-vpn-lib-uniffi/src/mobile.rs.
		val initialConfig = VpnConfig(
			configDir = storagePath,
			dataDir = storagePath,
			logDir = logDir,
			userAgent = userAgent,
			tunProvider = service,
			connectivityMonitor = service,
		)

		val networkStatsEnabled = appConfigProvider.isNetworkStatsEnabled()
		val svc = NymVpnService.newService(initialConfig, env, service)
		val sender = svc.getCommandSender()
		syncNetworkStats(sender, networkStatsEnabled)
		commandSender = sender
		nymVpnService = svc

		if (!initialized.isCompleted) initialized.complete(Unit)
		events.tryEmit(VpnServiceEvent.Log("core initialized"))

		migrateLegacyConfigIfNeeded()
		refreshCoreStateAfterInit()
	}

	/**
	 * One-time migration for installs that pre-date the vpn service persisting its own config:
	 * pushes the settings previously kept in [CoreVpnConfigRepository]'s local store into the
	 * vpn service so they aren't silently reset to defaults.
	 */
	private suspend fun migrateLegacyConfigIfNeeded() {
		if (configRepo.isMigratedToRustConfig()) return

		if (!configRepo.hasLegacyConfig()) {
			// Fresh install: the vpn service's own defaults are authoritative.
			configRepo.markMigratedToRustConfig()
			return
		}

		runCatching {
			val legacy = configRepo.readLegacyFullConfigForMigration()
			requireCoreSender { sender ->
				sender.setEntryPoint(legacy.entryPoint)
				sender.setExitPoint(legacy.exitPoint)
				sender.setEnableTwoHop(legacy.mode.isTwoHop())
				sender.setBridgeMode(legacy.bridgeMode)
				sender.setEnableCustomDns(legacy.customDnsEnabled)
				if (legacy.customDnsEnabled) sender.setCustomDns(legacy.customDns.toPlainDnsServers())
				sender.setEnableAdBlocking(legacy.adBlockingEnabled)
				sender.setFrontingMode(if (legacy.stealthMode) FrontingMode.ALWAYS else FrontingMode.ON_RETRY)
				sender.setGatewayIndependenceNotifications(legacy.nodeFamiliesNotificationsEnabled)
				sender.setGeoExclusionEnabled(legacy.geoExclusionEnabled)
				sender.setGeoExclusionListenPort(legacy.geoExclusionPort.toUShortClamped())
				sender.setGeoExclusionExcludedCountries(legacy.geoExclusionCountries)
			}
			configRepo.markMigratedToRustConfig()
		}.onFailure { Timber.tag(TAG).e(it, "Legacy config migration failed") }
	}

	private suspend fun refreshCoreStateAfterInit() {
		runCatching {
			val rustConfig = requireCoreSender { it.getConfig() }
			currentEntry = rustConfig.entryPoint
			currentExit = rustConfig.exitPoint

			if (!configRepo.hasEnsuredGeoLocationDefault()) {
				if (!rustConfig.gatewaySelectionAlgorithmConfig.enableGeoLocation) {
					requireCoreSender { it.setEnableGeoLocation(true) }
				}
				configRepo.markGeoLocationDefaultEnsured()
			}
		}.onFailure { Timber.tag(TAG).w(it, "refreshCoreStateAfterInit failed") }
	}

	private suspend fun syncNetworkStats(sender: NymVpnServiceCommandSender, enabled: Boolean) {
		// must land before the core is marked initialized, otherwise it isn't retried until the next core start
		withContext(NonCancellable) {
			runCatching { sender.setNetworkStatsEnabled(enabled) }
				.onSuccess { Timber.tag(TAG).i("NetworkStatsSynced enabled=%b", enabled) }
				.onFailure { Timber.tag(TAG).e(it, "NetworkStatsSyncFailed") }
		}
	}

	private fun syncLocalTunSettings(prefs: LocalVpnPrefs) {
		tun.setDisallowedApps(prefs.restrictedApps)
		tun.setBypassLan(prefs.bypassLan)
	}

	private suspend fun applyUpdateLocked(update: CoreVpnConfigUpdate) {
		when (update) {
			is CoreVpnConfigUpdate.SetNetwork -> configRepo.updateLocalPrefs { it.copy(network = update.value) }
			is CoreVpnConfigUpdate.SetDebugLog -> configRepo.updateLocalPrefs { it.copy(debugLog = update.value) }
			is CoreVpnConfigUpdate.SetSentry -> configRepo.updateLocalPrefs { it.copy(sentry = update.value) }
			is CoreVpnConfigUpdate.SetNetworkStatsEnabled -> requireCoreSender { it.setNetworkStatsEnabled(update.value) }
			is CoreVpnConfigUpdate.SetBypassLan -> {
				configRepo.updateLocalPrefs { it.copy(bypassLan = update.value) }
				tun.setBypassLan(update.value)
				reconnectIfConnected()
			}
			is CoreVpnConfigUpdate.SetRestrictedApps -> {
				configRepo.updateLocalPrefs { it.copy(restrictedApps = update.value) }
				tun.setDisallowedApps(update.value)
				reconnectIfConnected()
			}
			is CoreVpnConfigUpdate.SetEntryPoint -> requireCoreSender { it.setEntryPoint(update.value) }
			is CoreVpnConfigUpdate.SetExitPoint -> requireCoreSender { it.setExitPoint(update.value) }
			is CoreVpnConfigUpdate.SetMode -> requireCoreSender { it.setEnableTwoHop(update.value.isTwoHop()) }
			is CoreVpnConfigUpdate.SetProfile -> requireCoreSender { it.setProfile(update.value) }
			is CoreVpnConfigUpdate.SetEnableGeoLocation -> requireCoreSender { it.setEnableGeoLocation(update.value) }
			is CoreVpnConfigUpdate.SetBridgeMode -> requireCoreSender { it.setBridgeMode(update.value) }
			is CoreVpnConfigUpdate.SetCustomDnsEnabled -> requireCoreSender { it.setEnableCustomDns(update.value) }
			is CoreVpnConfigUpdate.SetCustomDns -> requireCoreSender { it.setCustomDns(update.value.toPlainDnsServers()) }
			is CoreVpnConfigUpdate.SetAdBlockingEnabled -> requireCoreSender { it.setEnableAdBlocking(update.value) }
			is CoreVpnConfigUpdate.SetStealthMode -> requireCoreSender {
				it.setFrontingMode(if (update.value) FrontingMode.ALWAYS else FrontingMode.ON_RETRY)
			}
			is CoreVpnConfigUpdate.SetTransportPreference -> requireCoreSender { it.setTransportPreference(update.value) }
			is CoreVpnConfigUpdate.SetNodeFamiliesNotificationsEnabled ->
				requireCoreSender { it.setGatewayIndependenceNotifications(update.value) }
			is CoreVpnConfigUpdate.SetGeoExclusionEnabled -> requireCoreSender { it.setGeoExclusionEnabled(update.value) }
			is CoreVpnConfigUpdate.SetGeoExclusionPort ->
				requireCoreSender { it.setGeoExclusionListenPort(update.value.toUShortClamped()) }
			is CoreVpnConfigUpdate.SetGeoExclusionCountries ->
				requireCoreSender { it.setGeoExclusionExcludedCountries(update.value) }
		}
	}

	private suspend fun reconnectIfConnected() {
		if (state != Tunnel.State.Down) {
			Timber.tag(TAG).i("Routing changed, triggering reconnect")
			reconnectLocked()
		}
	}

	fun isAlwaysOnHeuristic(intent: Intent?): Boolean = intent == null || intent.component == null || intent.component?.packageName != service.packageName
}

private fun Int.toUShortClamped(): UShort = coerceIn(UShort.MIN_VALUE.toInt(), UShort.MAX_VALUE.toInt()).toUShort()

private fun VpnServiceConfig.asCoreVpnConfig(localPrefs: LocalVpnPrefs, debugLogActive: Boolean?): CoreVpnConfig = CoreVpnConfig(
	entryPoint = entryPoint,
	exitPoint = exitPoint,
	mode = if (enableTwoHop) Tunnel.Mode.TWO_HOP_MIXNET else Tunnel.Mode.FIVE_HOP_MIXNET,
	bypassLan = localPrefs.bypassLan,
	bridgeMode = bridgeMode,
	customDnsEnabled = customDns.enabled,
	customDns = customDns.dnsServers.map { it.address },
	restrictedApps = localPrefs.restrictedApps,
	network = localPrefs.network,
	debugLog = localPrefs.debugLog,
	debugLogActive = debugLogActive,
	sentry = localPrefs.sentry,
	adBlockingEnabled = enableAdBlocking,
	stealthMode = frontingMode == FrontingMode.ALWAYS,
	transportPreference = transportPreference,
	nodeFamiliesNotificationsEnabled = gatewayIndependence.enableNotifications,
	geoExclusionEnabled = geoExclusion.enabled,
	geoExclusionPort = geoExclusion.listenPort.toInt(),
	geoExclusionCountries = geoExclusion.excludedCountries,
)

private fun List<String>.toPlainDnsServers(): List<DnsServer> = map { DnsServer.Plain(address = it, port = null, ipProto = PlainDnsProtocol.UDP_AND_TCP) }

private val DnsServer.address: String
	get() = when (this) {
		is DnsServer.Plain -> address
		is DnsServer.Tls -> address
		is DnsServer.Https -> address
		is DnsServer.Quic -> address
		is DnsServer.Http3 -> address
	}
