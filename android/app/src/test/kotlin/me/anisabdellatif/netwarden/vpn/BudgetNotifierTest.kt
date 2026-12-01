package me.anisabdellatif.netwarden.vpn

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import uniffi.netandroid.BudgetStatus

class BudgetNotifierTest {
    private fun status(used: ULong, id: ULong = 1uL, period: Long = 100) =
        BudgetStatus(id, "k", "App", used, 100uL, period)

    private fun levels(e: BudgetEvaluation) = e.alerts.map { it.level }

    @Test fun belowEightyPercentIsQuiet() {
        assertTrue(evaluateBudgets(listOf(status(79uL)), emptySet()).alerts.isEmpty())
    }

    @Test fun warnsOnceAtEightyThenReachedOnce() {
        var e = evaluateBudgets(listOf(status(80uL)), emptySet())
        assertEquals(listOf(BudgetLevel.Warn), levels(e))
        e = evaluateBudgets(listOf(status(90uL)), e.posted)
        assertTrue(e.alerts.isEmpty())
        e = evaluateBudgets(listOf(status(100uL)), e.posted)
        assertEquals(listOf(BudgetLevel.Reached), levels(e))
        e = evaluateBudgets(listOf(status(150uL)), e.posted)
        assertTrue(e.alerts.isEmpty())
    }

    @Test fun jumpingPastLimitPostsOnlyReached() {
        val e = evaluateBudgets(listOf(status(120uL)), emptySet())
        assertEquals(listOf(BudgetLevel.Reached), levels(e))
        assertTrue(evaluateBudgets(listOf(status(120uL)), e.posted).alerts.isEmpty())
    }

    @Test fun newPeriodNotifiesAgainAndOldMarkersAreDropped() {
        val first = evaluateBudgets(listOf(status(100uL, period = 100)), emptySet())
        val next = evaluateBudgets(listOf(status(85uL, period = 200)), first.posted)
        assertEquals(listOf(BudgetLevel.Warn), levels(next))
        assertTrue(next.posted.none { it.startsWith("1:100:") })
    }

    @Test fun rulesAreIndependentAndZeroLimitIgnored() {
        val zero = BudgetStatus(3uL, "k", "App", 5uL, 0uL, 100)
        val e = evaluateBudgets(listOf(status(85uL, 1uL), status(100uL, 2uL), zero), emptySet())
        assertEquals(listOf(1uL to BudgetLevel.Warn, 2uL to BudgetLevel.Reached), e.alerts.map { it.status.ruleId to it.level })
    }
}
