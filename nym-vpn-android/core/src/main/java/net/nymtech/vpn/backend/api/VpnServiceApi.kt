package net.nymtech.vpn.backend.api

import kotlinx.coroutines.flow.Flow
import net.nymtech.vpn.backend.Tunnel
import net.nymtech.vpn.config.CoreVpnConfigUpdate
import net.nymtech.vpn.model.NymGateway
import net.nymtech.vpn.model.RecentGateways
import net.nymtech.vpn.model.VpnServiceEvent
import net.nymtech.vpn.model.config.ConfigResult
import net.nymtech.vpn.model.config.CoreVpnConfig
import net.nymtech.vpn.model.connect.ConnectInitRequest
import net.nymtech.vpn.model.connect.ConnectResult
import net.nymtech.vpn.model.account.CreateAccountResult
import net.nymtech.vpn.model.freepass.FreepassResult
import net.nymtech.vpn.model.pairing.PairingCommandResult
import nym_vpn_lib_types.AccountControllerState
import nym_vpn_lib_types.AppCompatibility
import nym_vpn_lib_types.AutologinResponse
import nym_vpn_lib_types.FeatureFlags
import nym_vpn_lib_types.GatewayType
import nym_vpn_lib_types.GetDeeplinkParams
import nym_vpn_lib_types.ParsedAccountLinks
import nym_vpn_lib_types.QrPairingConfirmation
import nym_vpn_lib_types.QrUrl
import nym_vpn_lib_types.GatewaySelector
import nym_vpn_lib_types.StoredAccountMode
import nym_vpn_lib_types.SystemMessage
import nym_vpn_lib_types.TentativeGateways
import nym_vpn_lib_types.TunnelType
import nym_vpn_lib_types.VpnAccountSummary

interface VpnServiceApi {

	companion object {
		const val ACTION_BIND_APP = "net.nymtech.vpn.backend.service.BIND_APP"
	}

	suspend fun init(request: ConnectInitRequest): ConnectResult

	fun getState(): Tunnel.State

	/** Always-on with "Block connections without VPN"; null below API 29. */
	fun systemBlocksWithoutVpn(): Boolean? = null

	suspend fun getConfig(): CoreVpnConfig

	suspend fun applyUpdate(patch: CoreVpnConfigUpdate): ConfigResult
	suspend fun applyUpdates(patches: List<CoreVpnConfigUpdate>): ConfigResult

	suspend fun connect(): ConnectResult
	suspend fun disconnect(): ConnectResult
	suspend fun reconnect(): ConnectResult

	val events: Flow<VpnServiceEvent>

	suspend fun isMnemonicStored(): Boolean
	suspend fun storeMnemonic(mnemonic: String)
	suspend fun removeMnemonic()
	suspend fun deleteAccount()

	suspend fun getStoredMnemonic(): String

	/** Suspends until the core is initialized and accepts commands. */
	suspend fun awaitCoreInitialized()

	/**
	 * Asks the user to authenticate, so that operations using the stored mnemonic can proceed
	 * until [lockKeychain] is called. [reason] is shown in the prompt.
	 *
	 * @throws nym_secure_enclave.SecureEnclaveException when the user could not be authenticated.
	 */
	suspend fun unlockKeychain(reason: String)

	/** Revokes the authentication obtained with [unlockKeychain]. */
	suspend fun lockKeychain()

	suspend fun createAccount(freepass: String? = null): CreateAccountResult

	suspend fun registerAccount(token: String?): String
	suspend fun refreshAccount()
	suspend fun getAccountState(): AccountControllerState
	suspend fun getAccountLinks(locale: String): ParsedAccountLinks?
	suspend fun getSystemMessages(): List<SystemMessage>

	suspend fun getGateways(type: GatewayType): List<NymGateway>

	suspend fun getRecentGateways(tunnelType: TunnelType): RecentGateways?

	// Gateways, countries and regions the core never selects. Null when the core is not running.
	suspend fun getExcludedGatewaySelectors(): List<GatewaySelector>?
	suspend fun addExcludedGatewaySelector(selector: GatewaySelector)
	suspend fun removeExcludedGatewaySelector(selector: GatewaySelector)

	suspend fun getAppCompatibility(): AppCompatibility?
	suspend fun getDeviceIdentity(): String?
	suspend fun getAccountIdentity(): String?
	suspend fun getFeatureFlags(): FeatureFlags?
	suspend fun getDeeplink(params: GetDeeplinkParams): String?
	suspend fun getAutologinDeeplink(params: GetDeeplinkParams): AutologinResponse?
	suspend fun storeDeeplinkAccount(url: String)
	suspend fun getAccountMode(): StoredAccountMode?
	suspend fun getAccountSummary(): VpnAccountSummary?

	/** True when the backend says the account may get a free trial, or the account is not registered yet. Throws on failure. */
	suspend fun isTrialEligible(): Boolean
	suspend fun runDiagnostic(): String?
	suspend fun getTentativeGateways(): TentativeGateways?
	suspend fun setGatewayIndependenceEnabled(enabled: Boolean)

	// QR pairing: progress arrives as VpnServiceEvent.Pairing.
	suspend fun startPairing(): PairingCommandResult<QrUrl>
	suspend fun scannedPairingKey(publicKey: String): PairingCommandResult<QrPairingConfirmation>
	suspend fun verifiedPairingPin(sessionId: UInt): PairingCommandResult<Unit>
	suspend fun cancelPairing(): PairingCommandResult<Unit>

	suspend fun redeemFreepass(code: String): FreepassResult
}
