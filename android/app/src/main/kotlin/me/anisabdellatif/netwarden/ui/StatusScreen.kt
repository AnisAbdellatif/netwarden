package me.anisabdellatif.netwarden.ui

import android.content.pm.PackageManager
import android.content.res.Configuration
import android.os.Build
import android.text.format.DateFormat
import android.text.format.DateUtils
import java.util.Date
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.background
import androidx.compose.foundation.border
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
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.Check
import androidx.compose.material.icons.outlined.ErrorOutline
import androidx.compose.material.icons.outlined.Pause
import androidx.compose.material.icons.outlined.PowerSettingsNew
import androidx.compose.material.icons.outlined.Shield
import androidx.compose.material.icons.outlined.Warning
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Scaffold
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.TextButton
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TopAppBar
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import android.net.Uri
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import java.time.LocalDate
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.tooling.preview.Preview
import androidx.compose.ui.unit.dp
import me.anisabdellatif.netwarden.R
import me.anisabdellatif.netwarden.ui.components.LinkRow
import me.anisabdellatif.netwarden.ui.components.SectionHeader
import me.anisabdellatif.netwarden.ui.components.TabularNumbers
import me.anisabdellatif.netwarden.ui.components.ToggleRow
import me.anisabdellatif.netwarden.ui.theme.NetWardenTheme
import uniffi.netandroid.Feature
import uniffi.netandroid.RatePoint
import uniffi.netandroid.RuleRow
import uniffi.netandroid.Snapshot
import uniffi.netandroid.formatRate

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun StatusScreen(
    snapshot: Snapshot?,
    rules: List<RuleRow>,
    settings: AppSettings,
    hasUsageAccess: Boolean,
    onSetBits: (Boolean) -> Unit,
    onSetHideSystem: (Boolean) -> Unit,
    onSetStartOnBoot: (Boolean) -> Unit,
    onOpenUsageAccess: () -> Unit,
    onShowOnboarding: () -> Unit,
    onStartVpn: () -> Unit,
    modifier: Modifier = Modifier,
    vpnStartedAt: Long? = null,
    lastErrorAt: Long? = null,
    lastErrorText: String? = null,
    domains: DomainsViewModel? = null,
    onSetNewAppAlert: (Boolean) -> Unit = {},
    onSetSiUnits: (Boolean) -> Unit = {},
    deviceHistory: List<RatePoint> = emptyList()
) {
    val snackbar = remember { SnackbarHostState() }
    Scaffold(
        modifier = modifier,
        snackbarHost = { SnackbarHost(snackbar) },
        topBar = {
            TopAppBar(
                title = { Text(stringResource(R.string.status_title)) }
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

            val scope = rememberCoroutineScope()
            var pendingRestore by remember { mutableStateOf<Uri?>(null) }
            val backupDone = stringResource(R.string.backup_done)
            val backupFailed = stringResource(R.string.backup_failed)
            val restoreDone = stringResource(R.string.restore_done)
            val restoreFailed = stringResource(R.string.restore_failed)
            val backupLauncher = rememberLauncherForActivityResult(
                ActivityResultContracts.CreateDocument("application/json")
            ) { uri ->
                if (uri != null && domains != null) scope.launch {
                    val ok = runCatching {
                        val json = domains.exportConfig()
                        withContext(Dispatchers.IO) {
                            context.contentResolver.openOutputStream(uri, "wt")!!.use { it.write(json.toByteArray()) }
                        }
                    }.isSuccess
                    snackbar.showSnackbar(if (ok) backupDone else backupFailed)
                }
            }
            val restoreLauncher = rememberLauncherForActivityResult(
                ActivityResultContracts.OpenDocument()
            ) { uri -> pendingRestore = uri }
            pendingRestore?.let { uri ->
                AlertDialog(
                    onDismissRequest = { pendingRestore = null },
                    title = { Text(stringResource(R.string.restore_confirm_title)) },
                    text = { Text(stringResource(R.string.restore_confirm_text)) },
                    confirmButton = {
                        TextButton(onClick = {
                            pendingRestore = null
                            scope.launch {
                                val ok = runCatching {
                                    val json = withContext(Dispatchers.IO) {
                                        context.contentResolver.openInputStream(uri)!!.use { it.readBytes().decodeToString() }
                                    }
                                    domains?.importConfig(json) == true
                                }.getOrDefault(false)
                                snackbar.showSnackbar(if (ok) restoreDone else restoreFailed)
                            }
                        }) { Text(stringResource(R.string.restore_confirm_action)) }
                    },
                    dismissButton = {
                        TextButton(onClick = { pendingRestore = null }) { Text(stringResource(R.string.action_cancel)) }
                    }
                )
            }

            val blockRulesCount = rules.count { it.blocked }
            val limitRulesCount = rules.count { it.limitDown != null || it.limitUp != null }

            Column(
                modifier = Modifier
                    .fillMaxSize()
                    .padding(innerPadding)
                    .verticalScroll(rememberScrollState())
            ) {
                // Hero tile
                val isVpnOn = snapshot.vpnRunning
                val heroContainerColor = if (isVpnOn) {
                    MaterialTheme.colorScheme.primaryContainer
                } else {
                    MaterialTheme.colorScheme.surfaceContainerHigh
                }
                val heroContentColor = if (isVpnOn) {
                    MaterialTheme.colorScheme.onPrimaryContainer
                } else {
                    MaterialTheme.colorScheme.onSurfaceVariant
                }

                Surface(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(horizontal = 16.dp, vertical = 8.dp)
                        .clip(MaterialTheme.shapes.large)
                        .then(
                            if (!isVpnOn) Modifier.clickable(onClick = onStartVpn) else Modifier
                        ),
                    shape = MaterialTheme.shapes.large,
                    color = heroContainerColor,
                    contentColor = heroContentColor
                ) {
                    Row(
                        modifier = Modifier.padding(horizontal = 20.dp, vertical = 16.dp),
                        verticalAlignment = Alignment.CenterVertically
                    ) {
                        Icon(
                            imageVector = Icons.Outlined.Shield,
                            contentDescription = null,
                            modifier = Modifier.size(32.dp),
                            tint = heroContentColor
                        )
                        Spacer(modifier = Modifier.width(16.dp))
                        Column(modifier = Modifier.weight(1f)) {
                            Text(
                                text = stringResource(if (isVpnOn) R.string.status_vpn_on_title else R.string.status_vpn_off_title),
                                style = MaterialTheme.typography.titleMedium,
                                fontWeight = FontWeight.Medium
                            )
                            val vpnSubtitle = if (isVpnOn) {
                                if (vpnStartedAt != null) {
                                    val timeStr = DateFormat.getTimeFormat(context).format(Date(vpnStartedAt))
                                    stringResource(R.string.status_vpn_on_sub_started, timeStr)
                                } else {
                                    stringResource(R.string.status_vpn_on_sub)
                                }
                            } else {
                                stringResource(R.string.status_vpn_off_sub)
                            }
                            Text(
                                text = vpnSubtitle,
                                style = MaterialTheme.typography.bodyMedium,
                                color = heroContentColor
                            )
                        }
                    }
                }

                // Features section
                SectionHeader(text = stringResource(R.string.status_section_features))
                Surface(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(horizontal = 16.dp),
                    shape = MaterialTheme.shapes.large,
                    color = MaterialTheme.colorScheme.surfaceContainer
                ) {
                    Column(
                        modifier = Modifier.padding(vertical = 4.dp)
                    ) {
                        FeatureRow(
                            title = stringResource(R.string.status_feature_monitor_title),
                            subtitle = stringResource(R.string.status_feature_monitor_desc),
                            feature = snapshot.monitor,
                            vpnRunning = isVpnOn
                        )
                        HorizontalDivider(
                            modifier = Modifier.padding(horizontal = 16.dp),
                            color = MaterialTheme.colorScheme.outlineVariant.copy(alpha = 0.5f)
                        )
                        FeatureRow(
                            title = stringResource(R.string.status_feature_blocker_title),
                            subtitle = if (snapshot.blockerOn) {
                                pluralStringResource(R.plurals.status_feature_blocker_on_desc, blockRulesCount, blockRulesCount)
                            } else {
                                pluralStringResource(R.plurals.status_feature_blocker_off_desc, blockRulesCount, blockRulesCount)
                            },
                            feature = snapshot.firewall,
                            vpnRunning = isVpnOn
                        )
                        HorizontalDivider(
                            modifier = Modifier.padding(horizontal = 16.dp),
                            color = MaterialTheme.colorScheme.outlineVariant.copy(alpha = 0.5f)
                        )
                        FeatureRow(
                            title = stringResource(R.string.status_feature_limiter_title),
                            subtitle = if (snapshot.limiterOn) {
                                pluralStringResource(R.plurals.status_feature_limiter_on_desc, limitRulesCount, limitRulesCount)
                            } else {
                                pluralStringResource(R.plurals.status_feature_limiter_off_desc, limitRulesCount, limitRulesCount)
                            },
                            feature = snapshot.limiter,
                            vpnRunning = isVpnOn
                        )
                    }
                }

                // Traffic now section
                SectionHeader(text = stringResource(R.string.status_section_traffic))
                Surface(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(horizontal = 16.dp),
                    shape = MaterialTheme.shapes.large,
                    color = MaterialTheme.colorScheme.surfaceContainer
                ) {
                    val internetTotal = snapshot.internetDown + snapshot.internetUp
                    val localTotal = snapshot.localDown + snapshot.localUp
                    val totalTraffic = internetTotal + localTotal
                    val internetProgress = if (totalTraffic > 0.0) (internetTotal / totalTraffic).toFloat().coerceIn(0f, 1f) else 0f
                    val localProgress = if (totalTraffic > 0.0) (localTotal / totalTraffic).toFloat().coerceIn(0f, 1f) else 0f

                    Column(
                        modifier = Modifier.padding(16.dp),
                        verticalArrangement = Arrangement.spacedBy(14.dp)
                    ) {
                        Column {
                            Row(
                                modifier = Modifier.fillMaxWidth(),
                                horizontalArrangement = Arrangement.SpaceBetween
                            ) {
                                Text(
                                    text = stringResource(R.string.status_traffic_internet_label),
                                    style = MaterialTheme.typography.bodyMedium
                                )
                                Text(
                                    text = "↓ ${formatRate(snapshot.internetDown)} · ↑ ${formatRate(snapshot.internetUp)}",
                                    style = MaterialTheme.typography.bodyMedium.merge(TabularNumbers)
                                )
                            }
                            Spacer(modifier = Modifier.height(6.dp))
                            LinearProgressIndicator(
                                progress = { internetProgress },
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .height(8.dp)
                                    .clip(RoundedCornerShape(4.dp)),
                                color = MaterialTheme.colorScheme.primary,
                                trackColor = MaterialTheme.colorScheme.surfaceContainerHighest,
                                drawStopIndicator = {}
                            )
                        }

                        Column {
                            Row(
                                modifier = Modifier.fillMaxWidth(),
                                horizontalArrangement = Arrangement.SpaceBetween
                            ) {
                                Text(
                                    text = stringResource(R.string.status_traffic_local_label),
                                    style = MaterialTheme.typography.bodyMedium
                                )
                                Text(
                                    text = "↓ ${formatRate(snapshot.localDown)} · ↑ ${formatRate(snapshot.localUp)}",
                                    style = MaterialTheme.typography.bodyMedium.merge(TabularNumbers)
                                )
                            }
                            Spacer(modifier = Modifier.height(6.dp))
                            LinearProgressIndicator(
                                progress = { localProgress },
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .height(8.dp)
                                    .clip(RoundedCornerShape(4.dp)),
                                color = MaterialTheme.colorScheme.tertiary,
                                trackColor = MaterialTheme.colorScheme.surfaceContainerHighest,
                                drawStopIndicator = {}
                            )
                        }

                        if (deviceHistory.isNotEmpty()) {
                            HorizontalDivider(
                                color = MaterialTheme.colorScheme.outlineVariant.copy(alpha = 0.5f)
                            )
                            TrafficChart(points = deviceHistory)
                        }
                    }
                }

                // Last error section
                if (lastErrorText != null) {
                    SectionHeader(text = stringResource(R.string.status_section_last_error))
                    Surface(
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(horizontal = 16.dp),
                        shape = MaterialTheme.shapes.large,
                        color = MaterialTheme.colorScheme.surfaceContainer
                    ) {
                        Row(
                            modifier = Modifier.padding(16.dp),
                            verticalAlignment = Alignment.CenterVertically
                        ) {
                            Icon(
                                imageVector = Icons.Outlined.ErrorOutline,
                                contentDescription = null,
                                tint = MaterialTheme.colorScheme.onSurfaceVariant
                            )
                            Spacer(modifier = Modifier.width(16.dp))
                            Column(modifier = Modifier.weight(1f)) {
                                Text(
                                    text = lastErrorText,
                                    style = MaterialTheme.typography.bodyMedium,
                                    color = MaterialTheme.colorScheme.onSurface
                                )
                                if (lastErrorAt != null) {
                                    val relativeTime = if (DateUtils.isToday(lastErrorAt)) {
                                        stringResource(
                                            R.string.status_error_today,
                                            DateFormat.getTimeFormat(context).format(Date(lastErrorAt))
                                        )
                                    } else {
                                        DateUtils.formatDateTime(
                                            context,
                                            lastErrorAt,
                                            DateUtils.FORMAT_SHOW_DATE or DateUtils.FORMAT_SHOW_TIME
                                        )
                                    }
                                    Text(
                                        text = relativeTime,
                                        style = MaterialTheme.typography.bodySmall,
                                        color = MaterialTheme.colorScheme.onSurfaceVariant
                                    )
                                }
                            }
                        }
                    }
                }

                SectionHeader(text = stringResource(R.string.history_title))
                UsageHistoryCard(key = null, modifier = Modifier.padding(horizontal = 16.dp))

                // Settings section
                SectionHeader(text = stringResource(R.string.status_section_settings))
                Surface(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(horizontal = 16.dp),
                    shape = MaterialTheme.shapes.large,
                    color = MaterialTheme.colorScheme.surfaceContainer
                ) {
                    Column(
                        modifier = Modifier.padding(vertical = 4.dp)
                    ) {
                        ToggleRow(
                            title = stringResource(R.string.settings_bits_title),
                            subtitle = stringResource(R.string.settings_bits_desc),
                            checked = settings.bits,
                            onCheckedChange = onSetBits
                        )
                        HorizontalDivider(
                            modifier = Modifier.padding(horizontal = 16.dp),
                            color = MaterialTheme.colorScheme.outlineVariant.copy(alpha = 0.5f)
                        )
                        ToggleRow(
                            title = stringResource(R.string.settings_si_units_title),
                            subtitle = stringResource(R.string.settings_si_units_desc),
                            checked = settings.siUnits,
                            onCheckedChange = onSetSiUnits
                        )
                        HorizontalDivider(
                            modifier = Modifier.padding(horizontal = 16.dp),
                            color = MaterialTheme.colorScheme.outlineVariant.copy(alpha = 0.5f)
                        )
                        ToggleRow(
                            title = stringResource(R.string.settings_hide_system_title),
                            checked = settings.hideSystem,
                            onCheckedChange = onSetHideSystem
                        )
                        HorizontalDivider(
                            modifier = Modifier.padding(horizontal = 16.dp),
                            color = MaterialTheme.colorScheme.outlineVariant.copy(alpha = 0.5f)
                        )
                        ToggleRow(
                            title = stringResource(R.string.settings_start_on_boot_title),
                            checked = settings.startOnBoot,
                            onCheckedChange = onSetStartOnBoot
                        )
                        HorizontalDivider(
                            modifier = Modifier.padding(horizontal = 16.dp),
                            color = MaterialTheme.colorScheme.outlineVariant.copy(alpha = 0.5f)
                        )
                        ToggleRow(
                            title = stringResource(R.string.settings_new_app_alert_title),
                            subtitle = stringResource(R.string.settings_new_app_alert_desc),
                            checked = settings.newAppAlert,
                            onCheckedChange = onSetNewAppAlert
                        )
                        HorizontalDivider(
                            modifier = Modifier.padding(horizontal = 16.dp),
                            color = MaterialTheme.colorScheme.outlineVariant.copy(alpha = 0.5f)
                        )
                        LinkRow(
                            title = stringResource(R.string.settings_usage_access_title),
                            subtitle = if (hasUsageAccess) {
                                stringResource(R.string.settings_usage_access_granted_desc)
                            } else {
                                stringResource(R.string.settings_usage_access_not_granted_desc)
                            },
                            onClick = onOpenUsageAccess
                        )
                        HorizontalDivider(
                            modifier = Modifier.padding(horizontal = 16.dp),
                            color = MaterialTheme.colorScheme.outlineVariant.copy(alpha = 0.5f)
                        )
                        HorizontalDivider(
                            modifier = Modifier.padding(horizontal = 16.dp),
                            color = MaterialTheme.colorScheme.outlineVariant.copy(alpha = 0.5f)
                        )
                        LinkRow(
                            title = stringResource(R.string.settings_backup_title),
                            subtitle = stringResource(R.string.settings_backup_desc),
                            onClick = { backupLauncher.launch("netwarden-rules-${LocalDate.now()}.json") }
                        )
                        HorizontalDivider(
                            modifier = Modifier.padding(horizontal = 16.dp),
                            color = MaterialTheme.colorScheme.outlineVariant.copy(alpha = 0.5f)
                        )
                        LinkRow(
                            title = stringResource(R.string.settings_restore_title),
                            subtitle = stringResource(R.string.settings_restore_desc),
                            onClick = { restoreLauncher.launch(arrayOf("application/json", "text/plain", "application/octet-stream")) }
                        )
                        HorizontalDivider(
                            modifier = Modifier.padding(horizontal = 16.dp),
                            color = MaterialTheme.colorScheme.outlineVariant.copy(alpha = 0.5f)
                        )
                        LinkRow(
                            title = stringResource(R.string.settings_how_it_works_title),
                            subtitle = null,
                            onClick = onShowOnboarding
                        )
                    }
                }

                // Footer
                Text(
                    text = stringResource(R.string.status_footer_version, versionName),
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                    textAlign = TextAlign.Center,
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(horizontal = 16.dp, vertical = 24.dp)
                )
            }
        }
    }
}

@Composable
private fun FeatureRow(
    title: String,
    subtitle: String,
    feature: Feature,
    vpnRunning: Boolean,
    modifier: Modifier = Modifier
) {
    Row(
        modifier = modifier
            .fillMaxWidth()
            .padding(horizontal = 16.dp, vertical = 12.dp),
        verticalAlignment = Alignment.CenterVertically
    ) {
        Column(modifier = Modifier.weight(1f)) {
            Text(
                text = title,
                style = MaterialTheme.typography.titleMedium
            )
            Spacer(modifier = Modifier.height(2.dp))
            Text(
                text = subtitle,
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant
            )
            if (vpnRunning && feature is Feature.Unavailable) {
                Spacer(modifier = Modifier.height(2.dp))
                Text(
                    text = feature.reason,
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.error
                )
            }
        }
        FeatureStatusPill(feature = feature, vpnRunning = vpnRunning)
    }
}

@Composable
private fun FeatureStatusPill(
    feature: Feature,
    vpnRunning: Boolean,
    modifier: Modifier = Modifier
) {
    val (containerColor, contentColor, icon, text, borderModifier) = if (!vpnRunning) {
        PillStyle(
            containerColor = Color.Transparent,
            contentColor = MaterialTheme.colorScheme.onSurfaceVariant,
            icon = Icons.Outlined.PowerSettingsNew,
            text = stringResource(R.string.status_pill_off),
            borderModifier = Modifier.border(
                width = 1.dp,
                color = MaterialTheme.colorScheme.outline,
                shape = RoundedCornerShape(14.dp)
            )
        )
    } else when (feature) {
        is Feature.Active -> {
            PillStyle(
                containerColor = MaterialTheme.colorScheme.primaryContainer,
                contentColor = MaterialTheme.colorScheme.onPrimaryContainer,
                icon = Icons.Outlined.Check,
                text = stringResource(R.string.status_pill_active),
                borderModifier = Modifier
            )
        }
        is Feature.Idle -> {
            PillStyle(
                containerColor = Color.Transparent,
                contentColor = MaterialTheme.colorScheme.onSurfaceVariant,
                icon = Icons.Outlined.Pause,
                text = stringResource(R.string.status_pill_idle),
                borderModifier = Modifier.border(
                    width = 1.dp,
                    color = MaterialTheme.colorScheme.outline,
                    shape = RoundedCornerShape(14.dp)
                )
            )
        }
        is Feature.NeedsAdmin -> {
            PillStyle(
                containerColor = MaterialTheme.colorScheme.errorContainer,
                contentColor = MaterialTheme.colorScheme.onErrorContainer,
                icon = Icons.Outlined.Warning,
                text = stringResource(R.string.status_pill_needs_admin),
                borderModifier = Modifier
            )
        }
        is Feature.Unavailable -> {
            PillStyle(
                containerColor = MaterialTheme.colorScheme.errorContainer,
                contentColor = MaterialTheme.colorScheme.onErrorContainer,
                icon = Icons.Outlined.Warning,
                text = stringResource(R.string.status_pill_unavailable),
                borderModifier = Modifier
            )
        }
    }

    Box(
        modifier = modifier
            .height(28.dp)
            .clip(RoundedCornerShape(14.dp))
            .background(containerColor)
            .then(borderModifier)
            .padding(horizontal = 10.dp),
        contentAlignment = Alignment.Center
    ) {
        Row(
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.Center
        ) {
            Icon(
                imageVector = icon,
                contentDescription = null,
                tint = contentColor,
                modifier = Modifier.size(16.dp)
            )
            Spacer(modifier = Modifier.width(4.dp))
            Text(
                text = text,
                style = MaterialTheme.typography.labelMedium,
                fontWeight = FontWeight.Medium,
                color = contentColor
            )
        }
    }
}

private data class PillStyle(
    val containerColor: Color,
    val contentColor: Color,
    val icon: androidx.compose.ui.graphics.vector.ImageVector,
    val text: String,
    val borderModifier: Modifier
)

@Preview(showBackground = true, name = "Light")
@Composable
private fun StatusScreenLightPreview() {
    NetWardenTheme {
        StatusScreen(
            snapshot = Snapshot(
                apps = emptyList(),
                rateDown = 3.3 * 1024 * 1024,
                rateUp = 1.28 * 1024 * 1024,
                vpnRunning = true,
                monitor = Feature.Active,
                firewall = Feature.Active,
                limiter = Feature.Idle,
                blockerOn = true,
                limiterOn = false,
                lastError = "Stopped: another VPN app took over",
                internetDown = 3.3 * 1024 * 1024,
                internetUp = 1.28 * 1024 * 1024,
                localDown = 120.0 * 1024,
                localUp = 30.0 * 1024
            ),
            rules = listOf(
                RuleRow("1", "App 1", "pkg1", true, null, null),
                RuleRow("2", "App 2", "pkg2", true, null, null),
                RuleRow("3", "App 3", "pkg3", true, null, null),
                RuleRow("4", "App 4", "pkg4", false, 1024u, null),
                RuleRow("5", "App 5", "pkg5", false, null, 1024u)
            ),
            settings = AppSettings(bits = false, hideSystem = true, startOnBoot = true),
            hasUsageAccess = true,
            onSetBits = {},
            onSetHideSystem = {},
            onSetStartOnBoot = {},
            onOpenUsageAccess = {},
            onShowOnboarding = {},
            onStartVpn = {}
        )
    }
}

@Preview(showBackground = true, uiMode = Configuration.UI_MODE_NIGHT_YES, name = "Dark")
@Composable
private fun StatusScreenDarkPreview() {
    NetWardenTheme {
        StatusScreen(
            snapshot = Snapshot(
                apps = emptyList(),
                rateDown = 0.0,
                rateUp = 0.0,
                vpnRunning = false,
                monitor = Feature.Idle,
                firewall = Feature.Idle,
                limiter = Feature.Idle,
                blockerOn = false,
                limiterOn = false,
                lastError = null,
                internetDown = 0.0,
                internetUp = 0.0,
                localDown = 0.0,
                localUp = 0.0
            ),
            rules = emptyList(),
            settings = AppSettings(),
            hasUsageAccess = false,
            onSetBits = {},
            onSetHideSystem = {},
            onSetStartOnBoot = {},
            onOpenUsageAccess = {},
            onShowOnboarding = {},
            onStartVpn = {}
        )
    }
}
