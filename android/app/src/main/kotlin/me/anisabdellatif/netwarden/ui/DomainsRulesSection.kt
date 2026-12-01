package me.anisabdellatif.netwarden.ui

import android.content.Context
import android.net.ConnectivityManager
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.Info
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.produceState
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import java.text.DateFormat
import java.util.Date
import kotlinx.coroutines.delay
import me.anisabdellatif.netwarden.R
import me.anisabdellatif.netwarden.ui.components.NoticeCard
import me.anisabdellatif.netwarden.ui.components.SectionHeader
import me.anisabdellatif.netwarden.ui.components.ToggleRow
import uniffi.netandroid.DnsStats

private const val STEVEN_BLACK = "https://raw.githubusercontent.com/StevenBlack/hosts/master/hosts"

@Composable
fun DomainsRulesSection(model: DomainsViewModel) {
    val state by model.state.collectAsStateWithLifecycle()
    val connectivity = LocalContext.current.getSystemService(Context.CONNECTIVITY_SERVICE) as ConnectivityManager
    val stats by produceState(DnsStats(0uL, 0uL), model) {
        while (true) {
            value = model.dnsStats()
            delay(1000)
        }
    }
    val strict by produceState(false, connectivity) {
        while (true) {
            value = connectivity.activeNetwork?.let { connectivity.getLinkProperties(it)?.privateDnsServerName } != null
            delay(1000)
        }
    }
    LazyColumn(
        modifier = Modifier.fillMaxSize(),
        contentPadding = PaddingValues(16.dp),
        verticalArrangement = Arrangement.spacedBy(8.dp)
    ) {
        item {
            Text(stringResource(R.string.domains_stats, stats.queries.toString(), stats.blocked.toString()),
                style = MaterialTheme.typography.bodyMedium)
        }
        if (strict) item {
            NoticeCard(stringResource(R.string.domains_strict_dns), Icons.Outlined.Info, null, {})
        }
        state.error?.let { error -> item { Text(stringResource(error), color = MaterialTheme.colorScheme.error) } }
        item { SectionHeader(text = stringResource(R.string.domains_global)) }
        item { DomainInput(R.string.domains_hostname, R.string.domains_block) { model.block(it, null) } }
        items(state.rules.filter { it.key == null }, key = { "rule:" + it.pattern }) { rule ->
            DomainAction(rule.pattern, R.string.domains_remove) { model.unblock(rule.pattern, null) }
        }
        item { SectionHeader(text = stringResource(R.string.domains_lists)) }
        item {
            Column {
                DomainInput(R.string.domains_list_url, R.string.domains_download) { model.download(it) }
                if (state.lists.none { it.url == STEVEN_BLACK }) {
                    val name = stringResource(R.string.domains_steven_black)
                    TextButton(onClick = { model.download(STEVEN_BLACK, name) }, enabled = STEVEN_BLACK !in state.downloading) {
                        Text(stringResource(R.string.domains_add_preset, name))
                    }
                }
                if (state.downloading.isNotEmpty()) Text(stringResource(R.string.domains_downloading))
            }
        }
        items(state.lists, key = { "list:" + it.url }) { list ->
            val count = list.count.toInt()
            val date = DateFormat.getDateInstance().format(Date(list.updatedUnix.toLong() * 1000))
            Column {
                ToggleRow(title = list.name, checked = list.enabled,
                    onCheckedChange = { model.setListEnabled(list.url, it) })
                Text(pluralStringResource(R.plurals.domains_entries, count, count))
                Text(stringResource(R.string.domains_updated, date), style = MaterialTheme.typography.bodySmall)
                TextButton(onClick = { model.download(list.url, list.name) }, enabled = list.url !in state.downloading) {
                    Text(stringResource(R.string.domains_refresh), softWrap = false)
                }
                TextButton(onClick = { model.removeList(list.url) }, enabled = list.url !in state.downloading) {
                    Text(stringResource(R.string.domains_remove), softWrap = false)
                }
            }
        }
    }
}
