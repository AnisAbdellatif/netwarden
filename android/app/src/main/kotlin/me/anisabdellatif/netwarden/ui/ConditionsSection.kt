package me.anisabdellatif.netwarden.ui

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.Add
import androidx.compose.material.icons.outlined.Block
import androidx.compose.material.icons.outlined.Delete
import androidx.compose.material.icons.outlined.Speed
import androidx.compose.material3.AssistChip
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import kotlinx.coroutines.delay
import me.anisabdellatif.netwarden.R
import me.anisabdellatif.netwarden.ui.components.BadgeTone
import me.anisabdellatif.netwarden.ui.components.RuleBadge
import me.anisabdellatif.netwarden.ui.components.SectionHeader
import uniffi.netandroid.CondAction
import uniffi.netandroid.Trigger

private val QUICK_BLOCKS = listOf(
    R.string.cond_quick_15m to 15 * 60L,
    R.string.cond_quick_1h to 3600L,
    R.string.cond_quick_8h to 8 * 3600L
)

@OptIn(ExperimentalLayoutApi::class)
@Composable
fun ConditionsSection(
    key: String,
    model: ConditionsViewModel,
    hasUsageAccess: Boolean,
    onOpenUsageAccess: () -> Unit,
    modifier: Modifier = Modifier
) {
    val state by model.state.collectAsStateWithLifecycle()
    var showSheet by rememberSaveable { mutableStateOf(false) }
    val context = LocalContext.current
    val format = remember(context) { AndroidCondFormat(context) }
    LaunchedEffect(key) {
        while (true) {
            model.refresh(key)
            delay(1000)
        }
    }
    val now = System.currentTimeMillis() / 1000
    val rules = state.rules.filter { it.key == key }

    Column(modifier, verticalArrangement = Arrangement.spacedBy(8.dp)) {
        SectionHeader(text = stringResource(R.string.cond_title))
        FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
            for ((label, seconds) in QUICK_BLOCKS) {
                AssistChip(
                    modifier = Modifier.heightIn(min = 48.dp),
                    onClick = { model.add(key, CondAction.Block, Trigger.Until((now + seconds).toULong())) },
                    label = { Text(stringResource(label)) },
                    leadingIcon = { Icon(Icons.Outlined.Block, contentDescription = null) }
                )
            }
        }
        if (rules.isEmpty()) {
            Text(
                stringResource(R.string.cond_empty),
                style = MaterialTheme.typography.bodyMedium,
                color = MaterialTheme.colorScheme.onSurfaceVariant
            )
        }
        for (rule in rules) {
            val summary = conditionSummary(rule, state.budgets[rule.id]?.used, now, format)
            val active = rule.id in state.active
            val switchLabel = stringResource(R.string.cond_enabled_switch, summary)
            Row(Modifier.heightIn(min = 56.dp), verticalAlignment = Alignment.CenterVertically) {
                Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                    Text(summary, style = MaterialTheme.typography.bodyLarge)
                    if (active) {
                        val block = rule.action is CondAction.Block
                        RuleBadge(
                            text = stringResource(R.string.cond_active_now),
                            tone = if (block) BadgeTone.Blocked else BadgeTone.Limited,
                            icon = if (block) Icons.Outlined.Block else Icons.Outlined.Speed
                        )
                    }
                }
                Switch(
                    checked = rule.enabled,
                    onCheckedChange = { model.setEnabled(key, rule.id, it) },
                    modifier = Modifier
                        .padding(horizontal = 8.dp)
                        .semantics { contentDescription = switchLabel }
                )
                IconButton(onClick = { model.remove(key, rule.id) }) {
                    Icon(Icons.Outlined.Delete, contentDescription = stringResource(R.string.cond_delete))
                }
            }
        }
        OutlinedButton(onClick = { showSheet = true }) {
            Icon(Icons.Outlined.Add, contentDescription = null)
            Text(stringResource(R.string.cond_add), Modifier.padding(start = 8.dp))
        }
    }
    if (showSheet) {
        AddConditionSheet(
            hasUsageAccess = hasUsageAccess,
            onOpenUsageAccess = onOpenUsageAccess,
            onDismiss = { showSheet = false },
            onAdd = { action, trigger -> model.add(key, action, trigger) }
        )
    }
}
