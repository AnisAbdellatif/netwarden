package me.anisabdellatif.netwarden.ui

import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import me.anisabdellatif.netwarden.R
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import uniffi.netandroid.RuleRow

@RunWith(AndroidJUnit4::class)
class RulesScreenTest {

    @get:Rule
    val composeTestRule = createComposeRule()

    private val context get() = InstrumentationRegistry.getInstrumentation().targetContext

    @Test
    fun emptyStateTextShownWhenNoRules() {
        composeTestRule.setContent {
            RulesScreen(
                rules = emptyList(),
                blockerOn = true,
                limiterOn = true,
                onSetBlockerOn = {},
                onSetLimiterOn = {},
                onRuleClick = {},
                onClear = {}
            )
        }

        composeTestRule.onNodeWithText(context.getString(R.string.rules_empty)).assertIsDisplayed()
    }

    @Test
    fun filterChipsFilter() {
        val rules = listOf(
            RuleRow("app1", "Firefox", "org.mozilla.firefox", blocked = true, limitDown = null, limitUp = null, condRules = 0u),
            RuleRow("app2", "Chrome", "com.android.chrome", blocked = false, limitDown = 1024u * 1024u, limitUp = null, condRules = 0u),
            RuleRow("app3", "Signal", "org.thoughtcrime.securesms", blocked = true, limitDown = null, limitUp = 512u * 1024u, condRules = 0u)
        )

        composeTestRule.setContent {
            RulesScreen(
                rules = rules,
                blockerOn = true,
                limiterOn = true,
                onSetBlockerOn = {},
                onSetLimiterOn = {},
                onRuleClick = {},
                onClear = {}
            )
        }

        // Initially all 3 are displayed
        composeTestRule.onNodeWithText("Firefox").assertIsDisplayed()
        composeTestRule.onNodeWithText("Chrome").assertIsDisplayed()
        composeTestRule.onNodeWithText("Signal").assertIsDisplayed()

        // Filter to Blocked
        composeTestRule.onNodeWithText(context.getString(R.string.rules_filter_blocked, 2)).performClick()
        composeTestRule.onNodeWithText("Firefox").assertIsDisplayed()
        composeTestRule.onNodeWithText("Signal").assertIsDisplayed()
        composeTestRule.onNodeWithText("Chrome").assertDoesNotExist()

        // Filter to Limited
        composeTestRule.onNodeWithText(context.getString(R.string.rules_filter_limited, 2)).performClick()
        composeTestRule.onNodeWithText("Chrome").assertIsDisplayed()
        composeTestRule.onNodeWithText("Signal").assertIsDisplayed()
        composeTestRule.onNodeWithText("Firefox").assertDoesNotExist()

        // Filter back to All
        composeTestRule.onNodeWithText(context.getString(R.string.rules_filter_all, 3)).performClick()
        composeTestRule.onNodeWithText("Firefox").assertIsDisplayed()
        composeTestRule.onNodeWithText("Chrome").assertIsDisplayed()
        composeTestRule.onNodeWithText("Signal").assertIsDisplayed()
    }

    @Test
    fun deleteDialogRemoveCallsOnClear() {
        val rule = RuleRow(
            key = "app1",
            name = "Firefox",
            packageName = "org.mozilla.firefox",
            blocked = true,
            limitDown = null,
            limitUp = null,
            condRules = 0u
        )
        var clearedKey: String? = null

        composeTestRule.setContent {
            RulesScreen(
                rules = listOf(rule),
                blockerOn = true,
                limiterOn = true,
                onSetBlockerOn = {},
                onSetLimiterOn = {},
                onRuleClick = {},
                onClear = { clearedKey = it }
            )
        }

        composeTestRule.onNodeWithText("Firefox").assertIsDisplayed()

        // Tap delete icon to open confirmation dialog
        composeTestRule.onNodeWithContentDescription(context.getString(R.string.rules_cd_delete, "Firefox")).performClick()
        composeTestRule.onNodeWithText(context.getString(R.string.rules_dialog_title_format, "Firefox")).assertIsDisplayed()

        // Cancel
        composeTestRule.onNodeWithText(context.getString(R.string.common_cancel)).performClick()
        assertNull(clearedKey)
        composeTestRule.onNodeWithText(context.getString(R.string.rules_dialog_title_format, "Firefox")).assertDoesNotExist()

        // Open dialog again and click Remove
        composeTestRule.onNodeWithContentDescription(context.getString(R.string.rules_cd_delete, "Firefox")).performClick()
        composeTestRule.onNodeWithText(context.getString(R.string.rules_dialog_confirm)).performClick()
        assertEquals("app1", clearedKey)
    }

    @Test
    fun turnOnBannerCallsOnSetLimiterOn() {
        val rule = RuleRow(
            key = "app1",
            name = "Video player",
            packageName = "com.video",
            blocked = false,
            limitDown = 1024u * 1024u,
            limitUp = null,
            condRules = 0u
        )
        var limiterTurnedOn = false

        composeTestRule.setContent {
            RulesScreen(
                rules = listOf(rule),
                blockerOn = true,
                limiterOn = false,
                onSetBlockerOn = {},
                onSetLimiterOn = { limiterTurnedOn = it },
                onRuleClick = {},
                onClear = {}
            )
        }

        val expectedBanner = context.resources.getQuantityString(R.plurals.rules_banner_limiter_off, 1, 1)
        composeTestRule.onNodeWithText(expectedBanner).assertIsDisplayed()

        // Tap "Turn on" button on the banner
        composeTestRule.onNodeWithText(context.getString(R.string.rules_banner_turn_on)).performClick()
        assertTrue(limiterTurnedOn)
    }
}
