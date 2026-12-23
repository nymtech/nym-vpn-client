package net.nymtech.nymvpn.manager.excludedgatewayselector

import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import net.nymtech.nymvpn.manager.backend.BackendManager
import nym_vpn_lib_types.GatewaySelector
import timber.log.Timber
import javax.inject.Inject

class NymExcludedGatewaySelectorManager @Inject constructor(private val backendManager: BackendManager) : ExcludedGatewaySelectorManager {

	companion object {
		private const val TAG = "excluded-manager"
	}

	private val _excludedFlow = MutableStateFlow<List<GatewaySelector>>(emptyList())
	override val excludedFlow: StateFlow<List<GatewaySelector>> = _excludedFlow.asStateFlow()

	override suspend fun refresh() {
		backendManager.getExcludedGatewaySelectors()?.let { _excludedFlow.value = it }
	}

	override suspend fun addExcluded(selector: GatewaySelector) = mutate { backendManager.addExcludedGatewaySelector(selector) }

	override suspend fun removeExcluded(selector: GatewaySelector) = mutate { backendManager.removeExcludedGatewaySelector(selector) }

	private suspend fun mutate(block: suspend () -> Unit) {
		runCatching { block() }
			.onFailure { Timber.tag(TAG).e(it, "ExcludedMutationFailed") }
		refresh()
	}
}
