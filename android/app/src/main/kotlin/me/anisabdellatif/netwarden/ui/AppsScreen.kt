package me.anisabdellatif.netwarden.ui

import android.text.format.DateFormat
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.text.TextAutoSize
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Clear
import androidx.compose.material.icons.filled.PowerSettingsNew
import androidx.compose.material.icons.outlined.Block
import androidx.compose.material.icons.outlined.ErrorOutline
import androidx.compose.material.icons.outlined.Search
import androidx.compose.material.icons.outlined.Shield
import androidx.compose.material.icons.outlined.Speed
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.Card
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Scaffold
import androidx.compose.material3.SegmentedButton
import androidx.compose.material3.SegmentedButtonDefaults
import androidx.compose.material3.SingleChoiceSegmentedButtonRow
import androidx.compose.material3.Surface
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TextField
import androidx.compose.material3.TextFieldDefaults
import androidx.compose.material3.TopAppBar
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusProperties
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.input.pointer.PointerEventPass
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.tooling.preview.Preview
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import java.util.Date
import me.anisabdellatif.netwarden.R
import me.anisabdellatif.netwarden.stats.UsageRow
import me.anisabdellatif.netwarden.ui.components.AppIcon
import me.anisabdellatif.netwarden.ui.components.BadgeTone
import me.anisabdellatif.netwarden.ui.components.RateValue
import me.anisabdellatif.netwarden.ui.components.RuleBadge
import me.anisabdellatif.netwarden.ui.components.SectionHeader
import me.anisabdellatif.netwarden.ui.components.TabularNumbers
import me.anisabdellatif.netwarden.ui.components.ToggleRow
import me.anisabdellatif.netwarden.ui.theme.NetWardenTheme
import uniffi.netandroid.AppRow
import uniffi.netandroid.Feature
import uniffi.netandroid.RuleRow
import uniffi.netandroid.Snapshot
import uniffi.netandroid.formatBytes
import uniffi.netandroid.formatRate

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun AppsScreen(
    snapshot: Snapshot?,
    rules: List<RuleRow> = emptyList(),
    visibleApps: List<AppRow> = emptyList(),
    hasUsageAccess: Boolean = false,
    usage: List<UsageRow> = emptyList(),
    query: String = "",
    sort: AppSort = AppSort.Rate,
    selectedKey: String? = null,
    compact: Boolean = true,
    todayBytes: Map<String, Long> = emptyMap(),
    lastErrorAt: Long? = null,
    lastErrorText: String? = null,
    onQueryChange: (String) -> Unit = {},
    onSortChange: (AppSort) -> Unit = {},
    onAppClick: (String) -> Unit,
    onOpenUsageAccess: () -> Unit = {},
    onStartVpn: () -> Unit,
    onStopVpn: () -> Unit,
    onSetBlockerOn: (Boolean) -> Unit,
    onSetLimiterOn: (Boolean) -> Unit,
    modifier: Modifier = Modifier
) {
    val searchFocusRequester = remember { FocusRequester() }
    var searchExpanded by rememberSaveable { mutableStateOf(false) }
    // Not saved: only an icon tap in this composition may focus the field, never a restore.
    var focusOnExpand by remember { mutableStateOf(false) }
    val showSearchPill = !compact || searchExpanded || query.isNotEmpty()
    val vpnRunning = snapshot?.vpnRunning == true

    if (compact) {
        Scaffold(
            topBar = {
                TopAppBar(
                    title = {
                        Row(verticalAlignment = Alignment.CenterVertically) {
                            Icon(
                                imageVector = Icons.Outlined.Shield,
                                contentDescription = null,
                                tint = MaterialTheme.colorScheme.primary
                            )
                            Spacer(modifier = Modifier.width(8.dp))
                            Text(
                                text = stringResource(R.string.app_name),
                                style = MaterialTheme.typography.titleLarge
                            )
                        }
                    },
                    actions = {
                        IconButton(onClick = {
                            searchExpanded = !searchExpanded
                            focusOnExpand = searchExpanded
                        }) {
                            Icon(
                                imageVector = Icons.Outlined.Search,
                                contentDescription = stringResource(R.string.apps_cd_search)
                            )
                        }
                    }
                )
            },
            modifier = modifier
        ) { innerPadding ->
            AppsContent(
                snapshot = snapshot,
                rules = rules,
                visibleApps = visibleApps,
                hasUsageAccess = hasUsageAccess,
                usage = usage,
                query = query,
                sort = sort,
                selectedKey = selectedKey,
                compact = true,
                todayBytes = todayBytes,
                lastErrorAt = lastErrorAt,
                lastErrorText = lastErrorText,
                focusRequester = searchFocusRequester,
                autoFocus = focusOnExpand,
                vpnRunning = vpnRunning,
                showSearchPill = showSearchPill,
                onQueryChange = onQueryChange,
                onClearSearch = {
                    if (query.isNotEmpty()) {
                        onQueryChange("")
                    } else {
                        searchExpanded = false
                    }
                },
                onSortChange = onSortChange,
                onAppClick = onAppClick,
                onOpenUsageAccess = onOpenUsageAccess,
                onStartVpn = onStartVpn,
                onStopVpn = onStopVpn,
                onSetBlockerOn = onSetBlockerOn,
                onSetLimiterOn = onSetLimiterOn,
                modifier = Modifier
                    .fillMaxSize()
                    .padding(innerPadding)
            )
        }
    } else {
        AppsContent(
            snapshot = snapshot,
            rules = rules,
            visibleApps = visibleApps,
            hasUsageAccess = hasUsageAccess,
            usage = usage,
            query = query,
            sort = sort,
            selectedKey = selectedKey,
            compact = false,
            todayBytes = todayBytes,
            lastErrorAt = lastErrorAt,
            lastErrorText = lastErrorText,
            focusRequester = searchFocusRequester,
            autoFocus = false,
            vpnRunning = vpnRunning,
            showSearchPill = true,
            onQueryChange = onQueryChange,
            onClearSearch = { onQueryChange("") },
            onSortChange = onSortChange,
            onAppClick = onAppClick,
            onOpenUsageAccess = onOpenUsageAccess,
            onStartVpn = onStartVpn,
            onStopVpn = onStopVpn,
            onSetBlockerOn = onSetBlockerOn,
            onSetLimiterOn = onSetLimiterOn,
            modifier = modifier
                .fillMaxSize()
                .statusBarsPadding()
        )
    }
}

