package me.anisabdellatif.netwarden.ui

import android.text.format.DateFormat
import androidx.annotation.StringRes
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.Info
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.FilterChip
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.RadioButton
import androidx.compose.material3.SheetValue
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.TimePicker
import androidx.compose.material3.rememberBottomSheetState
import androidx.compose.material3.rememberTimePickerState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import me.anisabdellatif.netwarden.R
import me.anisabdellatif.netwarden.ui.components.NoticeCard
import uniffi.netandroid.BudgetPeriod
import uniffi.netandroid.CondAction
import uniffi.netandroid.NetKind
import uniffi.netandroid.Trigger
import uniffi.netandroid.parseRate
import java.time.Instant
import java.time.ZoneId

private enum class Kind(@StringRes val label: Int) {
    Cellular(R.string.cond_opt_cellular),
    Wifi(R.string.cond_opt_wifi),
    Roaming(R.string.cond_opt_roaming),
    Until(R.string.cond_opt_until),
    Schedule(R.string.cond_opt_schedule),
    ScreenOff(R.string.cond_opt_screen_off),
    Background(R.string.cond_opt_background),
    Budget(R.string.cond_opt_budget)
}

private val DURATIONS = listOf(
    R.string.cond_dur_15m to 15, R.string.cond_dur_1h to 60, R.string.cond_dur_4h to 240,
    R.string.cond_dur_8h to 480, R.string.cond_dur_24h to 1440
)

