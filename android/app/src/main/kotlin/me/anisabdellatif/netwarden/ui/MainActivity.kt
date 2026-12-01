package me.anisabdellatif.netwarden.ui

import android.Manifest
import android.app.Activity
import android.content.Intent
import android.content.pm.PackageManager
import android.net.VpnService
import android.os.Build
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.BackHandler
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.consumeWindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Checklist
import androidx.compose.material.icons.filled.GridView
import androidx.compose.material.icons.filled.MonitorHeart
import androidx.compose.material.icons.filled.PowerSettingsNew
import androidx.compose.material.icons.outlined.Checklist
import androidx.compose.material.icons.outlined.GridView
import androidx.compose.material.icons.outlined.MonitorHeart
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.FloatingActionButton
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.NavigationBar
import androidx.compose.material3.NavigationBarItem
import androidx.compose.material3.NavigationRail
import androidx.compose.material3.NavigationRailItem
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.adaptive.ExperimentalMaterial3AdaptiveApi
import androidx.compose.material3.adaptive.currentWindowAdaptiveInfo
import androidx.compose.material3.adaptive.layout.PaneScaffoldDirective
import androidx.compose.material3.adaptive.layout.calculatePaneScaffoldDirective
import androidx.compose.material3.adaptive.navigation3.ListDetailSceneStrategy
import androidx.compose.material3.adaptive.navigation3.rememberListDetailSceneStrategy
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.tooling.preview.Preview
import androidx.compose.ui.unit.dp
import androidx.core.content.ContextCompat
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LifecycleEventEffect
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewmodel.compose.viewModel
import androidx.navigation3.runtime.entryProvider
import androidx.navigation3.ui.NavDisplay
import androidx.window.core.layout.WindowSizeClass
import kotlinx.coroutines.flow.MutableStateFlow
import me.anisabdellatif.netwarden.NetWardenApp
import me.anisabdellatif.netwarden.R
import me.anisabdellatif.netwarden.stats.UsageStatsReader
import me.anisabdellatif.netwarden.ui.theme.NetWardenTheme
import me.anisabdellatif.netwarden.vpn.NetWardenVpnService

data object OnboardingRoute
data object AppsRoute
data class AppDetailRoute(val key: String)
data object RulesRoute
data object StatusRoute

private data class NavDestination(
    val route: Any,
    val labelRes: Int,
    val filledIcon: ImageVector,
    val outlinedIcon: ImageVector
)

private val NavDestinations = listOf(
    NavDestination(
        route = AppsRoute,
        labelRes = R.string.nav_apps,
        filledIcon = Icons.Filled.GridView,
        outlinedIcon = Icons.Outlined.GridView
    ),
    NavDestination(
        route = RulesRoute,
        labelRes = R.string.nav_rules,
        filledIcon = Icons.Filled.Checklist,
        outlinedIcon = Icons.Outlined.Checklist
    ),
    NavDestination(
        route = StatusRoute,
        labelRes = R.string.nav_status,
        filledIcon = Icons.Filled.MonitorHeart,
        outlinedIcon = Icons.Outlined.MonitorHeart
    )
)

class MainActivity : ComponentActivity() {

    private val startVpnTrigger = MutableStateFlow(false)
    private val openAppKey = MutableStateFlow<String?>(null)

    @OptIn(ExperimentalMaterial3AdaptiveApi::class)
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        // Recreated activities get the original intent back; only act on a fresh launch.
        if (savedInstanceState == null) handleIntent(intent)

        val app = application as NetWardenApp
        val initialOnboarded = app.settings.settings.value.onboarded
        val initialRoute: Any = if (initialOnboarded) AppsRoute else OnboardingRoute

