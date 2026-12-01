package me.anisabdellatif.netwarden.ui.screenshots

import android.app.Application
import android.os.Looper
import androidx.activity.ComponentActivity
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.Surface
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.test.ComposeUiTest
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.onRoot
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.v2.runAndroidComposeUiTest
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.dp
import com.github.takahirom.roborazzi.captureRoboImage
import java.util.TimeZone
import me.anisabdellatif.netwarden.R
import me.anisabdellatif.netwarden.stats.UsageRow
import me.anisabdellatif.netwarden.ui.AppDetailScreen
import me.anisabdellatif.netwarden.ui.AppSettings
import me.anisabdellatif.netwarden.ui.ConditionsSection
import me.anisabdellatif.netwarden.ui.ConditionsViewModel
import me.anisabdellatif.netwarden.ui.AppsScreen
import me.anisabdellatif.netwarden.ui.DomainsViewModel
import me.anisabdellatif.netwarden.ui.OnboardingScreen
import me.anisabdellatif.netwarden.ui.RulesScreen
import me.anisabdellatif.netwarden.ui.StatusScreen
import me.anisabdellatif.netwarden.ui.UsageHistoryCard
import me.anisabdellatif.netwarden.ui.theme.NetWardenTheme
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import uniffi.netandroid.AppRow
import uniffi.netandroid.BudgetPeriod
import uniffi.netandroid.BudgetStatus
import uniffi.netandroid.CondAction
import uniffi.netandroid.CondRule
import uniffi.netandroid.NetKind
import uniffi.netandroid.Trigger
import uniffi.netandroid.Connection
import uniffi.netandroid.DayUsage
import uniffi.netandroid.DnsStats
import uniffi.netandroid.DomainRule
import uniffi.netandroid.Feature
import uniffi.netandroid.HostList
import uniffi.netandroid.NetCore
import uniffi.netandroid.NoHandle
import uniffi.netandroid.RuleRow
import uniffi.netandroid.Snapshot

/** Layout regression suite. Goldens: `src/test/screenshots/<screen>_<config>.png`. See android/TESTING.md. */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(application = Application::class) // not NetWardenApp: no real core on the JVM
class ScreenshotTest {

    private class Cfg(val id: String, val qualifiers: String, val dark: Boolean = false, val fontScale: Float = 1f)

    private val configs = listOf(
        Cfg("phone", "w411dp-h891dp-xxhdpi"),
        Cfg("landscape", "w891dp-h411dp-land-xxhdpi"),
        Cfg("tablet", "w1280dp-h800dp-xhdpi"),
        Cfg("dark", "w411dp-h891dp-night-xxhdpi", dark = true),
        Cfg("font2", "w411dp-h891dp-xxhdpi", fontScale = 2f),
    )

    @Before
    fun pinEnvironment() = TimeZone.setDefault(TimeZone.getTimeZone("UTC"))

    /** Adding a screen = one `@Test fun x() = shoot("x") { ... }`; `interact` runs before the capture. */
    @OptIn(ExperimentalTestApi::class)
    private fun shoot(name: String, interact: ComposeUiTest.() -> Unit = {}, content: @Composable (compact: Boolean) -> Unit) {
        for (cfg in configs) {
            RuntimeEnvironment.setQualifiers(cfg.qualifiers)
            runAndroidComposeUiTest<ComponentActivity> {
                setContent {
                    val density = LocalDensity.current
                    CompositionLocalProvider(LocalDensity provides Density(density.density, cfg.fontScale)) {
                        NetWardenTheme(darkTheme = cfg.dark, dynamicColor = false) {
                            @Suppress("ConfigurationScreenWidthHeight") // fixed qualifiers per config, never changes at runtime
                            content(LocalConfiguration.current.screenWidthDp < 600)
                        }
                    }
                }
                interact()
                mainClock.advanceTimeBy(500) // finish animations / LaunchedEffects
                onRoot().captureRoboImage("src/test/screenshots/${name}_${cfg.id}.png")
            }
        }
    }

