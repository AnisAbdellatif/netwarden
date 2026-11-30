package me.anisabdellatif.netwarden.ui

import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onNodeWithText
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import me.anisabdellatif.netwarden.R
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import uniffi.netandroid.AppRow
import uniffi.netandroid.Feature
import uniffi.netandroid.Snapshot

@RunWith(AndroidJUnit4::class)
class AppsScreenTest {

    @get:Rule
    val composeTestRule = createComposeRule()

    private val context get() = InstrumentationRegistry.getInstrumentation().targetContext

    private fun createSnapshot(vpnRunning: Boolean): Snapshot = Snapshot(
        apps = emptyList(),
        rateDown = 0.0,
        rateUp = 0.0,
        vpnRunning = vpnRunning,
        monitor = Feature.Active,
        firewall = Feature.Active,
        limiter = Feature.Idle,
        blockerOn = false,
        limiterOn = false,
        lastError = null,
        internetDown = 0.0,
        internetUp = 0.0,
        localDown = 0.0,
        localUp = 0.0
    )

    private fun createApp(key: String, name: String, packageName: String): AppRow = AppRow(
        key = key,
        name = name,
        packageName = packageName,
        rateDown = 100.0,
        rateUp = 50.0,
        totalDown = 1000uL,
        totalUp = 500uL,
        connections = 2u,
        running = true,
        blocked = false,
        limitDown = null,
        limitUp = null
    )

    @Test
    fun vpnOffAndNoUsageAccessShowsGrantAccessCard() {
        composeTestRule.setContent {
            AppsScreen(
                snapshot = createSnapshot(vpnRunning = false),
                hasUsageAccess = false,
                onAppClick = {},
                onStartVpn = {},
                onStopVpn = {},
                onSetBlockerOn = {},
                onSetLimiterOn = {}
            )
        }

        composeTestRule.onNodeWithText(context.getString(R.string.apps_usage_permission_title))
            .assertIsDisplayed()
        composeTestRule.onNodeWithText(context.getString(R.string.apps_usage_permission_button))
            .assertIsDisplayed()
    }

    @Test
    fun vpnOnShowsAppRowsByName() {
        val app1 = createApp("app1", "Firefox Browser", "org.mozilla.firefox")
        val app2 = createApp("app2", "Google Chrome", "com.android.chrome")

        composeTestRule.setContent {
            AppsScreen(
                snapshot = createSnapshot(vpnRunning = true),
                visibleApps = listOf(app1, app2),
                hasUsageAccess = false,
                onAppClick = {},
                onStartVpn = {},
                onStopVpn = {},
                onSetBlockerOn = {},
                onSetLimiterOn = {}
            )
        }

        composeTestRule.onNodeWithText("Firefox Browser").assertIsDisplayed()
        composeTestRule.onNodeWithText("Google Chrome").assertIsDisplayed()
    }
}
