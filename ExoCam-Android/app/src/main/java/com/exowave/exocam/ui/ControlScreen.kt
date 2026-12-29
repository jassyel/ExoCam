package com.exowave.exocam.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.*
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.exowave.exocam.ExoColors
import com.exowave.exocam.OutfitFamily

data class ControlUiState(
    val host: String,
    val port: String,
    val autoFound: Boolean,
    val isValidHost: Boolean,
    val isValidPort: Boolean,
    val isLive: Boolean,
    val is4K: Boolean,
    val targetFps: Int,
    val useHevc: Boolean,
    val useBack: Boolean,
    val torchOn: Boolean,
    val dimScreen: Boolean,
    val status: String,
)

@Composable
fun ExoControlScreen(
    state: ControlUiState,
    onHostChange: (String) -> Unit,
    onPortChange: (String) -> Unit,
    onToggle4K: (Boolean) -> Unit,
    onSelectFps: (Int) -> Unit,
    onToggleHevc: (Boolean) -> Unit,
    onSelectBack: (Boolean) -> Unit,
    onToggleTorch: () -> Unit,
    onToggleDim: (Boolean) -> Unit,
    onStartStop: () -> Unit,
) {
    val canStart = state.isLive || (state.isValidHost && state.isValidPort)

    Column(
        modifier = Modifier
            .fillMaxSize()
            .background(ExoColors.BgVoid)
            .statusBarsPadding()
            .navigationBarsPadding()
            .padding(horizontal = 20.dp, vertical = 14.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        // Header
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text(
                "EXOCAM",
                color = ExoColors.TextPrimary,
                fontFamily = OutfitFamily,
                fontWeight = FontWeight.ExtraBold,
                fontSize = 24.sp,
                letterSpacing = 1.sp,
            )
            ExoStatusBadge(isLive = state.isLive)
        }

        // 1. Destino PC
        ExoCard {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text(
                    "DESTINO PC",
                    color = ExoColors.AccentCyan,
                    fontFamily = OutfitFamily,
                    fontWeight = FontWeight.Bold,
                    fontSize = 10.sp,
                    letterSpacing = 1.sp,
                )
                if (state.autoFound) {
                    Text(
                        "Auto-sync",
                        color = ExoColors.AccentEmerald,
                        fontFamily = OutfitFamily,
                        fontWeight = FontWeight.Bold,
                        fontSize = 10.sp,
                    )
                }
            }
            val fieldColors = OutlinedTextFieldDefaults.colors(
                focusedBorderColor = ExoColors.AccentCyan,
                unfocusedBorderColor = ExoColors.BorderSubtle,
                errorBorderColor = ExoColors.AccentRed,
                focusedTextColor = ExoColors.TextPrimary,
                unfocusedTextColor = ExoColors.TextPrimary,
                errorTextColor = ExoColors.TextPrimary,
                focusedLabelColor = ExoColors.AccentCyan,
                unfocusedLabelColor = ExoColors.TextMuted,
                errorLabelColor = ExoColors.AccentRed,
                cursorColor = ExoColors.AccentCyan,
                errorCursorColor = ExoColors.AccentCyan,
            )
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                OutlinedTextField(
                    value = state.host,
                    onValueChange = onHostChange,
                    label = { Text("IP", fontFamily = OutfitFamily) },
                    singleLine = true,
                    enabled = !state.isLive,
                    isError = !state.isValidHost,
                    modifier = Modifier.weight(1f),
                    colors = fieldColors,
                )
                OutlinedTextField(
                    value = state.port,
                    onValueChange = onPortChange,
                    label = { Text("Puerto", fontFamily = OutfitFamily) },
                    singleLine = true,
                    enabled = !state.isLive,
                    isError = !state.isValidPort,
                    modifier = Modifier.width(92.dp),
                    colors = fieldColors,
                )
            }
            if (!state.isValidHost || !state.isValidPort) {
                Text(
                    "IP o puerto inválido (ej. 192.168.137.1 : 9000)",
                    color = ExoColors.AccentRed,
                    fontFamily = OutfitFamily,
                    fontSize = 11.sp,
                )
            }
        }

        // 2. Video (Resolución • FPS • Códec)
        ExoCard {
            Text(
                "VIDEO",
                color = ExoColors.AccentPink,
                fontFamily = OutfitFamily,
                fontWeight = FontWeight.Bold,
                fontSize = 10.sp,
                letterSpacing = 1.sp,
            )
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                ExoChip("1080p", !state.is4K, ExoColors.AccentCyan, !state.isLive, { onToggle4K(false) }, Modifier.weight(1f))
                ExoChip("4K", state.is4K, ExoColors.AccentCyan, !state.isLive, { onToggle4K(true) }, Modifier.weight(1f))
            }
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                ExoChip("30 fps", state.targetFps == 30, ExoColors.AccentEmerald, !state.isLive, { onSelectFps(30) }, Modifier.weight(1f))
                ExoChip("60 fps", state.targetFps == 60, ExoColors.AccentEmerald, !state.isLive, { onSelectFps(60) }, Modifier.weight(1f))
            }
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                ExoChip("H.264", !state.useHevc, ExoColors.AccentPink, !state.isLive, { onToggleHevc(false) }, Modifier.weight(1f))
                ExoChip("HEVC", state.useHevc, ExoColors.AccentPink, !state.isLive, { onToggleHevc(true) }, Modifier.weight(1f))
            }
        }

        // 3. Cámara
        ExoCard {
            Text(
                "CÁMARA",
                color = ExoColors.AccentEmerald,
                fontFamily = OutfitFamily,
                fontWeight = FontWeight.Bold,
                fontSize = 10.sp,
                letterSpacing = 1.sp,
            )
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                ExoChip("Trasera", state.useBack, ExoColors.AccentEmerald, !state.isLive, { onSelectBack(true) }, Modifier.weight(1f))
                ExoChip("Frontal", !state.useBack, ExoColors.AccentEmerald, !state.isLive, { onSelectBack(false) }, Modifier.weight(1f))
                ExoChip("Flash", state.torchOn, Color(0xFFFACC15), !state.isLive && state.useBack, onToggleTorch, Modifier.weight(1f))
            }
        }

        // 4. Energía
        ExoCard {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Column {
                    Text(
                        "Pantalla negra AMOLED",
                        color = ExoColors.TextPrimary,
                        fontFamily = OutfitFamily,
                        fontWeight = FontWeight.Bold,
                        fontSize = 13.sp,
                    )
                    Text(
                        "Toca la pantalla para despertar",
                        color = ExoColors.TextMuted,
                        fontFamily = OutfitFamily,
                        fontSize = 11.sp,
                    )
                }
                Switch(
                    checked = state.dimScreen,
                    onCheckedChange = onToggleDim,
                )
            }
        }

        Spacer(modifier = Modifier.weight(1f))

        Text(
            text = state.status,
            color = ExoColors.TextMuted,
            fontFamily = OutfitFamily,
            fontSize = 11.5.sp,
        )

        Button(
            enabled = canStart,
            onClick = onStartStop,
            modifier = Modifier
                .fillMaxWidth()
                .height(52.dp),
            shape = RoundedCornerShape(10.dp),
            colors = ButtonDefaults.buttonColors(
                containerColor = if (state.isLive) ExoColors.AccentRed else ExoColors.AccentCyan,
                contentColor = Color(0xFF0A0C10),
                disabledContainerColor = ExoColors.BgElevated,
                disabledContentColor = ExoColors.TextMuted,
            ),
        ) {
            Text(
                text = if (state.isLive) "DETENER" else "INICIAR TRANSMISIÓN",
                fontFamily = OutfitFamily,
                fontWeight = FontWeight.ExtraBold,
                fontSize = 14.sp,
                letterSpacing = 0.8.sp,
            )
        }
    }
}
