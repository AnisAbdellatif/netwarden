package me.anisabdellatif.netwarden.ui

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.text.TextAutoSize
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material.icons.filled.Check
import androidx.compose.material.icons.filled.MoreVert
import androidx.compose.material.icons.outlined.Block
import androidx.compose.material.icons.outlined.Info
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.FilterChip
import androidx.compose.material3.FilterChipDefaults
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Scaffold
import androidx.compose.material3.SegmentedButton
import androidx.compose.material3.SegmentedButtonDefaults
import androidx.compose.material3.SingleChoiceSegmentedButtonRow
import androidx.compose.material3.Surface
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TopAppBar
import androidx.compose.material3.TopAppBarDefaults
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.sp
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.tooling.preview.Preview
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.delay
import me.anisabdellatif.netwarden.R
import me.anisabdellatif.netwarden.ui.components.AppIcon
import me.anisabdellatif.netwarden.ui.components.NoticeCard
import me.anisabdellatif.netwarden.ui.components.RateValue
import me.anisabdellatif.netwarden.ui.components.SectionHeader
import me.anisabdellatif.netwarden.ui.components.TabularNumbers
import me.anisabdellatif.netwarden.ui.components.ToggleRow
import me.anisabdellatif.netwarden.ui.theme.NetWardenTheme
import uniffi.netandroid.AppRow
import uniffi.netandroid.Connection
import uniffi.netandroid.Direction
import uniffi.netandroid.Feature
import uniffi.netandroid.RatePoint
import uniffi.netandroid.RuleRow
import uniffi.netandroid.Snapshot
import uniffi.netandroid.formatBytes
import uniffi.netandroid.formatRate
import uniffi.netandroid.parseRate

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun AppDetailScreen(
    key: String,
    snapshot: Snapshot?,
    rules: List<RuleRow> = emptyList(),
    loadHistory: suspend () -> List<RatePoint>,
    loadConnections: suspend () -> List<Connection>,
    onBack: () -> Unit,
    onSetBlocked: (Boolean) -> Unit,
    onSetLimit: (Direction, UInt?) -> Unit,
    onResetTotals: () -> Unit,
    onSetBlockerOn: (Boolean) -> Unit = {},
    onSetLimiterOn: (Boolean) -> Unit = {},
    showBack: Boolean = true,
    modifier: Modifier = Modifier,
    domains: DomainsViewModel? = null,
    conditions: ConditionsViewModel? = null,
    hasUsageAccess: Boolean = false,
    onOpenUsageAccess: () -> Unit = {}
) {
    val app = snapshot?.apps?.firstOrNull { it.key == key }
    val rule = rules.firstOrNull { it.key == key }

    val name = app?.name ?: rule?.name ?: key
    val packageName = app?.packageName ?: rule?.packageName ?: key
    val rateDown = app?.rateDown ?: 0.0
    val rateUp = app?.rateUp ?: 0.0
    val totalDown = app?.totalDown ?: 0uL
    val totalUp = app?.totalUp ?: 0uL
    val totalBytes = totalDown + totalUp
    val blocked = app?.blocked ?: rule?.blocked ?: false
    val limitDown = app?.limitDown ?: rule?.limitDown
    val limitUp = app?.limitUp ?: rule?.limitUp
    val blockerOn = snapshot?.blockerOn ?: false
    val limiterOn = snapshot?.limiterOn ?: false

    var rangeMinutes by rememberSaveable { mutableIntStateOf(10) }

    val history by produceState<List<RatePoint>>(initialValue = emptyList(), key) {
        while (true) {
            value = loadHistory()
            delay(1000)
        }
    }
    val connections by produceState<List<Connection>>(initialValue = emptyList(), key) {
        while (true) {
            value = loadConnections()
            delay(1000)
        }
    }

    val detailBody = @Composable {
        BoxWithConstraints(modifier = Modifier.fillMaxSize()) {
            val isWide = maxWidth >= 600.dp

            Scaffold(
                containerColor = if (!showBack) MaterialTheme.colorScheme.surfaceContainerLowest else MaterialTheme.colorScheme.background,
                topBar = {
                    TopAppBar(
                        title = {},
                        windowInsets = if (!showBack) WindowInsets(0) else TopAppBarDefaults.windowInsets,
                        colors = TopAppBarDefaults.topAppBarColors(
                            containerColor = if (!showBack) MaterialTheme.colorScheme.surfaceContainerLowest else MaterialTheme.colorScheme.background
                        ),
                        navigationIcon = {
                            if (showBack) {
                                IconButton(onClick = onBack) {
                                    Icon(
                                        imageVector = Icons.AutoMirrored.Filled.ArrowBack,
                                        contentDescription = stringResource(R.string.common_cd_back)
                                    )
                                }
                            }
                        },
                        actions = {
                            var menuExpanded by remember { mutableStateOf(false) }
                            Box {
                                IconButton(onClick = { menuExpanded = true }) {
                                    Icon(
                                        imageVector = Icons.Default.MoreVert,
                                        contentDescription = stringResource(R.string.detail_cd_more_options)
                                    )
                                }
                                DropdownMenu(
                                    expanded = menuExpanded,
                                    onDismissRequest = { menuExpanded = false }
                                ) {
                                    DropdownMenuItem(
                                        text = { Text(stringResource(R.string.detail_reset_totals)) },
                                        onClick = {
                                            menuExpanded = false
                                            onResetTotals()
                                        }
                                    )
                                }
                            }
                        }
                    )
                }
            ) { innerPadding ->
                Column(
                    modifier = Modifier
                        .fillMaxSize()
                        .verticalScroll(rememberScrollState())
                        .padding(innerPadding)
                        .padding(if (isWide) 24.dp else 16.dp)
                ) {
                if (isWide) {
                    // Header for wide layout: Icon, Name/Package, and three stats in a row
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(bottom = 20.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(16.dp)
                    ) {
                        AppIcon(
                            packageName = packageName,
                            name = name,
                            size = 56.dp
                        )
                        Column(modifier = Modifier.weight(1f)) {
                            Text(
                                text = name,
                                style = MaterialTheme.typography.headlineSmall
                            )
                            Text(
                                text = packageName,
                                style = MaterialTheme.typography.bodySmall.copy(fontFamily = FontFamily.Monospace),
                                color = MaterialTheme.colorScheme.onSurfaceVariant
                            )
                        }
                        Row(
                            horizontalArrangement = Arrangement.spacedBy(24.dp),
                            verticalAlignment = Alignment.CenterVertically
                        ) {
                            Column {
                                Text(
                                    text = stringResource(R.string.detail_stat_down_now_wide),
                                    style = MaterialTheme.typography.labelSmall,
                                    color = MaterialTheme.colorScheme.onSurfaceVariant
                                )
                                RateValue(
                                    rate = formatRate(rateDown),
                                    numberStyle = MaterialTheme.typography.titleLarge,
                                    unitStyle = MaterialTheme.typography.titleSmall
                                )
                            }
                            Column {
                                Text(
                                    text = stringResource(R.string.detail_stat_up_now_wide),
                                    style = MaterialTheme.typography.labelSmall,
                                    color = MaterialTheme.colorScheme.onSurfaceVariant
                                )
                                RateValue(
                                    rate = formatRate(rateUp),
                                    numberStyle = MaterialTheme.typography.titleLarge,
                                    unitStyle = MaterialTheme.typography.titleSmall
                                )
                            }
                            Column {
                                Text(
                                    text = stringResource(R.string.detail_stat_total_wide),
                                    style = MaterialTheme.typography.labelSmall,
                                    color = MaterialTheme.colorScheme.onSurfaceVariant
                                )
                                RateValue(
                                    rate = formatBytes(totalBytes.toDouble()),
                                    numberStyle = MaterialTheme.typography.titleLarge,
                                    unitStyle = MaterialTheme.typography.titleSmall
                                )
                            }
                        }
                    }

                    // Two columns on wide: left = chart + connections, right = notice + rules
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.spacedBy(20.dp)
                    ) {
                        Column(
                            modifier = Modifier.weight(1f),
                            verticalArrangement = Arrangement.spacedBy(16.dp)
                        ) {
                            LiveTrafficCard(
                                history = history,
                                rangeMinutes = rangeMinutes,
                                onRangeChange = { rangeMinutes = it }
                            )
                            UsageHistoryCard(key = key)
                            ConnectionsSection(connections = connections)
                            domains?.let { AppDomainsSection(key, it) }
                        }

                        Column(
                            modifier = Modifier.weight(1f),
                            verticalArrangement = Arrangement.spacedBy(12.dp)
                        ) {
                            SectionHeader(text = stringResource(R.string.detail_rules_header))
                            NoticesSection(
                                blocked = blocked,
                                blockerOn = blockerOn,
                                limitDown = limitDown,
                                limitUp = limitUp,
                                limiterOn = limiterOn,
                                onSetBlockerOn = onSetBlockerOn,
                                onSetLimiterOn = onSetLimiterOn
                            )
                            RulesCard(
                                blocked = blocked,
                                limitDown = limitDown,
                                limitUp = limitUp,
                                limiterOn = limiterOn,
                                onSetBlocked = onSetBlocked,
                                onSetLimit = onSetLimit
                            )
                            conditions?.let { ConditionsSection(key, it, hasUsageAccess, onOpenUsageAccess) }
                        }
                    }
                } else {
                    // Header for compact layout
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(bottom = 16.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(16.dp)
                    ) {
                        AppIcon(
                            packageName = packageName,
                            name = name,
                            size = 56.dp
                        )
                        Column(modifier = Modifier.weight(1f)) {
                            Text(
                                text = name,
                                style = MaterialTheme.typography.headlineSmall
                            )
                            Text(
                                text = packageName,
                                style = MaterialTheme.typography.bodySmall.copy(fontFamily = FontFamily.Monospace),
                                color = MaterialTheme.colorScheme.onSurfaceVariant
                            )
                        }
                    }

                    // 2x2 stat tiles
                    Column(
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(bottom = 16.dp),
                        verticalArrangement = Arrangement.spacedBy(8.dp)
                    ) {
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.spacedBy(8.dp)
                        ) {
                            StatTile(
                                label = stringResource(R.string.detail_stat_download_now),
                                value = formatRate(rateDown),
                                modifier = Modifier.weight(1f)
                            )
                            StatTile(
                                label = stringResource(R.string.detail_stat_upload_now),
                                value = formatRate(rateUp),
                                modifier = Modifier.weight(1f)
                            )
                        }
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.spacedBy(8.dp)
                        ) {
                            StatTile(
                                label = stringResource(R.string.detail_stat_download_total),
                                value = formatBytes(totalDown.toDouble()),
                                modifier = Modifier.weight(1f)
                            )
                            StatTile(
                                label = stringResource(R.string.detail_stat_upload_total),
                                value = formatBytes(totalUp.toDouble()),
                                modifier = Modifier.weight(1f)
                            )
                        }
                    }

                    // Live traffic card
                    LiveTrafficCard(
                        history = history,
                        rangeMinutes = rangeMinutes,
                        onRangeChange = { rangeMinutes = it }
                    )
                    UsageHistoryCard(key = key, modifier = Modifier.padding(top = 16.dp))

                    Spacer(modifier = Modifier.height(16.dp))

                    // Rules section
                    SectionHeader(text = stringResource(R.string.detail_rules_header))
                    NoticesSection(
                        blocked = blocked,
                        blockerOn = blockerOn,
                        limitDown = limitDown,
                        limitUp = limitUp,
                        limiterOn = limiterOn,
                        onSetBlockerOn = onSetBlockerOn,
                        onSetLimiterOn = onSetLimiterOn
                    )
                    RulesCard(
                        blocked = blocked,
                        limitDown = limitDown,
                        limitUp = limitUp,
                        limiterOn = limiterOn,
                        onSetBlocked = onSetBlocked,
                        onSetLimit = onSetLimit
                    )
                    conditions?.let {
                        Spacer(modifier = Modifier.height(16.dp))
                        ConditionsSection(key, it, hasUsageAccess, onOpenUsageAccess)
                    }

                    Spacer(modifier = Modifier.height(16.dp))

                    // Connections section
                    ConnectionsSection(connections = connections)
                        domains?.let {
                            Spacer(modifier = Modifier.height(16.dp))
                            AppDomainsSection(key, it)
                        }
                }
            }
        }
    }
}

    if (!showBack) {
        Surface(
            modifier = modifier
                .fillMaxSize()
                .statusBarsPadding()
                .padding(16.dp),
            shape = MaterialTheme.shapes.extraLarge,
            color = MaterialTheme.colorScheme.surfaceContainerLowest,
            border = BorderStroke(1.dp, MaterialTheme.colorScheme.outlineVariant)
        ) {
            detailBody()
        }
    } else {
        Box(modifier = modifier.fillMaxSize()) {
            detailBody()
        }
    }
}

