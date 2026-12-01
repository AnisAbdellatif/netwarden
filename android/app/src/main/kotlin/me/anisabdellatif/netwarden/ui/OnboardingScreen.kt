package me.anisabdellatif.netwarden.ui

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.ErrorOutline
import androidx.compose.material.icons.outlined.Lock
import androidx.compose.material.icons.outlined.MonitorHeart
import androidx.compose.material.icons.outlined.Shield
import androidx.compose.material3.Button
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.PathEffect
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.withTransform
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.tooling.preview.Preview
import androidx.compose.ui.unit.dp
import me.anisabdellatif.netwarden.R
import me.anisabdellatif.netwarden.ui.theme.NetWardenTheme
import kotlin.math.min

@Composable
fun OnboardingScreen(
    onContinue: () -> Unit,
    modifier: Modifier = Modifier
) {
    Scaffold(
        modifier = modifier
    ) { innerPadding ->
        Column(
            modifier = Modifier
                .fillMaxSize()
                .padding(innerPadding)
                .verticalScroll(rememberScrollState())
        ) {
            // Illustration panel
            Surface(
                modifier = Modifier
                    .fillMaxWidth()
                    .height(220.dp)
                    .padding(horizontal = 16.dp, vertical = 16.dp),
                shape = MaterialTheme.shapes.extraLarge,
                color = MaterialTheme.colorScheme.surfaceContainer
            ) {
                Box(
                    modifier = Modifier.fillMaxSize(),
                    contentAlignment = Alignment.Center
                ) {
                    OnboardingIllustration(
                        modifier = Modifier
                            .fillMaxSize()
                            .padding(16.dp)
                    )
                }
            }

            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(horizontal = 24.dp)
            ) {
                Text(
                    text = stringResource(R.string.onboarding_headline),
                    style = MaterialTheme.typography.headlineMedium,
                    fontWeight = FontWeight.Normal,
                    modifier = Modifier.padding(top = 8.dp, bottom = 20.dp)
                )

                OnboardingFeatureRow(
                    icon = Icons.Outlined.MonitorHeart,
                    title = stringResource(R.string.onboarding_section_how_it_works_title),
                    body = stringResource(R.string.onboarding_section_how_it_works_body),
                    tileColor = MaterialTheme.colorScheme.primaryContainer,
                    iconColor = MaterialTheme.colorScheme.onPrimaryContainer
                )

                Spacer(modifier = Modifier.height(20.dp))

                OnboardingFeatureRow(
                    icon = Icons.Outlined.Shield,
                    title = stringResource(R.string.onboarding_section_privacy_title),
                    body = stringResource(R.string.onboarding_section_privacy_body),
                    tileColor = MaterialTheme.colorScheme.primaryContainer,
                    iconColor = MaterialTheme.colorScheme.onPrimaryContainer
                )

                Spacer(modifier = Modifier.height(20.dp))

                OnboardingFeatureRow(
                    icon = Icons.Outlined.ErrorOutline,
                    title = stringResource(R.string.onboarding_section_single_vpn_title),
                    body = stringResource(R.string.onboarding_section_single_vpn_body),
                    tileColor = MaterialTheme.colorScheme.tertiaryContainer,
                    iconColor = MaterialTheme.colorScheme.onTertiaryContainer
                )

                Spacer(modifier = Modifier.height(20.dp))

                OnboardingFeatureRow(
                    icon = Icons.Outlined.Lock,
                    title = stringResource(R.string.onboarding_section_permissions_title),
                    body = stringResource(R.string.onboarding_section_permissions_body),
                    tileColor = MaterialTheme.colorScheme.tertiaryContainer,
                    iconColor = MaterialTheme.colorScheme.onTertiaryContainer
                )

                Spacer(modifier = Modifier.height(24.dp))

                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(bottom = 32.dp),
                    horizontalArrangement = Arrangement.End
                ) {
                    Button(
                        onClick = onContinue,
                        shape = RoundedCornerShape(24.dp)
                    ) {
                        Text(
                            text = stringResource(R.string.onboarding_continue),
                            style = MaterialTheme.typography.labelLarge,
                            fontWeight = FontWeight.SemiBold,
                            modifier = Modifier.padding(horizontal = 8.dp, vertical = 4.dp)
                        )
                    }
                }
            }
        }
    }
}