        setContent {
            NetWardenTheme {
                val context = LocalContext.current
                val viewModel: MainViewModel = viewModel(factory = MainViewModel.Factory)
                val uiState by viewModel.state.collectAsStateWithLifecycle()
                val domains: DomainsViewModel = viewModel { DomainsViewModel(app.core) }
                val conditions: ConditionsViewModel = viewModel { ConditionsViewModel(app.core) }

                LifecycleEventEffect(Lifecycle.Event.ON_RESUME) {
                    viewModel.refreshUsage()
                }

                val vpnConsentLauncher = rememberLauncherForActivityResult(
                    ActivityResultContracts.StartActivityForResult()
                ) { result ->
                    if (result.resultCode == Activity.RESULT_OK) {
                        NetWardenVpnService.start(context)
                    }
                }

                val postNotificationLauncher = rememberLauncherForActivityResult(
                    ActivityResultContracts.RequestPermission()
                ) { /* denial is fine; service still runs */ }

                LaunchedEffect(uiState.settings.onboarded) {
                    if (uiState.settings.onboarded && Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
                        if (ContextCompat.checkSelfPermission(
                                context,
                                Manifest.permission.POST_NOTIFICATIONS
                            ) != PackageManager.PERMISSION_GRANTED
                        ) {
                            postNotificationLauncher.launch(Manifest.permission.POST_NOTIFICATIONS)
                        }
                    }
                }

                var showConsentDialog by remember { mutableStateOf(false) }

                fun onStartVpn() {
                    val prepareIntent = VpnService.prepare(context)
                    if (prepareIntent == null) {
                        NetWardenVpnService.start(context)
                    } else {
                        showConsentDialog = true
                    }
                }

                val shouldStartVpn by startVpnTrigger.collectAsStateWithLifecycle()
                LaunchedEffect(shouldStartVpn) {
                    if (shouldStartVpn) {
                        startVpnTrigger.value = false
                        onStartVpn()
                    }
                }

                if (showConsentDialog) {
                    AlertDialog(
                        onDismissRequest = { showConsentDialog = false },
                        title = { Text(stringResource(R.string.consent_dialog_title)) },
                        text = {
                            Text(stringResource(R.string.vpn_consent_dialog_text))
                        },
                        confirmButton = {
                            TextButton(
                                onClick = {
                                    showConsentDialog = false
                                    val prepareIntent = VpnService.prepare(context)
                                    if (prepareIntent == null) {
                                        NetWardenVpnService.start(context)
                                    } else {
                                        vpnConsentLauncher.launch(prepareIntent)
                                    }
                                }
                            ) {
                                Text(stringResource(R.string.action_continue))
                            }
                        },
                        dismissButton = {
                            TextButton(onClick = { showConsentDialog = false }) {
                                Text(stringResource(R.string.action_cancel))
                            }
                        }
                    )
                }

                val backStack = remember { mutableStateListOf<Any>(initialRoute) }
                // The scaffold auto-focuses the destination pane, which lands on the always-visible
                // search field and opens the keyboard (issuetracker 452372356). copy() drops the flag.
                val baseDirective = calculatePaneScaffoldDirective(currentWindowAdaptiveInfo())
                val directive = remember(baseDirective) {
                    with(baseDirective) {
                        PaneScaffoldDirective(
                            maxHorizontalPartitions, horizontalPartitionSpacerSize,
                            maxVerticalPartitions, verticalPartitionSpacerSize,
                            defaultPanePreferredWidth, defaultPanePreferredHeight,
                            excludedBounds, shouldAutoFocusCurrentDestination = false
                        )
                    }
                }
                val sceneStrategy = rememberListDetailSceneStrategy<Any>(directive = directive)

                val windowAdaptiveInfo = currentWindowAdaptiveInfo()
                val isCompact = !windowAdaptiveInfo.windowSizeClass.isWidthAtLeastBreakpoint(WindowSizeClass.WIDTH_DP_MEDIUM_LOWER_BOUND)

                val currentRoute = backStack.lastOrNull()
                val isDetailAlone = isCompact && currentRoute is AppDetailRoute
                val isOnboarding = currentRoute is OnboardingRoute || backStack.firstOrNull() is OnboardingRoute
                val showNav = !isOnboarding && !isDetailAlone

                val activeTab: Any = when {
                    backStack.any { it is RulesRoute } -> RulesRoute
                    backStack.any { it is StatusRoute } -> StatusRoute
                    else -> AppsRoute
                }

                fun selectTab(tab: Any) {
                    if (activeTab == tab) {
                        while (backStack.size > 1) {
                            backStack.removeLastOrNull()
                        }
                    } else {
                        backStack.clear()
                        backStack.add(tab)
                    }
                }

                BackHandler(
                    enabled = backStack.size == 1 && backStack.firstOrNull() != AppsRoute && backStack.firstOrNull() !is OnboardingRoute
                ) {
                    backStack.clear()
                    backStack.add(AppsRoute)
                }

                fun navigateToDetail(key: String) {
                    if (backStack.lastOrNull() is AppDetailRoute) {
                        backStack[backStack.lastIndex] = AppDetailRoute(key)
                    } else {
                        backStack.add(AppDetailRoute(key))
                    }
                }

                val pendingOpenApp by openAppKey.collectAsStateWithLifecycle()
                LaunchedEffect(pendingOpenApp, uiState.settings.onboarded) {
                    val key = pendingOpenApp ?: return@LaunchedEffect
                    if (!uiState.settings.onboarded) return@LaunchedEffect
                    openAppKey.value = null
                    backStack.clear()
                    backStack.add(AppsRoute)
                    navigateToDetail(key)
                }

                val navContent: @Composable () -> Unit = {
                    NavDisplay(
                        backStack = backStack,
                        onBack = {
                            if (backStack.size > 1) {
                                backStack.removeLastOrNull()
                            } else if (backStack.firstOrNull() != AppsRoute && backStack.firstOrNull() !is OnboardingRoute) {
                                backStack.clear()
                                backStack.add(AppsRoute)
                            }
                        },
                        sceneStrategies = listOf(sceneStrategy),
                        entryProvider = entryProvider {
                            entry<OnboardingRoute> {
                                OnboardingScreen(
                                    onContinue = {
                                        if (!uiState.settings.onboarded) {
                                            viewModel.setOnboarded(true)
                                            backStack.clear()
                                            backStack.add(AppsRoute)
                                        } else {
                                            backStack.removeLastOrNull()
                                        }
                                    }
                                )
                            }
                            entry<AppsRoute>(
                                metadata = ListDetailSceneStrategy.listPane(
                                    detailPlaceholder = {
                                        EmptyDetailPlaceholder()
                                    }
                                )
                            ) {
                                val selectedKey = (backStack.lastOrNull() as? AppDetailRoute)?.key
                                AppsScreen(
                                    snapshot = uiState.snapshot,
                                    rules = uiState.rules,
                                    visibleApps = uiState.visibleApps,
                                    hasUsageAccess = uiState.hasUsageAccess,
                                    usage = uiState.usage,
                                    query = uiState.query,
                                    sort = uiState.sort,
                                    selectedKey = selectedKey,
                                    compact = isCompact,
                                    todayBytes = uiState.todayBytes,
                                    lastErrorAt = uiState.lastErrorAt,
                                    lastErrorText = uiState.lastErrorText,
                                    onQueryChange = { viewModel.setQuery(it) },
                                    onSortChange = { viewModel.setSort(it) },
                                    onAppClick = { key -> navigateToDetail(key) },
                                    onOpenUsageAccess = { context.startActivity(UsageStatsReader.accessIntent()) },
                                    onStartVpn = { onStartVpn() },
                                    onStopVpn = { NetWardenVpnService.stop(context) },
                                    onSetBlockerOn = { viewModel.setBlockerOn(it) },
                                    onSetLimiterOn = { viewModel.setLimiterOn(it) }
                                )
                            }
                            entry<AppDetailRoute>(
                                metadata = ListDetailSceneStrategy.detailPane()
                            ) { route ->
                                AppDetailScreen(
                                    key = route.key,
                                    snapshot = uiState.snapshot,
                                    rules = uiState.rules,
                                    loadHistory = { viewModel.appHistory(route.key) },
                                    loadConnections = { viewModel.connections(route.key) },
                                    onBack = { backStack.removeLastOrNull() },
                                    onSetBlocked = { viewModel.setBlocked(route.key, it) },
                                    onSetLimit = { dir, limit -> viewModel.setLimit(route.key, dir, limit) },
                                    onResetTotals = { viewModel.resetTotals(route.key) },
                                    onSetBlockerOn = { viewModel.setBlockerOn(it) },
                                    onSetLimiterOn = { viewModel.setLimiterOn(it) },
                                    domains = domains,
                                    conditions = conditions,
                                    hasUsageAccess = uiState.hasUsageAccess,
                                    onOpenUsageAccess = { context.startActivity(UsageStatsReader.accessIntent()) },
                                    showBack = isCompact
                                )
                            }
                            entry<RulesRoute>(
                                metadata = ListDetailSceneStrategy.listPane(
                                    detailPlaceholder = {
                                        EmptyDetailPlaceholder()
                                    }
                                )
                            ) {
                                RulesScreen(
                                    rules = uiState.rules,
                                    blockerOn = uiState.snapshot?.blockerOn == true,
                                    limiterOn = uiState.snapshot?.limiterOn == true,
                                    onSetBlockerOn = { viewModel.setBlockerOn(it) },
                                    onSetLimiterOn = { viewModel.setLimiterOn(it) },
                                    onRuleClick = { key -> navigateToDetail(key) },
                                    onClear = { key -> viewModel.clearRules(key) },
                                    domains = domains,
                                    selectedKey = (backStack.lastOrNull() as? AppDetailRoute)?.key
                                )
                            }
                            entry<StatusRoute> {
                                StatusScreen(
                                    snapshot = uiState.snapshot,
                                    rules = uiState.rules,
                                    settings = uiState.settings,
                                    hasUsageAccess = uiState.hasUsageAccess,
                                    vpnStartedAt = uiState.vpnStartedAt,
                                    lastErrorAt = uiState.lastErrorAt,
                                    lastErrorText = uiState.lastErrorText,
                                    onSetBits = { viewModel.setBits(it) },
                                    onSetSiUnits = { viewModel.setSiUnits(it) },
                                    deviceHistory = uiState.deviceHistory,
                                    onSetHideSystem = { viewModel.setHideSystem(it) },
                                    onSetStartOnBoot = { viewModel.setStartOnBoot(it) },
                                    onSetNewAppAlert = { viewModel.setNewAppAlert(it) },
                                    domains = domains,
                                    onOpenUsageAccess = { context.startActivity(UsageStatsReader.accessIntent()) },
                                    onShowOnboarding = { backStack.add(OnboardingRoute) },
                                    onStartVpn = { onStartVpn() }
                                )
                            }
                        }
                    )
                }

                if (isCompact) {
                    Scaffold(
                        contentWindowInsets = WindowInsets(0),
                        bottomBar = {
                            if (showNav) {
                                NavigationBar {
                                    NavDestinations.forEach { dest ->
                                        val selected = activeTab == dest.route
                                        NavigationBarItem(
                                            selected = selected,
                                            onClick = { selectTab(dest.route) },
                                            icon = {
                                                Icon(
                                                    imageVector = if (selected) dest.filledIcon else dest.outlinedIcon,
                                                    contentDescription = null
                                                )
                                            },
                                            label = { Text(stringResource(dest.labelRes)) }
                                        )
                                    }
                                }
                            }
                        }
                    ) { innerPadding ->
                        Box(
                            modifier = Modifier
                                .fillMaxSize()
                                .padding(innerPadding)
                                .consumeWindowInsets(innerPadding)
                        ) {
                            navContent()
                        }
                    }
                } else {
                    Row(modifier = Modifier.fillMaxSize()) {
                        if (showNav) {
                            val vpnRunning = uiState.snapshot?.vpnRunning == true
                            NavigationRail(
                                header = {
                                    FloatingActionButton(
                                        onClick = {
                                            if (vpnRunning) {
                                                NetWardenVpnService.stop(context)
                                            } else {
                                                onStartVpn()
                                            }
                                        },
                                        containerColor = if (vpnRunning) {
                                            MaterialTheme.colorScheme.primaryContainer
                                        } else {
                                            MaterialTheme.colorScheme.surfaceContainerHigh
                                        },
                                        contentColor = if (vpnRunning) {
                                            MaterialTheme.colorScheme.onPrimaryContainer
                                        } else {
                                            MaterialTheme.colorScheme.onSurfaceVariant
                                        },
                                        shape = RoundedCornerShape(16.dp),
                                        modifier = Modifier.padding(bottom = 12.dp)
                                    ) {
                                        Icon(
                                            imageVector = Icons.Default.PowerSettingsNew,
                                            contentDescription = stringResource(
                                                if (vpnRunning) R.string.cd_stop_monitoring else R.string.cd_start_monitoring
                                            )
                                        )
                                    }
                                }
                            ) {
                                NavDestinations.forEach { dest ->
                                    val selected = activeTab == dest.route
                                    NavigationRailItem(
                                        selected = selected,
                                        onClick = { selectTab(dest.route) },
                                        icon = {
                                            Icon(
                                                imageVector = if (selected) dest.filledIcon else dest.outlinedIcon,
                                                contentDescription = null
                                            )
                                        },
                                        label = { Text(stringResource(dest.labelRes)) }
                                    )
                                }
                            }
                        }
                        Box(
                            modifier = Modifier
                                .weight(1f)
                                .fillMaxHeight()
                        ) {
                            navContent()
                        }
                    }
                }
            }
        }
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        setIntent(intent)
        handleIntent(intent)
    }

    private fun handleIntent(intent: Intent?) {
        if (intent?.action == ACTION_START_VPN) {
            intent.action = null
            startVpnTrigger.value = true
        }
        intent?.getStringExtra(EXTRA_OPEN_APP)?.let {
            intent.removeExtra(EXTRA_OPEN_APP)
            openAppKey.value = it
        }
    }

    override fun onStop() {
        super.onStop()
        (application as NetWardenApp).core.save()
    }

    companion object {
        const val ACTION_START_VPN = "me.anisabdellatif.netwarden.action.START_VPN"
        const val EXTRA_OPEN_APP = "open_app"
    }
}

