package me.anisabdellatif.netwarden.ui

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.ListItem
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TopAppBar
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.tooling.preview.Preview
import me.anisabdellatif.netwarden.R
import me.anisabdellatif.netwarden.ui.theme.NetWardenTheme

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun SettingsScreen(
    settings: AppSettings,
    hasUsageAccess: Boolean,
    onSetBits: (Boolean) -> Unit,
    onSetHideSystem: (Boolean) -> Unit,
    onOpenUsageAccess: () -> Unit,
    onShowOnboarding: () -> Unit,
    onBack: () -> Unit,
) {
    Scaffold(
        topBar = {
            TopAppBar(
                title = { Text(stringResource(R.string.settings_title)) },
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
                .padding(innerPadding)
                .verticalScroll(rememberScrollState())
        ) {
            ListItem(
                modifier = Modifier.toggleable(
                    value = settings.bits,
                    role = Role.Switch,
                    onValueChange = onSetBits
                ),
                supportingContent = { Text(stringResource(R.string.settings_bits_desc)) },
                trailingContent = {
                    Switch(
                        checked = settings.bits,
                        onCheckedChange = null
                    )
                }
            ) {
                Text(stringResource(R.string.settings_bits_title))
            }
            HorizontalDivider()

            ListItem(
                modifier = Modifier.toggleable(
                    value = settings.hideSystem,
                    role = Role.Switch,
                    onValueChange = onSetHideSystem
                ),
                supportingContent = { Text(stringResource(R.string.settings_hide_system_desc)) },
                trailingContent = {
                    Switch(
                        checked = settings.hideSystem,
                        onCheckedChange = null
                    )
                }
            ) {
                Text(stringResource(R.string.settings_hide_system_title))
            }
            HorizontalDivider()

            ListItem(
                modifier = Modifier.clickable(onClick = onOpenUsageAccess),
                supportingContent = {
                    Text(
                        if (hasUsageAccess) stringResource(R.string.settings_usage_access_granted)
                        else stringResource(R.string.settings_usage_access_not_granted)
                    )
                }
            ) {
                Text(stringResource(R.string.settings_usage_access_title))
            }
            HorizontalDivider()

            ListItem(
                modifier = Modifier.clickable(onClick = onShowOnboarding)
            ) {
                Text(stringResource(R.string.settings_how_it_works_title))
            }
        }
    }
}

@Preview(showBackground = true)
@Composable
private fun SettingsScreenPreview() {
    NetWardenTheme {
        SettingsScreen(
            settings = AppSettings(bits = true, hideSystem = false, onboarded = true),
            hasUsageAccess = false,
            onSetBits = {},
            onSetHideSystem = {},
            onOpenUsageAccess = {},
            onShowOnboarding = {},
            onBack = {}
        )
    }
}
