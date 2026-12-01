package me.anisabdellatif.netwarden.ui.components

import android.content.pm.PackageManager
import android.util.LruCache
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.ChevronRight
import androidx.compose.material.icons.outlined.Block
import androidx.compose.material.icons.outlined.Info
import androidx.compose.material.icons.outlined.Speed
import androidx.compose.material3.Icon
import androidx.compose.material3.ListItem
import androidx.compose.material3.ListItemDefaults
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.PathEffect
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.tooling.preview.Preview
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.core.graphics.drawable.toBitmap
import me.anisabdellatif.netwarden.ui.theme.NetWardenTheme

val TabularNumbers: TextStyle = TextStyle(fontFeatureSettings = "tnum")

private data class AppIconKey(val packageName: String, val sizePx: Int)

internal object AppIconCache {
    private val cache = LruCache<AppIconKey, ImageBitmap>(128)

    fun get(packageName: String, sizePx: Int, packageManager: PackageManager): ImageBitmap? {
        val key = AppIconKey(packageName, sizePx)
        synchronized(cache) {
            cache.get(key)?.let { return it }
        }
        val bitmap = try {
            packageManager.getApplicationIcon(packageName)
                .toBitmap(sizePx, sizePx)
                .asImageBitmap()
        } catch (_: Exception) {
            null
        }
        if (bitmap != null) {
            synchronized(cache) {
                cache.put(key, bitmap)
            }
        }
        return bitmap
    }
}

@Composable
fun AppIcon(
    packageName: String?,
    name: String,
    size: Dp = 40.dp,
    modifier: Modifier = Modifier
) {
    val context = LocalContext.current
    val density = LocalDensity.current
    val sizePx = remember(size, density) { with(density) { size.roundToPx() } }
    val icon = remember(packageName, sizePx) {
        if (packageName != null) {
            AppIconCache.get(packageName, sizePx, context.packageManager)
        } else {
            null
        }
    }

    val cornerRadius = size * 0.3f
    val shape = RoundedCornerShape(cornerRadius)

    if (icon != null) {
        Image(
            bitmap = icon,
            contentDescription = null,
            modifier = modifier
                .size(size)
                .clip(shape)
        )
    } else {
        val monogram = name.firstOrNull { !it.isWhitespace() }?.uppercase() ?: "?"
        val colorIndex = (name.hashCode() and 0x7FFFFFFF) % 5
        val colorScheme = MaterialTheme.colorScheme
        val (containerColor, contentColor) = when (colorIndex) {
            0 -> colorScheme.primaryContainer to colorScheme.onPrimaryContainer
            1 -> colorScheme.secondaryContainer to colorScheme.onSecondaryContainer
            2 -> colorScheme.tertiaryContainer to colorScheme.onTertiaryContainer
            3 -> colorScheme.errorContainer to colorScheme.onErrorContainer
            else -> colorScheme.surfaceContainerHighest to colorScheme.onSurfaceVariant
        }

        Box(
            modifier = modifier
                .size(size)
                .clip(shape)
                .background(containerColor),
            contentAlignment = Alignment.Center
        ) {
            Text(
                text = monogram,
                style = MaterialTheme.typography.titleMedium,
                color = contentColor
            )
        }
    }
}

enum class BadgeTone { Blocked, Limited, Paused }

@Composable
fun RuleBadge(
    text: String,
    tone: BadgeTone,
    icon: ImageVector? = null,
    modifier: Modifier = Modifier
) {
    val colorScheme = MaterialTheme.colorScheme
    val (containerColor, contentColor) = when (tone) {
        BadgeTone.Blocked -> colorScheme.errorContainer to colorScheme.onErrorContainer
        BadgeTone.Limited -> colorScheme.secondaryContainer to colorScheme.onSecondaryContainer
        BadgeTone.Paused -> Color.Transparent to colorScheme.onSurfaceVariant
    }

    val outlineColor = colorScheme.outline
    val borderModifier = if (tone == BadgeTone.Paused) {
        Modifier.drawBehind {
            val strokeWidth = 1.dp.toPx()
            val radius = 8.dp.toPx()
            drawRoundRect(
                color = outlineColor,
                topLeft = Offset(strokeWidth / 2, strokeWidth / 2),
                size = Size(size.width - strokeWidth, size.height - strokeWidth),
                cornerRadius = CornerRadius(radius, radius),
                style = Stroke(
                    width = strokeWidth,
                    pathEffect = PathEffect.dashPathEffect(floatArrayOf(4.dp.toPx(), 3.dp.toPx()), 0f)
                )
            )
        }
    } else {
        Modifier
    }

    Box(
        modifier = modifier
            .heightIn(min = 24.dp)
            .clip(MaterialTheme.shapes.small)
            .background(containerColor)
            .then(borderModifier)
            .padding(horizontal = 8.dp),
        contentAlignment = Alignment.Center
    ) {
        Row(
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.Center
        ) {
            if (icon != null) {
                Icon(
                    imageVector = icon,
                    contentDescription = null,
                    tint = contentColor,
                    modifier = Modifier.size(14.dp)
                )
                Spacer(modifier = Modifier.width(4.dp))
            }
            Text(
                text = text,
                style = MaterialTheme.typography.labelMedium,
                color = contentColor,
                maxLines = 1,
                softWrap = false
            )
        }
    }
}

