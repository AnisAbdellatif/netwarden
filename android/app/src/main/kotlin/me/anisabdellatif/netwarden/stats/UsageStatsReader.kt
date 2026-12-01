package me.anisabdellatif.netwarden.stats

import android.app.AppOpsManager
import android.app.usage.NetworkStats
import android.app.usage.NetworkStatsManager
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.net.ConnectivityManager
import android.os.Process
import android.provider.Settings
import android.util.Log
import java.time.LocalDate
import java.time.ZoneId

data class UsageRow(
    val uid: Int,
    val packageName: String?,
    val label: String,
    val rxBytes: Long,
    val txBytes: Long
)

/**
 * Reads Android per-app network usage statistics.
 *
 * Must be called off the main thread as querying [NetworkStatsManager] and resolving
 * package labels via [PackageManager] performs disk and IPC operations.
 *
 * Note on API choice: [NetworkStatsManager.querySummary] with NetworkTemplate is system-only
 * (`@SystemApi`). The public non-system API available to applications is
 * `querySummary(int networkType, String subscriberId, long startTime, long endTime)` using
 * [ConnectivityManager.TYPE_WIFI] and [ConnectivityManager.TYPE_MOBILE].
 */
object UsageStatsReader {
    private const val TAG = "UsageStatsReader"

    @Suppress("DEPRECATION")
    fun hasAccess(ctx: Context): Boolean {
        val appOps = ctx.getSystemService(Context.APP_OPS_SERVICE) as? AppOpsManager ?: return false
        val mode = appOps.unsafeCheckOpNoThrow(
            AppOpsManager.OPSTR_GET_USAGE_STATS,
            Process.myUid(),
            ctx.packageName
        )
        return mode == AppOpsManager.MODE_ALLOWED
    }

    fun accessIntent(): Intent = Intent(Settings.ACTION_USAGE_ACCESS_SETTINGS)

    fun today(ctx: Context): List<UsageRow> {
        if (!hasAccess(ctx)) return emptyList()

        val nsm = ctx.getSystemService(Context.NETWORK_STATS_SERVICE) as? NetworkStatsManager
            ?: return emptyList()

        val start = LocalDate.now().atStartOfDay(ZoneId.systemDefault()).toInstant().toEpochMilli()
        val end = System.currentTimeMillis()

        val rxTotals = HashMap<Int, Long>()
        val txTotals = HashMap<Int, Long>()

        fun collect(networkType: Int) {
            try {
                @Suppress("DEPRECATION")
                val stats = nsm.querySummary(networkType, null, start, end) ?: return
                stats.use {
                    val bucket = NetworkStats.Bucket()
                    while (it.hasNextBucket()) {
                        it.getNextBucket(bucket)
                        val uid = bucket.uid
                        rxTotals[uid] = (rxTotals[uid] ?: 0L) + bucket.rxBytes
                        txTotals[uid] = (txTotals[uid] ?: 0L) + bucket.txBytes
                    }
                }
            } catch (e: Exception) {
                Log.w(TAG, "Failed to query network summary for type $networkType", e)
            }
        }

        @Suppress("DEPRECATION")
        collect(ConnectivityManager.TYPE_WIFI)
        @Suppress("DEPRECATION")
        collect(ConnectivityManager.TYPE_MOBILE)

        val uids = (rxTotals.keys + txTotals.keys).toSet()
        val pm = ctx.packageManager
        val systemLabel = ctx.getString(me.anisabdellatif.netwarden.R.string.common_system)
        return uids.map { uid ->
            val (pkg, label) = resolveAppInfo(pm, uid, systemLabel)
            val rx = rxTotals[uid] ?: 0L
            val tx = txTotals[uid] ?: 0L
            UsageRow(uid = uid, packageName = pkg, label = label, rxBytes = rx, txBytes = tx)
        }.sortedByDescending { it.rxBytes + it.txBytes }
    }

    private fun resolveAppInfo(pm: PackageManager, uid: Int, systemLabel: String): Pair<String?, String> {
        if (uid == 0 || uid == 1000) {
            return Pair(null, systemLabel)
        }
        val pkg = pm.getPackagesForUid(uid)?.firstOrNull() ?: return Pair(null, systemLabel)
        return try {
            val appInfo = pm.getApplicationInfo(pkg, 0)
            val label = pm.getApplicationLabel(appInfo).toString()
            Pair(pkg, label)
        } catch (_: PackageManager.NameNotFoundException) {
            Pair(null, systemLabel)
        }
    }
}
