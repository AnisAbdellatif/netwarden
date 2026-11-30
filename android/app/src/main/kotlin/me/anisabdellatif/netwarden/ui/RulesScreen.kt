package me.anisabdellatif.netwarden.ui

import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material.icons.filled.Delete
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.TopAppBar
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import androidx.core.graphics.drawable.toBitmap
import me.anisabdellatif.netwarden.R
import uniffi.netandroid.RuleRow
import uniffi.netandroid.formatRate

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun RulesScreen(
    rules: List<RuleRow>,
    onRuleClick: (String) -> Unit,
    onClear: (String) -> Unit,
    onBack: () -> Unit
) {
    var ruleToClear by remember { mutableStateOf<RuleRow?>(null) }
    val context = LocalContext.current
    val packageManager = context.packageManager
    val density = LocalDensity.current
    val iconSizePx = remember(density) { with(density) { 48.dp.roundToPx() } }
    val iconCache = remember { mutableMapOf<String, ImageBitmap?>() }

    Scaffold(
        topBar = {
            TopAppBar(
                title = { Text(stringResource(R.string.rules_title)) },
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
        if (rules.isEmpty()) {
            Box(
                modifier = Modifier
                    .fillMaxSize()
                    .padding(innerPadding)
                    .padding(16.dp),
                contentAlignment = Alignment.Center
            ) {
                Text(
                    text = stringResource(R.string.rules_empty),
                    style = MaterialTheme.typography.bodyMedium,
                    color = MaterialTheme.colorScheme.onSurfaceVariant
                )
            }
        } else {
            LazyColumn(
                contentPadding = innerPadding,
                modifier = Modifier.fillMaxSize()
            ) {
                items(rules, key = { it.key }) { rule ->
                    val icon = remember(rule.packageName) {
                        iconCache.getOrPut(rule.packageName) {
                            try {
                                packageManager.getApplicationIcon(rule.packageName)
                                    .toBitmap(iconSizePx, iconSizePx)
                                    .asImageBitmap()
                            } catch (_: Exception) {
                                null
                            }
                        }
                    }

                    val blockedText = stringResource(R.string.rules_badge_blocked)
                    val limitDownPattern = stringResource(R.string.rules_limit_down)
                    val limitUpPattern = stringResource(R.string.rules_limit_up)
                    val parts = remember(rule.blocked, rule.limitDown, rule.limitUp, blockedText, limitDownPattern, limitUpPattern) {
                        val list = mutableListOf<String>()
                        if (rule.blocked) list.add(blockedText)
                        rule.limitDown?.let { list.add(limitDownPattern.format(formatRate(it.toDouble()))) }
                        rule.limitUp?.let { list.add(limitUpPattern.format(formatRate(it.toDouble()))) }
                        list.joinToString(" · ")
                    }

                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .clickable { onRuleClick(rule.key) }
                            .padding(horizontal = 16.dp, vertical = 8.dp),
                        verticalAlignment = Alignment.CenterVertically
                    ) {
                        if (icon != null) {
                            Image(
                                bitmap = icon,
                                contentDescription = null,
                                modifier = Modifier.size(48.dp)
                            )
                        } else {
                            val initial = rule.name.firstOrNull()?.uppercaseChar()?.toString() ?: "?"
                            Box(
                                modifier = Modifier
                                    .size(48.dp)
                                    .background(MaterialTheme.colorScheme.primaryContainer, CircleShape),
                                contentAlignment = Alignment.Center
                            ) {
                                Text(
                                    text = initial,
                                    style = MaterialTheme.typography.titleMedium,
                                    color = MaterialTheme.colorScheme.onPrimaryContainer
                                )
                            }
                        }

                        Spacer(modifier = Modifier.width(12.dp))

                        Column(modifier = Modifier.weight(1f)) {
                            Text(
                                text = rule.name,
                                style = MaterialTheme.typography.bodyLarge
                            )
                            if (parts.isNotEmpty()) {
                                Text(
                                    text = parts,
                                    style = MaterialTheme.typography.bodySmall,
                                    color = MaterialTheme.colorScheme.onSurfaceVariant
                                )
                            }
                        }

                        IconButton(
                            onClick = { ruleToClear = rule }
                        ) {
                            Icon(
                                imageVector = Icons.Default.Delete,
                                contentDescription = stringResource(R.string.rules_cd_delete, rule.name)
                            )
                        }
                    }
                }
            }
        }
    }

    ruleToClear?.let { rule ->
        AlertDialog(
            onDismissRequest = { ruleToClear = null },
            title = { Text(stringResource(R.string.rules_dialog_title)) },
            text = { Text(stringResource(R.string.rules_dialog_message, rule.name)) },
            confirmButton = {
                TextButton(
                    onClick = {
                        onClear(rule.key)
                        ruleToClear = null
                    }
                ) {
                    Text(stringResource(R.string.rules_dialog_confirm))
                }
            },
            dismissButton = {
                TextButton(onClick = { ruleToClear = null }) {
                    Text(stringResource(R.string.common_cancel))
                }
            }
        )
    }
}