    @Test fun apps_vpn_on() = shoot("apps_vpn_on") { compact ->
        AppsScreen(
            snapshot = snapshot(vpn = true), visibleApps = apps, compact = compact,
            todayBytes = mapOf("org.mozilla.firefox" to 358_612_992L, "com.android.chrome" to 52_428_800L),
            onAppClick = {}, onStartVpn = {}, onStopVpn = {}, onSetBlockerOn = {}, onSetLimiterOn = {},
        )
    }

    @Test fun apps_vpn_off() = shoot("apps_vpn_off") { compact ->
        AppsScreen(
            snapshot = snapshot(vpn = false), hasUsageAccess = true, compact = compact, usage = usage,
            lastErrorAt = ERROR_AT, lastErrorText = "VPN revoked by another app",
            onAppClick = {}, onStartVpn = {}, onStopVpn = {}, onSetBlockerOn = {}, onSetLimiterOn = {},
        )
    }

    @Test fun app_detail() = shoot("app_detail") { compact ->
        AppDetailScreen(
            key = "app1", snapshot = snapshot(vpn = true), rules = rules,
            loadHistory = { emptyList() }, loadConnections = { connections },
            onBack = {}, onSetBlocked = {}, onSetLimit = { _, _ -> }, onResetTotals = {}, showBack = compact,
        )
    }

    @Test fun rules_apps() {
        val vm = domainsVm() // built outside composition: it blocks until the fake core has loaded
        shoot("rules_apps") { RulesScreen(
            rules = rules, blockerOn = true, limiterOn = true, onSetBlockerOn = {}, onSetLimiterOn = {},
            onRuleClick = {}, onClear = {}, domains = vm,
        ) }
    }

    @Test fun rules_domains() {
        val vm = domainsVm()
        shoot("rules_domains", interact = {
            onNodeWithText(RuntimeEnvironment.getApplication().getString(R.string.domains_title))
                .performClick()
        }) {
            RulesScreen(
                rules = rules, blockerOn = true, limiterOn = true, onSetBlockerOn = {}, onSetLimiterOn = {},
                onRuleClick = {}, onClear = {}, domains = vm,
            )
        }
    }

    @Test fun status() = shoot("status") {
        StatusScreen(
            snapshot = snapshot(vpn = true), rules = rules, settings = AppSettings(), hasUsageAccess = true,
            onSetBits = {}, onSetHideSystem = {}, onSetStartOnBoot = {}, onOpenUsageAccess = {},
            onShowOnboarding = {}, onStartVpn = {}, vpnStartedAt = STARTED_AT,
            lastErrorAt = ERROR_AT, lastErrorText = "VPN revoked by another app",
            deviceHistory = listOf(
                uniffi.netandroid.RatePoint(200_000f, 30_000f),
                uniffi.netandroid.RatePoint(650_000f, 80_000f),
                uniffi.netandroid.RatePoint(420_000f, 45_000f),
                uniffi.netandroid.RatePoint(980_000f, 110_000f),
            ),
        )
    }

    @Test fun onboarding() = shoot("onboarding") { OnboardingScreen(onContinue = {}) }

    @Test fun usage_history_card() = shoot("usage_history_card") {
        Surface { UsageHistoryCard(key = null, load = { history }) }
    }

    @OptIn(ExperimentalTestApi::class)
    @Test fun conditions_section() {
        val vm = conditionsVm()
        shoot("conditions_section", interact = {
            val active = RuntimeEnvironment.getApplication().getString(R.string.cond_active_now)
            waitUntil(timeoutMillis = 5_000) { onAllNodesWithText(active).fetchSemanticsNodes().isNotEmpty() }
        }) {
            Surface { ConditionsSection(key = "app1", model = vm, hasUsageAccess = false, onOpenUsageAccess = {}, modifier = Modifier.padding(16.dp)) }
        }
    }

