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
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.remember
import androidx.compose.ui.platform.LocalContext
import androidx.core.content.ContextCompat
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewmodel.compose.viewModel
import androidx.navigation3.runtime.entryProvider
import androidx.navigation3.ui.NavDisplay
import me.anisabdellatif.netwarden.NetWardenApp
import me.anisabdellatif.netwarden.ui.theme.NetWardenTheme
import me.anisabdellatif.netwarden.vpn.NetWardenVpnService

data object AppsRoute
data class AppDetailRoute(val key: String)

class MainActivity : ComponentActivity() {

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()

        setContent {
            NetWardenTheme {
                val context = LocalContext.current
                val viewModel: MainViewModel = viewModel(factory = MainViewModel.Factory)
                val uiState by viewModel.state.collectAsStateWithLifecycle()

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

                LaunchedEffect(Unit) {
                    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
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

                val backStack = remember { mutableStateListOf<Any>(AppsRoute) }

                NavDisplay(
                    backStack = backStack,
                    onBack = { backStack.removeLastOrNull() },
                    entryProvider = entryProvider {
                        entry<AppsRoute> {
                            AppsScreen(
                                snapshot = uiState.snapshot,
                                history = uiState.deviceHistory,
                                onAppClick = { key -> backStack.add(AppDetailRoute(key)) },
                                onStartVpn = { onStartVpn() },
                                onStopVpn = { NetWardenVpnService.stop(context) },
                                onSetBlockerOn = { viewModel.setBlockerOn(it) },
                                onSetLimiterOn = { viewModel.setLimiterOn(it) }
                            )
                        }
                        entry<AppDetailRoute> { route ->
                            AppDetailScreen(
                                key = route.key,
                                snapshot = uiState.snapshot,
                                loadHistory = { viewModel.appHistory(route.key) },
                                loadConnections = { viewModel.connections(route.key) },
                                onBack = { backStack.removeLastOrNull() },
                                onSetBlocked = { viewModel.setBlocked(route.key, it) },
                                onSetLimit = { dir, limit -> viewModel.setLimit(route.key, dir, limit) },
                                onResetTotals = { viewModel.resetTotals(route.key) }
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