@Composable
private fun AppsContent(
    snapshot: Snapshot?,
    rules: List<RuleRow>,
    visibleApps: List<AppRow>,
    hasUsageAccess: Boolean,
    usage: List<UsageRow>,
    query: String,
    sort: AppSort,
    selectedKey: String?,
    compact: Boolean,
    todayBytes: Map<String, Long>,
    lastErrorAt: Long?,
    lastErrorText: String?,
    focusRequester: FocusRequester,
    autoFocus: Boolean,
    vpnRunning: Boolean,
    showSearchPill: Boolean,
    onQueryChange: (String) -> Unit,
    onClearSearch: () -> Unit,
    onSortChange: (AppSort) -> Unit,
    onAppClick: (String) -> Unit,
    onOpenUsageAccess: () -> Unit,
    onStartVpn: () -> Unit,
    onStopVpn: () -> Unit,
    onSetBlockerOn: (Boolean) -> Unit,
    onSetLimiterOn: (Boolean) -> Unit,
    modifier: Modifier = Modifier
) {
    val focusManager = LocalFocusManager.current

    LazyColumn(modifier = modifier) {
        if (!compact) {
            item {
                Spacer(modifier = Modifier.height(16.dp))
            }
        }

        if (vpnRunning) {
            item {
                HeroCardOn(
                    snapshot = snapshot,
                    rules = rules,
                    compact = compact,
                    onStopVpn = onStopVpn,
                    onSetBlockerOn = onSetBlockerOn,
                    onSetLimiterOn = onSetLimiterOn,
                    modifier = Modifier.padding(horizontal = 16.dp, vertical = 4.dp)
                )
            }
        } else {
            lastErrorText?.let { error ->
                item {
                    ErrorBanner(
                        errorText = error,
                        lastErrorAt = lastErrorAt,
                        modifier = Modifier.padding(horizontal = 16.dp, vertical = 6.dp)
                    )
                }
            }
            item {
                HeroCardOff(
                    rules = rules,
                    compact = compact,
                    onStartVpn = onStartVpn,
                    modifier = Modifier.padding(horizontal = 16.dp, vertical = 4.dp)
                )
            }
        }

        if (showSearchPill) {
            item {
                SearchPill(
                    query = query,
                    focusRequester = focusRequester,
                    autoFocus = autoFocus,
                    onQueryChange = onQueryChange,
                    onClear = onClearSearch,
                    onSearch = { focusManager.clearFocus() },
                    modifier = Modifier.padding(horizontal = 16.dp, vertical = 8.dp)
                )
            }
        }

        if (vpnRunning) {
            item {
                SectionHeaderRow(
                    appCount = visibleApps.size,
                    sort = sort,
                    onSortChange = onSortChange
                )
            }

            if (visibleApps.isEmpty()) {
                item {
                    EmptyAppsState(
                        isSearch = query.trim().isNotEmpty(),
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(48.dp)
                    )
                }
            } else {
                items(visibleApps, key = { it.key }) { app ->
                    AppRowItem(
                        app = app,
                        limiterOn = snapshot?.limiterOn == true,
                        isSelected = selectedKey != null && selectedKey == app.key,
                        todayBytes = todayBytes,
                        onClick = { onAppClick(app.key) }
                    )
                }
            }
        } else {
            if (hasUsageAccess) {
                item {
                    SectionHeader(
                        text = stringResource(R.string.apps_usage_today_title),
                        trailing = {
                            Text(
                                text = stringResource(R.string.apps_usage_from_stats),
                                style = MaterialTheme.typography.labelMedium,
                                color = MaterialTheme.colorScheme.onSurfaceVariant
                            )
                        }
                    )
                }

                if (usage.isEmpty()) {
                    item {
                        Box(
                            modifier = Modifier
                                .fillMaxWidth()
                                .padding(32.dp),
                            contentAlignment = Alignment.Center
                        ) {
                            Text(
                                text = stringResource(R.string.apps_usage_empty),
                                style = MaterialTheme.typography.bodyMedium,
                                color = MaterialTheme.colorScheme.onSurfaceVariant
                            )
                        }
                    }
                } else {
                    val maxTotal = usage.maxOfOrNull { it.rxBytes + it.txBytes }?.takeIf { it > 0 } ?: 1L
                    items(usage, key = { "${it.uid}_${it.packageName ?: it.label}" }) { row ->
                        UsageRowItem(row = row, maxTotal = maxTotal)
                    }
                }
            } else {
                item {
                    Card(
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(16.dp),
                        shape = MaterialTheme.shapes.large,
                        colors = CardDefaults.cardColors(
                            containerColor = MaterialTheme.colorScheme.surfaceContainerHigh
                        )
                    ) {
                        Column(modifier = Modifier.padding(16.dp)) {
                            Text(
                                text = stringResource(R.string.apps_usage_permission_title),
                                style = MaterialTheme.typography.titleMedium
                            )
                            Spacer(modifier = Modifier.height(12.dp))
                            Button(onClick = onOpenUsageAccess) {
                                Text(stringResource(R.string.apps_usage_permission_button))
                            }
                        }
                    }
                }
            }
        }
    }
}

