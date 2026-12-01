package me.anisabdellatif.netwarden.vpn

import android.app.usage.UsageEvents
import android.app.usage.UsageStatsManager
import android.content.Context
import android.os.PowerManager
import me.anisabdellatif.netwarden.stats.UsageStatsReader
import uniffi.netandroid.NetCoreInterface
import uniffi.netandroid.Trigger

/**
 * Feeds the foreground package to [ContextReporter] for Background rules. Call [tick] every 2 s; it only
 * queries usage events while the screen is on, usage access is granted and an enabled Background rule exists.
 */
internal class ForegroundWatcher(
    private val context: Context,
    private val core: NetCoreInterface,
    private val reporter: () -> ContextReporter?
) {
    private val power = context.getSystemService(Context.POWER_SERVICE) as PowerManager
    private val usage = context.getSystemService(Context.USAGE_STATS_SERVICE) as UsageStatsManager
    private var since = 0L
    private var running = false

    fun tick(now: Long = System.currentTimeMillis()) {
        val wanted = power.isInteractive && UsageStatsReader.hasAccess(context) &&
            core.condRules(null).any { it.enabled && it.trigger is Trigger.Background }
        if (!wanted) {
            // Unknown foreground fails open (rule inactive).
            if (running) reporter()?.setForeground(null)
            running = false
            return
        }
        if (!running) since = now - 10 * 60_000
        running = true
        val events = usage.queryEvents(since, now)
        val event = UsageEvents.Event()
        var latest: String? = null
        while (events.hasNextEvent()) {
            events.getNextEvent(event)
            @Suppress("DEPRECATION")
            if (event.eventType == UsageEvents.Event.ACTIVITY_RESUMED || event.eventType == UsageEvents.Event.MOVE_TO_FOREGROUND) {
                latest = event.packageName
            }
        }
        since = now - 1_000
        if (latest != null) reporter()?.setForeground(latest)
    }

    fun stop() {
        if (running) reporter()?.setForeground(null)
        running = false
    }
}
