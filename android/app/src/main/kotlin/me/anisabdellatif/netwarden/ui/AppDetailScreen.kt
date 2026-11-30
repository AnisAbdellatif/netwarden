package me.anisabdellatif.netwarden.ui

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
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
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.TopAppBar
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.delay
import uniffi.netandroid.Connection
import uniffi.netandroid.Direction
import uniffi.netandroid.RatePoint
import uniffi.netandroid.Snapshot
import uniffi.netandroid.formatBytes
import uniffi.netandroid.formatRate
import uniffi.netandroid.parseRate

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun AppDetailScreen(
    key: String,
    snapshot: Snapshot?,
    loadHistory: suspend () -> List<RatePoint>,
    loadConnections: suspend () -> List<Connection>,
    onBack: () -> Unit,
    onSetBlocked: (Boolean) -> Unit,
    onSetLimit: (Direction, UInt?) -> Unit,
    onResetTotals: () -> Unit
) {
    val app = snapshot?.apps?.firstOrNull { it.key == key }

    if (app == null) {
        Scaffold(
            topBar = {
                TopAppBar(
                    title = { Text("App Details") },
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
            Box(
                modifier = Modifier
                    .fillMaxSize()
                    .padding(innerPadding),
                contentAlignment = Alignment.Center
            ) {
                Text("App not seen yet")
            }
        }
        return
    }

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
                title = { Text(app.name) },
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
        Column(
            modifier = Modifier
                .fillMaxSize()
                .verticalScroll(rememberScrollState())
                .padding(innerPadding)
                .padding(16.dp)
        ) {
            Text("Package: ${app.packageName}", style = MaterialTheme.typography.bodyMedium)
            Spacer(modifier = Modifier.height(4.dp))
            Text(
                "Rates: ↓ ${formatRate(app.rateDown)} ↑ ${formatRate(app.rateUp)}\nTotals: ↓ ${formatBytes(app.totalDown.toDouble())} ↑ ${formatBytes(app.totalUp.toDouble())}",
                style = MaterialTheme.typography.bodyMedium
            )

            Spacer(modifier = Modifier.height(16.dp))
            TrafficChart(
                points = history,
                modifier = Modifier.fillMaxWidth()
            )

            Spacer(modifier = Modifier.height(16.dp))
            Text(
                "Connections (${connections.size})",
                style = MaterialTheme.typography.titleMedium
            )
            Spacer(modifier = Modifier.height(4.dp))
            if (connections.isEmpty()) {
                Text(
                    "None",
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant
                )
            } else {
                connections.take(50).forEach { conn ->
                    val remote = if (conn.remote.isEmpty()) "listening" else conn.remote
                    Text(
                        text = "${conn.proto} $remote · ${conn.state}",
                        style = MaterialTheme.typography.bodySmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                        modifier = Modifier.padding(vertical = 2.dp)
                    )
                }
                if (connections.size > 50) {
                    Text(
                        text = "+${connections.size - 50} more",
                        style = MaterialTheme.typography.bodySmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                        modifier = Modifier.padding(vertical = 2.dp)
                    )
                }
            }

            Spacer(modifier = Modifier.height(16.dp))
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically
            ) {
                Text("Block internet", style = MaterialTheme.typography.titleMedium)
                Switch(
                    checked = app.blocked,
                    onCheckedChange = onSetBlocked
                )
            }
            if (!snapshot.blockerOn) {
                Text(
                    "Blocker is off: rules are saved but not applied",
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant
                )
            }

            Spacer(modifier = Modifier.height(16.dp))
            LimitRow(
                label = "Download limit",
                currentLimit = app.limitDown,
                onSetLimit = { onSetLimit(Direction.DOWN, it) }
            )
            LimitRow(
                label = "Upload limit",
                currentLimit = app.limitUp,
                onSetLimit = { onSetLimit(Direction.UP, it) }
            )
            if (!snapshot.limiterOn) {
                Text(
                    "Limiter is off: rules are saved but not applied",
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant
                )
            }

            Spacer(modifier = Modifier.height(16.dp))
            TextButton(onClick = onResetTotals) {
                Text("Reset totals")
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

    Column(
        modifier = Modifier
            .fillMaxWidth()
            .padding(vertical = 8.dp)
    ) {
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically
        ) {
            Text(label, style = MaterialTheme.typography.titleMedium)
            Switch(
                checked = currentLimit != null,
                onCheckedChange = { checked ->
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
                label = { Text("Rate") },
                isError = isError,
                supportingText = if (isError) {
                    { Text("Use e.g. 500KB or 2MB") }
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
                Text("Apply")
            }
        }
    }
}
