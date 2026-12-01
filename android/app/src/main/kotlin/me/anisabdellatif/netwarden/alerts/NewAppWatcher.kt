package me.anisabdellatif.netwarden.alerts

import android.Manifest
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.os.Build
import androidx.core.app.NotificationCompat
import androidx.core.content.ContextCompat
import androidx.core.content.edit
import me.anisabdellatif.netwarden.NetWardenApp
import me.anisabdellatif.netwarden.R
import me.anisabdellatif.netwarden.ui.MainActivity
import uniffi.netandroid.AppRow

/** Posts an alert the first time an app uses the network. Call from one thread only. */
class NewAppWatcher(private val context: Context) {
    private val prefs = context.getSharedPreferences(PREFS, Context.MODE_PRIVATE)
    private val known: MutableSet<String> = loadOrSeed()

    private fun loadOrSeed(): MutableSet<String> {
        prefs.getStringSet(KEY_KNOWN, null)?.let { return it.toMutableSet() }
        // First run: everything already installed counts as known, so nothing floods.
        val seed = installedWithInternet()
        prefs.edit { putStringSet(KEY_KNOWN, seed) }
        return seed.toMutableSet()
    }

    @Suppress("DEPRECATION")
    private fun installedWithInternet(): Set<String> {
        val pm = context.packageManager
        val packages = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            pm.getInstalledPackages(PackageManager.PackageInfoFlags.of(PackageManager.GET_PERMISSIONS.toLong()))
        } else {
            pm.getInstalledPackages(PackageManager.GET_PERMISSIONS)
        }
        return packages.filter { Manifest.permission.INTERNET in it.requestedPermissions.orEmpty() }
            .mapTo(mutableSetOf()) { it.packageName }
    }

    /** New apps are always marked known; the alert is only posted when [alert] is true. */
    fun check(apps: List<AppRow>, alert: Boolean) {
        val fresh = apps.filter {
            it.packageName != "system" && !it.packageName.startsWith("uid:") &&
                it.packageName !in known && (it.totalDown + it.totalUp > 0uL || it.rateDown + it.rateUp > 0.0)
        }
        if (fresh.isEmpty()) return
        known += fresh.map { it.packageName }
        prefs.edit { putStringSet(KEY_KNOWN, known.toSet()) }
        if (alert && canNotify()) fresh.forEach(::notify)
    }

    private fun canNotify() = Build.VERSION.SDK_INT < Build.VERSION_CODES.TIRAMISU ||
        ContextCompat.checkSelfPermission(context, Manifest.permission.POST_NOTIFICATIONS) == PackageManager.PERMISSION_GRANTED

    private fun notify(app: AppRow) {
        val id = app.key.hashCode()
        val open = PendingIntent.getActivity(
            context, id,
            Intent(context, MainActivity::class.java).apply {
                putExtra(MainActivity.EXTRA_OPEN_APP, app.key)
                flags = Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_CLEAR_TOP
            },
            PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT
        )
        fun action(name: String, block: Boolean) = PendingIntent.getBroadcast(
            context, if (block) id else id xor 1,
            Intent(context, AlertActionReceiver::class.java).apply {
                action = name
                putExtra(AlertActionReceiver.EXTRA_KEY, app.key)
                putExtra(AlertActionReceiver.EXTRA_ID, id)
            },
            PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT
        )
        val notification = NotificationCompat.Builder(context, NetWardenApp.NOTIFICATION_CHANNEL_ALERTS)
            .setSmallIcon(R.drawable.ic_shield)
            .setContentTitle(context.getString(R.string.new_app_alert_title, app.name))
            .setContentText(context.getString(R.string.new_app_alert_text))
            .setContentIntent(open)
            .setAutoCancel(true)
            .addAction(0, context.getString(R.string.new_app_alert_block), action(AlertActionReceiver.ACTION_BLOCK, true))
            .addAction(0, context.getString(R.string.new_app_alert_allow), action(AlertActionReceiver.ACTION_ALLOW, false))
            .build()
        (context.getSystemService(Context.NOTIFICATION_SERVICE) as NotificationManager).notify(NOTIFICATION_TAG, id, notification)
    }

    companion object {
        const val NOTIFICATION_TAG = "new_app"
        private const val PREFS = "known_apps"
        private const val KEY_KNOWN = "known"
    }
}