@Composable
private fun StatTile(
    label: String,
    value: String,
    modifier: Modifier = Modifier
) {
    Surface(
        modifier = modifier,
        shape = MaterialTheme.shapes.medium,
        color = MaterialTheme.colorScheme.surfaceContainer
    ) {
        Column(
            modifier = Modifier.padding(horizontal = 16.dp, vertical = 12.dp),
            verticalArrangement = Arrangement.spacedBy(2.dp)
        ) {
            Text(
                text = label,
                style = MaterialTheme.typography.labelMedium,
                color = MaterialTheme.colorScheme.onSurfaceVariant
            )
            RateValue(
                rate = value,
                numberStyle = MaterialTheme.typography.titleLarge,
                unitStyle = MaterialTheme.typography.titleSmall
            )
        }
    }
}

@OptIn(ExperimentalMaterial3Api::class, ExperimentalLayoutApi::class)
@Composable
private fun LiveTrafficCard(
    history: List<RatePoint>,
    rangeMinutes: Int,
    onRangeChange: (Int) -> Unit,
    modifier: Modifier = Modifier
) {
    Surface(
        modifier = modifier.fillMaxWidth(),
        shape = MaterialTheme.shapes.large,
        color = MaterialTheme.colorScheme.surface,
        border = BorderStroke(1.dp, MaterialTheme.colorScheme.outlineVariant)
    ) {
        Column(modifier = Modifier.padding(16.dp)) {
            FlowRow(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                itemVerticalAlignment = Alignment.CenterVertically,
                verticalArrangement = Arrangement.spacedBy(8.dp)
            ) {
                Text(
                    text = stringResource(R.string.detail_chart_title),
                    style = MaterialTheme.typography.titleMedium
                )
                val ranges = listOf(2, 10, 20)
                SingleChoiceSegmentedButtonRow {
                    ranges.forEachIndexed { index, minutes ->
                        SegmentedButton(
                            shape = SegmentedButtonDefaults.itemShape(index = index, count = ranges.size),
                            onClick = { onRangeChange(minutes) },
                            selected = rangeMinutes == minutes,
                            label = {
                        Text(
                            stringResource(R.string.common_range_minutes, minutes),
                            maxLines = 1,
                            softWrap = false,
                            autoSize = TextAutoSize.StepBased(minFontSize = 10.sp)
                        )
                    }
                        )
                    }
                }
            }
            Spacer(modifier = Modifier.height(12.dp))
            TrafficChart(
                points = history,
                rangeMinutes = rangeMinutes,
                modifier = Modifier.fillMaxWidth()
            )
        }
    }
}

