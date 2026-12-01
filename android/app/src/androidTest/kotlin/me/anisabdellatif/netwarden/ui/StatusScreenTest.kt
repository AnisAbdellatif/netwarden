package me.anisabdellatif.netwarden.ui

import androidx.compose.ui.semantics.ProgressBarRangeInfo
import androidx.compose.ui.test.assertCountEquals
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.hasProgressBarRangeInfo
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollTo
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import me.anisabdellatif.netwarden.R
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import uniffi.netandroid.Feature
import uniffi.netandroid.Snapshot

@RunWith(AndroidJUnit4::class)
class StatusScreenTest {

    @get:Rule
    val composeTestRule = createComposeRule()

    private val context get() = InstrumentationRegistry.getInstrumentation().targetContext

    private fun sampleSnapshot(
        limiter: Feature = Feature.Idle
    ) = Snapshot(
        apps = emptyList(),
        rateDown = 0.0,
        rateUp = 0.0,
        vpnRunning = true,
        monitor = Feature.Active,
        firewall = Feature.Active,
        limiter = limiter,
        blockerOn = true,
        limiterOn = false,
        lastError = null,
        internetDown = 0.0,
        internetUp = 0.0,
        localDown = 0.0,
        localUp = 0.0
    )

    @Test
    fun nullSnapshotShowsProgressIndicator() {
        composeTestRule.setContent {
            StatusScreen(
                snapshot = null,
                rules = emptyList(),
                settings = AppSettings(),
                hasUsageAccess = false,
                onSetBits = {},
                onSetHideSystem = {},
                onSetStartOnBoot = {},
                onOpenUsageAccess = {},
                onShowOnboarding = {},
                onStartVpn = {}
            )
        }

        composeTestRule.onNode(hasProgressBarRangeInfo(ProgressBarRangeInfo.Indeterminate))
            .assertIsDisplayed()
    }

    @Test
    fun unavailableLimiterShowsReasonText() {
        composeTestRule.setContent {
            StatusScreen(
                snapshot = sampleSnapshot(limiter = Feature.Unavailable("reason x")),
                rules = emptyList(),
                settings = AppSettings(),
                hasUsageAccess = false,
                onSetBits = {},
                onSetHideSystem = {},
                onSetStartOnBoot = {},
                onOpenUsageAccess = {},
                onShowOnboarding = {},
                onStartVpn = {}
            )
        }

        composeTestRule.onNodeWithText("reason x").assertIsDisplayed()
    }

    @Test
    fun vpnOffShowsOffPillAndHidesReasonText() {
        composeTestRule.setContent {
            StatusScreen(
                snapshot = sampleSnapshot(limiter = Feature.Unavailable("reason x")).copy(vpnRunning = false),
                rules = emptyList(),
                settings = AppSettings(),
                hasUsageAccess = false,
                onSetBits = {},
                onSetHideSystem = {},
                onSetStartOnBoot = {},
                onOpenUsageAccess = {},
                onShowOnboarding = {},
                onStartVpn = {}
            )
        }

        composeTestRule.onAllNodesWithText(context.getString(R.string.status_pill_off)).assertCountEquals(3)
        composeTestRule.onNodeWithText("reason x").assertDoesNotExist()
    }

    @Test
    fun tappingBitsRowLabelCallsOnSetBits() {
        var bitsValue: Boolean? = null

        composeTestRule.setContent {
            StatusScreen(
                snapshot = sampleSnapshot(),
                rules = emptyList(),
                settings = AppSettings(bits = false),
                hasUsageAccess = false,
                onSetBits = { bitsValue = it },
                onSetHideSystem = {},
                onSetStartOnBoot = {},
                onOpenUsageAccess = {},
                onShowOnboarding = {},
                onStartVpn = {}
            )
        }

        composeTestRule.onNodeWithText(context.getString(R.string.settings_bits_title))
            .performScrollTo()
            .performClick()
        assertEquals(true, bitsValue)
    }

