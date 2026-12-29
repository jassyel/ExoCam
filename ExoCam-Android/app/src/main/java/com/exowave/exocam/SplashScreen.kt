package com.exowave.exocam

import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.lerp
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp

@Composable
fun ExoSplashScreen(progress: Float) {
    val infinite = rememberInfiniteTransition(label = "x_ribbon")
    val phase by infinite.animateFloat(
        initialValue = 0f,
        targetValue = 1f,
        animationSpec = infiniteRepeatable(tween(2400, easing = LinearEasing)),
        label = "phase",
    )

    Box(
        modifier = Modifier
            .fillMaxSize()
            .background(Brush.verticalGradient(listOf(Color(0xFF07080C), Color(0xFF040508))))
    ) {
        // Subtle 12-vertex Giant ExoWave X
        Canvas(modifier = Modifier.fillMaxSize()) {
            val h = size.height * 0.56f
            val w = h * 0.72f
            val cx = size.width * 0.62f
            val cy = size.height * 0.44f
            val x0 = cx - w / 2f
            val x1 = cx + w / 2f
            val y0 = cy - h / 2f
            val y1 = cy + h / 2f
            val a = w * 0.275f
            val notchDy = h * (0.5f * w - a) / (w - a).coerceAtLeast(1f)

            val pts = listOf(
                Offset(x0, y0), Offset(x0 + a, y0), Offset(cx, y0 + notchDy),
                Offset(x1 - a, y0), Offset(x1, y0), Offset(cx + 0.5f * a, cy),
                Offset(x1, y1), Offset(x1 - a, y1), Offset(cx, y1 - notchDy),
                Offset(x0 + a, y1), Offset(x0, y1), Offset(cx - 0.5f * a, cy),
            )
            val path = Path().apply {
                moveTo(pts[0].x, pts[0].y)
                for (i in 1 until pts.size) lineTo(pts[i].x, pts[i].y)
                close()
            }
            drawPath(path, color = Color(0x16736EAF))
            val ribbonColor = lerp(ExoColors.AccentCyan, ExoColors.AccentPink, phase)
            drawPath(
                path,
                color = ribbonColor.copy(alpha = 0.28f),
                style = Stroke(width = 2.5f),
            )
        }

        Column(
            modifier = Modifier
                .align(Alignment.CenterStart)
                .padding(horizontal = 36.dp),
            verticalArrangement = Arrangement.Center,
        ) {
            Text(
                text = "EXOCAM",
                color = ExoColors.TextPrimary,
                fontFamily = OutfitFamily,
                fontWeight = FontWeight.ExtraBold,
                fontSize = 44.sp,
                letterSpacing = 2.sp,
            )
            Text(
                text = "WIRELESS CAMERA • 60FPS",
                color = ExoColors.AccentCyan,
                fontFamily = OutfitFamily,
                fontWeight = FontWeight.Bold,
                fontSize = 11.sp,
                letterSpacing = 1.5.sp,
            )
            Spacer(modifier = Modifier.height(28.dp))
            Box(
                modifier = Modifier
                    .width(220.dp)
                    .height(4.dp)
                    .clip(RoundedCornerShape(2.dp))
                    .background(Color(0xFF1C202A))
            ) {
                Box(
                    modifier = Modifier
                        .fillMaxWidth(progress.coerceIn(0.02f, 1f))
                        .height(4.dp)
                        .background(
                            Brush.horizontalGradient(
                                listOf(ExoColors.AccentCyan, ExoColors.AccentPink)
                            )
                        )
                )
            }
            Spacer(modifier = Modifier.height(10.dp))
            Text(
                text = "Inicializando Camera2 + MediaCodec...",
                color = ExoColors.TextMuted,
                fontFamily = OutfitFamily,
                fontSize = 12.sp,
            )
        }
    }
}