@Composable
private fun NoticesSection(
    blocked: Boolean,
    blockerOn: Boolean,
    limitDown: UInt?,
    limitUp: UInt?,
    limiterOn: Boolean,
    onSetBlockerOn: (Boolean) -> Unit,
    onSetLimiterOn: (Boolean) -> Unit
) {
    val hasBlockRule = blocked
    val hasLimitRule = limitDown != null || limitUp != null

    if (hasBlockRule && !blockerOn) {
        NoticeCard(
            text = buildAnnotatedString {
                append("The global ")
                withStyle(SpanStyle(fontWeight = FontWeight.Bold)) {
                    append("Blocker")
                }
                append(" is off. This block is saved but not applied.")
            },
            icon = Icons.Outlined.Info,
            actionLabel = stringResource(R.string.detail_turn_on_blocker),
            onAction = { onSetBlockerOn(true) }
        )
        Spacer(modifier = Modifier.height(8.dp))
    }

    if (hasLimitRule && !limiterOn) {
        NoticeCard(
            text = buildAnnotatedString {
                append("The global ")
                withStyle(SpanStyle(fontWeight = FontWeight.Bold)) {
                    append("Limiter")
                }
                append(" is off. These limits are saved but not applied.")
            },
            icon = Icons.Outlined.Info,
            actionLabel = stringResource(R.string.detail_turn_on_limiter),
            onAction = { onSetLimiterOn(true) }
        )
        Spacer(modifier = Modifier.height(8.dp))
    }
}

