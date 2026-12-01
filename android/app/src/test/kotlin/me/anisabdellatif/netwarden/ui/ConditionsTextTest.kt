package me.anisabdellatif.netwarden.ui

import me.anisabdellatif.netwarden.R
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test
import uniffi.netandroid.BudgetPeriod
import uniffi.netandroid.CondAction
import uniffi.netandroid.CondRule
import uniffi.netandroid.NetKind
import uniffi.netandroid.Trigger
import java.time.Instant
import java.time.ZoneId

/** Renders "<resource id>[args]" so tests check which string and arguments the builder picked. */
private object FakeFormat : CondFormat {
    override fun string(id: Int, vararg args: Any) = "$id${args.toList()}"
    override fun plural(id: Int, n: Int, vararg args: Any) = "$id#$n${args.toList()}"
    override fun rate(bytesPerSec: UInt) = "r$bytesPerSec"
    override fun bytes(bytes: ULong) = "b$bytes"
    override fun dayName(index: Int) = "d$index"
}

private fun rule(action: CondAction, trigger: Trigger) = CondRule(1uL, "k", "App", "pkg", action, trigger, true)

private fun summary(action: CondAction, trigger: Trigger, used: ULong? = null, now: Long = 1000) =
    conditionSummary(rule(action, trigger), used, now, FakeFormat)

class ConditionsTextTest {
    private val block = CondAction.Block
    private fun s(vararg parts: Any) = FakeFormat.string(R.string.cond_summary, *parts)

    @Test fun networkTriggers() {
        assertEquals(
            s(FakeFormat.string(R.string.cond_action_block), FakeFormat.string(R.string.cond_trigger_cellular)),
            summary(block, Trigger.Network(NetKind.CELLULAR))
        )
        assertEquals(
            s(FakeFormat.string(R.string.cond_action_block), FakeFormat.string(R.string.cond_trigger_wifi)),
            summary(block, Trigger.Network(NetKind.WIFI))
        )
    }

    @Test fun untilShowsMinutesThenHours() {
        // 58 min left, rounded up
        assertEquals(
            s(FakeFormat.string(R.string.cond_action_block), FakeFormat.plural(R.plurals.cond_trigger_until_min, 58, 58)),
            summary(block, Trigger.Until((1000 + 58 * 60 - 10).toULong()))
        )
        assertEquals(
            s(FakeFormat.string(R.string.cond_action_block), FakeFormat.string(R.string.cond_trigger_until_hm, 8, 0)),
            summary(block, Trigger.Until((1000 + 8 * 3600).toULong()))
        )
    }

    @Test fun limitScheduleWithRange() {
        val action = CondAction.Limit(125_000u, null)
        val trigger = Trigger.Schedule(0b0011111u, (22 * 60).toUShort(), (7 * 60).toUShort())
        val days = FakeFormat.string(R.string.cond_days_range, "d0", "d4")
        assertEquals(
            s(
                FakeFormat.string(R.string.cond_action_limit, FakeFormat.string(R.string.cond_limit_down, "r125000")),
                FakeFormat.string(R.string.cond_trigger_schedule, "22:00", "07:00", days)
            ),
            summary(action, trigger)
        )
    }

    @Test fun budgetUsedOnlyWhenKnown() {
        val trigger = Trigger.Budget(BudgetPeriod.Monthly(1u), 500uL)
        val base = FakeFormat.string(R.string.cond_trigger_budget_monthly, "b500")
        val action = FakeFormat.string(R.string.cond_action_block)
        assertEquals(s(action, base), summary(block, trigger))
        assertEquals(s(action, FakeFormat.string(R.string.cond_with_used, base, "b312")), summary(block, trigger, used = 312uL))
    }

    @Test fun days() {
        assertEquals(FakeFormat.string(R.string.cond_days_all), daysText(0b1111111, FakeFormat))
        assertEquals("d0, d2", daysText(0b0000101, FakeFormat))
        assertEquals("d5, d6", daysText(0b1100000, FakeFormat))
        assertEquals("d0, d1, d3", daysText(0b0001011, FakeFormat))
        assertEquals(FakeFormat.string(R.string.cond_days_range, "d1", "d3"), daysText(0b0001110, FakeFormat))
    }

    @Test fun parseBytesUnits() {
        assertEquals(500uL * 1048576uL, parseBytes("500"))
        assertEquals(500uL * 1048576uL, parseBytes(" 500 mb "))
        assertEquals(1_610_612_736uL, parseBytes("1.5GB"))
        assertEquals(1_610_612_736uL, parseBytes("1,5 g"))
        assertEquals(2uL * 1073741824uL, parseBytes("2", GB))
        assertEquals(1024uL, parseBytes("1kb"))
    }

    @Test fun parseBytesRejectsInvalid() {
        for (bad in listOf("", "abc", "-5", "0", "0MB", "5 furlongs", "1e9", "1.2.3", "MB")) assertNull(bad, parseBytes(bad))
    }

    @Test fun nextClockTimeRollsToTomorrow() {
        val utc = ZoneId.of("UTC")
        val now = Instant.parse("2026-03-10T12:00:00Z")
        assertEquals(Instant.parse("2026-03-10T18:30:00Z").epochSecond, nextClockTimeUnix(now, utc, 18, 30))
        assertEquals(Instant.parse("2026-03-11T08:00:00Z").epochSecond, nextClockTimeUnix(now, utc, 8, 0))
    }
}
