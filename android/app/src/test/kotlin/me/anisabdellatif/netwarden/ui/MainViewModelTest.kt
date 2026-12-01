package me.anisabdellatif.netwarden.ui

import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.launch
import kotlinx.coroutines.test.StandardTestDispatcher
import kotlinx.coroutines.test.resetMain
import kotlinx.coroutines.test.runTest
import kotlinx.coroutines.test.setMain
import me.anisabdellatif.netwarden.stats.UsageRow
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test
import uniffi.netandroid.AppRow
import uniffi.netandroid.Direction
import uniffi.netandroid.RuleRow

@OptIn(ExperimentalCoroutinesApi::class)
class MainViewModelTest {

    private val testDispatcher = StandardTestDispatcher()

    @Before
    fun setUp() {
        Dispatchers.setMain(testDispatcher)
    }

    @After
    fun tearDown() {
        Dispatchers.resetMain()
    }

    private fun createApp(
        key: String,
        name: String,
        packageName: String,
        rateDown: Double = 0.0,
        rateUp: Double = 0.0,
        totalDown: ULong = 0uL,
        totalUp: ULong = 0uL,
        blocked: Boolean = false,
        limitDown: UInt? = null,
        limitUp: UInt? = null
    ) = AppRow(
        key = key,
        name = name,
        packageName = packageName,
        rateDown = rateDown,
        rateUp = rateUp,
        totalDown = totalDown,
        totalUp = totalUp,
        connections = 0u,
        running = true,
        blocked = blocked,
        limitDown = limitDown,
        limitUp = limitUp,
        condRules = 0u,
        condBlocking = false
    )

    @Test
    fun queryFiltersByNameAndPackageNameCaseInsensitive() = runTest(testDispatcher) {
        val app1 = createApp("app1", "Firefox Browser", "org.mozilla.firefox")
        val app2 = createApp("app2", "Google Chrome", "com.android.chrome")
        val app3 = createApp("app3", "NetWarden", "me.anisabdellatif.netwarden")

        val core = FakeNetCore(currentSnapshot = FakeNetCore.createSnapshot(apps = listOf(app1, app2, app3), vpnRunning = true))
        val settings = FakeSettings()
        val device = FakeDeviceInfo()
        val viewModel = MainViewModel(core, settings, device, testDispatcher, clock = { 0L })

        backgroundScope.launch { viewModel.state.collect {} }
        testScheduler.runCurrent()

        assertEquals(3, viewModel.state.value.visibleApps.size)

        // Filter by name (case-insensitive uppercase)
        viewModel.setQuery("FIRE")
        testScheduler.runCurrent()
        assertEquals(listOf("app1"), viewModel.state.value.visibleApps.map { it.key })

        // Filter by package name
        viewModel.setQuery("mozilla")
        testScheduler.runCurrent()
        assertEquals(listOf("app1"), viewModel.state.value.visibleApps.map { it.key })

        // Filter by name substring
        viewModel.setQuery("chrome")
        testScheduler.runCurrent()
        assertEquals(listOf("app2"), viewModel.state.value.visibleApps.map { it.key })

        // Filter with no match
        viewModel.setQuery("unknown")
        testScheduler.runCurrent()
        assertTrue(viewModel.state.value.visibleApps.isEmpty())

        // Clear query
        viewModel.setQuery("")
        testScheduler.runCurrent()
        assertEquals(3, viewModel.state.value.visibleApps.size)
    }

    @Test
    fun hideSystemHidesIsSystemAppPackagesAndSystemUidKeys() = runTest(testDispatcher) {
        val appUser = createApp("user", "User App", "com.example.user")
        val appSysPkg = createApp("syspkg", "System Service", "com.android.systemui")
        val appSystem = createApp("sys", "System", "system")
        val appUid = createApp("uid", "Kernel UID", "uid:1000")

        val core = FakeNetCore(
            currentSnapshot = FakeNetCore.createSnapshot(
                apps = listOf(appUser, appSysPkg, appSystem, appUid),
                vpnRunning = true
            )
        )
        val settings = FakeSettings(AppSettings(hideSystem = false))
        val device = FakeDeviceInfo(systemPackages = setOf("com.android.systemui"))
        val viewModel = MainViewModel(core, settings, device, testDispatcher, clock = { 0L })

        backgroundScope.launch { viewModel.state.collect {} }
        testScheduler.runCurrent()

        // With hideSystem = false, all 4 apps are visible
        assertEquals(4, viewModel.state.value.visibleApps.size)

        // Enable hideSystem: only User App remains
        viewModel.setHideSystem(true)
        testScheduler.runCurrent()

        assertEquals(listOf("user"), viewModel.state.value.visibleApps.map { it.key })
    }