    // ---- deterministic fake data ----
    private companion object {
        const val STARTED_AT = 1_773_000_000_000L // 2026-03-08 20:00 UTC
        val FRESH = 4_102_444_800L.toULong() // year 2100: never stale, so the VM skips its network refresh
        const val ERROR_AT = 1_772_000_000_000L // 2026-02-25, never "today"

        fun app(key: String, name: String, pkg: String, blocked: Boolean = false, limitDown: UInt? = null) = AppRow(
            key = key, name = name, packageName = pkg, rateDown = 120_000.0, rateUp = 30_000.0,
            totalDown = 48_000_000uL, totalUp = 6_000_000uL, connections = 3u, running = true,
            blocked = blocked, limitDown = limitDown, limitUp = null, condRules = 0u, condBlocking = false,
        )

        val apps = listOf(
            app("app1", "Firefox Browser", "org.mozilla.firefox", limitDown = 1_048_576u),
            app("app2", "Google Chrome", "com.android.chrome", blocked = true),
            app("app3", "Video Player", "com.example.video"),
            app("app4", "Messenger", "com.example.chat", limitDown = 262_144u),
        )

        fun snapshot(vpn: Boolean) = Snapshot(
            apps = apps, rateDown = 480_000.0, rateUp = 120_000.0, vpnRunning = vpn,
            monitor = Feature.Active, firewall = Feature.Active, limiter = Feature.Active,
            blockerOn = true, limiterOn = true, lastError = null,
            internetDown = 480_000.0, internetUp = 120_000.0, localDown = 0.0, localUp = 0.0,
        )

        val rules = apps.filter { it.blocked || it.limitDown != null }.map {
            RuleRow(it.key, it.name, it.packageName, it.blocked, it.limitDown, it.limitUp)
        }

        val usage = listOf(
            UsageRow(10001, "com.example.video", "Video Player", 734_003_200L, 52_428_800L),
            UsageRow(10002, "org.mozilla.firefox", "Firefox Browser", 188_743_680L, 20_971_520L),
            UsageRow(10003, "com.example.chat", "Messenger", 9_437_184L, 3_145_728L),
        )

        val connections = listOf(
            Connection("TCP", "151.101.1.69:443", "ESTABLISHED", "www.wikipedia.org", 1_240_000uL, 48_000uL),
            Connection("TCP", "142.250.74.46:443", "ESTABLISHED", "www.google.com", 320_000uL, 12_000uL),
            Connection("UDP", "1.1.1.1:53", "", null),
        )

        // 14 days from 2026-03-01 UTC (a fixed past month, so the "this month" total is stable).
        val history = (0 until 14).map { DayUsage(1_772_323_200L + it * 86_400L, (50L + (it * 37) % 90).toULong() * 1_048_576uL, (5L + it % 4).toULong() * 1_048_576uL) }
    }

    /** A real [NetCore] shell (no native handle) whose domain calls return fixed data. */
    private fun domainsVm(): DomainsViewModel {
        val core = object : NetCore(NoHandle) {
            override fun domainRules() = listOf(DomainRule("*.doubleclick.net", null), DomainRule("tracker.example.com", "app1"))
            override fun dnsStats() = DnsStats(1_204uL, 312uL)
            override fun hostLists() = listOf(
                HostList("https://example.com/hosts.txt", "StevenBlack unified", true, 78_231u, FRESH),
                HostList("https://example.org/ads.txt", "Ad servers", false, 3_412u, FRESH),
            )
        }
        val vm = DomainsViewModel(core)
        while (vm.state.value.rules.isEmpty()) { shadowOf(Looper.getMainLooper()).idle(); Thread.sleep(10) }
        return vm
    }

    /** Fixed rules with no clock dependence (no `Until`): Wi-Fi block (active), weeknight schedule limit, monthly budget. */
    private fun conditionsVm(): ConditionsViewModel {
        fun rule(id: ULong, action: CondAction, trigger: Trigger, enabled: Boolean = true) =
            CondRule(id, "app1", "Firefox Browser", "org.mozilla.firefox", action, trigger, enabled)
        val core = object : NetCore(NoHandle) {
            override fun condRules(key: String?) = listOf(
                rule(1uL, CondAction.Block, Trigger.Network(NetKind.WIFI)),
                rule(2uL, CondAction.Limit(262_144u, null), Trigger.Schedule(0b0011111u, 1320u, 420u), enabled = false),
                rule(3uL, CondAction.Block, Trigger.Budget(BudgetPeriod.Monthly(1u), 2_147_483_648uL)),
            )
            override fun activeCondRuleIds() = listOf(1uL)
            override fun budgetStatus() = listOf(BudgetStatus(3uL, "app1", "Firefox Browser", 1_610_612_736uL, 2_147_483_648uL, 1_772_323_200L))
        }
        return ConditionsViewModel(core)
    }
}
