package net.nymtech.vpn.util.notifications

import android.app.Activity
import android.app.PendingIntent
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import timber.log.Timber
import java.util.concurrent.atomic.AtomicBoolean

// PendingIntent identity is Intent.filterEquals() + requestCode, so equal intents need distinct codes.
enum class NotificationIntent(val requestCode: Int) {
	VPN_STATUS(0),
	VPN_ALERT(1),
	;

	fun create(context: Context): PendingIntent? {
		val target = activity?.let { ComponentName(context, it) } ?: launcherActivity(context) ?: return null
		val intent = Intent(Intent.ACTION_MAIN).apply {
			component = target
			flags = Intent.FLAG_ACTIVITY_CLEAR_TOP or Intent.FLAG_ACTIVITY_SINGLE_TOP
		}
		return PendingIntent.getActivity(
			context,
			requestCode,
			intent,
			PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
		)
	}

	companion object {
		// Set in host Application.onCreate, which runs before VpnService.onCreate, including always-on VPN starts.
		@Volatile
		var activity: Class<out Activity>? = null

		private val missingActivityLogged = AtomicBoolean(false)

		private fun launcherActivity(context: Context): ComponentName? {
			if (missingActivityLogged.compareAndSet(false, true)) {
				Timber.w("NotificationIntent.activity not set; falling back to the launcher activity")
			}
			val pm = context.packageManager
			val launcher = pm.getLaunchIntentForPackage(context.packageName)?.component ?: return null
			// Launcher entry may be an <activity-alias> disabled on icon switch; use its targetActivity.
			val real = try {
				pm.getActivityInfo(launcher, 0).targetActivity
			} catch (_: PackageManager.NameNotFoundException) {
				null
			}
			return real?.let { ComponentName(context.packageName, it) } ?: launcher
		}
	}
}
