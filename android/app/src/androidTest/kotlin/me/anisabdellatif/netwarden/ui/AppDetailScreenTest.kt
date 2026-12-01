package me.anisabdellatif.netwarden.ui

import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollTo
import androidx.compose.ui.test.performTextInput
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import me.anisabdellatif.netwarden.R
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import uniffi.netandroid.AppRow
import uniffi.netandroid.Direction
import uniffi.netandroid.Feature
import uniffi.netandroid.Snapshot
import uniffi.netandroid.parseRate

@RunWith(AndroidJUnit4::class)
class AppDetailScreenTest {

    @get:Rule
    val composeTestRule = createComposeRule()

    private val context get() = InstrumentationRegistry.getInstrumentation().targetContext

    private fun createSnapshot(
        apps: List<AppRow> = emptyList(),
        blockerOn: Boolean = true,
        limiterOn: Boolean = true
    ): Snapshot = Snapshot(
        apps = apps,
        rateDown = 0.0,
        rateUp = 0.0,
        vpnRunning = true,
        monitor = Feature.Active,
        firewall = Feature.Active,
        limiter = Feature.Active,
        blockerOn = blockerOn,
        limiterOn = limiterOn,
        lastError = null,
        internetDown = 0.0,
        internetUp = 0.0,
        localDown = 0.0,
        localUp = 0.0
    )

    private fun createApp(
        key: String = "test.app",
        name: String = "Test App",
        packageName: String = "com.example.test",
        blocked: Boolean = false,
        limitDown: UInt? = null,
        limitUp: UInt? = null
    ): AppRow = AppRow(
        key = key,
        name = name,
        packageName = packageName,
        rateDown = 1000.0,
        rateUp = 500.0,
        totalDown = 10000uL,
        totalUp = 5000uL,
        connections = 1u,
        running = true,
        blocked = blocked,
        limitDown = limitDown,
        limitUp = limitUp,
        condRules = 0u,
        condBlocking = false
    )

    @Test
    fun blockToggleCallsBack() {
        val app = createApp(blocked = false)
        var blockedResult: Boolean? = null

        composeTestRule.setContent {
            AppDetailScreen(
                key = app.key,
                snapshot = createSnapshot(apps = listOf(app)),
                loadHistory = { emptyList() },
                loadConnections = { emptyList() },
                onBack = {},
                onSetBlocked = { blockedResult = it },
                onSetLimit = { _, _ -> },
                onResetTotals = {}
            )
        }

        composeTestRule.onNodeWithText(context.getString(R.string.detail_block_internet))
            .performScrollTo()
            .performClick()

        assertEquals(true, blockedResult)
    }

    @Test
    fun tappingPresetChipCallsOnSetLimit() {
        val app = createApp(limitDown = parseRate("256KB"))
        var limitDir: Direction? = null
        var limitVal: UInt? = null

        composeTestRule.setContent {
            AppDetailScreen(
                key = app.key,
                snapshot = createSnapshot(apps = listOf(app)),
                loadHistory = { emptyList() },
                loadConnections = { emptyList() },
                onBack = {},
                onSetBlocked = {},
                onSetLimit = { dir, limit ->
                    limitDir = dir
                    limitVal = limit
                },
                onResetTotals = {}
            )
        }

        composeTestRule.onNodeWithText(context.getString(R.string.detail_limit_preset_1m))
            .performScrollTo()
            .performClick()

        assertEquals(Direction.DOWN, limitDir)
        assertEquals(parseRate("1MB"), limitVal)
    }

    @Test
    fun badCustomInputShowsErrorText() {
        val app = createApp(limitDown = parseRate("1MB"))

        composeTestRule.setContent {
            AppDetailScreen(
                key = app.key,
                snapshot = createSnapshot(apps = listOf(app)),
                loadHistory = { emptyList() },
                loadConnections = { emptyList() },
                onBack = {},
                onSetBlocked = {},
                onSetLimit = { _, _ -> },
                onResetTotals = {}
            )
        }

        // Tap "Custom" chip to show custom rate text field
        composeTestRule.onNodeWithText(context.getString(R.string.detail_limit_custom))
            .performScrollTo()
            .performClick()

        // Find the custom rate text field and enter bad input
        composeTestRule.onNodeWithText(context.getString(R.string.detail_custom_download_label))
            .performScrollTo()
            .performTextInput("not-a-rate")

        // Tap the apply button
        composeTestRule.onNodeWithContentDescription(context.getString(R.string.detail_limit_apply))
            .performClick()

        // Verify error text is displayed
        composeTestRule.onNodeWithText(context.getString(R.string.detail_limit_rate_error))
            .assertIsDisplayed()
    }

    @Test
    fun turnOnLimiterNoticeButtonCallsCallback() {
        val app = createApp(limitDown = parseRate("1MB"))
        var limiterOnCalledWith: Boolean? = null

        composeTestRule.setContent {
            AppDetailScreen(
                key = app.key,
                snapshot = createSnapshot(apps = listOf(app), limiterOn = false),
                loadHistory = { emptyList() },
                loadConnections = { emptyList() },
                onBack = {},
                onSetBlocked = {},
                onSetLimit = { _, _ -> },
                onResetTotals = {},
                onSetLimiterOn = { limiterOnCalledWith = it }
            )
        }

        composeTestRule.onNodeWithText(context.getString(R.string.detail_turn_on_limiter))
            .performScrollTo()
            .assertIsDisplayed()
            .performClick()

        assertEquals(true, limiterOnCalledWith)
    }
}
