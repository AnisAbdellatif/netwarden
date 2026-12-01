package me.anisabdellatif.netwarden.vpn

import android.app.NotificationManager
import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import androidx.core.app.NotificationCompat
import androidx.core.content.edit
import me.anisabdellatif.netwarden.NetWardenApp
import me.anisabdellatif.netwarden.R
import me.anisabdellatif.netwarden.ui.MainActivity
import uniffi.netandroid.BudgetPeriod
import uniffi.netandroid.BudgetStatus
import uniffi.netandroid.CondAction
import uniffi.netandroid.NetCoreInterface
import uniffi.netandroid.Trigger

internal enum class BudgetLevel { Warn, Reached }

internal data class BudgetAlert(val status: BudgetStatus, val level: BudgetLevel)

internal data class BudgetEvaluation(val alerts: List<BudgetAlert>, val posted: Set<String>)

/**
 * Pure once-per-period logic. [posted] holds "ruleId:periodStart:level" markers; a rule that jumps
 * straight past 100 % posts only the "reached" alert. Markers of finished periods are dropped.
 */
internal fun evaluateBudgets(statuses: List<BudgetStatus>, posted: Set<String>): BudgetEvaluation {
    fun prefix(s: BudgetStatus) = "${s.ruleId}:${s.periodStartUnix}:"
    val live = statuses.map(::prefix).toSet()
    val next = posted.filterTo(mutableSetOf()) { marker -> live.any { marker.startsWith(it) } }
    val alerts = mutableListOf<BudgetAlert>()
    for (s in statuses) {
        if (s.limit == 0uL) continue
        val level = when {
            s.used >= s.limit -> BudgetLevel.Reached
            s.used * 5uL >= s.limit * 4uL -> BudgetLevel.Warn
            else -> continue
        }
        val marker = prefix(s) + level
        if (marker !in next) alerts += BudgetAlert(s, level)
        next += marker
        if (level == BudgetLevel.Reached) next += prefix(s) + BudgetLevel.Warn
    }
    return BudgetEvaluation(alerts, next)
}

/** Posts the 80 % / 100 % alerts. Call from the periodic loop; it throttles itself to every 30 s. */
internal class BudgetNotifier(private val context: Context, private val core: NetCoreInterface) {
    private val prefs = context.getSharedPreferences("budget_alerts", Context.MODE_PRIVATE)
    private var lastRun = 0L

    fun tick(now: Long = System.currentTimeMillis()) {
        if (now - lastRun < 30_000) return
        lastRun = now
        val statuses = core.budgetStatus()
        val result = evaluateBudgets(statuses, prefs.getStringSet(KEY, emptySet()).orEmpty())
        if (result.posted != prefs.getStringSet(KEY, emptySet())) {
            prefs.edit { putStringSet(KEY, result.posted) }
        }
        if (result.alerts.isEmpty()) return
        val rules = core.condRules(null).associateBy { it.id }
        val nm = context.getSystemService(Context.NOTIFICATION_SERVICE) as NotificationManager
        for (alert in result.alerts) {
            val rule = rules[alert.status.ruleId]
            val monthly = (rule?.trigger as? Trigger.Budget)?.period is BudgetPeriod.Monthly
            val text = when {
                alert.level == BudgetLevel.Warn ->
                    context.getString(if (monthly) R.string.budget_warn_monthly else R.string.budget_warn_daily, alert.status.name)
                rule?.action is CondAction.Limit -> context.getString(R.string.budget_reached_limited, alert.status.name)
                else -> context.getString(R.string.budget_reached_blocked, alert.status.name)
            }
            val open = PendingIntent.getActivity(
                context, 0,
                Intent(context, MainActivity::class.java).apply { flags = Intent.FLAG_ACTIVITY_SINGLE_TOP },
                PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT
            )
            nm.notify(
                "budget:${alert.status.ruleId}:${alert.level}".hashCode(),
                NotificationCompat.Builder(context, NetWardenApp.NOTIFICATION_CHANNEL_ALERTS)
                    .setSmallIcon(R.drawable.ic_shield)
                    .setContentText(text)
                    .setContentTitle(context.getString(R.string.app_name))
                    .setContentIntent(open)
                    .setAutoCancel(true)
                    .build()
            )
        }
    }

    private companion object {
        const val KEY = "posted"
    }
}
