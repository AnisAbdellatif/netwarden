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
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.tooling.preview.Preview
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
                title = { Text("Settings") },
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
                .padding(innerPadding)
                .verticalScroll(rememberScrollState())
        ) {
            ListItem(
                modifier = Modifier.toggleable(
                    value = settings.bits,
                    role = Role.Switch,
                    onValueChange = onSetBits
                ),
                supportingContent = { Text("Mb/s instead of MB/s") },
                trailingContent = {
                    Switch(
                        checked = settings.bits,
                        onCheckedChange = null
                    )
                }
            ) {
                Text("Show speeds in bits")
            }
            HorizontalDivider()

            ListItem(
                modifier = Modifier.toggleable(
                    value = settings.hideSystem,
                    role = Role.Switch,
                    onValueChange = onSetHideSystem
                ),
                supportingContent = { Text("System services and apps without a launcher entry") },
                trailingContent = {
                    Switch(
                        checked = settings.hideSystem,
                        onCheckedChange = null
                    )
                }
            ) {
                Text("Hide system apps")
            }
            HorizontalDivider()

            ListItem(
                modifier = Modifier.clickable(onClick = onOpenUsageAccess),
                supportingContent = {
                    Text(
                        if (hasUsageAccess) "Granted: today's usage shows while the VPN is off"
                        else "Not granted: tap to allow in Android settings"
                    )
                }
            ) {
                Text("Usage access")
            }
            HorizontalDivider()

            ListItem(
                modifier = Modifier.clickable(onClick = onShowOnboarding)
            ) {
                Text("How NetWarden works")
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
