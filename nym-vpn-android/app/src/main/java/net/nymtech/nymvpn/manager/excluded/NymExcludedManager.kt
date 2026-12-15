package net.nymtech.nymvpn.manager.excluded

import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import net.nymtech.nymvpn.manager.backend.BackendManager
import nym_vpn_lib_types.Selector
import timber.log.Timber
import javax.inject.Inject

class NymExcludedManager @Inject constructor(private val backendManager: BackendManager) : ExcludedManager {

	companion object {
		private const val TAG = "excluded-manager"
	}

	private val _excludedFlow = MutableStateFlow<List<Selector>>(emptyList())
	override val excludedFlow: StateFlow<List<Selector>> = _excludedFlow.asStateFlow()

	override suspend fun refresh() {
		backendManager.getExcludedSelectors()?.let { _excludedFlow.value = it }
	}

	override suspend fun addExcluded(selector: Selector) = mutate { backendManager.addExcludedSelector(selector) }

	override suspend fun removeExcluded(selector: Selector) = mutate { backendManager.removeExcludedSelector(selector) }

	private suspend fun mutate(block: suspend () -> Unit) {
		runCatching { block() }
			.onFailure { Timber.tag(TAG).e(it, "ExcludedMutationFailed") }
		refresh()
	}
}