@Composable
private fun SearchPill(
    query: String,
    focusRequester: FocusRequester? = null,
    autoFocus: Boolean = false,
    onQueryChange: (String) -> Unit,
    onClear: () -> Unit,
    onSearch: () -> Unit,
    modifier: Modifier = Modifier
) {
    if (autoFocus && focusRequester != null) {
        LaunchedEffect(autoFocus) {
            runCatching { focusRequester.requestFocus() }
        }
    }
    // Compose hands initial focus (and IME) to the first focusable on window attach, even in
    // touch mode. Refuse focus until the user touches the field or autoFocus is requested.
    var touched by remember { mutableStateOf(false) }
    TextField(
        value = query,
        onValueChange = onQueryChange,
        placeholder = { Text(stringResource(R.string.apps_search_placeholder)) },
        leadingIcon = {
            Icon(
                imageVector = Icons.Outlined.Search,
                contentDescription = stringResource(R.string.apps_cd_search),
                tint = MaterialTheme.colorScheme.onSurfaceVariant
            )
        },
        trailingIcon = if (query.isNotEmpty()) {
            {
                IconButton(onClick = onClear) {
                    Icon(
                        imageVector = Icons.Default.Clear,
                        contentDescription = stringResource(R.string.apps_cd_clear),
                        tint = MaterialTheme.colorScheme.onSurfaceVariant
                    )
                }
            }
        } else null,
        singleLine = true,
        shape = CircleShape,
        colors = TextFieldDefaults.colors(
            focusedContainerColor = MaterialTheme.colorScheme.surfaceContainerHigh,
            unfocusedContainerColor = MaterialTheme.colorScheme.surfaceContainerHigh,
            focusedIndicatorColor = Color.Transparent,
            unfocusedIndicatorColor = Color.Transparent,
            disabledIndicatorColor = Color.Transparent
        ),
        keyboardOptions = KeyboardOptions(imeAction = ImeAction.Search),
        keyboardActions = KeyboardActions(onSearch = { onSearch() }),
        modifier = modifier
            .fillMaxWidth()
            .pointerInput(Unit) {
                awaitPointerEventScope {
                    while (true) {
                        val e = awaitPointerEvent(PointerEventPass.Initial)
                        if (e.changes.any { it.pressed }) touched = true
                    }
                }
            }
            .focusProperties { canFocus = touched || autoFocus }
            .then(if (focusRequester != null) Modifier.focusRequester(focusRequester) else Modifier)
    )
}

