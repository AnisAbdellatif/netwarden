package me.anisabdellatif.netwarden.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.Block
import androidx.compose.material.icons.outlined.Checklist
import androidx.compose.material.icons.outlined.Delete
import androidx.compose.material.icons.outlined.Speed
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.FilterChip
import androidx.compose.material3.FilterChipDefaults
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Scaffold
import androidx.compose.material3.SegmentedButton
import androidx.compose.material3.SegmentedButtonDefaults
import androidx.compose.material3.SingleChoiceSegmentedButtonRow
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.TopAppBar
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.tooling.preview.Preview
import androidx.compose.ui.unit.dp
import me.anisabdellatif.netwarden.R
import me.anisabdellatif.netwarden.ui.components.AppIcon
import me.anisabdellatif.netwarden.ui.components.BadgeTone
import me.anisabdellatif.netwarden.ui.components.RuleBadge
import me.anisabdellatif.netwarden.ui.theme.NetWardenTheme
import uniffi.netandroid.RuleRow
import uniffi.netandroid.formatRate

enum class RuleFilter { All, Blocked, Limited }

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun RulesScreen(
    rules: List<RuleRow>,
    blockerOn: Boolean,
    limiterOn: Boolean,
    onSetBlockerOn: (Boolean) -> Unit,
    onSetLimiterOn: (Boolean) -> Unit,
    onRuleClick: (String) -> Unit,
    onClear: (String) -> Unit,
    modifier: Modifier = Modifier,
    domains: DomainsViewModel? = null,
    selectedKey: String? = null
) {
    var showDomains by rememberSaveable { mutableStateOf(false) }
    var selectedFilter by rememberSaveable { mutableStateOf(RuleFilter.All) }
    var ruleToClear by remember { mutableStateOf<RuleRow?>(null) }

    val totalCount = rules.size
    val blockedCount = rules.count { it.blocked }
    val limitedCount = rules.count { it.limitDown != null || it.limitUp != null }

    val filteredRules = when (selectedFilter) {
        RuleFilter.All -> rules
        RuleFilter.Blocked -> rules.filter { it.blocked }
        RuleFilter.Limited -> rules.filter { it.limitDown != null || it.limitUp != null }
    }

    Scaffold(
        modifier = modifier,
        topBar = {
            TopAppBar(
                title = { Text(stringResource(R.string.rules_title)) }
            )
        }
    ) { innerPadding ->
        Column(
            modifier = Modifier
                .fillMaxSize()
                .padding(innerPadding)
        ) {
            if (domains != null) {
                SingleChoiceSegmentedButtonRow(Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 4.dp)) {
                    listOf(R.string.nav_apps, R.string.domains_title).forEachIndexed { index, label ->
                        SegmentedButton(
                            selected = showDomains == (index == 1),
                            onClick = { showDomains = index == 1 },
                            shape = SegmentedButtonDefaults.itemShape(index, 2)
                        ) { Text(stringResource(label), maxLines = 1, softWrap = false) }
                    }
                }
                if (showDomains) {
                    DomainsRulesSection(domains)
                    return@Column
                }
            }
            // Filter chips
            if (rules.isNotEmpty()) {
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .horizontalScroll(rememberScrollState())
                        .padding(horizontal = 16.dp, vertical = 4.dp),
                    horizontalArrangement = Arrangement.spacedBy(8.dp)
                ) {
                    FilterChip(
                        selected = selectedFilter == RuleFilter.All,
                        onClick = { selectedFilter = RuleFilter.All },
                        label = { Text(stringResource(R.string.rules_filter_all, totalCount), maxLines = 1, softWrap = false) },
                        shape = RoundedCornerShape(8.dp)
                    )
                    FilterChip(
                        selected = selectedFilter == RuleFilter.Blocked,
                        onClick = { selectedFilter = RuleFilter.Blocked },
                        label = { Text(stringResource(R.string.rules_filter_blocked, blockedCount), maxLines = 1, softWrap = false) },
                        shape = RoundedCornerShape(8.dp)
                    )
                    FilterChip(
                        selected = selectedFilter == RuleFilter.Limited,
                        onClick = { selectedFilter = RuleFilter.Limited },
                        label = { Text(stringResource(R.string.rules_filter_limited, limitedCount), maxLines = 1, softWrap = false) },
                        shape = RoundedCornerShape(8.dp)
                    )
                }
            }

            // Banners when blocker/limiter are off and relevant rules exist
            if (!limiterOn && limitedCount > 0) {
                RulesBanner(
                    text = pluralStringResource(R.plurals.rules_banner_limiter_off, limitedCount, limitedCount),
                    icon = Icons.Outlined.Speed,
                    onAction = { onSetLimiterOn(true) },
                    modifier = Modifier.padding(horizontal = 16.dp, vertical = 4.dp)
                )
            }
            if (!blockerOn && blockedCount > 0) {
                RulesBanner(
                    text = pluralStringResource(R.plurals.rules_banner_blocker_off, blockedCount, blockedCount),
                    icon = Icons.Outlined.Block,
                    onAction = { onSetBlockerOn(true) },
                    modifier = Modifier.padding(horizontal = 16.dp, vertical = 4.dp)
                )
            }

            if (filteredRules.isEmpty()) {
                Box(
                    modifier = Modifier
                        .fillMaxSize()
                        .padding(16.dp),
                    contentAlignment = Alignment.Center
                ) {
                    Column(
                        horizontalAlignment = Alignment.CenterHorizontally,
                        verticalArrangement = Arrangement.Center
                    ) {
                        Icon(
                            imageVector = Icons.Outlined.Checklist,
                            contentDescription = null,
                            modifier = Modifier.size(56.dp),
                            tint = MaterialTheme.colorScheme.onSurfaceVariant
                        )
                        Spacer(modifier = Modifier.height(16.dp))
                        Text(
                            text = stringResource(R.string.rules_empty),
                            style = MaterialTheme.typography.bodyMedium,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                            textAlign = TextAlign.Center
                        )
                    }
                }
            } else {
                LazyColumn(
                    modifier = Modifier.fillMaxSize()
                ) {
                    items(filteredRules, key = { it.key }) { rule ->
                        val isSelected = rule.key == selectedKey
                        Row(
                            modifier = Modifier
                                .fillMaxWidth()
                                .padding(horizontal = 8.dp, vertical = 2.dp)
                                .clip(MaterialTheme.shapes.large)
                                .background(if (isSelected) MaterialTheme.colorScheme.secondaryContainer else Color.Transparent)
                                .clickable { onRuleClick(rule.key) }
                                .padding(start = 8.dp, end = 4.dp, top = 8.dp, bottom = 8.dp),
                            verticalAlignment = Alignment.CenterVertically
                        ) {
                            AppIcon(
                                packageName = rule.packageName,
                                name = rule.name,
                                size = 40.dp
                            )

                            Spacer(modifier = Modifier.width(16.dp))

                            Column(
                                modifier = Modifier.weight(1f)
                            ) {
                                Text(
                                    text = rule.name,
                                    style = MaterialTheme.typography.titleMedium
                                )
                                Spacer(modifier = Modifier.height(4.dp))
                                Row(
                                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                                    verticalAlignment = Alignment.CenterVertically
                                ) {
                                    if (rule.blocked) {
                                        RuleBadge(
                                            text = if (blockerOn) {
                                                stringResource(R.string.rules_badge_blocked)
                                            } else {
                                                stringResource(R.string.rules_badge_blocked_paused)
                                            },
                                            tone = if (blockerOn) BadgeTone.Blocked else BadgeTone.Paused,
                                            icon = Icons.Outlined.Block
                                        )
                                    }
                                    if (rule.condRules > 0u) {
                                        RuleBadge(
                                            text = pluralStringResource(R.plurals.cond_count, rule.condRules.toInt(), rule.condRules.toInt()),
                                            tone = BadgeTone.Limited
                                        )
                                    }
                                    rule.limitDown?.let { limit ->
                                        val formatted = formatRate(limit.toDouble())
                                        RuleBadge(
                                            text = if (limiterOn) {
                                                stringResource(R.string.rules_limit_down, formatted)
                                            } else {
                                                stringResource(R.string.rules_limit_down_paused, formatted)
                                            },
                                            tone = if (limiterOn) BadgeTone.Limited else BadgeTone.Paused
                                        )
                                    }
                                    rule.limitUp?.let { limit ->
                                        val formatted = formatRate(limit.toDouble())
                                        RuleBadge(
                                            text = if (limiterOn) {
                                                stringResource(R.string.rules_limit_up, formatted)
                                            } else {
                                                stringResource(R.string.rules_limit_up_paused, formatted)
                                            },
                                            tone = if (limiterOn) BadgeTone.Limited else BadgeTone.Paused
                                        )
                                    }
                                }
                            }

                            IconButton(
                                onClick = { ruleToClear = rule }
                            ) {
                                Icon(
                                    imageVector = Icons.Outlined.Delete,
                                    contentDescription = stringResource(R.string.rules_cd_delete, rule.name),
                                    tint = MaterialTheme.colorScheme.onSurfaceVariant
                                )
                            }
                        }
                    }
                }
            }
        }
    }

    ruleToClear?.let { rule ->
        AlertDialog(
            onDismissRequest = { ruleToClear = null },
            icon = {
                Icon(
                    imageVector = Icons.Outlined.Delete,
                    contentDescription = null,
                    tint = MaterialTheme.colorScheme.secondary
                )
            },
            title = {
                Text(
                    text = stringResource(R.string.rules_dialog_title_format, rule.name),
                    textAlign = TextAlign.Center
                )
            },
            text = {
                Text(
                    text = stringResource(R.string.rules_dialog_body),
                    style = MaterialTheme.typography.bodyMedium,
                    color = MaterialTheme.colorScheme.onSurfaceVariant
                )
            },
            confirmButton = {
                TextButton(
                    onClick = {
                        val key = rule.key
                        ruleToClear = null
                        onClear(key)
                    }
                ) {
                    Text(
                        text = stringResource(R.string.rules_dialog_confirm),
                        color = MaterialTheme.colorScheme.error,
                        fontWeight = FontWeight.SemiBold
                    )
                }
            },
            dismissButton = {
                TextButton(onClick = { ruleToClear = null }) {
                    Text(
                        text = stringResource(R.string.common_cancel),
                        fontWeight = FontWeight.SemiBold
                    )
                }
            }
        )
    }
}