@Composable
private fun RulesCard(
    blocked: Boolean,
    limitDown: UInt?,
    limitUp: UInt?,
    limiterOn: Boolean,
    onSetBlocked: (Boolean) -> Unit,
    onSetLimit: (Direction, UInt?) -> Unit
) {
    Surface(
        modifier = Modifier.fillMaxWidth(),
        shape = MaterialTheme.shapes.large,
        color = MaterialTheme.colorScheme.surfaceContainer
    ) {
        Column {
            // Block internet
            ToggleRow(
                title = stringResource(R.string.detail_block_internet),
                subtitle = stringResource(R.string.detail_block_internet_subtitle),
                checked = blocked,
                onCheckedChange = onSetBlocked,
                leading = Icons.Outlined.Block
            )

            HorizontalDivider(
                color = MaterialTheme.colorScheme.outlineVariant,
                modifier = Modifier.padding(horizontal = 16.dp)
            )

            // Download limit
            LimitItem(
                direction = Direction.DOWN,
                currentLimit = limitDown,
                limiterOn = limiterOn,
                onSetLimit = { onSetLimit(Direction.DOWN, it) }
            )

            HorizontalDivider(
                color = MaterialTheme.colorScheme.outlineVariant,
                modifier = Modifier.padding(horizontal = 16.dp)
            )

            // Upload limit
            LimitItem(
                direction = Direction.UP,
                currentLimit = limitUp,
                limiterOn = limiterOn,
                onSetLimit = { onSetLimit(Direction.UP, it) }
            )
        }
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun LimitItem(
    direction: Direction,
    currentLimit: UInt?,
    limiterOn: Boolean,
    onSetLimit: (UInt?) -> Unit
) {
    val isDown = direction == Direction.DOWN
    val title = if (isDown) {
        stringResource(R.string.detail_download_limit)
    } else {
        stringResource(R.string.detail_upload_limit)
    }
    val glyph = if (isDown) "↓" else "↑"

    val subtitle = if (currentLimit == null) {
        stringResource(R.string.detail_limit_off)
    } else {
        val formatted = formatRate(currentLimit.toDouble())
        if (!limiterOn) {
            stringResource(R.string.detail_limit_subtitle_paused, formatted)
        } else {
            stringResource(R.string.detail_limit_subtitle_active, formatted)
        }
    }

    var customActive by rememberSaveable { mutableStateOf(false) }
    val presets = remember { listOf("256KB", "1MB", "5MB") }
    val presetValues = remember { presets.mapNotNull { parseRate(it) } }

    val isCurrentPreset = currentLimit != null && currentLimit in presetValues
    val showCustomField = customActive || (currentLimit != null && !isCurrentPreset)

    var customText by rememberSaveable(currentLimit) {
        mutableStateOf(
            if (currentLimit != null && !isCurrentPreset) {
                formatRate(currentLimit.toDouble()).removeSuffix("/s").trim()
            } else ""
        )
    }
    var isError by rememberSaveable { mutableStateOf(false) }
    val focusManager = LocalFocusManager.current

    val applyCustom: () -> Unit = {
        val parsed = parseRate(customText.trim())
        if (parsed != null) {
            isError = false
            onSetLimit(parsed)
            focusManager.clearFocus()
        } else {
            isError = true
        }
    }

    val onToggle: (Boolean) -> Unit = { checked ->
        if (checked) {
            val parsed = parseRate(customText.trim())
            if (parsed != null) {
                isError = false
                onSetLimit(parsed)
            } else {
                val defaultLimit = parseRate("1MB")
                isError = false
                onSetLimit(defaultLimit)
            }
        } else {
            isError = false
            customActive = false
            onSetLimit(null)
        }
    }

    Column(
        modifier = Modifier
            .fillMaxWidth()
            .padding(vertical = 4.dp)
    ) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .toggleable(
                    value = currentLimit != null,
                    role = Role.Switch,
                    onValueChange = onToggle
                )
                .padding(horizontal = 16.dp, vertical = 8.dp),
            verticalAlignment = Alignment.CenterVertically
        ) {
            Text(
                text = glyph,
                style = MaterialTheme.typography.titleLarge,
                fontWeight = FontWeight.SemiBold,
                modifier = Modifier.width(32.dp)
            )
            Column(modifier = Modifier.weight(1f)) {
                Text(
                    text = title,
                    style = MaterialTheme.typography.titleMedium
                )
                Text(
                    text = subtitle,
                    style = MaterialTheme.typography.bodyMedium.merge(TabularNumbers),
                    color = MaterialTheme.colorScheme.onSurfaceVariant
                )
            }
            Switch(
                checked = currentLimit != null,
                onCheckedChange = null
            )
        }

        if (currentLimit != null) {
            FlowRow(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(start = 48.dp, end = 16.dp, top = 4.dp, bottom = 4.dp),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
                verticalArrangement = Arrangement.spacedBy(8.dp)
            ) {
                presets.forEach { presetKey ->
                    val presetVal = parseRate(presetKey)
                    val isSelected = currentLimit == presetVal && !customActive
                    val label = when (presetKey) {
                        "256KB" -> stringResource(R.string.detail_limit_preset_256k)
                        "1MB" -> stringResource(R.string.detail_limit_preset_1m)
                        "5MB" -> stringResource(R.string.detail_limit_preset_5m)
                        else -> presetKey
                    }
                    FilterChip(
                        selected = isSelected,
                        onClick = {
                            customActive = false
                            isError = false
                            onSetLimit(presetVal)
                        },
                        label = { Text(label) },
                        leadingIcon = if (isSelected) {
                            {
                                Icon(
                                    imageVector = Icons.Default.Check,
                                    contentDescription = null,
                                    modifier = Modifier.size(FilterChipDefaults.IconSize)
                                )
                            }
                        } else null
                    )
                }

                val customChipLabel = if (!isCurrentPreset) {
                    val rate = formatRate(currentLimit.toDouble()).removeSuffix("/s").trim()
                    stringResource(R.string.detail_limit_custom_applied, rate)
                } else {
                    stringResource(R.string.detail_limit_custom)
                }
                val isCustomChipSelected = showCustomField
                FilterChip(
                    selected = isCustomChipSelected,
                    onClick = {
                        customActive = true
                    },
                    label = { Text(customChipLabel) },
                    leadingIcon = if (isCustomChipSelected) {
                        {
                            Icon(
                                imageVector = Icons.Default.Check,
                                contentDescription = null,
                                modifier = Modifier.size(FilterChipDefaults.IconSize)
                            )
                        }
                    } else null
                )
            }

            if (showCustomField) {
                Column(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(start = 48.dp, end = 16.dp, top = 8.dp, bottom = 8.dp)
                ) {
                    OutlinedTextField(
                        value = customText,
                        onValueChange = {
                            customText = it
                            isError = false
                        },
                        label = {
                            Text(
                                if (isDown) {
                                    stringResource(R.string.detail_custom_download_label)
                                } else {
                                    stringResource(R.string.detail_custom_upload_label)
                                }
                            )
                        },
                        suffix = { Text(stringResource(R.string.detail_limit_suffix)) },
                        supportingText = {
                            if (isError) {
                                Text(stringResource(R.string.detail_limit_rate_error))
                            } else {
                                Text(stringResource(R.string.detail_limit_rate_help))
                            }
                        },
                        isError = isError,
                        trailingIcon = {
                            IconButton(onClick = applyCustom) {
                                Icon(
                                    imageVector = Icons.Default.Check,
                                    contentDescription = stringResource(R.string.detail_limit_apply)
                                )
                            }
                        },
                        singleLine = true,
                        keyboardOptions = KeyboardOptions(imeAction = ImeAction.Done),
                        keyboardActions = KeyboardActions(onDone = { applyCustom() }),
                        modifier = Modifier.fillMaxWidth()
                    )
                }
            }
        }
    }
}

