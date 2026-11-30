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
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.tooling.preview.Preview
import androidx.compose.ui.unit.dp
import me.anisabdellatif.netwarden.R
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
                title = { Text(stringResource(R.string.status_title)) },
                navigationIcon = {
                    IconButton(onClick = onBack) {
                        Icon(
                            imageVector = Icons.AutoMirrored.Filled.ArrowBack,
                            contentDescription = stringResource(R.string.common_cd_back)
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
            val unknownVersion = stringResource(R.string.status_version_unknown)
            val versionName = remember(context) {
                try {
                    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
                        context.packageManager.getPackageInfo(
                            context.packageName,
                            PackageManager.PackageInfoFlags.of(0)
                        ).versionName ?: unknownVersion
                    } else {
                        @Suppress("DEPRECATION")
                        context.packageManager.getPackageInfo(context.packageName, 0).versionName ?: unknownVersion
                    }
                } catch (_: Exception) {
                    unknownVersion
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
                        text = stringResource(R.string.status_vpn_label),
                        style = MaterialTheme.typography.titleMedium,
                        modifier = Modifier.weight(1f)
                    )
                    Text(
                        text = if (snapshot.vpnRunning) stringResource(R.string.status_vpn_on) else stringResource(R.string.status_vpn_off),
                        style = MaterialTheme.typography.bodyLarge,
                        color = MaterialTheme.colorScheme.onSurfaceVariant
                    )
                }

                HorizontalDivider()

                FeatureRow(
                    name = stringResource(R.string.status_feature_monitor),
                    feature = snapshot.monitor
                )
                FeatureRow(
                    name = stringResource(R.string.status_feature_blocker),
                    feature = snapshot.firewall,
                    switchStatus = stringResource(
                        R.string.status_blocker_switch_status,
                        stringResource(if (snapshot.blockerOn) R.string.status_switch_on else R.string.status_switch_off)
                    )
                )
                FeatureRow(
                    name = stringResource(R.string.status_feature_limiter),
                    feature = snapshot.limiter,
                    switchStatus = stringResource(
                        R.string.status_limiter_switch_status,
                        stringResource(if (snapshot.limiterOn) R.string.status_switch_on else R.string.status_switch_off)
                    )
                )

                HorizontalDivider()

                Column(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(vertical = 12.dp)
                ) {
                    Text(
                        text = stringResource(R.string.status_traffic_title),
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
                            text = stringResource(R.string.status_traffic_internet),
                            style = MaterialTheme.typography.bodyMedium
                        )
                        Text(
                            text = stringResource(R.string.status_traffic_rates, netDown, netUp),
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
                            text = stringResource(R.string.status_traffic_local),
                            style = MaterialTheme.typography.bodyMedium
                        )
                        Text(
                            text = stringResource(R.string.status_traffic_rates, locDown, locUp),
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
                            text = stringResource(R.string.status_last_error_title),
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
                    text = stringResource(R.string.status_version, versionName),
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
    modifier: Modifier = Modifier,
    switchStatus: String? = null
) {
    val stateText: String
    val reasonText: String?
    when (feature) {
        is Feature.Active -> {
            stateText = stringResource(R.string.status_feature_active)
            reasonText = null
        }
        is Feature.Idle -> {
            stateText = stringResource(R.string.status_feature_idle)
            reasonText = null
        }
        is Feature.NeedsAdmin -> {
            stateText = stringResource(R.string.status_feature_needs_admin)
            reasonText = null
        }
        is Feature.Unavailable -> {
            stateText = stringResource(R.string.status_feature_unavailable)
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
