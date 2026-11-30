package me.anisabdellatif.netwarden.ui

import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import me.anisabdellatif.netwarden.R
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith

@RunWith(AndroidJUnit4::class)
class SettingsScreenTest {

    @get:Rule
    val composeTestRule = createComposeRule()

    private val context get() = InstrumentationRegistry.getInstrumentation().targetContext

    @Test
    fun tappingBitsRowLabelCallsOnSetBits() {
        var bitsValue: Boolean? = null

        composeTestRule.setContent {
            SettingsScreen(
                settings = AppSettings(bits = false, hideSystem = false, onboarded = true),
                hasUsageAccess = false,
                onSetBits = { bitsValue = it },
                onSetHideSystem = {},
                onOpenUsageAccess = {},
                onShowOnboarding = {},
                onBack = {}
            )
        }

        // Tap the label (not the switch directly)
        composeTestRule.onNodeWithText(context.getString(R.string.settings_bits_title)).performClick()
        assertEquals(true, bitsValue)
    }

    @Test
    fun tappingUsageAccessRowCallsOnOpenUsageAccess() {
        var openedUsageAccess = false

        composeTestRule.setContent {
            SettingsScreen(
                settings = AppSettings(bits = false, hideSystem = false, onboarded = true),
                hasUsageAccess = false,
                onSetBits = {},
                onSetHideSystem = {},
                onOpenUsageAccess = { openedUsageAccess = true },
                onShowOnboarding = {},
                onBack = {}
            )
        }

        composeTestRule.onNodeWithText(context.getString(R.string.settings_usage_access_title)).performClick()
        assertTrue(openedUsageAccess)
    }
}
