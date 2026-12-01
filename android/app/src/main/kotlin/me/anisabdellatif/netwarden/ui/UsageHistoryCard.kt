package me.anisabdellatif.netwarden.ui

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.SegmentedButton
import androidx.compose.material3.SegmentedButtonDefaults
import androidx.compose.material3.SingleChoiceSegmentedButtonRow
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.foundation.text.TextAutoSize
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import me.anisabdellatif.netwarden.NetWardenApp
import me.anisabdellatif.netwarden.R
import me.anisabdellatif.netwarden.ui.components.TabularNumbers
import uniffi.netandroid.DayUsage
import uniffi.netandroid.formatBytes
import java.text.SimpleDateFormat
import java.util.Calendar
import java.util.Date
import java.util.Locale

/** Enough days to cover the current month (up to 31) and the 30d range. */
private const val LOAD_DAYS = 31

internal data class UsageSummary(val total: Double, val peakIndex: Int, val peak: Double)

internal fun summarize(days: List<DayUsage>): UsageSummary {
    val totals = days.map { (it.down + it.up).toDouble() }
    val peak = totals.withIndex().maxByOrNull { it.value }
    return UsageSummary(totals.sum(), if (peak == null || peak.value <= 0.0) -1 else peak.index, peak?.value ?: 0.0)
}

internal fun monthTotal(days: List<DayUsage>, now: Calendar = Calendar.getInstance()): Double {
    val start = (now.clone() as Calendar).apply {
        set(Calendar.DAY_OF_MONTH, 1)
        set(Calendar.HOUR_OF_DAY, 0)
        set(Calendar.MINUTE, 0)
        set(Calendar.SECOND, 0)
        set(Calendar.MILLISECOND, 0)
    }.timeInMillis / 1000
    // A day starts at local midnight, so allow an hour of slack around DST/offset skew.
    return days.filter { it.dayStartUnix >= start - 3600 }.sumOf { (it.down + it.up).toDouble() }
}

/** Daily usage bars for one app, or the whole device when [key] is null. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun UsageHistoryCard(
    key: String?,
    modifier: Modifier = Modifier,
    load: suspend (String?) -> List<DayUsage> = rememberUsageLoader()
) {
    var range by remember { mutableIntStateOf(7) }
    var days by remember { mutableStateOf<List<DayUsage>>(emptyList()) }
    LaunchedEffect(key) { days = runCatching { load(key) }.getOrDefault(emptyList()) }

    val shown = days.takeLast(range)
    val summary = summarize(shown)
    val month = monthTotal(days)
    val dayName = remember { SimpleDateFormat("EEEE", Locale.getDefault()) }
    val description = if (summary.peakIndex < 0) {
        pluralStringResource(R.plurals.history_cd_none, range, range)
    } else {
        pluralStringResource(
            R.plurals.history_cd_summary, range, range, formatBytes(summary.total),
            dayName.format(Date(shown[summary.peakIndex].dayStartUnix * 1000)), formatBytes(summary.peak)
        )
    }

    Surface(
        modifier = modifier.fillMaxWidth(),
        shape = MaterialTheme.shapes.large,
        color = MaterialTheme.colorScheme.surface,
        border = BorderStroke(1.dp, MaterialTheme.colorScheme.outlineVariant)
    ) {
        Column(modifier = Modifier.padding(16.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically
            ) {
                Text(
                    text = stringResource(R.string.history_title),
                    style = MaterialTheme.typography.titleMedium,
                    modifier = Modifier.weight(1f, fill = false).padding(end = 8.dp)
                )
                val ranges = listOf(7, 30)
                SingleChoiceSegmentedButtonRow {
                    ranges.forEachIndexed { index, n ->
                        SegmentedButton(
                            shape = SegmentedButtonDefaults.itemShape(index, ranges.size),
                            onClick = { range = n },
                            selected = range == n,
                            label = {
                                Text(
                                    stringResource(R.string.history_range_short, n),
                                    maxLines = 1,
                                    softWrap = false,
                                    autoSize = TextAutoSize.StepBased(minFontSize = 10.sp)
                                )
                            }
                        )
                    }
                }
            }
            Column(modifier = Modifier.semantics(mergeDescendants = true) { contentDescription = description }) {
                Bars(shown, Modifier.clearAndSetSemantics { })
                Spacer(Modifier.height(4.dp))
                DayLabels(shown, range, Modifier.clearAndSetSemantics { })
            }
            Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(16.dp)) {
                Total(pluralStringResource(R.plurals.history_total_range, range, range), summary.total, Modifier.weight(1f))
                Total(stringResource(R.string.history_total_month), month, Modifier.weight(1f))
            }
        }
    }
}

@Composable
private fun rememberUsageLoader(): suspend (String?) -> List<DayUsage> {
    val core = (LocalContext.current.applicationContext as? NetWardenApp)?.core
    return { key -> if (core == null) emptyList() else withContext(Dispatchers.IO) { core.dailyUsage(key, LOAD_DAYS.toUInt()) } }
}

@Composable
private fun Bars(days: List<DayUsage>, modifier: Modifier) {
    val bar = MaterialTheme.colorScheme.secondaryContainer
    val today = MaterialTheme.colorScheme.primary
    val axis = MaterialTheme.colorScheme.outlineVariant
    Canvas(modifier = modifier.fillMaxWidth().height(96.dp)) {
        val max = days.maxOfOrNull { (it.down + it.up).toDouble() }?.takeIf { it > 0 } ?: 1.0
        val slot = size.width / days.size.coerceAtLeast(1)
        val gap = slot * 0.2f
        days.forEachIndexed { i, d ->
            val h = ((d.down + d.up).toDouble() / max * (size.height - 2.dp.toPx())).toFloat().coerceAtLeast(2.dp.toPx())
            drawRoundRect(
                color = if (i == days.lastIndex) today else bar,
                topLeft = Offset(i * slot + gap / 2, size.height - h),
                size = Size(slot - gap, h),
                cornerRadius = CornerRadius(3.dp.toPx())
            )
        }
        drawLine(axis, Offset(0f, size.height), Offset(size.width, size.height), 1.dp.toPx())
    }
}

@Composable
private fun DayLabels(days: List<DayUsage>, range: Int, modifier: Modifier) {
    val style = MaterialTheme.typography.labelSmall.merge(TabularNumbers)
    val color = MaterialTheme.colorScheme.onSurfaceVariant
    if (range <= 7) {
        val fmt = remember { SimpleDateFormat("EEEEE", Locale.getDefault()) }
        Row(modifier.fillMaxWidth()) {
            days.forEach {
                Text(fmt.format(Date(it.dayStartUnix * 1000)), style = style, color = color, maxLines = 1, softWrap = false,
                    textAlign = TextAlign.Center, modifier = Modifier.weight(1f))
            }
        }
    } else {
        val fmt = remember { SimpleDateFormat("d MMM", Locale.getDefault()) }
        Row(modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
            listOfNotNull(days.firstOrNull(), days.lastOrNull()).forEach {
                Text(fmt.format(Date(it.dayStartUnix * 1000)), style = style, color = color, maxLines = 1, softWrap = false)
            }
        }
    }
}

@Composable
private fun Total(label: String, bytes: Double, modifier: Modifier) {
    Column(modifier) {
        Text(label, style = MaterialTheme.typography.labelMedium, color = MaterialTheme.colorScheme.onSurfaceVariant)
        Text(formatBytes(bytes), style = MaterialTheme.typography.titleMedium.merge(TabularNumbers))
    }
}
