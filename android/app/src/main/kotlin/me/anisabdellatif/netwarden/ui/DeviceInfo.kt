package me.anisabdellatif.netwarden.ui

import android.content.Context
import android.content.pm.ApplicationInfo
import android.content.pm.PackageManager
import android.os.Build
import java.util.concurrent.ConcurrentHashMap
import me.anisabdellatif.netwarden.stats.UsageRow
import me.anisabdellatif.netwarden.stats.UsageStatsReader
import me.anisabdellatif.netwarden.vpn.VpnPrefs

interface DeviceInfo {
    fun isSystemApp(packageName: String): Boolean
    fun hasUsageAccess(): Boolean
    fun usageToday(): List<UsageRow>
    fun vpnStartedAt(): Long?
    fun lastErrorText(): String?
    fun lastErrorAt(errorText: String): Long?
    fun recordError(errorText: String, at: Long)
}

class AndroidDeviceInfo(private val context: Context) : DeviceInfo {
    private val packageManager: PackageManager = context.packageManager
    private val cache = ConcurrentHashMap<String, Boolean>()

    override fun isSystemApp(packageName: String): Boolean {
        if (packageName == "system" || packageName.startsWith("uid:")) {
            return true
        }
        return cache.getOrPut(packageName) {
            try {
                if (packageManager.getLaunchIntentForPackage(packageName) != null) {
                    false
                } else {
                    val appInfo = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
                        packageManager.getApplicationInfo(
                            packageName,
                            PackageManager.ApplicationInfoFlags.of(0)
                        )
                    } else {
                        @Suppress("DEPRECATION")
                        packageManager.getApplicationInfo(packageName, 0)
                    }
                    (appInfo.flags and (ApplicationInfo.FLAG_SYSTEM or ApplicationInfo.FLAG_UPDATED_SYSTEM_APP)) != 0
                }
            } catch (_: Exception) {
                false
            }
        }
    }

    override fun hasUsageAccess(): Boolean = UsageStatsReader.hasAccess(context)

    override fun usageToday(): List<UsageRow> = UsageStatsReader.today(context)

    override fun vpnStartedAt(): Long? = VpnPrefs.startedAt(context)

    override fun lastErrorText(): String? = VpnPrefs.lastErrorText(context)

    override fun lastErrorAt(errorText: String): Long? = VpnPrefs.lastErrorAt(context, errorText)

    override fun recordError(errorText: String, at: Long) {
        VpnPrefs.recordError(context, errorText, at)
    }
}