    @Test
    fun sortOrdersRateTotalNameCorrectly() = runTest(testDispatcher) {
        val appA = createApp("A", "Zeta", "pkg.z", rateDown = 10.0, rateUp = 20.0, totalDown = 100uL, totalUp = 200uL) // rate=30, total=300
        val appB = createApp("B", "Alpha", "pkg.a", rateDown = 100.0, rateUp = 200.0, totalDown = 10uL, totalUp = 20uL) // rate=300, total=30
        val appC = createApp("C", "Mango", "pkg.m", rateDown = 50.0, rateUp = 50.0, totalDown = 500uL, totalUp = 500uL) // rate=100, total=1000

        val core = FakeNetCore(currentSnapshot = FakeNetCore.createSnapshot(apps = listOf(appA, appB, appC), vpnRunning = true))
        val settings = FakeSettings()
        val device = FakeDeviceInfo()
        val viewModel = MainViewModel(core, settings, device, testDispatcher, clock = { 0L })

        backgroundScope.launch { viewModel.state.collect {} }
        testScheduler.runCurrent()

        // Default sort: Rate descending (B: 300, C: 100, A: 30)
        viewModel.setSort(AppSort.Rate)
        testScheduler.runCurrent()
        assertEquals(listOf("B", "C", "A"), viewModel.state.value.visibleApps.map { it.key })

        // Total descending (C: 1000, A: 300, B: 30)
        viewModel.setSort(AppSort.Total)
        testScheduler.runCurrent()
        assertEquals(listOf("C", "A", "B"), viewModel.state.value.visibleApps.map { it.key })

        // Name ascending case-insensitive (Alpha, Mango, Zeta)
        viewModel.setSort(AppSort.Name)
        testScheduler.runCurrent()
        assertEquals(listOf("B", "C", "A"), viewModel.state.value.visibleApps.map { it.key })
    }

    @Test
    fun settingsChangesAppearInStateWithoutWaitingAPoll() = runTest(testDispatcher) {
        val core = FakeNetCore()
        val settings = FakeSettings(AppSettings(bits = false, hideSystem = false, onboarded = false))
        val device = FakeDeviceInfo()
        val viewModel = MainViewModel(core, settings, device, testDispatcher, clock = { 0L })

        backgroundScope.launch { viewModel.state.collect {} }
        testScheduler.runCurrent()

        assertFalse(viewModel.state.value.settings.bits)
        assertFalse(viewModel.state.value.settings.hideSystem)
        assertFalse(viewModel.state.value.settings.onboarded)

        viewModel.setBits(true)
        testScheduler.runCurrent()
        assertTrue(viewModel.state.value.settings.bits)

        viewModel.setSiUnits(true)
        testScheduler.runCurrent()
        assertTrue(viewModel.state.value.settings.siUnits)

        viewModel.setHideSystem(true)
        testScheduler.runCurrent()
        assertTrue(viewModel.state.value.settings.hideSystem)

        viewModel.setOnboarded(true)
        testScheduler.runCurrent()
        assertTrue(viewModel.state.value.settings.onboarded)

        viewModel.setStartOnBoot(false)
        testScheduler.runCurrent()
        assertFalse(viewModel.state.value.settings.startOnBoot)
    }

    @Test
    fun setStartOnBootUpdatesSettingsInState() = runTest(testDispatcher) {
        val core = FakeNetCore()
        val settings = FakeSettings(AppSettings(startOnBoot = true))
        val device = FakeDeviceInfo()
        val viewModel = MainViewModel(core, settings, device, testDispatcher, clock = { 0L })

        backgroundScope.launch { viewModel.state.collect {} }
        testScheduler.runCurrent()

        assertTrue(viewModel.state.value.settings.startOnBoot)

        viewModel.setStartOnBoot(false)
        testScheduler.runCurrent()

        assertFalse(viewModel.state.value.settings.startOnBoot)
    }

