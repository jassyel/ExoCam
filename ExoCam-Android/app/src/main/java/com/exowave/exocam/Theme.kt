package com.exowave.exocam

import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.Font
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight

object ExoColors {
    val BgVoid = Color(0xFF000000)
    val BgPanel = Color(0xFF0B0D11)
    val BgSurface = Color(0xFF12151B)
    val BgElevated = Color(0xFF1A1E26)
    val BorderSubtle = Color(0xFF222731)
    val BorderStrong = Color(0xFF343C4A)
    val TextPrimary = Color(0xFFEEF1F6)
    val TextSecondary = Color(0xFFAEB6C4)
    val TextMuted = Color(0xFF767E8E)
    val AccentCyan = Color(0xFF22D3EE)
    val AccentPink = Color(0xFFEC4899)
    val AccentEmerald = Color(0xFF10B981)
    val AccentRed = Color(0xFFEF4444)
}

val OutfitFamily = FontFamily(
    Font(R.font.outfit_regular, FontWeight.Normal),
    Font(R.font.outfit_bold, FontWeight.Bold),
    Font(R.font.outfit_extrabold, FontWeight.ExtraBold),
)
