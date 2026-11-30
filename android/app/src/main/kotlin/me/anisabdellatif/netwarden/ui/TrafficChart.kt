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
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import me.anisabdellatif.netwarden.R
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
    val baselineColor = MaterialTheme.colorScheme.outlineVariant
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
                .height(120.dp)
        ) {
            Canvas(modifier = Modifier.fillMaxSize()) {
                val baselineY = size.height - 2.dp.toPx()
                drawLine(
                    color = baselineColor,
                    start = Offset(0f, baselineY),
                    end = Offset(size.width, baselineY),
                    strokeWidth = 1.dp.toPx()
                )

                if (data.isNotEmpty() && max > 0f) {
                    val step = size.width / (count - 1).toFloat()
                    val startIndex = count - data.size
                    val chartHeight = size.height - 16.dp.toPx()

                    val downPath = Path()
                    val upPath = Path()

                    data.forEachIndexed { i, pt ->
                        val x = (startIndex + i) * step
                        val yDown = baselineY - (pt.down / maxScale).coerceIn(0f, 1f) * chartHeight
                        val yUp = baselineY - (pt.up / maxScale).coerceIn(0f, 1f) * chartHeight
                        if (i == 0) {
                            downPath.moveTo(x, yDown)
                            upPath.moveTo(x, yUp)
                        } else {
                            downPath.lineTo(x, yDown)
                            upPath.lineTo(x, yUp)
                        }
                    }

                    if (data.size == 1) {
                        val x = startIndex * step
                        val yDown = baselineY - (data[0].down / maxScale).coerceIn(0f, 1f) * chartHeight
                        val yUp = baselineY - (data[0].up / maxScale).coerceIn(0f, 1f) * chartHeight
                        drawCircle(tertiaryColor, radius = 2.dp.toPx(), center = Offset(x, yUp))
                        drawCircle(primaryColor, radius = 2.dp.toPx(), center = Offset(x, yDown))
                    } else {
                        drawPath(
                            upPath,
                            color = tertiaryColor,
                            style = Stroke(
                                width = 2.dp.toPx(),
                                cap = StrokeCap.Round,
                                join = StrokeJoin.Round
                            )
                        )
                        drawPath(
                            downPath,
                            color = primaryColor,
                            style = Stroke(
                                width = 2.dp.toPx(),
                                cap = StrokeCap.Round,
                                join = StrokeJoin.Round
                            )
                        )
                    }
                }
            }

            Text(
                text = formatRate(maxScale.toDouble()),
                style = MaterialTheme.typography.labelSmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
                modifier = Modifier
                    .align(Alignment.TopStart)
                    .padding(4.dp)
            )
        }

        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(top = 4.dp),
            horizontalArrangement = Arrangement.spacedBy(16.dp, Alignment.CenterHorizontally),
            verticalAlignment = Alignment.CenterVertically
        ) {
            Text(
                text = stringResource(R.string.chart_legend_download),
                style = MaterialTheme.typography.labelSmall,
                color = primaryColor
            )
            Text(
                text = stringResource(R.string.chart_legend_upload),
                style = MaterialTheme.typography.labelSmall,
                color = tertiaryColor
            )
        }
    }
}