@OptIn(ExperimentalMaterial3Api::class, ExperimentalLayoutApi::class)
@Composable
fun AddConditionSheet(
    hasUsageAccess: Boolean,
    onOpenUsageAccess: () -> Unit,
    onDismiss: () -> Unit,
    onAdd: (CondAction, Trigger) -> Unit
) {
    var limit by rememberSaveable { mutableStateOf(false) }
    var down by rememberSaveable { mutableStateOf("") }
    var up by rememberSaveable { mutableStateOf("") }
    var kind by rememberSaveable { mutableStateOf(Kind.Cellular) }
    var untilClock by rememberSaveable { mutableStateOf(false) }
    var durationMinutes by rememberSaveable { mutableIntStateOf(60) }
    var untilMinute by rememberSaveable { mutableIntStateOf(18 * 60) }
    var days by rememberSaveable { mutableIntStateOf(0b0011111) }
    var start by rememberSaveable { mutableIntStateOf(22 * 60) }
    var end by rememberSaveable { mutableIntStateOf(7 * 60) }
    var monthly by rememberSaveable { mutableStateOf(false) }
    var resetDay by rememberSaveable { mutableStateOf("1") }
    var amount by rememberSaveable { mutableStateOf("") }
    var gigabytes by rememberSaveable { mutableStateOf(false) }

    val downRate = parseRate(down.trim())
    val upRate = parseRate(up.trim())
    val limitOk = (down.isBlank() || downRate != null) && (up.isBlank() || upRate != null) &&
        (downRate != null || upRate != null)
    val budgetBytes = parseBytes(amount, if (gigabytes) GB else MB)
    val resetDayValue = resetDay.toIntOrNull()?.takeIf { it in 1..28 }
    val scheduleOk = days != 0 && start != end
    val valid = (!limit || limitOk) && when (kind) {
        Kind.Schedule -> scheduleOk
        Kind.Budget -> budgetBytes != null && (!monthly || resetDayValue != null)
        else -> true
    }

    ModalBottomSheet(onDismissRequest = onDismiss, sheetState = rememberBottomSheetState(SheetValue.Expanded)) {
        Column(
            Modifier.verticalScroll(rememberScrollState()).padding(horizontal = 24.dp).padding(bottom = 24.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp)
        ) {
            Text(stringResource(R.string.cond_sheet_title), style = MaterialTheme.typography.titleLarge)

            Text(stringResource(R.string.cond_sheet_action), style = MaterialTheme.typography.titleSmall)
            FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                ChoiceChip(!limit, R.string.cond_action_block_chip) { limit = false }
                ChoiceChip(limit, R.string.cond_action_limit_chip) { limit = true }
            }
            if (limit) {
                RateField(down, R.string.cond_limit_down_field, downRate != null) { down = it }
                RateField(up, R.string.cond_limit_up_field, upRate != null) { up = it }
                Text(
                    stringResource(if (limitOk) R.string.cond_limit_hint else R.string.cond_limit_required),
                    style = MaterialTheme.typography.bodySmall,
                    color = if (limitOk) MaterialTheme.colorScheme.onSurfaceVariant else MaterialTheme.colorScheme.error
                )
            }

            Text(stringResource(R.string.cond_sheet_trigger), style = MaterialTheme.typography.titleSmall)
            for (option in Kind.entries) {
                Row(
                    Modifier.fillMaxWidth().heightIn(min = 48.dp)
                        .selectable(selected = kind == option, role = Role.RadioButton) { kind = option },
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    RadioButton(selected = kind == option, onClick = null)
                    Text(stringResource(option.label), Modifier.padding(start = 12.dp))
                }
                if (kind == option && option !in setOf(Kind.Cellular, Kind.Wifi, Kind.Roaming, Kind.ScreenOff)) {
                    Column(Modifier.padding(start = 36.dp, bottom = 8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                        when (option) {
                            Kind.Until -> {
                                FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                                    ChoiceChip(!untilClock, R.string.cond_until_mode_duration) { untilClock = false }
                                    ChoiceChip(untilClock, R.string.cond_until_mode_clock) { untilClock = true }
                                }
                                if (untilClock) {
                                    TimeButton(R.string.cond_until_at, untilMinute) { untilMinute = it }
                                } else {
                                    FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                                        for ((label, minutes) in DURATIONS) {
                                            ChoiceChip(durationMinutes == minutes, label) { durationMinutes = minutes }
                                        }
                                    }
                                }
                            }
                            Kind.Schedule -> {
                                Text(stringResource(R.string.cond_schedule_days), style = MaterialTheme.typography.labelLarge)
                                val format = AndroidCondFormat(LocalContext.current)
                                FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                                    for (day in 0..6) {
                                        FilterChip(
                                            modifier = Modifier.heightIn(min = 48.dp),
                                            selected = days shr day and 1 == 1,
                                            onClick = { days = days xor (1 shl day) },
                                            label = { Text(format.dayName(day), softWrap = false) }
                                        )
                                    }
                                }
                                TimeButton(R.string.cond_schedule_from, start) { start = it }
                                TimeButton(R.string.cond_schedule_to, end) { end = it }
                                if (!scheduleOk) {
                                    Text(
                                        stringResource(R.string.cond_schedule_invalid),
                                        style = MaterialTheme.typography.bodySmall,
                                        color = MaterialTheme.colorScheme.error
                                    )
                                }
                            }
                            Kind.Background -> if (!hasUsageAccess) {
                                NoticeCard(
                                    text = stringResource(R.string.cond_background_notice),
                                    icon = Icons.Outlined.Info,
                                    actionLabel = stringResource(R.string.cond_open_usage_access),
                                    onAction = onOpenUsageAccess
                                )
                            }
                            Kind.Budget -> {
                                FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                                    ChoiceChip(!monthly, R.string.cond_budget_daily) { monthly = false }
                                    ChoiceChip(monthly, R.string.cond_budget_monthly) { monthly = true }
                                }
                                if (monthly) {
                                    OutlinedTextField(
                                        value = resetDay,
                                        onValueChange = { resetDay = it.filter(Char::isDigit).take(2) },
                                        label = { Text(stringResource(R.string.cond_budget_reset_day)) },
                                        isError = resetDayValue == null,
                                        singleLine = true,
                                        keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number),
                                        modifier = Modifier.fillMaxWidth()
                                    )
                                }
                                OutlinedTextField(
                                    value = amount,
                                    onValueChange = { amount = it },
                                    label = { Text(stringResource(R.string.cond_budget_amount)) },
                                    isError = amount.isNotBlank() && budgetBytes == null,
                                    supportingText = {
                                        if (amount.isNotBlank() && budgetBytes == null) Text(stringResource(R.string.cond_budget_invalid))
                                    },
                                    singleLine = true,
                                    keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Decimal),
                                    modifier = Modifier.fillMaxWidth()
                                )
                                FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                                    ChoiceChip(!gigabytes, R.string.cond_unit_mb) { gigabytes = false }
                                    ChoiceChip(gigabytes, R.string.cond_unit_gb) { gigabytes = true }
                                }
                            }
                            else -> Unit
                        }
                    }
                }
            }

            FlowRow(
                Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(8.dp, Alignment.End),
                verticalArrangement = Arrangement.spacedBy(8.dp)
            ) {
                TextButton(onClick = onDismiss) { Text(stringResource(R.string.cond_cancel)) }
                Button(
                    enabled = valid,
                    onClick = {
                        val action = if (limit) CondAction.Limit(downRate, upRate) else CondAction.Block
                        val trigger = when (kind) {
                            Kind.Cellular -> Trigger.Network(NetKind.CELLULAR)
                            Kind.Wifi -> Trigger.Network(NetKind.WIFI)
                            Kind.Roaming -> Trigger.Roaming
                            Kind.Until -> {
                                val now = Instant.now()
                                Trigger.Until(
                                    (if (untilClock) nextClockTimeUnix(now, ZoneId.systemDefault(), untilMinute / 60, untilMinute % 60)
                                    else now.epochSecond + durationMinutes * 60L).toULong()
                                )
                            }
                            Kind.Schedule -> Trigger.Schedule(days.toUByte(), start.toUShort(), end.toUShort())
                            Kind.ScreenOff -> Trigger.ScreenOff
                            Kind.Background -> Trigger.Background
                            Kind.Budget -> Trigger.Budget(
                                if (monthly) BudgetPeriod.Monthly(resetDayValue!!.toUByte()) else BudgetPeriod.Daily,
                                budgetBytes!!
                            )
                        }
                        onAdd(action, trigger)
                        onDismiss()
                    }
                ) { Text(stringResource(R.string.cond_confirm)) }
            }
        }
    }
}