@Composable
fun SectionHeader(
    text: String,
    modifier: Modifier = Modifier,
    trailing: @Composable (() -> Unit)? = null
) {
    Row(
        modifier = modifier
            .fillMaxWidth()
            .padding(horizontal = 16.dp, vertical = 8.dp),
        horizontalArrangement = Arrangement.SpaceBetween,
        verticalAlignment = Alignment.CenterVertically
    ) {
        Text(
            text = text,
            style = MaterialTheme.typography.titleSmall,
            color = MaterialTheme.colorScheme.primary,
            modifier = Modifier.weight(1f, fill = false).padding(end = 8.dp)
        )
        // Weighted so both sides wrap by word instead of colliding at large font scales.
        if (trailing != null) {
            Box(modifier = Modifier.weight(1f, fill = false), contentAlignment = Alignment.CenterEnd) {
                trailing()
            }
        }
    }
}

@Composable
fun RateValue(
    rate: String,
    numberStyle: TextStyle,
    unitStyle: TextStyle,
    prefix: String = "",
    modifier: Modifier = Modifier
) {
    val lastSpace = rate.lastIndexOf(' ')
    val (number, unit) = if (lastSpace != -1) {
        rate.substring(0, lastSpace) to rate.substring(lastSpace + 1)
    } else {
        rate to ""
    }
    Text(
        text = buildAnnotatedString {
            if (prefix.isNotEmpty()) {
                withStyle(numberStyle.merge(TabularNumbers).toSpanStyle()) {
                    append(prefix)
                }
            }
            withStyle(numberStyle.merge(TabularNumbers).toSpanStyle()) {
                append(number)
            }
            if (unit.isNotEmpty()) {
                append(" ")
                withStyle(unitStyle.merge(TabularNumbers).toSpanStyle()) {
                    append(unit)
                }
            }
        },
        modifier = modifier
    )
}

@Composable
fun NoticeCard(
    text: AnnotatedString,
    icon: ImageVector,
    actionLabel: String?,
    onAction: () -> Unit,
    modifier: Modifier = Modifier
) {
    Surface(
        modifier = modifier.fillMaxWidth(),
        shape = MaterialTheme.shapes.large,
        color = MaterialTheme.colorScheme.tertiaryContainer,
        contentColor = MaterialTheme.colorScheme.onTertiaryContainer
    ) {
        Row(
            modifier = Modifier.padding(16.dp),
            verticalAlignment = Alignment.Top
        ) {
            Icon(
                imageVector = icon,
                contentDescription = null,
                modifier = Modifier.size(24.dp)
            )
            Spacer(modifier = Modifier.width(12.dp))
            Column(modifier = Modifier.weight(1f)) {
                Text(
                    text = text,
                    style = MaterialTheme.typography.bodyMedium,
                    color = MaterialTheme.colorScheme.onTertiaryContainer
                )
                if (actionLabel != null) {
                    Spacer(modifier = Modifier.height(4.dp))
                    TextButton(
                        onClick = onAction,
                        contentPadding = PaddingValues(0.dp)
                    ) {
                        Text(
                            text = actionLabel,
                            style = MaterialTheme.typography.labelLarge,
                            color = MaterialTheme.colorScheme.primary
                        )
                    }
                }
            }
        }
    }
}

@Composable
fun NoticeCard(
    text: String,
    icon: ImageVector,
    actionLabel: String?,
    onAction: () -> Unit,
    modifier: Modifier = Modifier
) = NoticeCard(
    text = AnnotatedString(text),
    icon = icon,
    actionLabel = actionLabel,
    onAction = onAction,
    modifier = modifier
)