    @Test
    fun usageLoadedOnlyWhenVpnOffAndAccessGrantedAndFilteredByHideSystem() = runTest(testDispatcher) {
        val usageUser = UsageRow(1001, "com.example.user", "User App", 100, 200)
        val usageSystemNull = UsageRow(1000, null, "System", 50, 50)
        val usageSysPkg = UsageRow(1002, "com.android.systemui", "System UI", 30, 30)
        val rawUsage = listOf(usageUser, usageSystemNull, usageSysPkg)

        val core = FakeNetCore(currentSnapshot = FakeNetCore.createSnapshot(vpnRunning = true))
        val settings = FakeSettings(AppSettings(hideSystem = false))
        val device = FakeDeviceInfo(
            systemPackages = setOf("com.android.systemui"),
            usageAccessGranted = true,
            usageRows = rawUsage
        )
        val viewModel = MainViewModel(core, settings, device, testDispatcher, clock = { 0L })

        backgroundScope.launch { viewModel.state.collect {} }
        testScheduler.runCurrent()

        // 1. VPN on + Access granted -> usage empty
        assertTrue(viewModel.state.value.usage.isEmpty())

        // 2. VPN off + Access NOT granted -> usage empty
        core.currentSnapshot = FakeNetCore.createSnapshot(vpnRunning = false)
        device.usageAccessGranted = false
        viewModel.refresh()
        testScheduler.runCurrent()
        assertTrue(viewModel.state.value.usage.isEmpty())

        // 3. VPN off + Access granted + hideSystem false -> all usage returned
        device.usageAccessGranted = true
        viewModel.refreshUsage()
        testScheduler.runCurrent()
        assertEquals(3, viewModel.state.value.usage.size)

        // 4. VPN off + Access granted + hideSystem true -> only User App returned
        viewModel.setHideSystem(true)
        testScheduler.runCurrent()
        assertEquals(listOf(usageUser), viewModel.state.value.usage)
    }

    @Test
    fun actionsCallCoreWithRightArgumentsAndTriggerRefresh() = runTest(testDispatcher) {
        val app = createApp("app1", "Firefox", "org.mozilla.firefox", totalDown = 500uL, totalUp = 200uL)
        val core = FakeNetCore(currentSnapshot = FakeNetCore.createSnapshot(apps = listOf(app), vpnRunning = true))
        val settings = FakeSettings()
        val device = FakeDeviceInfo()
        val viewModel = MainViewModel(core, settings, device, testDispatcher, clock = { 0L })

        backgroundScope.launch { viewModel.state.collect {} }
        testScheduler.runCurrent()

        // setBlocked
        viewModel.setBlocked("app1", true)
        testScheduler.runCurrent()
        assertEquals(listOf(FakeNetCore.SetBlockedCall("app1", true)), core.setBlockedCalls)
        assertTrue(viewModel.state.value.visibleApps.first { it.key == "app1" }.blocked)

        // setLimit
        viewModel.setLimit("app1", Direction.DOWN, 256000u)
        testScheduler.runCurrent()
        assertEquals(listOf(FakeNetCore.SetLimitCall("app1", Direction.DOWN, 256000u)), core.setLimitCalls)
        assertEquals(256000u, viewModel.state.value.visibleApps.first { it.key == "app1" }.limitDown)

        // clearRules
        viewModel.clearRules("app1")
        testScheduler.runCurrent()
        assertEquals(listOf("app1"), core.clearRulesCalls)
        val clearedApp = viewModel.state.value.visibleApps.first { it.key == "app1" }
        assertFalse(clearedApp.blocked)
        assertEquals(null, clearedApp.limitDown)

        // resetTotals
        viewModel.resetTotals("app1")
        testScheduler.runCurrent()
        assertEquals(listOf("app1"), core.resetTotalsCalls)
        val resetApp = viewModel.state.value.visibleApps.first { it.key == "app1" }
        assertEquals(0uL, resetApp.totalDown)
        assertEquals(0uL, resetApp.totalUp)

        // setBlockerOn
        viewModel.setBlockerOn(true)
        testScheduler.runCurrent()
        assertEquals(listOf(true), core.setBlockerOnCalls)
        assertTrue(viewModel.state.value.snapshot?.blockerOn == true)

        // setLimiterOn
        viewModel.setLimiterOn(true)
        testScheduler.runCurrent()
        assertEquals(listOf(true), core.setLimiterOnCalls)
        assertTrue(viewModel.state.value.snapshot?.limiterOn == true)
    }