@Composable
private fun ChoiceChip(selected: Boolean, @StringRes label: Int, onClick: () -> Unit) {
    FilterChip(
        modifier = Modifier.heightIn(min = 48.dp),
        selected = selected,
        onClick = onClick,
        label = { Text(stringResource(label)) }
    )
}

@Composable
private fun RateField(value: String, @StringRes label: Int, valid: Boolean, onChange: (String) -> Unit) {
    OutlinedTextField(
        value = value,
        onValueChange = onChange,
        label = { Text(stringResource(label)) },
        isError = value.isNotBlank() && !valid,
        supportingText = { if (value.isNotBlank() && !valid) Text(stringResource(R.string.cond_limit_invalid)) },
        singleLine = true,
        modifier = Modifier.fillMaxWidth()
    )
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun TimeButton(@StringRes label: Int, minute: Int, onPicked: (Int) -> Unit) {
    var open by rememberSaveable { mutableStateOf(false) }
    OutlinedButton(onClick = { open = true }, modifier = Modifier.heightIn(min = 48.dp)) {
        Text(stringResource(label, formatMinute(minute)))
    }
    if (open) {
        val state = rememberTimePickerState(minute / 60, minute % 60, DateFormat.is24HourFormat(LocalContext.current))
        AlertDialog(
            onDismissRequest = { open = false },
            title = { Text(stringResource(R.string.cond_pick_time)) },
            text = { TimePicker(state) },
            confirmButton = {
                TextButton(onClick = { onPicked(state.hour * 60 + state.minute); open = false }) {
                    Text(stringResource(R.string.cond_ok))
                }
            },
            dismissButton = { TextButton(onClick = { open = false }) { Text(stringResource(R.string.cond_cancel)) } }
        )
    }
}
