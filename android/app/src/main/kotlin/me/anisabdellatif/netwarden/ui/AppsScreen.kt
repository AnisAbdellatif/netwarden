package me.anisabdellatif.netwarden.ui

import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.Button
import androidx.compose.material3.Card
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TopAppBar
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.unit.dp
import androidx.core.graphics.drawable.toBitmap
import uniffi.netandroid.AppRow
import uniffi.netandroid.Feature
import uniffi.netandroid.RatePoint
import uniffi.netandroid.Snapshot
import uniffi.netandroid.formatBytes
import uniffi.netandroid.formatRate

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun AppsScreen(
    snapshot: Snapshot?,
    history: List<RatePoint> = emptyList(),
    onAppClick: (String) -> Unit,
    onStartVpn: () -> Unit,
    onStopVpn: () -> Unit,
    onSetBlockerOn: (Boolean) -> Unit,
    onSetLimiterOn: (Boolean) -> Unit
) {
    Scaffold(
        topBar = {
            TopAppBar(
                title = {
                    Column {
                        Text("NetWarden", style = MaterialTheme.typography.titleLarge)
                        val down = formatRate(snapshot?.rateDown ?: 0.0)
                        val up = formatRate(snapshot?.rateUp ?: 0.0)
                        Text(
                            "↓ $down ↑ $up",
                            style = MaterialTheme.typography.labelMedium,
                            color = MaterialTheme.colorScheme.onSurfaceVariant
                        )
                    }
                }
            )
        }
    ) { innerPadding ->
        val context = LocalContext.current
        val packageManager = context.packageManager
        val density = LocalDensity.current
        val iconSizePx = remember(density) { with(density) { 48.dp.roundToPx() } }
        val iconCache = remember { mutableMapOf<String, ImageBitmap?>() }

        LazyColumn(
            contentPadding = innerPadding,
            modifier = Modifier.fillMaxSize()
        ) {
            item {
                StatusCard(
                    snapshot = snapshot,
                    history = history,
                    onStartVpn = onStartVpn,
                    onStopVpn = onStopVpn,
                    onSetBlockerOn = onSetBlockerOn,
                    onSetLimiterOn = onSetLimiterOn,
                    modifier = Modifier.padding(16.dp)
                )
            }

            val apps = snapshot?.apps.orEmpty()
            if (apps.isEmpty()) {
                item {
                    Text(
                        text = "No traffic yet. Start the VPN.",
                        modifier = Modifier.padding(16.dp),
                        style = MaterialTheme.typography.bodyMedium,
                        color = MaterialTheme.colorScheme.onSurfaceVariant
                    )
                }
            } else {
                items(apps, key = { it.key }) { app ->
                    val icon = remember(app.packageName) {
                        iconCache.getOrPut(app.packageName) {
                            try {
                                packageManager.getApplicationIcon(app.packageName)
                                    .toBitmap(iconSizePx, iconSizePx)
                                    .asImageBitmap()
                            } catch (_: Exception) {
                                null
                            }
                        }
                    }

                    AppRowItem(
                        app = app,
                        icon = icon,
                        onClick = { onAppClick(app.key) }
                    )
                }
            }
        }
    }
}