    @Test
    fun rulesListComesFromCoreRules() = runTest(testDispatcher) {
        val rule1 = RuleRow("app1", "Firefox", "org.mozilla.firefox", true, null, null, condRules = 0u)
        val rule2 = RuleRow("app2", "Chrome", "com.android.chrome", false, 100000u, null, condRules = 0u)
        val core = FakeNetCore(rulesList = listOf(rule1, rule2))
        val settings = FakeSettings()
        val device = FakeDeviceInfo()
        val viewModel = MainViewModel(core, settings, device, testDispatcher, clock = { 0L })

        backgroundScope.launch { viewModel.state.collect {} }
        testScheduler.runCurrent()

        assertEquals(listOf(rule1, rule2), viewModel.state.value.rules)
    }

    @Test
    fun persistedRevokeErrorShowsWhenVpnStoppedAndSnapshotHasNoError() = runTest(testDispatcher) {
        val core = FakeNetCore(currentSnapshot = FakeNetCore.createSnapshot(vpnRunning = false))
        val device = FakeDeviceInfo(recordedErrorText = "x")
        val viewModel = MainViewModel(
            core = core,
            settings = FakeSettings(),
            device = device,
            dispatcher = testDispatcher,
            clock = { 0L },
            wallClock = { 1000L }
        )

        backgroundScope.launch { viewModel.state.collect {} }
        testScheduler.runCurrent()

        assertEquals("x", viewModel.state.value.lastErrorText)
        assertEquals(1000L, viewModel.state.value.lastErrorAt)
    }

    @Test
    fun errorIsStampedOnceAndKeepsItsFirstTimeAndNewErrorGetsNewTime() = runTest(testDispatcher) {
        var currentWallTime = 1000L
        val core = FakeNetCore(
            currentSnapshot = FakeNetCore.createSnapshot(
                vpnRunning = false
            ).copy(lastError = "Connection refused")
        )
        val settings = FakeSettings()
        val device = FakeDeviceInfo()
        val viewModel = MainViewModel(
            core = core,
            settings = settings,
            device = device,
            dispatcher = testDispatcher,
            clock = { 0L },
            wallClock = { currentWallTime }
        )

        backgroundScope.launch { viewModel.state.collect {} }
        testScheduler.runCurrent()

        // Stamped once with current time
        assertEquals(1000L, viewModel.state.value.lastErrorAt)
        assertEquals(1000L, device.lastErrorAt("Connection refused"))

        // Time passes, poll again with the same error text
        currentWallTime = 2000L
        viewModel.refresh()
        testScheduler.runCurrent()

        // Keeps its first time
        assertEquals(1000L, viewModel.state.value.lastErrorAt)
        assertEquals(1000L, device.lastErrorAt("Connection refused"))

        // New error text arrives
        currentWallTime = 3000L
        core.currentSnapshot = core.currentSnapshot.copy(lastError = "Another VPN started")
        viewModel.refresh()
        testScheduler.runCurrent()

        // New error text gets new time
        assertEquals(3000L, viewModel.state.value.lastErrorAt)
        assertEquals(3000L, device.lastErrorAt("Another VPN started"))
    }

    @Test
    fun todayBytesPopulatedWhenVpnOnAndUsageAccessGranted() = runTest(testDispatcher) {
        val row1 = UsageRow(1001, "org.mozilla.firefox", "Firefox", 300L, 200L)
        val row2 = UsageRow(1002, "com.android.chrome", "Chrome", 500L, 500L)
        val core = FakeNetCore(currentSnapshot = FakeNetCore.createSnapshot(vpnRunning = true))
        val settings = FakeSettings()
        val device = FakeDeviceInfo(
            usageAccessGranted = true,
            usageRows = listOf(row1, row2)
        )
        val viewModel = MainViewModel(core, settings, device, testDispatcher, clock = { 0L })

        backgroundScope.launch { viewModel.state.collect {} }
        testScheduler.runCurrent()

        assertEquals(
            mapOf("org.mozilla.firefox" to 500L, "com.android.chrome" to 1000L),
            viewModel.state.value.todayBytes
        )
    }
}
