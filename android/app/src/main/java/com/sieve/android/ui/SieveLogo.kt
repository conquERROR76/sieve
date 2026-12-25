package com.sieve.android.ui

import androidx.compose.foundation.Canvas
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.drawscope.Stroke
import com.sieve.android.ui.theme.BykyoGold
import com.sieve.android.ui.theme.SieveGreen

/**
 * Exact Compose Canvas rendering of the PC Sieve "Kalkan Elek" SVG logo (viewBox 0 0 100 100).
 */
@Composable
fun SieveKalkanLogo(
    modifier: Modifier = Modifier,
    active: Boolean = false,
    rimColor: Color = if (active) SieveGreen else BykyoGold,
    fillColor: Color = Color(0xFF09090B),
) {
    Canvas(modifier = modifier) {
        val sx = size.width / 100f
        val sy = size.height / 100f
        val s = minOf(sx, sy)

        val shield = Path().apply {
            moveTo(50f * s, 8f * s)
            lineTo(88f * s, 18f * s)
            lineTo(86f * s, 45f * s)
            cubicTo(86f * s, 68f * s, 70f * s, 84f * s, 50f * s, 93f * s)
            cubicTo(30f * s, 84f * s, 14f * s, 68f * s, 14f * s, 45f * s)
            lineTo(12f * s, 18f * s)
            close()
        }

        drawPath(path = shield, color = fillColor)
        drawPath(
            path = shield,
            color = rimColor,
            style = Stroke(width = 6.5f * s, join = StrokeJoin.Round)
        )

        // 3 rounded sieve bars
        drawLine(
            color = Color.White,
            start = Offset(27f * s, 33f * s),
            end = Offset(73f * s, 33f * s),
            strokeWidth = 8.5f * s,
            cap = StrokeCap.Round
        )
        drawLine(
            color = Color(0xFFD4D4D8),
            start = Offset(34f * s, 47f * s),
            end = Offset(66f * s, 47f * s),
            strokeWidth = 8.5f * s,
            cap = StrokeCap.Round
        )
        drawLine(
            color = Color(0xFFA1A1AA),
            start = Offset(41f * s, 61f * s),
            end = Offset(59f * s, 61f * s),
            strokeWidth = 8.5f * s,
            cap = StrokeCap.Round
        )

        // Bottom filtered drop dot
        drawCircle(
            color = rimColor,
            radius = 5.5f * s,
            center = Offset(50f * s, 76f * s)
        )
    }
}