    @Test
    fun tappingHideSystemRowLabelCallsOnSetHideSystem() {
        var hideSystemValue: Boolean? = null

        composeTestRule.setContent {
            StatusScreen(
                snapshot = sampleSnapshot(),
                rules = emptyList(),
                settings = AppSettings(hideSystem = false),
                hasUsageAccess = false,
                onSetBits = {},
                onSetHideSystem = { hideSystemValue = it },
                onSetStartOnBoot = {},
                onOpenUsageAccess = {},
                onShowOnboarding = {},
                onStartVpn = {}
            )
        }

        composeTestRule.onNodeWithText(context.getString(R.string.settings_hide_system_title))
            .performScrollTo()
            .performClick()
        assertEquals(true, hideSystemValue)
    }

    @Test
    fun tappingStartAfterRebootRowLabelCallsOnSetStartOnBoot() {
        var startOnBootValue: Boolean? = null

        composeTestRule.setContent {
            StatusScreen(
                snapshot = sampleSnapshot(),
                rules = emptyList(),
                settings = AppSettings(startOnBoot = false),
                hasUsageAccess = false,
                onSetBits = {},
                onSetHideSystem = {},
                onSetStartOnBoot = { startOnBootValue = it },
                onOpenUsageAccess = {},
                onShowOnboarding = {},
                onStartVpn = {}
            )
        }

        composeTestRule.onNodeWithText(context.getString(R.string.settings_start_on_boot_title))
            .performScrollTo()
            .performClick()
        assertEquals(true, startOnBootValue)
    }

    @Test
    fun tappingUsageAccessRowCallsOnOpenUsageAccess() {
        var openedUsageAccess = false

        composeTestRule.setContent {
            StatusScreen(
                snapshot = sampleSnapshot(),
                rules = emptyList(),
                settings = AppSettings(),
                hasUsageAccess = false,
                onSetBits = {},
                onSetHideSystem = {},
                onSetStartOnBoot = {},
                onOpenUsageAccess = { openedUsageAccess = true },
                onShowOnboarding = {},
                onStartVpn = {}
            )
        }

        composeTestRule.onNodeWithText(context.getString(R.string.settings_usage_access_title))
            .performScrollTo()
            .performClick()
        assertTrue(openedUsageAccess)
    }

    @Test
    fun tappingHowItWorksRowCallsOnShowOnboarding() {
        var openedOnboarding = false

        composeTestRule.setContent {
            StatusScreen(
                snapshot = sampleSnapshot(),
                rules = emptyList(),
                settings = AppSettings(),
                hasUsageAccess = false,
                onSetBits = {},
                onSetHideSystem = {},
                onSetStartOnBoot = {},
                onOpenUsageAccess = {},
                onShowOnboarding = { openedOnboarding = true },
                onStartVpn = {}
            )
        }

        composeTestRule.onNodeWithText(context.getString(R.string.settings_how_it_works_title))
            .performScrollTo()
            .performClick()
        assertTrue(openedOnboarding)
    }

    @Test
    fun vpnOnWithStartedAtShowsStartedTimeInHeroSubtitle() {
        composeTestRule.setContent {
            StatusScreen(
                snapshot = sampleSnapshot(),
                rules = emptyList(),
                settings = AppSettings(),
                hasUsageAccess = false,
                vpnStartedAt = 1700000000000L,
                onSetBits = {},
                onSetHideSystem = {},
                onSetStartOnBoot = {},
                onOpenUsageAccess = {},
                onShowOnboarding = {},
                onStartVpn = {}
            )
        }

        composeTestRule.onNodeWithText("started", substring = true).assertIsDisplayed()
    }

    @Test
    fun lastErrorWithTimestampShowsErrorAndTime() {
        composeTestRule.setContent {
            StatusScreen(
                snapshot = sampleSnapshot().copy(lastError = "Stopped: another VPN app took over"),
                rules = emptyList(),
                settings = AppSettings(),
                hasUsageAccess = false,
                lastErrorAt = 1700000000000L,
                lastErrorText = "Stopped: another VPN app took over",
                onSetBits = {},
                onSetHideSystem = {},
                onSetStartOnBoot = {},
                onOpenUsageAccess = {},
                onShowOnboarding = {},
                onStartVpn = {}
            )
        }

        composeTestRule.onNodeWithText("Stopped: another VPN app took over").assertIsDisplayed()
    }
}
