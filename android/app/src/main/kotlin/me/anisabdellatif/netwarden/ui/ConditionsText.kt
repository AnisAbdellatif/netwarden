package me.anisabdellatif.netwarden.ui

import android.content.Context
import androidx.annotation.PluralsRes
import androidx.annotation.StringRes
import me.anisabdellatif.netwarden.R
import uniffi.netandroid.BudgetPeriod
import uniffi.netandroid.CondAction
import uniffi.netandroid.CondRule
import uniffi.netandroid.NetKind
import uniffi.netandroid.Trigger
import uniffi.netandroid.formatBytes
import uniffi.netandroid.formatRate
import java.time.DayOfWeek
import java.time.Instant
import java.time.ZoneId
import java.time.format.TextStyle
import java.util.Locale

/** Text lookups the summary builder needs; a fake in unit tests, Android resources in the app. */
internal interface CondFormat {
    fun string(@StringRes id: Int, vararg args: Any): String
    fun plural(@PluralsRes id: Int, n: Int, vararg args: Any): String
    fun rate(bytesPerSec: UInt): String
    fun bytes(bytes: ULong): String

    /** Short weekday name, 0 = Monday. */
    fun dayName(index: Int): String
}

internal class AndroidCondFormat(private val context: Context) : CondFormat {
    override fun string(id: Int, vararg args: Any) = context.getString(id, *args)
    override fun plural(id: Int, n: Int, vararg args: Any) = context.resources.getQuantityString(id, n, *args)
    override fun rate(bytesPerSec: UInt) = formatRate(bytesPerSec.toDouble())
    override fun bytes(bytes: ULong) = formatBytes(bytes.toDouble())
    override fun dayName(index: Int): String =
        DayOfWeek.of(index + 1).getDisplayName(TextStyle.SHORT, Locale.getDefault())
}

/** One line such as "Block on mobile data" or "Block after 500 MB a month (312 MB used)". */
internal fun conditionSummary(rule: CondRule, used: ULong?, nowUnix: Long, f: CondFormat): String {
    val action = when (val a = rule.action) {
        CondAction.Block -> f.string(R.string.cond_action_block)
        is CondAction.Limit -> f.string(R.string.cond_action_limit, limitText(a.down, a.up, f))
    }
    val trigger = when (val t = rule.trigger) {
        is Trigger.Network -> f.string(
            when (t.kind) {
                NetKind.WIFI -> R.string.cond_trigger_wifi
                NetKind.CELLULAR -> R.string.cond_trigger_cellular
                NetKind.OTHER -> R.string.cond_trigger_other
                NetKind.OFFLINE -> R.string.cond_trigger_offline
            }
        )
        Trigger.Roaming -> f.string(R.string.cond_trigger_roaming)
        is Trigger.Until -> {
            val mins = ((t.unixSecs.toLong() - nowUnix + 59) / 60).coerceAtLeast(1).toInt()
            if (mins < 60) f.plural(R.plurals.cond_trigger_until_min, mins, mins)
            else f.string(R.string.cond_trigger_until_hm, mins / 60, mins % 60)
        }
        is Trigger.Schedule -> f.string(
            R.string.cond_trigger_schedule,
            formatMinute(t.startMinute.toInt()),
            formatMinute(t.endMinute.toInt()),
            daysText(t.daysMask.toInt(), f)
        )
        Trigger.ScreenOff -> f.string(R.string.cond_trigger_screen_off)
        Trigger.Background -> f.string(R.string.cond_trigger_background)
        is Trigger.Budget -> {
            val base = f.string(
                if (t.period is BudgetPeriod.Daily) R.string.cond_trigger_budget_daily else R.string.cond_trigger_budget_monthly,
                f.bytes(t.bytes)
            )
            if (used == null) base else f.string(R.string.cond_with_used, base, f.bytes(used))
        }
    }
    return f.string(R.string.cond_summary, action, trigger)
}

private fun limitText(down: UInt?, up: UInt?, f: CondFormat) = when {
    down != null && up != null -> f.string(R.string.cond_limit_both, f.rate(down), f.rate(up))
    down != null -> f.string(R.string.cond_limit_down, f.rate(down))
    up != null -> f.string(R.string.cond_limit_up, f.rate(up))
    else -> ""
}

internal fun formatMinute(minute: Int) = "%02d:%02d".format(minute / 60, minute % 60)

/** Bit 0 = Monday. A single run of 3+ days reads "Mon–Fri"; anything else is a comma list. */
internal fun daysText(mask: Int, f: CondFormat): String {
    val days = (0..6).filter { mask shr it and 1 == 1 }
    if (days.size == 7) return f.string(R.string.cond_days_all)
    if (days.size >= 3 && days.last() - days.first() == days.size - 1) {
        return f.string(R.string.cond_days_range, f.dayName(days.first()), f.dayName(days.last()))
    }
    return days.joinToString(", ") { f.dayName(it) }
}

/** "500", "500MB", "1.5 GB", "2gb": binary units like the rest of NetWarden. Null when invalid or zero. */
internal fun parseBytes(text: String, defaultMultiplier: Long = MB): ULong? {
    val match = Regex("""^\s*(\d+(?:[.,]\d+)?)\s*([a-zA-Z]*)\s*$""").matchEntire(text) ?: return null
    val multiplier = when (match.groupValues[2].lowercase()) {
        "" -> defaultMultiplier
        "kb", "k" -> 1L shl 10
        "mb", "m" -> MB
        "gb", "g" -> GB
        else -> return null
    }
    val bytes = match.groupValues[1].replace(',', '.').toDouble() * multiplier
    return if (bytes >= 1 && bytes < 1e15) bytes.toULong() else null
}

internal const val MB = 1L shl 20
internal const val GB = 1L shl 30

/** Next occurrence of a local clock time: today if still ahead, otherwise tomorrow. */
internal fun nextClockTimeUnix(now: Instant, zone: ZoneId, hour: Int, minute: Int): Long {
    val today = now.atZone(zone).toLocalDate().atTime(hour, minute).atZone(zone)
    return (if (today.toInstant().isAfter(now)) today else today.plusDays(1)).toEpochSecond()
}