@Composable
private fun HeroCardOn(
    snapshot: Snapshot?,
    rules: List<RuleRow>,
    compact: Boolean,
    onStopVpn: () -> Unit,
    onSetBlockerOn: (Boolean) -> Unit,
    onSetLimiterOn: (Boolean) -> Unit,
    modifier: Modifier = Modifier
) {
    val blockCount = remember(rules) { rules.count { it.blocked } }
    val limitCount = remember(rules) { rules.count { it.limitDown != null || it.limitUp != null } }
    val onlineCount = remember(snapshot?.apps) { snapshot?.apps?.count { it.connections > 0u } ?: 0 }

    val noBlockRulesStr = stringResource(R.string.apps_no_block_rules)
    val blockRulesAppliedStr = pluralStringResource(R.plurals.apps_block_rules_applied, blockCount, blockCount)
    val blockRulesStr = pluralStringResource(R.plurals.apps_block_rules, blockCount, blockCount)
    val notAppliedStr = stringResource(R.string.apps_not_applied)

    val noLimitsStr = stringResource(R.string.apps_no_limits)
    val limitsAppliedStr = pluralStringResource(R.plurals.apps_limits_applied, limitCount, limitCount)
    val limitsSavedStr = pluralStringResource(R.plurals.apps_limits_saved, limitCount, limitCount)

    Surface(
        shape = MaterialTheme.shapes.extraLarge,
        color = MaterialTheme.colorScheme.primaryContainer,
        contentColor = MaterialTheme.colorScheme.onPrimaryContainer,
        modifier = modifier.fillMaxWidth()
    ) {
        Column(
            modifier = Modifier.padding(20.dp),
            verticalArrangement = Arrangement.spacedBy(16.dp)
        ) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.SpaceBetween
            ) {
                Column(
                    modifier = Modifier.weight(1f),
                    verticalArrangement = Arrangement.spacedBy(4.dp)
                ) {
                    Text(
                        text = stringResource(R.string.apps_monitoring_on).uppercase(),
                        style = MaterialTheme.typography.labelMedium.copy(letterSpacing = 0.5.sp),
                        color = MaterialTheme.colorScheme.onPrimaryContainer
                    )
                    Row(
                        horizontalArrangement = Arrangement.spacedBy(16.dp),
                        verticalAlignment = Alignment.CenterVertically
                    ) {
                        RateValue(
                            rate = formatRate(snapshot?.rateDown ?: 0.0),
                            prefix = "↓ ",
                            numberStyle = MaterialTheme.typography.headlineMedium,
                            unitStyle = MaterialTheme.typography.titleSmall
                        )
                        RateValue(
                            rate = formatRate(snapshot?.rateUp ?: 0.0),
                            prefix = "↑ ",
                            numberStyle = MaterialTheme.typography.headlineMedium,
                            unitStyle = MaterialTheme.typography.titleSmall
                        )
                    }
                    Text(
                        text = pluralStringResource(R.plurals.apps_online_count, onlineCount, onlineCount),
                        style = MaterialTheme.typography.bodyMedium,
                        color = MaterialTheme.colorScheme.onPrimaryContainer
                    )
                }

                if (compact) {
                    val stopMonitoringCd = stringResource(R.string.cd_stop_monitoring)
                    Surface(
                        onClick = onStopVpn,
                        shape = RoundedCornerShape(20.dp),
                        color = MaterialTheme.colorScheme.primary,
                        contentColor = MaterialTheme.colorScheme.onPrimary,
                        modifier = Modifier.size(64.dp)
                    ) {
                        Box(
                            contentAlignment = Alignment.Center,
                            modifier = Modifier
                                .fillMaxSize()
                                .semantics { contentDescription = stopMonitoringCd }
                        ) {
                            Icon(
                                imageVector = Icons.Default.PowerSettingsNew,
                                contentDescription = null,
                                modifier = Modifier.size(28.dp)
                            )
                        }
                    }
                }
            }

            if (compact) {
                Surface(
                    shape = MaterialTheme.shapes.large,
                    color = MaterialTheme.colorScheme.surface,
                    modifier = Modifier.fillMaxWidth()
                ) {
                    Column {
                        val blockerSubtitle = remember(blockCount, snapshot?.blockerOn, noBlockRulesStr, blockRulesAppliedStr, blockRulesStr, notAppliedStr) {
                            if (blockCount == 0) {
                                AnnotatedString(noBlockRulesStr)
                            } else if (snapshot?.blockerOn == true) {
                                AnnotatedString(blockRulesAppliedStr)
                            } else {
                                buildAnnotatedString {
                                    append("$blockRulesStr · ")
                                    withStyle(SpanStyle(fontWeight = FontWeight.Bold)) {
                                        append(notAppliedStr)
                                    }
                                }
                            }
                        }

                        ToggleRow(
                            title = stringResource(R.string.apps_blocker_switch),
                            subtitle = blockerSubtitle,
                            checked = snapshot?.blockerOn == true,
                            onCheckedChange = onSetBlockerOn,
                            leading = Icons.Outlined.Block
                        )

                        HorizontalDivider(
                            modifier = Modifier.padding(horizontal = 16.dp),
                            color = MaterialTheme.colorScheme.outlineVariant
                        )

                        val limiterSubtitle = remember(limitCount, snapshot?.limiterOn, noLimitsStr, limitsAppliedStr, limitsSavedStr, notAppliedStr) {
                            if (limitCount == 0) {
                                AnnotatedString(noLimitsStr)
                            } else if (snapshot?.limiterOn == true) {
                                AnnotatedString(limitsAppliedStr)
                            } else {
                                buildAnnotatedString {
                                    append("$limitsSavedStr · ")
                                    withStyle(SpanStyle(fontWeight = FontWeight.Bold)) {
                                        append(notAppliedStr)
                                    }
                                }
                            }
                        }

                        ToggleRow(
                            title = stringResource(R.string.apps_limiter_switch),
                            subtitle = limiterSubtitle,
                            checked = snapshot?.limiterOn == true,
                            onCheckedChange = onSetLimiterOn,
                            leading = Icons.Outlined.Speed
                        )
                    }
                }
            } else {
                Row(
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                    modifier = Modifier.fillMaxWidth()
                ) {
                    val blockerChipText = if (blockCount == 0) {
                        stringResource(R.string.apps_chip_none)
                    } else if (snapshot?.blockerOn == true) {
                        pluralStringResource(R.plurals.apps_chip_applied, blockCount, blockCount)
                    } else {
                        pluralStringResource(R.plurals.apps_chip_not_applied, blockCount, blockCount)
                    }

                    Surface(
                        shape = RoundedCornerShape(16.dp),
                        color = MaterialTheme.colorScheme.surface,
                        modifier = Modifier
                            .weight(1f)
                            .toggleable(
                                value = snapshot?.blockerOn == true,
                                role = Role.Switch,
                                onValueChange = onSetBlockerOn
                            )
                    ) {
                        Row(
                            modifier = Modifier.padding(start = 14.dp, top = 8.dp, bottom = 8.dp, end = 8.dp),
                            verticalAlignment = Alignment.CenterVertically
                        ) {
                            Column(modifier = Modifier.weight(1f)) {
                                Text(
                                    text = stringResource(R.string.apps_blocker_switch),
                                    style = MaterialTheme.typography.titleSmall
                                )
                                Text(
                                    text = blockerChipText,
                                    style = MaterialTheme.typography.bodySmall,
                                    color = MaterialTheme.colorScheme.onSurfaceVariant
                                )
                            }
                            Switch(
                                checked = snapshot?.blockerOn == true,
                                onCheckedChange = null
                            )
                        }
                    }

                    val limiterChipText = if (limitCount == 0) {
                        stringResource(R.string.apps_chip_none)
                    } else if (snapshot?.limiterOn == true) {
                        pluralStringResource(R.plurals.apps_chip_applied, limitCount, limitCount)
                    } else {
                        pluralStringResource(R.plurals.apps_chip_not_applied, limitCount, limitCount)
                    }

                    Surface(
                        shape = RoundedCornerShape(16.dp),
                        color = MaterialTheme.colorScheme.surface,
                        modifier = Modifier
                            .weight(1f)
                            .toggleable(
                                value = snapshot?.limiterOn == true,
                                role = Role.Switch,
                                onValueChange = onSetLimiterOn
                            )
                    ) {
                        Row(
                            modifier = Modifier.padding(start = 14.dp, top = 8.dp, bottom = 8.dp, end = 8.dp),
                            verticalAlignment = Alignment.CenterVertically
                        ) {
                            Column(modifier = Modifier.weight(1f)) {
                                Text(
                                    text = stringResource(R.string.apps_limiter_switch),
                                    style = MaterialTheme.typography.titleSmall
                                )
                                Text(
                                    text = limiterChipText,
                                    style = MaterialTheme.typography.bodySmall,
                                    color = MaterialTheme.colorScheme.onSurfaceVariant
                                )
                            }
                            Switch(
                                checked = snapshot?.limiterOn == true,
                                onCheckedChange = null
                            )
                        }
                    }
                }
            }
        }
    }
}

