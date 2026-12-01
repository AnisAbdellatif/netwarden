package me.anisabdellatif.netwarden.ui

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.PathEffect
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.drawText
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.tooling.preview.Preview
import androidx.compose.ui.unit.dp
import me.anisabdellatif.netwarden.R
import me.anisabdellatif.netwarden.ui.components.TabularNumbers
import me.anisabdellatif.netwarden.ui.theme.NetWardenTheme
import uniffi.netandroid.RatePoint
import uniffi.netandroid.formatRate

@Composable
fun TrafficChart(
    points: List<RatePoint>,
    modifier: Modifier = Modifier,
    rangeMinutes: Int = 10
) {
    val count = rangeMinutes * 30
    val data = remember(points, count) { points.takeLast(count) }
    val max = remember(data) { data.maxOfOrNull { maxOf(it.down, it.up) } ?: 0f }
    val maxScale = remember(max) { maxOf(1024f, max) }

    val primaryColor = MaterialTheme.colorScheme.primary
    val tertiaryColor = MaterialTheme.colorScheme.tertiary
    val outlineVariantColor = MaterialTheme.colorScheme.outlineVariant
    val onSurfaceVariantColor = MaterialTheme.colorScheme.onSurfaceVariant
    val textMeasurer = rememberTextMeasurer()
    val labelStyle = MaterialTheme.typography.labelSmall.copy(color = onSurfaceVariantColor).merge(TabularNumbers)

    val maxRateText = remember(maxScale) { formatRate(maxScale.toDouble()) }
    val midRateText = remember(maxScale) { formatRate((maxScale / 2f).toDouble()) }
    val xStartText = stringResource(R.string.detail_chart_x_min, rangeMinutes)
    val xEndText = stringResource(R.string.detail_chart_now)
    val chartDescription = stringResource(
        R.string.chart_content_description,
        rangeMinutes,
        formatRate(max.toDouble())
    )

    Column(
        modifier = modifier.semantics {
            contentDescription = chartDescription
        }
    ) {
        Box(
            modifier = Modifier
                .fillMaxWidth()
                .height(150.dp)
        ) {
            Canvas(modifier = Modifier.fillMaxSize()) {
                val maxTextLayout = textMeasurer.measure(maxRateText, labelStyle)
                val midTextLayout = textMeasurer.measure(midRateText, labelStyle)
                val maxLabelWidth = maxOf(maxTextLayout.size.width, midTextLayout.size.width).toFloat()
                val labelMargin = 8.dp.toPx()
                val rightPadding = 4.dp.toPx()
                val gutter = maxLabelWidth + labelMargin + rightPadding
                val plotWidth = (size.width - gutter).coerceAtLeast(0f)

                val topY = 10.dp.toPx()
                val baselineY = size.height - 20.dp.toPx()
                val midY = (topY + baselineY) / 2f
                val chartPlotHeight = baselineY - topY

                val dashEffect = PathEffect.dashPathEffect(
                    floatArrayOf(4.dp.toPx(), 4.dp.toPx()),
                    0f
                )

                // Dashed horizontal gridlines at max and max/2
                drawLine(
                    color = outlineVariantColor,
                    start = Offset(0f, topY),
                    end = Offset(plotWidth, topY),
                    strokeWidth = 1.dp.toPx(),
                    pathEffect = dashEffect
                )
                drawLine(
                    color = outlineVariantColor,
                    start = Offset(0f, midY),
                    end = Offset(plotWidth, midY),
                    strokeWidth = 1.dp.toPx(),
                    pathEffect = dashEffect
                )
                // Baseline gridline
                drawLine(
                    color = outlineVariantColor,
                    start = Offset(0f, baselineY),
                    end = Offset(plotWidth, baselineY),
                    strokeWidth = 1.dp.toPx()
                )

                // Right-aligned rate labels in gutter
                drawText(
                    textLayoutResult = maxTextLayout,
                    topLeft = Offset(size.width - maxTextLayout.size.width - rightPadding, topY - maxTextLayout.size.height / 2f)
                )
                drawText(
                    textLayoutResult = midTextLayout,
                    topLeft = Offset(size.width - midTextLayout.size.width - rightPadding, midY - midTextLayout.size.height / 2f)
                )

                // X labels: -N min and now
                val xStartLayout = textMeasurer.measure(xStartText, labelStyle)
                drawText(
                    textLayoutResult = xStartLayout,
                    topLeft = Offset(0f, baselineY + 4.dp.toPx())
                )
                val xEndLayout = textMeasurer.measure(xEndText, labelStyle)
                drawText(
                    textLayoutResult = xEndLayout,
                    topLeft = Offset(plotWidth - xEndLayout.size.width, baselineY + 4.dp.toPx())
                )

                if (data.isNotEmpty() && maxScale > 0f) {
                    val step = if (count > 1) plotWidth / (count - 1).toFloat() else 0f
                    val startIndex = count - data.size

                    val downPath = Path()
                    val downAreaPath = Path()
                    val upPath = Path()

                    val firstX = startIndex * step
                    val firstYDown = baselineY - (data[0].down / maxScale).coerceIn(0f, 1f) * chartPlotHeight
                    val firstYUp = baselineY - (data[0].up / maxScale).coerceIn(0f, 1f) * chartPlotHeight

                    downPath.moveTo(firstX, firstYDown)
                    downAreaPath.moveTo(firstX, baselineY)
                    downAreaPath.lineTo(firstX, firstYDown)
                    upPath.moveTo(firstX, firstYUp)

                    for (i in 1 until data.size) {
                        val pt = data[i]
                        val x = (startIndex + i) * step
                        val yDown = baselineY - (pt.down / maxScale).coerceIn(0f, 1f) * chartPlotHeight
                        val yUp = baselineY - (pt.up / maxScale).coerceIn(0f, 1f) * chartPlotHeight

                        downPath.lineTo(x, yDown)
                        downAreaPath.lineTo(x, yDown)
                        upPath.lineTo(x, yUp)
                    }

                    val lastX = (startIndex + data.size - 1) * step
                    downAreaPath.lineTo(lastX, baselineY)
                    downAreaPath.close()

                    // Download area fill
                    drawPath(
                        path = downAreaPath,
                        color = primaryColor.copy(alpha = 0.12f)
                    )

                    if (data.size == 1) {
                        drawCircle(primaryColor, radius = 2.dp.toPx(), center = Offset(firstX, firstYDown))
                        drawCircle(tertiaryColor, radius = 2.dp.toPx(), center = Offset(firstX, firstYUp))
                    } else {
                        // Download solid line
                        drawPath(
                            path = downPath,
                            color = primaryColor,
                            style = Stroke(
                                width = 2.5.dp.toPx(),
                                cap = StrokeCap.Round,
                                join = StrokeJoin.Round
                            )
                        )

                        // Upload dashed line
                        drawPath(
                            path = upPath,
                            color = tertiaryColor,
                            style = Stroke(
                                width = 2.dp.toPx(),
                                cap = StrokeCap.Round,
                                join = StrokeJoin.Round,
                                pathEffect = PathEffect.dashPathEffect(
                                    floatArrayOf(5.dp.toPx(), 4.dp.toPx()),
                                    0f
                                )
                            )
                        )
                    }
                }
            }
        }

        // Legend with drawn swatches
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(top = 8.dp),
            horizontalArrangement = Arrangement.spacedBy(20.dp),
            verticalAlignment = Alignment.CenterVertically
        ) {
            Row(
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(6.dp)
            ) {
                Canvas(modifier = Modifier.size(width = 20.dp, height = 4.dp)) {
                    val y = size.height / 2f
                    drawLine(
                        color = primaryColor,
                        start = Offset(0f, y),
                        end = Offset(size.width, y),
                        strokeWidth = 3.dp.toPx(),
                        cap = StrokeCap.Round
                    )
                }
                Text(
                    text = stringResource(R.string.detail_chart_legend_download),
                    style = MaterialTheme.typography.bodySmall,
                    color = onSurfaceVariantColor
                )
            }
            Row(
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(6.dp)
            ) {
                Canvas(modifier = Modifier.size(width = 20.dp, height = 4.dp)) {
                    val y = size.height / 2f
                    drawLine(
                        color = tertiaryColor,
                        start = Offset(0f, y),
                        end = Offset(size.width, y),
                        strokeWidth = 2.5.dp.toPx(),
                        pathEffect = PathEffect.dashPathEffect(
                            floatArrayOf(5.dp.toPx(), 3.dp.toPx()),
                            0f
                        ),
                        cap = StrokeCap.Round
                    )
                }
                Text(
                    text = stringResource(R.string.detail_chart_legend_upload),
                    style = MaterialTheme.typography.bodySmall,
                    color = onSurfaceVariantColor
                )
            }
        }
    }
}

@Preview(showBackground = true)
@Composable
private fun TrafficChartPreview() {
    NetWardenTheme {
        Column(modifier = Modifier.padding(16.dp)) {
            val points = (0..60).map { i ->
                RatePoint(
                    down = 500000f + 300000f * kotlin.math.sin(i / 5.0).toFloat(),
                    up = 50000f + 20000f * kotlin.math.cos(i / 3.0).toFloat()
                )
            }
            TrafficChart(
                points = points,
                rangeMinutes = 2
            )
        }
    }
}