@Composable
fun ToggleRow(
    title: String,
    checked: Boolean,
    onCheckedChange: (Boolean) -> Unit,
    modifier: Modifier = Modifier,
    subtitle: AnnotatedString? = null,
    leading: ImageVector? = null
) {
    ListItem(
        headlineContent = {
            Text(
                text = title,
                style = MaterialTheme.typography.titleMedium
            )
        },
        supportingContent = subtitle?.let {
            {
                Text(
                    text = it,
                    style = MaterialTheme.typography.bodyMedium,
                    color = MaterialTheme.colorScheme.onSurfaceVariant
                )
            }
        },
        leadingContent = leading?.let {
            {
                Icon(
                    imageVector = it,
                    contentDescription = null,
                    tint = MaterialTheme.colorScheme.onSurfaceVariant
                )
            }
        },
        trailingContent = {
            Switch(
                checked = checked,
                onCheckedChange = null
            )
        },
        colors = ListItemDefaults.colors(
            containerColor = Color.Transparent
        ),
        modifier = modifier
            .fillMaxWidth()
            .toggleable(
                value = checked,
                role = Role.Switch,
                onValueChange = onCheckedChange
            )
    )
}

@Composable
fun ToggleRow(
    title: String,
    checked: Boolean,
    onCheckedChange: (Boolean) -> Unit,
    modifier: Modifier = Modifier,
    subtitle: String?,
    leading: ImageVector? = null
) = ToggleRow(
    title = title,
    checked = checked,
    onCheckedChange = onCheckedChange,
    modifier = modifier,
    subtitle = subtitle?.let { AnnotatedString(it) },
    leading = leading
)

@Composable
fun LinkRow(
    title: String,
    subtitle: String?,
    onClick: () -> Unit,
    modifier: Modifier = Modifier
) {
    ListItem(
        headlineContent = {
            Text(
                text = title,
                style = MaterialTheme.typography.titleMedium
            )
        },
        supportingContent = subtitle?.let {
            {
                Text(
                    text = it,
                    style = MaterialTheme.typography.bodyMedium,
                    color = MaterialTheme.colorScheme.onSurfaceVariant
                )
            }
        },
        trailingContent = {
            Icon(
                imageVector = Icons.Filled.ChevronRight,
                contentDescription = null,
                tint = MaterialTheme.colorScheme.onSurfaceVariant
            )
        },
        colors = ListItemDefaults.colors(
            containerColor = Color.Transparent
        ),
        modifier = modifier
            .fillMaxWidth()
            .clickable(onClick = onClick)
    )
}

@Preview(showBackground = true)
@Composable
private fun ComponentsPreview() {
    NetWardenTheme {
        Column(modifier = Modifier.padding(16.dp)) {
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                AppIcon(packageName = null, name = "Firefox", size = 40.dp)
                AppIcon(packageName = null, name = "Chrome", size = 40.dp)
                AppIcon(packageName = null, name = "NetWarden", size = 40.dp)
                AppIcon(packageName = null, name = "Video player", size = 40.dp)
                AppIcon(packageName = null, name = "Settings", size = 40.dp)
            }

            Spacer(modifier = Modifier.height(16.dp))

            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                RuleBadge(text = "Blocked", tone = BadgeTone.Blocked, icon = Icons.Outlined.Block)
                RuleBadge(text = "Limited", tone = BadgeTone.Limited, icon = Icons.Outlined.Speed)
                RuleBadge(text = "Limit paused", tone = BadgeTone.Paused, icon = Icons.Outlined.Speed)
            }

            Spacer(modifier = Modifier.height(16.dp))

            SectionHeader(text = "Live · 12 apps") {
                Text("Trailing action", style = MaterialTheme.typography.labelMedium)
            }

            Spacer(modifier = Modifier.height(8.dp))

            RateValue(
                rate = "3.42 MB/s",
                numberStyle = MaterialTheme.typography.headlineMedium,
                unitStyle = MaterialTheme.typography.titleSmall,
                prefix = "↓ "
            )

            Spacer(modifier = Modifier.height(16.dp))

            NoticeCard(
                text = "The global Limiter is off. These limits are saved but not applied.",
                icon = Icons.Outlined.Info,
                actionLabel = "Turn on Limiter",
                onAction = {}
            )

            Spacer(modifier = Modifier.height(16.dp))

            ToggleRow(
                title = "Blocker",
                subtitle = "3 block rules · applied",
                checked = true,
                onCheckedChange = {},
                leading = Icons.Outlined.Block
            )

            Spacer(modifier = Modifier.height(8.dp))

            LinkRow(
                title = "How NetWarden works",
                subtitle = "Tap to view onboarding guide",
                onClick = {}
            )
        }
    }
}