@Composable
private fun HeroCardOff(
    rules: List<RuleRow>,
    compact: Boolean,
    onStartVpn: () -> Unit,
    modifier: Modifier = Modifier
) {
    val blockCount = remember(rules) { rules.count { it.blocked } }
    val limitCount = remember(rules) { rules.count { it.limitDown != null || it.limitUp != null } }

    Surface(
        shape = MaterialTheme.shapes.extraLarge,
        color = MaterialTheme.colorScheme.surfaceContainerHigh,
        contentColor = MaterialTheme.colorScheme.onSurface,
        modifier = modifier.fillMaxWidth()
    ) {
        Column(
            modifier = Modifier.padding(20.dp),
            verticalArrangement = Arrangement.spacedBy(16.dp)
        ) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.SpaceBetween
            ) {
                Column(
                    modifier = Modifier.weight(1f),
                    verticalArrangement = Arrangement.spacedBy(4.dp)
                ) {
                    Text(
                        text = stringResource(R.string.apps_monitoring_off).uppercase(),
                        style = MaterialTheme.typography.labelMedium.copy(letterSpacing = 0.5.sp),
                        color = MaterialTheme.colorScheme.onSurfaceVariant
                    )
                    Text(
                        text = if (rules.isNotEmpty()) {
                            stringResource(R.string.apps_rules_not_enforced)
                        } else {
                            stringResource(R.string.apps_not_monitoring)
                        },
                        style = MaterialTheme.typography.headlineSmall
                    )
                    val sublineText = if (rules.isNotEmpty()) {
                        if (blockCount > 0 && limitCount > 0) {
                            stringResource(
                                R.string.apps_blocks_and_limits_waiting,
                                pluralStringResource(R.plurals.apps_blocks_count, blockCount, blockCount),
                                pluralStringResource(R.plurals.apps_limits_count, limitCount, limitCount)
                            )
                        } else if (blockCount > 0) {
                            pluralStringResource(R.plurals.apps_blocks_waiting, blockCount, blockCount)
                        } else if (limitCount > 0) {
                            pluralStringResource(R.plurals.apps_limits_waiting, limitCount, limitCount)
                        } else {
                            stringResource(R.string.apps_monitoring_off_subline_idle)
                        }
                    } else {
                        stringResource(R.string.apps_monitoring_off_subline_idle)
                    }
                    Text(
                        text = sublineText,
                        style = MaterialTheme.typography.bodyMedium,
                        color = MaterialTheme.colorScheme.onSurfaceVariant
                    )
                }

                if (compact) {
                    val startMonitoringCd = stringResource(R.string.cd_start_monitoring)
                    Surface(
                        onClick = onStartVpn,
                        shape = RoundedCornerShape(20.dp),
                        color = Color.Transparent,
                        border = BorderStroke(2.dp, MaterialTheme.colorScheme.outline),
                        modifier = Modifier.size(64.dp)
                    ) {
                        Box(
                            contentAlignment = Alignment.Center,
                            modifier = Modifier
                                .fillMaxSize()
                                .semantics { contentDescription = startMonitoringCd }
                        ) {
                            Icon(
                                imageVector = Icons.Default.PowerSettingsNew,
                                contentDescription = null,
                                tint = MaterialTheme.colorScheme.primary,
                                modifier = Modifier.size(28.dp)
                            )
                        }
                    }
                }
            }

            Button(
                onClick = onStartVpn,
                modifier = Modifier
                    .fillMaxWidth()
                    .height(48.dp),
                shape = CircleShape,
                colors = ButtonDefaults.buttonColors(
                    containerColor = MaterialTheme.colorScheme.primaryContainer,
                    contentColor = MaterialTheme.colorScheme.onPrimaryContainer
                )
            ) {
                Text(
                    text = stringResource(R.string.apps_start_monitoring),
                    style = MaterialTheme.typography.titleSmall
                )
            }
        }
    }
}