@Composable
private fun StatusCard(
    snapshot: Snapshot?,
    history: List<RatePoint>,
    onStartVpn: () -> Unit,
    onStopVpn: () -> Unit,
    onSetBlockerOn: (Boolean) -> Unit,
    onSetLimiterOn: (Boolean) -> Unit,
    modifier: Modifier = Modifier
) {
    Card(modifier = modifier.fillMaxWidth()) {
        Column(modifier = Modifier.padding(16.dp)) {
            val vpnRunning = snapshot?.vpnRunning == true
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically
            ) {
                Text(
                    text = if (vpnRunning) "VPN on" else "VPN off",
                    style = MaterialTheme.typography.titleMedium
                )
                Button(onClick = if (vpnRunning) onStopVpn else onStartVpn) {
                    Text(if (vpnRunning) "Stop" else "Start")
                }
            }

            Spacer(modifier = Modifier.height(8.dp))
            Text("Monitor: ${formatFeature(snapshot?.monitor)}", style = MaterialTheme.typography.bodyMedium)
            Text("Blocker: ${formatFeature(snapshot?.firewall)}", style = MaterialTheme.typography.bodyMedium)
            Text("Limiter: ${formatFeature(snapshot?.limiter)}", style = MaterialTheme.typography.bodyMedium)

            Spacer(modifier = Modifier.height(8.dp))
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically
            ) {
                Text("Blocker", style = MaterialTheme.typography.bodyLarge)
                Switch(
                    checked = snapshot?.blockerOn == true,
                    onCheckedChange = onSetBlockerOn
                )
            }

            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically
            ) {
                Text("Limiter", style = MaterialTheme.typography.bodyLarge)
                Switch(
                    checked = snapshot?.limiterOn == true,
                    onCheckedChange = onSetLimiterOn
                )
            }

            snapshot?.lastError?.let { err ->
                Spacer(modifier = Modifier.height(8.dp))
                Text(
                    text = err,
                    color = MaterialTheme.colorScheme.error,
                    style = MaterialTheme.typography.bodySmall
                )
            }

            Spacer(modifier = Modifier.height(12.dp))
            TrafficChart(
                points = history,
                modifier = Modifier.fillMaxWidth()
            )
        }
    }
}

private fun formatFeature(feature: Feature?): String = when (feature) {
    is Feature.Active -> "Active"
    is Feature.Idle -> "Idle"
    is Feature.NeedsAdmin -> "Needs Admin"
    is Feature.Unavailable -> feature.reason
    null -> "Unavailable"
}

@Composable
private fun AppRowItem(
    app: AppRow,
    icon: ImageBitmap?,
    onClick: () -> Unit
) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .clickable(onClick = onClick)
            .padding(horizontal = 16.dp, vertical = 8.dp),
        verticalAlignment = Alignment.CenterVertically
    ) {
        if (icon != null) {
            Image(
                bitmap = icon,
                contentDescription = "${app.name} icon",
                modifier = Modifier.size(48.dp)
            )
        } else {
            val initial = app.name.firstOrNull()?.uppercaseChar()?.toString() ?: "?"
            Box(
                modifier = Modifier
                    .size(48.dp)
                    .background(MaterialTheme.colorScheme.primaryContainer, CircleShape),
                contentAlignment = Alignment.Center
            ) {
                Text(
                    text = initial,
                    style = MaterialTheme.typography.titleMedium,
                    color = MaterialTheme.colorScheme.onPrimaryContainer
                )
            }
        }

        Spacer(modifier = Modifier.width(12.dp))

        Column(modifier = Modifier.weight(1f)) {
            Text(
                text = app.name,
                style = MaterialTheme.typography.bodyLarge
            )
            val downRate = formatRate(app.rateDown)
            val upRate = formatRate(app.rateUp)
            val total = formatBytes((app.totalDown + app.totalUp).toDouble())
            Text(
                text = "↓ $downRate ↑ $upRate · total $total",
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant
            )
        }

        if (app.blocked || app.limitDown != null || app.limitUp != null) {
            Spacer(modifier = Modifier.width(8.dp))
            Column(horizontalAlignment = Alignment.End) {
                if (app.blocked) {
                    Text(
                        text = "Blocked",
                        style = MaterialTheme.typography.labelSmall,
                        color = MaterialTheme.colorScheme.error
                    )
                }
                if (app.limitDown != null || app.limitUp != null) {
                    Text(
                        text = "Limited",
                        style = MaterialTheme.typography.labelSmall,
                        color = MaterialTheme.colorScheme.primary
                    )
                }
            }
        }
    }
}