@Composable
private fun ConnectionsSection(
    connections: List<Connection>,
    modifier: Modifier = Modifier
) {
    Column(modifier = modifier) {
        SectionHeader(
            text = stringResource(R.string.detail_connections_header, connections.size),
            modifier = Modifier.padding(bottom = 4.dp)
        )

        Surface(
            modifier = Modifier.fillMaxWidth(),
            shape = MaterialTheme.shapes.large,
            color = MaterialTheme.colorScheme.surface,
            border = BorderStroke(1.dp, MaterialTheme.colorScheme.outlineVariant)
        ) {
            if (connections.isEmpty()) {
                Text(
                    text = stringResource(R.string.detail_connections_none),
                    style = MaterialTheme.typography.bodyMedium,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                    modifier = Modifier.padding(16.dp)
                )
            } else {
                val listeningText = stringResource(R.string.detail_connections_listening)
                Column {
                    connections.take(50).forEachIndexed { index, conn ->
                        if (index > 0) {
                            HorizontalDivider(
                                color = MaterialTheme.colorScheme.outlineVariant,
                                modifier = Modifier.padding(horizontal = 16.dp)
                            )
                        }
                        val remote = if (conn.remote.isEmpty()) listeningText else conn.remote
                        Column(
                            modifier = Modifier
                                .fillMaxWidth()
                                .padding(horizontal = 16.dp, vertical = 10.dp)
                        ) {
                            Text(
                                text = conn.host ?: remote,
                                style = MaterialTheme.typography.bodyMedium.copy(fontFamily = FontFamily.Monospace),
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis
                            )
                            if (conn.host != null) {
                            Text(remote, style = MaterialTheme.typography.bodySmall,
                                color = MaterialTheme.colorScheme.onSurfaceVariant)
                        }
                        Spacer(modifier = Modifier.height(2.dp))
                            val meta = buildString {
                                append(conn.proto)
                                if (conn.state.isNotEmpty()) {
                                    append(" · ")
                                    append(conn.state)
                                }
                                if (conn.bytesDown > 0uL || conn.bytesUp > 0uL) {
                                    append(" · ↓ ")
                                    append(formatBytes(conn.bytesDown.toDouble()))
                                    append(" ↑ ")
                                    append(formatBytes(conn.bytesUp.toDouble()))
                                }
                            }
                            Text(
                                text = meta,
                                style = MaterialTheme.typography.labelSmall.merge(TabularNumbers),
                                color = MaterialTheme.colorScheme.onSurfaceVariant
                            )
                        }
                    }
                    if (connections.size > 50) {
                        HorizontalDivider(
                            color = MaterialTheme.colorScheme.outlineVariant,
                            modifier = Modifier.padding(horizontal = 16.dp)
                        )
                        Text(
                            text = stringResource(R.string.detail_connections_more, connections.size - 50),
                            style = MaterialTheme.typography.labelLarge,
                            color = MaterialTheme.colorScheme.primary,
                            modifier = Modifier.padding(16.dp)
                        )
                    }
                }
            }
        }
    }
}

