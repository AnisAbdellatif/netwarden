package me.anisabdellatif.netwarden.ui

import android.content.pm.PackageManager
import android.os.Build
import androidx.compose.foundation.background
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
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.material3.TopAppBar
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.tooling.preview.Preview
import androidx.compose.ui.unit.dp
import me.anisabdellatif.netwarden.ui.theme.NetWardenTheme
import uniffi.netandroid.Feature
import uniffi.netandroid.Snapshot
import uniffi.netandroid.formatRate

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun StatusScreen(
    snapshot: Snapshot?,
    onBack: () -> Unit
) {
    Scaffold(
        topBar = {
            TopAppBar(
                title = { Text("Status") },
                navigationIcon = {
                    IconButton(onClick = onBack) {
                        Icon(
                            imageVector = Icons.AutoMirrored.Filled.ArrowBack,
                            contentDescription = "Back"
                        )
                    }
                }
            )
        }
    ) { innerPadding ->
        if (snapshot == null) {
            Box(
                modifier = Modifier
                    .fillMaxSize()
                    .padding(innerPadding),
                contentAlignment = Alignment.Center
            ) {
                CircularProgressIndicator()
            }
        } else {
            val context = LocalContext.current
            val versionName = remember(context) {
                try {
                    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
                        context.packageManager.getPackageInfo(
                            context.packageName,
                            PackageManager.PackageInfoFlags.of(0)
                        ).versionName ?: "Unknown"
                    } else {
                        @Suppress("DEPRECATION")
                        context.packageManager.getPackageInfo(context.packageName, 0).versionName ?: "Unknown"
                    }
                } catch (_: Exception) {
                    "Unknown"
                }
            }

            Column(
                modifier = Modifier
                    .fillMaxSize()
                    .padding(innerPadding)
                    .verticalScroll(rememberScrollState())
                    .padding(16.dp)
            ) {
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(vertical = 12.dp)
                ) {
                    Text(
                        text = "VPN",
                        style = MaterialTheme.typography.titleMedium,
                        modifier = Modifier.weight(1f)
                    )
                    Text(
                        text = if (snapshot.vpnRunning) "On" else "Off",
                        style = MaterialTheme.typography.bodyLarge,
                        color = MaterialTheme.colorScheme.onSurfaceVariant
                    )
                }

                HorizontalDivider()

                FeatureRow(
                    name = "Monitor",
                    feature = snapshot.monitor
                )
                FeatureRow(
                    name = "Blocker",
                    feature = snapshot.firewall,
                    switchStatus = "Blocker switch: ${if (snapshot.blockerOn) "on" else "off"}"
                )
                FeatureRow(
                    name = "Limiter",
                    feature = snapshot.limiter,
                    switchStatus = "Limiter switch: ${if (snapshot.limiterOn) "on" else "off"}"
                )

                HorizontalDivider()

                Column(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(vertical = 12.dp)
                ) {
                    Text(
                        text = "Traffic",
                        style = MaterialTheme.typography.titleMedium,
                        modifier = Modifier.padding(bottom = 8.dp)
                    )
                    val netDown = formatRate(snapshot.internetDown)
                    val netUp = formatRate(snapshot.internetUp)
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(vertical = 4.dp),
                        horizontalArrangement = Arrangement.SpaceBetween
                    ) {
                        Text(
                            text = "Internet",
                            style = MaterialTheme.typography.bodyMedium
                        )
                        Text(
                            text = "↓ $netDown ↑ $netUp",
                            style = MaterialTheme.typography.bodyMedium,
                            color = MaterialTheme.colorScheme.onSurfaceVariant
                        )
                    }

                    val locDown = formatRate(snapshot.localDown)
                    val locUp = formatRate(snapshot.localUp)
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(vertical = 4.dp),
                        horizontalArrangement = Arrangement.SpaceBetween
                    ) {
                        Text(
                            text = "Local network",
                            style = MaterialTheme.typography.bodyMedium
                        )
                        Text(
                            text = "↓ $locDown ↑ $locUp",
                            style = MaterialTheme.typography.bodyMedium,
                            color = MaterialTheme.colorScheme.onSurfaceVariant
                        )
                    }
                }

                if (snapshot.lastError != null) {
                    HorizontalDivider()
                    Column(
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(vertical = 12.dp)
                    ) {
                        Text(
                            text = "Last error",
                            style = MaterialTheme.typography.titleMedium,
                            color = MaterialTheme.colorScheme.error,
                            modifier = Modifier.padding(bottom = 4.dp)
                        )
                        Text(
                            text = snapshot.lastError ?: "",
                            style = MaterialTheme.typography.bodyMedium,
                            color = MaterialTheme.colorScheme.error
                        )
                    }
                }

                Spacer(modifier = Modifier.height(32.dp))

                Text(
                    text = "Version $versionName",
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                    modifier = Modifier.align(Alignment.CenterHorizontally)
                )
            }
        }
    }
}

@Composable
private fun FeatureRow(
    name: String,
    feature: Feature,
    switchStatus: String? = null,
    modifier: Modifier = Modifier
) {
    val stateText: String
    val reasonText: String?
    when (feature) {
        is Feature.Active -> {
            stateText = "Active"
            reasonText = null
        }
        is Feature.Idle -> {
            stateText = "Idle: nothing to do"
            reasonText = null
        }
        is Feature.NeedsAdmin -> {
            stateText = "Needs admin"
            reasonText = null
        }
        is Feature.Unavailable -> {
            stateText = "Unavailable"
            reasonText = feature.reason
        }
    }

    val dotColor = when (feature) {
        is Feature.Active -> MaterialTheme.colorScheme.primary
        is Feature.Idle -> MaterialTheme.colorScheme.outline
        is Feature.NeedsAdmin, is Feature.Unavailable -> MaterialTheme.colorScheme.error
    }

    Column(
        modifier = modifier
            .fillMaxWidth()
            .padding(vertical = 10.dp)
    ) {
        Row(
            verticalAlignment = Alignment.CenterVertically,
            modifier = Modifier.fillMaxWidth()
        ) {
            Box(
                modifier = Modifier
                    .size(8.dp)
                    .background(dotColor, CircleShape)
            )
            Spacer(modifier = Modifier.width(12.dp))
            Text(
                text = name,
                style = MaterialTheme.typography.bodyLarge,
                modifier = Modifier.weight(1f)
            )
            Text(
                text = stateText,
                style = MaterialTheme.typography.bodyMedium,
                color = MaterialTheme.colorScheme.onSurfaceVariant
            )
        }
        if (reasonText != null) {
            Text(
                text = reasonText,
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.error,
                modifier = Modifier.padding(start = 20.dp, top = 2.dp)
            )
        }
        if (switchStatus != null) {
            Text(
                text = switchStatus,
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
                modifier = Modifier.padding(start = 20.dp, top = 2.dp)
            )
        }
    }
}

@Preview(showBackground = true)
@Composable
private fun StatusScreenPreview() {
    NetWardenTheme {
        StatusScreen(
            snapshot = Snapshot(
                apps = emptyList(),
                rateDown = 1024.0 * 500,
                rateUp = 1024.0 * 50,
                vpnRunning = true,
                monitor = Feature.Active,
                firewall = Feature.Active,
                limiter = Feature.Idle,
                blockerOn = true,
                limiterOn = false,
                lastError = null,
                internetDown = 1024.0 * 450,
                internetUp = 1024.0 * 40,
                localDown = 1024.0 * 50,
                localUp = 1024.0 * 10
            ),
            onBack = {}
        )
    }
}
