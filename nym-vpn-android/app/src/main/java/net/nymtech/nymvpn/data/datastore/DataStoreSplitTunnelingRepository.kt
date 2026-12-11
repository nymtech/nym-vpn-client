package net.nymtech.nymvpn.data.datastore

import androidx.datastore.preferences.core.stringPreferencesKey
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.flow.map
import kotlinx.serialization.json.Json
import net.nymtech.nymvpn.data.SplitTunnelingRepository
import net.nymtech.nymvpn.ui.screens.settings.tunneling.AppInfo
import timber.log.Timber
import javax.inject.Inject

class DataStoreSplitTunnelingRepository @Inject constructor(private val dataStoreManager: DataStoreManager) : SplitTunnelingRepository {

	companion object {
		val APP_INFO = stringPreferencesKey("app_info")
	}

	override val appInfoFlow: Flow<List<AppInfo>> = dataStoreManager.preferencesFlow
		.map { it?.get(APP_INFO) }
		.distinctUntilChanged()
		.map(::decode)

	override suspend fun saveAppInfoList(appInfo: List<AppInfo>) {
		val appInfoString = Json.encodeToString(appInfo)
		dataStoreManager.saveToDataStore(APP_INFO, appInfoString)
	}

	override suspend fun getAppInfoList(): List<AppInfo> = decode(dataStoreManager.getFromStore(APP_INFO))

	private fun decode(appInfoString: String?): List<AppInfo> = try {
		appInfoString?.let { Json.decodeFromString<List<AppInfo>>(it) } ?: emptyList()
	} catch (e: Exception) {
		Timber.e("Error getting app info: ${e.message}")
		emptyList()
	}
}