@Composable
private fun ErrorBanner(
    errorText: String,
    lastErrorAt: Long? = null,
    modifier: Modifier = Modifier
) {
    val context = LocalContext.current
    val message = if (lastErrorAt != null) {
        val time = DateFormat.getTimeFormat(context).format(Date(lastErrorAt))
        stringResource(R.string.apps_error_stopped_at, time, errorText)
    } else {
        errorText
    }
    Surface(
        shape = MaterialTheme.shapes.large,
        color = MaterialTheme.colorScheme.errorContainer,
        contentColor = MaterialTheme.colorScheme.onErrorContainer,
        modifier = modifier.fillMaxWidth()
    ) {
        Row(
            modifier = Modifier.padding(16.dp),
            verticalAlignment = Alignment.Top
        ) {
            Icon(
                imageVector = Icons.Outlined.ErrorOutline,
                contentDescription = null,
                tint = MaterialTheme.colorScheme.onErrorContainer,
                modifier = Modifier.size(24.dp)
            )
            Spacer(modifier = Modifier.width(12.dp))
            Text(
                text = message,
                style = MaterialTheme.typography.bodyMedium,
                color = MaterialTheme.colorScheme.onErrorContainer
            )
        }
    }
}

@Composable
private fun SectionHeaderRow(
    appCount: Int,
    sort: AppSort,
    onSortChange: (AppSort) -> Unit,
    modifier: Modifier = Modifier
) {
    Row(
        modifier = modifier
            .fillMaxWidth()
            .padding(start = 16.dp, end = 16.dp, top = 16.dp, bottom = 8.dp),
        horizontalArrangement = Arrangement.SpaceBetween,
        verticalAlignment = Alignment.CenterVertically
    ) {
        Text(
            text = pluralStringResource(R.plurals.apps_live_count, appCount, appCount),
            style = MaterialTheme.typography.titleSmall,
            color = MaterialTheme.colorScheme.onSurfaceVariant
        )

        val sortOptions = listOf(
            AppSort.Rate to stringResource(R.string.apps_sort_rate),
            AppSort.Total to stringResource(R.string.apps_sort_total),
            AppSort.Name to stringResource(R.string.apps_sort_name)
        )
        SingleChoiceSegmentedButtonRow {
            sortOptions.forEachIndexed { index, (s, label) ->
                SegmentedButton(
                    shape = SegmentedButtonDefaults.itemShape(index = index, count = sortOptions.size),
                    onClick = { onSortChange(s) },
                    selected = sort == s,
                    icon = { SegmentedButtonDefaults.Icon(active = sort == s) },
                    label = { Text(label, maxLines = 1, softWrap = false, autoSize = TextAutoSize.StepBased(minFontSize = 10.sp)) }
                )
            }
        }
    }
}

