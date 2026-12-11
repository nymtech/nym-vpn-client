package net.nymtech.nymvpn.data

import kotlinx.coroutines.flow.Flow
import net.nymtech.nymvpn.ui.screens.settings.tunneling.AppInfo

interface SplitTunnelingRepository {

	val appInfoFlow: Flow<List<AppInfo>>

	suspend fun saveAppInfoList(appInfo: List<AppInfo>)

	suspend fun getAppInfoList(): List<AppInfo>
}
