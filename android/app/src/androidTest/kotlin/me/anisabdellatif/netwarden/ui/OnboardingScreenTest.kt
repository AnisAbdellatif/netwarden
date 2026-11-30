package me.anisabdellatif.netwarden.ui

import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import me.anisabdellatif.netwarden.R
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith

@RunWith(AndroidJUnit4::class)
class OnboardingScreenTest {

    @get:Rule
    val composeTestRule = createComposeRule()

    private val context get() = InstrumentationRegistry.getInstrumentation().targetContext

    @Test
    fun continueCallsOnContinue() {
        var continued = false

        composeTestRule.setContent {
            OnboardingScreen(onContinue = { continued = true })
        }

        composeTestRule.onNodeWithText(context.getString(R.string.onboarding_continue)).performClick()
        assertTrue(continued)
    }
}
