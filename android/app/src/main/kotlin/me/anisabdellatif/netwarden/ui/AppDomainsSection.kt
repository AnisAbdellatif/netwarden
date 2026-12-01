package me.anisabdellatif.netwarden.ui

import androidx.annotation.StringRes
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import kotlinx.coroutines.delay
import me.anisabdellatif.netwarden.R
import me.anisabdellatif.netwarden.ui.components.SectionHeader
import uniffi.netandroid.HostSeen

@Composable
fun AppDomainsSection(key: String, model: DomainsViewModel) {
    val state by model.state.collectAsStateWithLifecycle()
    val recent by produceState<List<HostSeen>>(emptyList(), key, state.rules, state.lists) {
        while (true) {
            value = model.recentHosts(key)
            delay(1000)
        }
    }
    val rules = state.rules.filter { it.key == key }.map { it.pattern }.toSet()
    val observed = recent.map { it.host }.toSet()
    Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
        SectionHeader(text = stringResource(R.string.domains_title))
        Text(stringResource(R.string.domains_per_app_note), style = MaterialTheme.typography.bodySmall)
        DomainInput(R.string.domains_block_for_app, R.string.domains_block) { model.block(it, key) }
        state.error?.let { Text(stringResource(it), color = MaterialTheme.colorScheme.error) }
        for (host in rules - observed) {
            DomainAction(host, R.string.domains_unblock) { model.unblock(host, key) }
        }
        if (recent.isNotEmpty()) {
            SectionHeader(text = stringResource(R.string.domains_recent))
            for (entry in recent) {
                if (entry.host in rules) {
                    DomainAction(entry.host, R.string.domains_unblock) { model.unblock(entry.host, key) }
                } else if (entry.blocked) {
                    DomainAction(entry.host, R.string.domains_blocked_by_rule)
                } else {
                    DomainAction(entry.host, R.string.domains_block) { model.block(entry.host, key) }
                }
            }
        }
    }
}

@Composable
internal fun DomainInput(
    @StringRes label: Int,
    @StringRes action: Int,
    enabled: Boolean = true,
    onSubmit: (String) -> Unit
) {
    var input by rememberSaveable { mutableStateOf("") }
    Column {
        OutlinedTextField(
            value = input,
            onValueChange = { input = it },
            label = { Text(stringResource(label)) },
            singleLine = true,
            keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Uri),
            modifier = Modifier.fillMaxWidth()
        )
        TextButton(
            enabled = enabled && input.isNotBlank(),
            modifier = Modifier.align(Alignment.End),
            onClick = { onSubmit(input.trim()); input = "" }
        ) { Text(stringResource(action), softWrap = false) }
    }
}

@Composable
internal fun DomainAction(host: String, @StringRes label: Int, onAction: (() -> Unit)? = null) {
    Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
        Text(host, modifier = Modifier.weight(1f), maxLines = 2, overflow = TextOverflow.Ellipsis)
        if (onAction != null) {
            TextButton(onClick = onAction) { Text(stringResource(label), softWrap = false) }
        } else {
            Text(stringResource(label), style = MaterialTheme.typography.labelMedium)
        }
    }
}