@Composable
private fun OnboardingIllustration(modifier: Modifier = Modifier) {
    val phoneFill = MaterialTheme.colorScheme.surface
    val phoneStroke = MaterialTheme.colorScheme.outline
    val app1Color = MaterialTheme.colorScheme.secondaryContainer
    val app2Color = MaterialTheme.colorScheme.tertiaryContainer
    val app3Color = MaterialTheme.colorScheme.primaryContainer
    val app4Color = MaterialTheme.colorScheme.errorContainer
    val primaryColor = MaterialTheme.colorScheme.primary
    val onPrimaryColor = MaterialTheme.colorScheme.onPrimary
    val errorColor = MaterialTheme.colorScheme.error

    Canvas(modifier = modifier) {
        val targetWidth = 300f
        val targetHeight = 180f
        val scale = min(size.width / targetWidth, size.height / targetHeight)
        val dx = (size.width - targetWidth * scale) / 2f
        val dy = (size.height - targetHeight * scale) / 2f

        withTransform({
            translate(left = dx, top = dy)
            scale(scaleX = scale, scaleY = scale, pivot = Offset.Zero)
        }) {
            // Phone outline
            drawRoundRect(
                color = phoneFill,
                topLeft = Offset(105f, 10f),
                size = Size(90f, 160f),
                cornerRadius = CornerRadius(16f, 16f)
            )
            drawRoundRect(
                color = phoneStroke,
                topLeft = Offset(105f, 10f),
                size = Size(90f, 160f),
                cornerRadius = CornerRadius(16f, 16f),
                style = Stroke(width = 2f)
            )

            // Four app rects
            drawRoundRect(
                color = app1Color,
                topLeft = Offset(120f, 30f),
                size = Size(20f, 20f),
                cornerRadius = CornerRadius(6f, 6f)
            )
            drawRoundRect(
                color = app2Color,
                topLeft = Offset(120f, 62f),
                size = Size(20f, 20f),
                cornerRadius = CornerRadius(6f, 6f)
            )
            drawRoundRect(
                color = app3Color,
                topLeft = Offset(120f, 94f),
                size = Size(20f, 20f),
                cornerRadius = CornerRadius(6f, 6f)
            )
            drawRoundRect(
                color = app4Color,
                topLeft = Offset(120f, 126f),
                size = Size(20f, 20f),
                cornerRadius = CornerRadius(6f, 6f)
            )

            // Curved lines into shield
            val linesPath = Path().apply {
                moveTo(140f, 40f)
                cubicTo(155f, 40f, 155f, 88f, 166f, 88f)

                moveTo(140f, 72f)
                lineTo(166f, 72f)

                moveTo(140f, 104f)
                cubicTo(155f, 104f, 155f, 88f, 166f, 88f)

                moveTo(140f, 136f)
                cubicTo(152f, 136f, 150f, 112f, 158f, 102f)
            }
            drawPath(
                path = linesPath,
                color = primaryColor,
                style = Stroke(width = 2f, cap = StrokeCap.Round)
            )

            // Blocked short stroke
            drawLine(
                color = errorColor,
                start = Offset(150f, 128f),
                end = Offset(162f, 140f),
                strokeWidth = 2.5f,
                cap = StrokeCap.Round
            )

            // Shield
            val shieldPath = Path().apply {
                moveTo(176f, 70f)
                relativeLineTo(12f, 5f)
                relativeLineTo(0f, 9f)
                relativeCubicTo(0f, 8f, -5f, 14f, -12f, 17f)
                relativeCubicTo(-7f, -3f, -12f, -9f, -12f, -17f)
                relativeLineTo(0f, -9f)
                close()
            }
            drawPath(
                path = shieldPath,
                color = primaryColor
            )

            // Checkmark in shield
            val checkmarkPath = Path().apply {
                moveTo(171f, 85f)
                lineTo(175f, 89f)
                lineTo(182f, 82f)
            }
            drawPath(
                path = checkmarkPath,
                color = onPrimaryColor,
                style = Stroke(width = 2f, cap = StrokeCap.Round, join = StrokeJoin.Round)
            )

            // Dashed line from shield to globe
            drawLine(
                color = primaryColor,
                start = Offset(195f, 88f),
                end = Offset(248f, 88f),
                strokeWidth = 2f,
                pathEffect = PathEffect.dashPathEffect(floatArrayOf(4f, 4f), 0f)
            )

            // Globe
            drawCircle(
                color = primaryColor,
                radius = 10f,
                center = Offset(258f, 88f),
                style = Stroke(width = 2f)
            )
            drawLine(
                color = primaryColor,
                start = Offset(248f, 88f),
                end = Offset(268f, 88f),
                strokeWidth = 1.5f
            )
            val globeCurvedPath = Path().apply {
                moveTo(258f, 78f)
                cubicTo(253f, 84f, 253f, 92f, 258f, 98f)
                cubicTo(263f, 92f, 263f, 84f, 258f, 78f)
            }
            drawPath(
                path = globeCurvedPath,
                color = primaryColor,
                style = Stroke(width = 1.5f)
            )
        }
    }
}

@Composable
private fun OnboardingFeatureRow(
    icon: ImageVector,
    title: String,
    body: String,
    tileColor: Color,
    iconColor: Color,
    modifier: Modifier = Modifier
) {
    Row(
        modifier = modifier.fillMaxWidth(),
        verticalAlignment = Alignment.Top
    ) {
        Box(
            modifier = Modifier
                .size(40.dp)
                .clip(RoundedCornerShape(12.dp))
                .background(tileColor),
            contentAlignment = Alignment.Center
        ) {
            Icon(
                imageVector = icon,
                contentDescription = null,
                tint = iconColor,
                modifier = Modifier.size(24.dp)
            )
        }
        Spacer(modifier = Modifier.width(16.dp))
        Column(modifier = Modifier.weight(1f)) {
            Text(
                text = title,
                style = MaterialTheme.typography.titleMedium,
                fontWeight = FontWeight.Medium
            )
            Spacer(modifier = Modifier.height(2.dp))
            Text(
                text = body,
                style = MaterialTheme.typography.bodyMedium,
                color = MaterialTheme.colorScheme.onSurfaceVariant
            )
        }
    }
}

@Preview(showBackground = true)
@Composable
private fun OnboardingScreenPreview() {
    NetWardenTheme {
        OnboardingScreen(onContinue = {})
    }
}
