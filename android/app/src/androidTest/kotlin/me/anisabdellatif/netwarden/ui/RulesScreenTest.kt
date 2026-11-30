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
                onRuleClick = {},
                onClear = {},
                onBack = {}
            )
        }

        composeTestRule.onNodeWithText(context.getString(R.string.rules_empty)).assertIsDisplayed()
    }

    @Test
    fun rowShowsNameAndBlockedAndConfirmDialogClearsRule() {
        val rule = RuleRow(
            key = "app1",
            name = "Firefox",
            packageName = "org.mozilla.firefox",
            blocked = true,
            limitDown = null,
            limitUp = null
        )
        var clearedKey: String? = null

        composeTestRule.setContent {
            RulesScreen(
                rules = listOf(rule),
                onRuleClick = {},
                onClear = { clearedKey = it },
                onBack = {}
            )
        }

        // Row shows name and "Blocked"
        composeTestRule.onNodeWithText("Firefox").assertIsDisplayed()
        composeTestRule.onNodeWithText(context.getString(R.string.rules_badge_blocked)).assertIsDisplayed()

        // Tap delete button to open confirm dialog
        composeTestRule.onNodeWithContentDescription(context.getString(R.string.rules_cd_delete, "Firefox")).performClick()
        composeTestRule.onNodeWithText(context.getString(R.string.rules_dialog_message, "Firefox")).assertIsDisplayed()

        // Cancel dialog: onClear is not called and dialog closes
        composeTestRule.onNodeWithText(context.getString(R.string.common_cancel)).performClick()
        assertNull(clearedKey)
        composeTestRule.onNodeWithText(context.getString(R.string.rules_dialog_message, "Firefox")).assertDoesNotExist()

        // Open confirm dialog again and confirm
        composeTestRule.onNodeWithContentDescription(context.getString(R.string.rules_cd_delete, "Firefox")).performClick()
        composeTestRule.onNodeWithText(context.getString(R.string.rules_dialog_confirm)).performClick()
        assertEquals("app1", clearedKey)
    }
}