@Preview(showBackground = true, widthDp = 390, heightDp = 1000)
@Composable
private fun AppDetailScreenPhonePreview() {
    NetWardenTheme {
        AppDetailScreen(
            key = "com.example.videoplayer",
            snapshot = Snapshot(
                apps = listOf(
                    AppRow(
                        key = "com.example.videoplayer",
                        name = "Video player",
                        packageName = "com.example.videoplayer",
                        rateDown = 980_000.0,
                        rateUp = 12_000.0,
                        totalDown = 1_060_000_000uL,
                        totalUp = 41_000_000uL,
                        connections = 7u,
                        running = true,
                        blocked = false,
                        limitDown = 1_048_576u,
                        limitUp = 512_000u
                    )
                ),
                rateDown = 980_000.0,
                rateUp = 12_000.0,
                vpnRunning = true,
                monitor = Feature.Active,
                firewall = Feature.Active,
                limiter = Feature.Active,
                blockerOn = true,
                limiterOn = false,
                lastError = null,
                internetDown = 980_000.0,
                internetUp = 12_000.0,
                localDown = 0.0,
                localUp = 0.0
            ),
            rules = listOf(
                RuleRow(
                    key = "com.example.videoplayer",
                    name = "Video player",
                    packageName = "com.example.videoplayer",
                    blocked = false,
                    limitDown = 1_048_576u,
                    limitUp = 512_000u
                )
            ),
            loadHistory = { emptyList() },
            loadConnections = {
                listOf(
                    Connection(proto = "TCP", remote = "203.0.113.24:443", state = "ESTABLISHED", host = null),
                    Connection(proto = "UDP", remote = "198.51.100.7:443", state = "ACTIVE", host = null),
                    Connection(proto = "TCP", remote = "", state = "LISTEN", host = null)
                )
            },
            onBack = {},
            onSetBlocked = {},
            onSetLimit = { _, _ -> },
            onResetTotals = {},
            onSetBlockerOn = {},
            onSetLimiterOn = {}
        )
    }
}

