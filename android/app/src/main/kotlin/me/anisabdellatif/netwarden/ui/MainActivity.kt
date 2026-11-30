package me.anisabdellatif.netwarden.ui

import android.Manifest
import android.app.Activity
import android.content.pm.PackageManager
import android.net.VpnService
import android.os.Build
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.adaptive.ExperimentalMaterial3AdaptiveApi
import androidx.compose.material3.adaptive.navigation3.ListDetailSceneStrategy
import androidx.compose.material3.adaptive.navigation3.rememberListDetailSceneStrategy
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.tooling.preview.Preview
import androidx.core.content.ContextCompat
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LifecycleEventEffect
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewmodel.compose.viewModel
import androidx.navigation3.runtime.entryProvider
import androidx.navigation3.ui.NavDisplay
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
data object SettingsRoute

class MainActivity : ComponentActivity() {

    @OptIn(ExperimentalMaterial3AdaptiveApi::class)
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()

        val app = application as NetWardenApp
        val initialOnboarded = app.settings.settings.value.onboarded
        val initialRoute: Any = if (initialOnboarded) AppsRoute else OnboardingRoute

        setContent {
            NetWardenTheme {
                val context = LocalContext.current
                val viewModel: MainViewModel = viewModel(factory = MainViewModel.Factory)
                val uiState by viewModel.state.collectAsStateWithLifecycle()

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

                fun onStartVpn() {
                    val prepareIntent = VpnService.prepare(context)
                    if (prepareIntent == null) {
                        NetWardenVpnService.start(context)
                    } else {
                        vpnConsentLauncher.launch(prepareIntent)
                    }
                }

                val backStack = remember { mutableStateListOf<Any>(initialRoute) }
                val sceneStrategy = rememberListDetailSceneStrategy<Any>()

                fun navigateToDetail(key: String) {
                    if (backStack.lastOrNull() is AppDetailRoute) {
                        backStack[backStack.lastIndex] = AppDetailRoute(key)
                    } else {
                        backStack.add(AppDetailRoute(key))
                    }
                }

                NavDisplay(
                    backStack = backStack,
                    onBack = { backStack.removeLastOrNull() },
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
                            AppsScreen(
                                snapshot = uiState.snapshot,
                                history = uiState.deviceHistory,
                                visibleApps = uiState.visibleApps,
                                hasUsageAccess = uiState.hasUsageAccess,
                                usage = uiState.usage,
                                query = uiState.query,
                                sort = uiState.sort,
                                onQueryChange = { viewModel.setQuery(it) },
                                onSortChange = { viewModel.setSort(it) },
                                onAppClick = { key -> navigateToDetail(key) },
                                onRulesClick = { backStack.add(RulesRoute) },
                                onStatusClick = { backStack.add(StatusRoute) },
                                onSettingsClick = { backStack.add(SettingsRoute) },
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
                                onResetTotals = { viewModel.resetTotals(route.key) }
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
                                onRuleClick = { key -> navigateToDetail(key) },
                                onClear = { key -> viewModel.clearRules(key) },
                                onBack = { backStack.removeLastOrNull() }
                            )
                        }
                        entry<StatusRoute> {
                            StatusScreen(
                                snapshot = uiState.snapshot,
                                onBack = { backStack.removeLastOrNull() }
                            )
                        }
                        entry<SettingsRoute> {
                            SettingsScreen(
                                settings = uiState.settings,
                                hasUsageAccess = uiState.hasUsageAccess,
                                onSetBits = { viewModel.setBits(it) },
                                onSetHideSystem = { viewModel.setHideSystem(it) },
                                onOpenUsageAccess = { context.startActivity(UsageStatsReader.accessIntent()) },
                                onShowOnboarding = { backStack.add(OnboardingRoute) },
                                onBack = { backStack.removeLastOrNull() }
                            )
                        }
                    }
                )
            }
        }
    }

    override fun onStop() {
        super.onStop()
        (application as NetWardenApp).core.save()
    }
}

@Composable
fun EmptyDetailPlaceholder(modifier: Modifier = Modifier) {
    Box(
        modifier = modifier.fillMaxSize(),
        contentAlignment = Alignment.Center
    ) {
        Text(
            text = stringResource(R.string.detail_placeholder_select_app),
            style = MaterialTheme.typography.bodyLarge,
            color = MaterialTheme.colorScheme.onSurfaceVariant
        )
    }
}

@Preview(showBackground = true, widthDp = 900)
@Composable
private fun ListDetailPlaceholderPreview() {
    NetWardenTheme {
        EmptyDetailPlaceholder()
    }
}
