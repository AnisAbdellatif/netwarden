package me.anisabdellatif.netwarden.ui

import androidx.compose.ui.semantics.ProgressBarRangeInfo
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.hasProgressBarRangeInfo
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onNodeWithText
import androidx.test.ext.junit.runners.AndroidJUnit4
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import uniffi.netandroid.Feature
import uniffi.netandroid.Snapshot

@RunWith(AndroidJUnit4::class)
class StatusScreenTest {

    @get:Rule
    val composeTestRule = createComposeRule()

    @Test
    fun nullSnapshotShowsProgressIndicator() {
        composeTestRule.setContent {
            StatusScreen(
                snapshot = null,
                onBack = {}
            )
        }

        composeTestRule.onNode(hasProgressBarRangeInfo(ProgressBarRangeInfo.Indeterminate))
            .assertIsDisplayed()
    }

    @Test
    fun unavailableLimiterShowsReasonText() {
        val snapshot = Snapshot(
            apps = emptyList(),
            rateDown = 0.0,
            rateUp = 0.0,
            vpnRunning = true,
            monitor = Feature.Active,
            firewall = Feature.Active,
            limiter = Feature.Unavailable("reason x"),
            blockerOn = true,
            limiterOn = false,
            lastError = null,
            internetDown = 0.0,
            internetUp = 0.0,
            localDown = 0.0,
            localUp = 0.0
        )

        composeTestRule.setContent {
            StatusScreen(
                snapshot = snapshot,
                onBack = {}
            )
        }

        composeTestRule.onNodeWithText("reason x").assertIsDisplayed()
    }
}