@Preview(showBackground = true, widthDp = 1000, heightDp = 800)
@Composable
private fun AppDetailScreenWidePreview() {
    NetWardenTheme {
        AppDetailScreen(
            key = "com.example.videoplayer",
            snapshot = Snapshot(
                apps = listOf(
                    AppRow(
                        key = "com.example.videoplayer",
                        name = "Video player",
                        packageName = "com.example.videoplayer",
                        rateDown = 980_000.0,
                        rateUp = 12_000.0,
                        totalDown = 1_060_000_000uL,
                        totalUp = 41_000_000uL,
                        connections = 7u,
                        running = true,
                        blocked = false,
                        limitDown = 1_048_576u,
                        limitUp = 512_000u
                    )
                ),
                rateDown = 980_000.0,
                rateUp = 12_000.0,
                vpnRunning = true,
                monitor = Feature.Active,
                firewall = Feature.Active,
                limiter = Feature.Active,
                blockerOn = true,
                limiterOn = false,
                lastError = null,
                internetDown = 980_000.0,
                internetUp = 12_000.0,
                localDown = 0.0,
                localUp = 0.0
            ),
            rules = listOf(
                RuleRow(
                    key = "com.example.videoplayer",
                    name = "Video player",
                    packageName = "com.example.videoplayer",
                    blocked = false,
                    limitDown = 1_048_576u,
                    limitUp = 512_000u
                )
            ),
            loadHistory = { emptyList() },
            loadConnections = {
                listOf(
                    Connection(proto = "TCP", remote = "203.0.113.24:443", state = "ESTABLISHED", host = null),
                    Connection(proto = "UDP", remote = "198.51.100.7:443", state = "ACTIVE", host = null),
                    Connection(proto = "TCP", remote = "", state = "LISTEN", host = null)
                )
            },
            onBack = {},
            onSetBlocked = {},
            onSetLimit = { _, _ -> },
            onResetTotals = {},
            onSetBlockerOn = {},
            onSetLimiterOn = {},
            showBack = false
        )
    }
}