@Composable
private fun RulesBanner(
    text: String,
    icon: ImageVector,
    onAction: () -> Unit,
    modifier: Modifier = Modifier
) {
    Surface(
        modifier = modifier.fillMaxWidth(),
        shape = MaterialTheme.shapes.large,
        color = MaterialTheme.colorScheme.tertiaryContainer,
        contentColor = MaterialTheme.colorScheme.onTertiaryContainer
    ) {
        Row(
            modifier = Modifier.padding(start = 16.dp, top = 4.dp, bottom = 4.dp, end = 8.dp),
            verticalAlignment = Alignment.CenterVertically
        ) {
            Icon(
                imageVector = icon,
                contentDescription = null,
                modifier = Modifier.size(24.dp)
            )
            Spacer(modifier = Modifier.width(12.dp))
            Text(
                text = text,
                style = MaterialTheme.typography.bodyMedium,
                color = MaterialTheme.colorScheme.onTertiaryContainer,
                modifier = Modifier.weight(1f)
            )
            TextButton(onClick = onAction) {
                Text(
                    text = stringResource(R.string.rules_banner_turn_on),
                    style = MaterialTheme.typography.labelLarge,
                    color = MaterialTheme.colorScheme.primary,
                    fontWeight = FontWeight.SemiBold
                )
            }
        }
    }
}

@Preview(showBackground = true)
@Composable
private fun RulesScreenPreview() {
    NetWardenTheme {
        RulesScreen(
            rules = listOf(
                RuleRow("g", "Game launcher", "com.game", true, null, null),
                RuleRow("v", "Video player", "com.video", false, 1024u * 1024u, 500u * 1024u),
                RuleRow("p", "Photos backup", "com.photos", false, null, 256u * 1024u)
            ),
            blockerOn = true,
            limiterOn = false,
            onSetBlockerOn = {},
            onSetLimiterOn = {},
            onRuleClick = {},
            onClear = {}
        )
    }
}