@Composable
fun EmptyDetailPlaceholder(modifier: Modifier = Modifier) {
    Surface(
        modifier = modifier
            .fillMaxSize()
            .statusBarsPadding()
            .padding(16.dp),
        shape = MaterialTheme.shapes.extraLarge,
        color = MaterialTheme.colorScheme.surfaceContainerLowest,
        border = BorderStroke(1.dp, MaterialTheme.colorScheme.outlineVariant)
    ) {
        Box(
            modifier = Modifier.fillMaxSize(),
            contentAlignment = Alignment.Center
        ) {
            Column(
                horizontalAlignment = Alignment.CenterHorizontally
            ) {
                Icon(
                    imageVector = Icons.Outlined.GridView,
                    contentDescription = null,
                    tint = MaterialTheme.colorScheme.onSurfaceVariant,
                    modifier = Modifier.size(48.dp)
                )
                Spacer(modifier = Modifier.height(16.dp))
                Text(
                    text = stringResource(R.string.detail_placeholder_select_app),
                    style = MaterialTheme.typography.bodyLarge,
                    color = MaterialTheme.colorScheme.onSurfaceVariant
                )
            }
        }
    }
}

@Preview(showBackground = true, widthDp = 900)
@Composable
private fun ListDetailPlaceholderPreview() {
    NetWardenTheme {
        EmptyDetailPlaceholder()
    }
}
