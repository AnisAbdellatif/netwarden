package me.anisabdellatif.netwarden.ui

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material3.Button
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Scaffold
import androidx.compose.material3.SegmentedButton
import androidx.compose.material3.SegmentedButtonDefaults
import androidx.compose.material3.SingleChoiceSegmentedButtonRow
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.TopAppBar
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
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.delay
import me.anisabdellatif.netwarden.R
import uniffi.netandroid.Connection
import uniffi.netandroid.Direction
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
    onResetTotals: () -> Unit
) {
    val app = snapshot?.apps?.firstOrNull { it.key == key }
    val rule = rules.firstOrNull { it.key == key }

    val name = app?.name ?: rule?.name ?: key
    val packageName = app?.packageName ?: rule?.packageName ?: key
    val rateDown = app?.rateDown ?: 0.0
    val rateUp = app?.rateUp ?: 0.0
    val totalDown = app?.totalDown ?: 0uL
    val totalUp = app?.totalUp ?: 0uL
    val blocked = app?.blocked ?: rule?.blocked ?: false
    val limitDown = app?.limitDown ?: rule?.limitDown
    val limitUp = app?.limitUp ?: rule?.limitUp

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

    Scaffold(
        topBar = {
            TopAppBar(
                title = { Text(name) },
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
        Column(
            modifier = Modifier
                .fillMaxSize()
                .verticalScroll(rememberScrollState())
                .padding(innerPadding)
                .padding(16.dp)
        ) {
            Text(
                stringResource(R.string.detail_package, packageName),
                style = MaterialTheme.typography.bodyMedium
            )
            Spacer(modifier = Modifier.height(4.dp))
            Text(
                stringResource(
                    R.string.detail_rates_totals,
                    formatRate(rateDown),
                    formatRate(rateUp),
                    formatBytes(totalDown.toDouble()),
                    formatBytes(totalUp.toDouble())
                ),
                style = MaterialTheme.typography.bodyMedium
            )

            Spacer(modifier = Modifier.height(16.dp))
            TrafficChart(
                points = history,
                modifier = Modifier.fillMaxWidth(),
                rangeMinutes = rangeMinutes
            )

            Spacer(modifier = Modifier.height(8.dp))
            val ranges = listOf(2, 10, 20)
            SingleChoiceSegmentedButtonRow(modifier = Modifier.fillMaxWidth()) {
                ranges.forEachIndexed { index, minutes ->
                    SegmentedButton(
                        shape = SegmentedButtonDefaults.itemShape(index = index, count = ranges.size),
                        onClick = { rangeMinutes = minutes },
                        selected = rangeMinutes == minutes,
                        label = { Text(stringResource(R.string.common_range_minutes, minutes)) }
                    )
                }
            }

            Spacer(modifier = Modifier.height(16.dp))
            Text(
                pluralStringResource(R.plurals.detail_connections_count, connections.size, connections.size),
                style = MaterialTheme.typography.titleMedium
            )
            Spacer(modifier = Modifier.height(4.dp))
            if (connections.isEmpty()) {
                Text(
                    stringResource(R.string.detail_connections_none),
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant
                )
            } else {
                val listeningText = stringResource(R.string.detail_connections_listening)
                connections.take(50).forEach { conn ->
                    val remote = if (conn.remote.isEmpty()) listeningText else conn.remote
                    Text(
                        text = "${conn.proto} $remote · ${conn.state}",
                        style = MaterialTheme.typography.bodySmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                        modifier = Modifier.padding(vertical = 2.dp)
                    )
                }
                if (connections.size > 50) {
                    Text(
                        text = stringResource(R.string.detail_connections_more, connections.size - 50),
                        style = MaterialTheme.typography.bodySmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                        modifier = Modifier.padding(vertical = 2.dp)
                    )
                }
            }

            Spacer(modifier = Modifier.height(16.dp))
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .toggleable(
                        value = blocked,
                        role = Role.Switch,
                        onValueChange = onSetBlocked
                    )
                    .padding(vertical = 4.dp),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically
            ) {
                Text(stringResource(R.string.detail_block_internet), style = MaterialTheme.typography.titleMedium)
                Switch(
                    checked = blocked,
                    onCheckedChange = null
                )
            }
            if (blocked && snapshot?.blockerOn == false) {
                Text(
                    stringResource(R.string.detail_blocker_off_notice),
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant
                )
            }

            Spacer(modifier = Modifier.height(16.dp))
            LimitRow(
                label = stringResource(R.string.detail_download_limit),
                currentLimit = limitDown,
                onSetLimit = { onSetLimit(Direction.DOWN, it) }
            )
            LimitRow(
                label = stringResource(R.string.detail_upload_limit),
                currentLimit = limitUp,
                onSetLimit = { onSetLimit(Direction.UP, it) }
            )
            if ((limitDown != null || limitUp != null) && snapshot?.limiterOn == false) {
                Text(
                    stringResource(R.string.detail_limiter_off_notice),
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant
                )
            }

            Spacer(modifier = Modifier.height(16.dp))
            TextButton(onClick = onResetTotals) {
                Text(stringResource(R.string.detail_reset_totals))
            }
        }
    }
}

@Composable
private fun LimitRow(
    label: String,
    currentLimit: UInt?,
    onSetLimit: (UInt?) -> Unit
) {
    var text by remember(currentLimit) {
        mutableStateOf(currentLimit?.let { formatRate(it.toDouble()) } ?: "")
    }
    var isError by remember { mutableStateOf(false) }
    val focusManager = LocalFocusManager.current

    val apply = {
        val parsed = parseRate(text.trim())
        if (parsed != null) {
            isError = false
            onSetLimit(parsed)
            focusManager.clearFocus()
        } else {
            isError = true
        }
    }

    val onToggleLimit: (Boolean) -> Unit = { checked ->
        if (checked) {
            val parsed = parseRate(text.trim())
            if (parsed != null) {
                isError = false
                onSetLimit(parsed)
            } else {
                val defaultLimit = parseRate("1MB")
                text = "1MB"
                isError = false
                onSetLimit(defaultLimit)
            }
        } else {
            isError = false
            onSetLimit(null)
        }
    }

    Column(
        modifier = Modifier
            .fillMaxWidth()
            .padding(vertical = 8.dp)
    ) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .toggleable(
                    value = currentLimit != null,
                    role = Role.Switch,
                    onValueChange = onToggleLimit
                )
                .padding(vertical = 4.dp),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically
        ) {
            Text(label, style = MaterialTheme.typography.titleMedium)
            Switch(
                checked = currentLimit != null,
                onCheckedChange = null
            )
        }

        Spacer(modifier = Modifier.height(4.dp))
        Row(
            modifier = Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically
        ) {
            OutlinedTextField(
                value = text,
                onValueChange = {
                    text = it
                    isError = false
                },
                label = { Text(stringResource(R.string.detail_limit_rate_label)) },
                isError = isError,
                supportingText = if (isError) {
                    { Text(stringResource(R.string.detail_limit_rate_error)) }
                } else null,
                modifier = Modifier.weight(1f),
                singleLine = true,
                keyboardOptions = KeyboardOptions(imeAction = ImeAction.Done),
                keyboardActions = KeyboardActions(onDone = { apply() })
            )
            Spacer(modifier = Modifier.width(8.dp))
            Button(
                onClick = { apply() }
            ) {
                Text(stringResource(R.string.detail_limit_apply))
            }
        }
    }
}