@Composable
private fun AppRowItem(
    app: AppRow,
    limiterOn: Boolean,
    isSelected: Boolean,
    todayBytes: Map<String, Long> = emptyMap(),
    onClick: () -> Unit
) {
    val downRate = formatRate(app.rateDown)
    val upRate = formatRate(app.rateUp)
    val total = formatBytes((app.totalDown + app.totalUp).toDouble())
    val blockedText = stringResource(R.string.apps_badge_blocked)
    val limitedText = stringResource(R.string.apps_badge_limited)

    val rowDescription = buildString {
        append(stringResource(R.string.apps_row_content_description, app.name, downRate, upRate, total))
        if (app.blocked) {
            append(", ")
            append(blockedText)
        }
        if (app.limitDown != null || app.limitUp != null) {
            append(", ")
            append(limitedText)
        }
    }

    Row(
        modifier = Modifier
            .fillMaxWidth()
            .padding(horizontal = 8.dp, vertical = 2.dp)
            .clip(MaterialTheme.shapes.large)
            .background(if (isSelected) MaterialTheme.colorScheme.secondaryContainer else Color.Transparent)
            .clickable(onClick = onClick)
            .semantics(mergeDescendants = true) {
                contentDescription = rowDescription
            }
            .padding(horizontal = 8.dp, vertical = 8.dp)
            .heightIn(min = 72.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(16.dp)
    ) {
        AppIcon(
            packageName = app.packageName,
            name = app.name,
            size = 40.dp
        )

        Column(
            modifier = Modifier.weight(1f),
            verticalArrangement = Arrangement.spacedBy(4.dp)
        ) {
            Text(
                text = app.name,
                style = MaterialTheme.typography.titleMedium,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis
            )

            val hasLimit = app.limitDown != null || app.limitUp != null
            if (app.blocked || hasLimit) {
                Row(
                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    if (app.blocked) {
                        RuleBadge(
                            text = blockedText,
                            tone = BadgeTone.Blocked,
                            icon = Icons.Outlined.Block
                        )
                    }
                    if (hasLimit) {
                        RuleBadge(
                            text = stringResource(
                                if (limiterOn) R.string.apps_badge_limited else R.string.apps_badge_limit_paused
                            ),
                            tone = if (limiterOn) BadgeTone.Limited else BadgeTone.Paused,
                            icon = Icons.Outlined.Speed
                        )
                    }
                }
            } else {
                val pkgToday = todayBytes[app.packageName]
                val subline = if (pkgToday != null) {
                    stringResource(R.string.apps_row_today, formatBytes(pkgToday.toDouble()))
                } else {
                    stringResource(R.string.apps_row_total, total)
                }
                Text(
                    text = subline,
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant
                )
            }
        }

        Column(
            horizontalAlignment = Alignment.End,
            modifier = Modifier.width(96.dp)
        ) {
            Text(
                text = "↓ $downRate",
                style = MaterialTheme.typography.labelLarge.merge(TabularNumbers),
                color = MaterialTheme.colorScheme.onSurface
            )
            Text(
                text = "↑ $upRate",
                style = MaterialTheme.typography.bodySmall.merge(TabularNumbers),
                color = MaterialTheme.colorScheme.onSurfaceVariant
            )
        }
    }
}

@Composable
private fun UsageRowItem(
    row: UsageRow,
    maxTotal: Long
) {
    val totalBytes = row.rxBytes + row.txBytes
    val progress = (totalBytes.toFloat() / maxTotal.toFloat()).coerceIn(0f, 1f)
    val totalFormatted = formatBytes(totalBytes.toDouble())

    Row(
        modifier = Modifier
            .fillMaxWidth()
            .semantics(mergeDescendants = true) {
                contentDescription = "${row.label}, $totalFormatted"
            }
            .padding(horizontal = 16.dp, vertical = 8.dp)
            .heightIn(min = 64.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(16.dp)
    ) {
        AppIcon(
            packageName = row.packageName,
            name = row.label,
            size = 40.dp
        )

        Column(
            modifier = Modifier.weight(1f),
            verticalArrangement = Arrangement.spacedBy(8.dp)
        ) {
            Text(
                text = row.label,
                style = MaterialTheme.typography.titleMedium,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis
            )
            LinearProgressIndicator(
                progress = { progress },
                modifier = Modifier
                    .fillMaxWidth()
                    .height(6.dp)
                    .clip(CircleShape),
                drawStopIndicator = {}
            )
        }

        Text(
            text = totalFormatted,
            style = MaterialTheme.typography.bodyMedium.merge(TabularNumbers),
            textAlign = TextAlign.End,
            modifier = Modifier.width(72.dp)
        )
    }
}

@Composable
private fun EmptyAppsState(
    isSearch: Boolean,
    modifier: Modifier = Modifier
) {
    Box(
        modifier = modifier,
        contentAlignment = Alignment.Center
    ) {
        Column(
            horizontalAlignment = Alignment.CenterHorizontally,
            verticalArrangement = Arrangement.Center
        ) {
            Icon(
                imageVector = if (isSearch) Icons.Outlined.Search else Icons.Outlined.Speed,
                contentDescription = null,
                tint = MaterialTheme.colorScheme.onSurfaceVariant,
                modifier = Modifier.size(48.dp)
            )
            Spacer(modifier = Modifier.height(16.dp))
            Text(
                text = if (isSearch) {
                    stringResource(R.string.apps_empty_matching)
                } else {
                    stringResource(R.string.apps_empty_traffic)
                },
                style = MaterialTheme.typography.bodyMedium,
                color = MaterialTheme.colorScheme.onSurfaceVariant
            )
        }
    }
}

@Preview(showBackground = true)
@Composable
private fun AppsScreenVpnOnPreview() {
    NetWardenTheme {
        AppsScreen(
            snapshot = Snapshot(
                apps = listOf(
                    AppRow("app1", "Firefox Browser", "org.mozilla.firefox", 1240000.0, 64000.0, 300000000uL, 42000000uL, 5u, true, false, null, null),
                    AppRow("app2", "Video Player", "com.example.video", 980000.0, 12000.0, 1000000000uL, 100000000uL, 3u, true, false, 1000000u, null),
                    AppRow("app3", "Game Launcher", "com.example.game", 0.0, 0.0, 10000000uL, 2000000uL, 0u, false, true, null, null)
                ),
                rateDown = 3420000.0,
                rateUp = 1310000.0,
                vpnRunning = true,
                monitor = Feature.Active,
                firewall = Feature.Active,
                limiter = Feature.Idle,
                blockerOn = true,
                limiterOn = false,
                lastError = null,
                internetDown = 3420000.0,
                internetUp = 1310000.0,
                localDown = 0.0,
                localUp = 0.0
            ),
            rules = listOf(
                RuleRow("app3", "Game Launcher", "com.example.game", true, null, null),
                RuleRow("app2", "Video Player", "com.example.video", false, 1000000u, null)
            ),
            visibleApps = listOf(
                AppRow("app1", "Firefox Browser", "org.mozilla.firefox", 1240000.0, 64000.0, 300000000uL, 42000000uL, 5u, true, false, null, null),
                AppRow("app2", "Video Player", "com.example.video", 980000.0, 12000.0, 1000000000uL, 100000000uL, 3u, true, false, 1000000u, null),
                AppRow("app3", "Game Launcher", "com.example.game", 0.0, 0.0, 10000000uL, 2000000uL, 0u, false, true, null, null)
            ),
            compact = true,
            onAppClick = {},
            onStartVpn = {},
            onStopVpn = {},
            onSetBlockerOn = {},
            onSetLimiterOn = {}
        )
    }
}

@Preview(showBackground = true)
@Composable
private fun AppsScreenVpnOffWithErrorPreview() {
    NetWardenTheme(darkTheme = true) {
        AppsScreen(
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
                lastError = "Stopped because another VPN started",
                internetDown = 0.0,
                internetUp = 0.0,
                localDown = 0.0,
                localUp = 0.0
            ),
            rules = listOf(
                RuleRow("app1", "App 1", "com.app1", true, null, null),
                RuleRow("app2", "App 2", "com.app2", false, 500000u, null)
            ),
            hasUsageAccess = true,
            usage = listOf(
                UsageRow(1001, "Video player", "com.example.video", 1100000000L, 50000000L),
                UsageRow(1002, "Browser", "org.mozilla.firefox", 342000000L, 20000000L),
                UsageRow(1003, "Photos backup", "com.example.photos", 218000000L, 100000000L)
            ),
            compact = true,
            onAppClick = {},
            onStartVpn = {},
            onStopVpn = {},
            onSetBlockerOn = {},
            onSetLimiterOn = {}
        )
    }
}

@Preview(showBackground = true, widthDp = 420)
@Composable
private fun AppsScreenTabletPreview() {
    NetWardenTheme {
        AppsScreen(
            snapshot = Snapshot(
                apps = listOf(
                    AppRow("app1", "Firefox Browser", "org.mozilla.firefox", 1240000.0, 64000.0, 300000000uL, 42000000uL, 5u, true, false, null, null),
                    AppRow("app2", "Video Player", "com.example.video", 980000.0, 12000.0, 1000000000uL, 100000000uL, 3u, true, false, 1000000u, null)
                ),
                rateDown = 3420000.0,
                rateUp = 1310000.0,
                vpnRunning = true,
                monitor = Feature.Active,
                firewall = Feature.Active,
                limiter = Feature.Idle,
                blockerOn = true,
                limiterOn = false,
                lastError = null,
                internetDown = 3420000.0,
                internetUp = 1310000.0,
                localDown = 0.0,
                localUp = 0.0
            ),
            rules = listOf(
                RuleRow("app2", "Video Player", "com.example.video", false, 1000000u, null)
            ),
            visibleApps = listOf(
                AppRow("app1", "Firefox Browser", "org.mozilla.firefox", 1240000.0, 64000.0, 300000000uL, 42000000uL, 5u, true, false, null, null),
                AppRow("app2", "Video Player", "com.example.video", 980000.0, 12000.0, 1000000000uL, 100000000uL, 3u, true, false, 1000000u, null)
            ),
            selectedKey = "app2",
            compact = false,
            onAppClick = {},
            onStartVpn = {},
            onStopVpn = {},
            onSetBlockerOn = {},
            onSetLimiterOn = {}
        )
    }
}

@Preview(showBackground = true)
@Composable
private fun AppsScreenVpnOffNoUsagePreview() {
    NetWardenTheme {
        AppsScreen(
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
            hasUsageAccess = false,
            compact = true,
            onAppClick = {},
            onStartVpn = {},
            onStopVpn = {},
            onSetBlockerOn = {},
            onSetLimiterOn = {}
        )
    }
}
