package me.anisabdellatif.netwarden.ui

import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import me.anisabdellatif.netwarden.R
import me.anisabdellatif.netwarden.stats.UsageRow
import org.junit.Assert.assertTrue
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

    private fun createSnapshot(
        vpnRunning: Boolean,
        blockerOn: Boolean = false,
        limiterOn: Boolean = false,
        apps: List<AppRow> = emptyList(),
        lastError: String? = null
    ): Snapshot = Snapshot(
        apps = apps,
        rateDown = 1000.0,
        rateUp = 500.0,
        vpnRunning = vpnRunning,
        monitor = Feature.Active,
        firewall = Feature.Active,
        limiter = Feature.Idle,
        blockerOn = blockerOn,
        limiterOn = limiterOn,
        lastError = lastError,
        internetDown = 1000.0,
        internetUp = 500.0,
        localDown = 0.0,
        localUp = 0.0
    )

    private fun createApp(
        key: String,
        name: String,
        packageName: String,
        blocked: Boolean = false
    ): AppRow = AppRow(
        key = key,
        name = name,
        packageName = packageName,
        rateDown = 100.0,
        rateUp = 50.0,
        totalDown = 1000uL,
        totalUp = 500uL,
        connections = 2u,
        running = true,
        blocked = blocked,
        limitDown = null,
        limitUp = null,
        condRules = 0u,
        condBlocking = false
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

    @Test
    fun heroShowsMonitoringOnAndStopButtonContentDescription() {
        composeTestRule.setContent {
            AppsScreen(
                snapshot = createSnapshot(vpnRunning = true),
                onAppClick = {},
                onStartVpn = {},
                onStopVpn = {},
                onSetBlockerOn = {},
                onSetLimiterOn = {}
            )
        }

        composeTestRule.onNodeWithText(context.getString(R.string.apps_monitoring_on), substring = true, ignoreCase = true)
            .assertIsDisplayed()
        composeTestRule.onNodeWithContentDescription(context.getString(R.string.cd_stop_monitoring))
            .assertIsDisplayed()
    }

    @Test
    fun vpnOffShowsStartMonitoringButtonThatCallsOnStartVpn() {
        var startCalled = false
        composeTestRule.setContent {
            AppsScreen(
                snapshot = createSnapshot(vpnRunning = false),
                onAppClick = {},
                onStartVpn = { startCalled = true },
                onStopVpn = {},
                onSetBlockerOn = {},
                onSetLimiterOn = {}
            )
        }

        composeTestRule.onNodeWithText(context.getString(R.string.apps_start_monitoring))
            .assertIsDisplayed()
            .performClick()

        assertTrue(startCalled)
    }

    @Test
    fun blockerRowToggles() {
        var blockerToggled = false
        composeTestRule.setContent {
            AppsScreen(
                snapshot = createSnapshot(vpnRunning = true, blockerOn = false),
                onAppClick = {},
                onStartVpn = {},
                onStopVpn = {},
                onSetBlockerOn = { blockerToggled = true },
                onSetLimiterOn = {}
            )
        }

        composeTestRule.onNodeWithText(context.getString(R.string.apps_blocker_switch))
            .assertIsDisplayed()
            .performClick()

        assertTrue(blockerToggled)
    }

    @Test
    fun blockedBadgeRenderedForBlockedApp() {
        val app = createApp("app1", "Firefox", "org.mozilla.firefox", blocked = true)

        composeTestRule.setContent {
            AppsScreen(
                snapshot = createSnapshot(vpnRunning = true),
                visibleApps = listOf(app),
                onAppClick = {},
                onStartVpn = {},
                onStopVpn = {},
                onSetBlockerOn = {},
                onSetLimiterOn = {}
            )
        }

        composeTestRule.onNodeWithText("Firefox").assertIsDisplayed()
        composeTestRule.onNodeWithText(context.getString(R.string.apps_badge_blocked)).assertIsDisplayed()
    }

    @Test
    fun usageRowsRenderWhenOff() {
        val usageRow = UsageRow(
            uid = 10001,
            label = "Video Player",
            packageName = "com.example.video",
            rxBytes = 1048576L,
            txBytes = 524288L
        )

        composeTestRule.setContent {
            AppsScreen(
                snapshot = createSnapshot(vpnRunning = false),
                hasUsageAccess = true,
                usage = listOf(usageRow),
                onAppClick = {},
                onStartVpn = {},
                onStopVpn = {},
                onSetBlockerOn = {},
                onSetLimiterOn = {}
            )
        }

        composeTestRule.onNodeWithText("Video Player").assertIsDisplayed()
        composeTestRule.onNodeWithText(context.getString(R.string.apps_usage_today_title)).assertIsDisplayed()
    }

    @Test
    fun appRowShowsTodayBytesWhenAvailable() {
        val app = createApp("app1", "Firefox", "org.mozilla.firefox")

        composeTestRule.setContent {
            AppsScreen(
                snapshot = createSnapshot(vpnRunning = true),
                visibleApps = listOf(app),
                todayBytes = mapOf("org.mozilla.firefox" to 358612992L),
                onAppClick = {},
                onStartVpn = {},
                onStopVpn = {},
                onSetBlockerOn = {},
                onSetLimiterOn = {}
            )
        }

        composeTestRule.onNodeWithText("Firefox").assertIsDisplayed()
        composeTestRule.onNodeWithText("342 MB today").assertIsDisplayed()
    }

    @Test
    fun appRowShowsTotalWhenTodayBytesNotAvailable() {
        val app = createApp("app1", "Firefox", "org.mozilla.firefox")

        composeTestRule.setContent {
            AppsScreen(
                snapshot = createSnapshot(vpnRunning = true),
                visibleApps = listOf(app),
                todayBytes = emptyMap(),
                onAppClick = {},
                onStartVpn = {},
                onStopVpn = {},
                onSetBlockerOn = {},
                onSetLimiterOn = {}
            )
        }

        composeTestRule.onNodeWithText("Firefox").assertIsDisplayed()
        composeTestRule.onNodeWithText("total", substring = true).assertIsDisplayed()
    }

    @Test
    fun errorBannerShowsStoppedAtTimeWhenLastErrorAtKnown() {
        composeTestRule.setContent {
            AppsScreen(
                snapshot = createSnapshot(vpnRunning = false, lastError = "another VPN app took over"),
                lastErrorAt = 1700000000000L,
                lastErrorText = "another VPN app took over",
                onAppClick = {},
                onStartVpn = {},
                onStopVpn = {},
                onSetBlockerOn = {},
                onSetLimiterOn = {}
            )
        }

        composeTestRule.onNodeWithText("Stopped at", substring = true).assertIsDisplayed()
        composeTestRule.onNodeWithText("another VPN app took over", substring = true).assertIsDisplayed()
    }
}
