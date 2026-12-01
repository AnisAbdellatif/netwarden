package me.anisabdellatif.netwarden.ui

import java.util.Calendar
import org.junit.Assert.assertEquals
import org.junit.Test
import uniffi.netandroid.DayUsage

class UsageHistoryCardTest {
    private fun day(start: Long, down: ULong, up: ULong = 0uL) = DayUsage(start, down, up)

    @Test
    fun summarizeFindsTotalAndPeak() {
        val s = summarize(listOf(day(0, 100uL), day(86400, 300uL, 100uL), day(172800, 50uL)))
        assertEquals(550.0, s.total, 0.0)
        assertEquals(1, s.peakIndex)
        assertEquals(400.0, s.peak, 0.0)
    }

    @Test
    fun summarizeEmptyHasNoPeak() {
        assertEquals(-1, summarize(listOf(day(0, 0uL), day(86400, 0uL))).peakIndex)
        assertEquals(-1, summarize(emptyList()).peakIndex)
    }

    @Test
    fun monthTotalCountsOnlyCurrentMonth() {
        val now = Calendar.getInstance().apply { set(2026, Calendar.MARCH, 15, 12, 0, 0) }
        fun at(month: Int, d: Int) = Calendar.getInstance().apply { set(2026, month, d, 0, 0, 0) }.timeInMillis / 1000
        val days = listOf(day(at(Calendar.FEBRUARY, 28), 1000uL), day(at(Calendar.MARCH, 1), 10uL), day(at(Calendar.MARCH, 15), 5uL))
        assertEquals(15.0, monthTotal(days, now), 0.0)
    }
}
