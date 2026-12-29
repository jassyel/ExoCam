package com.exowave.exocam

import android.Manifest
import android.content.Intent
import android.content.pm.PackageManager
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.view.WindowManager
import androidx.activity.ComponentActivity
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.compose.setContent
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.material3.Text
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.unit.sp
import androidx.core.content.ContextCompat
import com.exowave.exocam.ui.ControlUiState
import com.exowave.exocam.ui.ExoControlScreen
import kotlinx.coroutines.delay
import java.net.DatagramPacket
import java.net.DatagramSocket
import java.net.SocketTimeoutException

class MainActivity : ComponentActivity() {
    private lateinit var streamer: CameraStreamer

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        window.addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)

        setContent {
            val prefs = remember { getSharedPreferences("exocam_prefs", MODE_PRIVATE) }
            var showSplash by remember { mutableStateOf(true) }
            var splashProgress by remember { mutableFloatStateOf(0f) }
            var status by remember { mutableStateOf("Listo") }
            var isLive by remember { mutableStateOf(false) }

            var host by remember { mutableStateOf(prefs.getString("last_host", "192.168.137.1") ?: "192.168.137.1") }
            var port by remember { mutableStateOf(prefs.getString("last_port", "9000") ?: "9000") }
            var autoFound by remember { mutableStateOf(false) }
            var is4K by remember { mutableStateOf(false) }
            var targetFps by remember { mutableIntStateOf(60) }
            var useHevc by remember { mutableStateOf(false) }
            var useBack by remember { mutableStateOf(true) }
            var dimScreen by remember { mutableStateOf(false) }
            var torchOn by remember { mutableStateOf(false) }

            val isValidHost = remember(host) {
                val parts = host.trim().split(".")
                parts.size == 4 && parts.all { it.toIntOrNull()?.let { n -> n in 0..255 } == true }
            }
            val isValidPort = remember(port) {
                port.toIntOrNull()?.let { it in 1..65535 } == true
            }

            fun startStreamNow(
                target4K: Boolean = is4K,
                fpsValue: Int = targetFps,
                targetHevc: Boolean = useHevc,
                targetBack: Boolean = useBack,
                targetTorch: Boolean = torchOn,
            ) {
                val w = if (target4K) 3840 else 1920
                val h = if (target4K) 2160 else 1080
                val br = if (target4K) {
                    if (targetHevc) 14_000_000 else 18_000_000
                } else {
                    if (targetHevc) 6_000_000 else 8_000_000
                }
                ContextCompat.startForegroundService(
                    this@MainActivity,
                    Intent(this@MainActivity, ExoCamService::class.java),
                )
                streamer.start(
                    StreamConfig(
                        host = host.trim(),
                        port = port.toIntOrNull() ?: 9000,
                        width = w,
                        height = h,
                        fps = fpsValue,
                        bitrateBps = br,
                        useHevc = targetHevc,
                        useBackCamera = targetBack,
                        torchOn = targetTorch,
                    )
                )
            }

            val hasCamera = remember {
                mutableStateOf(
                    ContextCompat.checkSelfPermission(this, Manifest.permission.CAMERA) ==
                        PackageManager.PERMISSION_GRANTED
                )
            }
            val permLauncher = rememberLauncherForActivityResult(
                ActivityResultContracts.RequestPermission()
            ) { granted -> hasCamera.value = granted }

            LaunchedEffect(Unit) {
                streamer = CameraStreamer(
                    context = this@MainActivity,
                    onStatus = { msg, live ->
                        runOnUiThread {
                            status = msg
                            isLive = live
                        }
                    },
                    onRemoteCommand = { cmd ->
                        runOnUiThread {
                            var restart = false
                            when (cmd) {
                                "RES:1080" -> { is4K = false; restart = true }
                                "RES:4K" -> { is4K = true; restart = true }
                                "FPS:30" -> { targetFps = 30; restart = true }
                                "FPS:60" -> { targetFps = 60; restart = true }
                                "CODEC:H264" -> { useHevc = false; restart = true }
                                "CODEC:HEVC" -> { useHevc = true; restart = true }
                                "CAM:BACK" -> { useBack = true; restart = true }
                                "CAM:FRONT" -> { useBack = false; torchOn = false; restart = true }
                                "DIM:ON" -> { dimScreen = true }
                                "DIM:OFF" -> { dimScreen = false }
                                "TORCH:ON" -> { torchOn = true; restart = true }
                                "TORCH:OFF" -> { torchOn = false; restart = true }
                            }
                            if (restart && isLive) {
                                streamer.stop()
                                Handler(Looper.getMainLooper()).postDelayed({
                                    startStreamNow(is4K, targetFps, useHevc, useBack, torchOn)
                                }, 180)
                            }
                        }
                    },
                )
                for (i in 1..18) {
                    splashProgress = i / 18f
                    delay(70)
                }
                showSplash = false

                Thread({
                    try {
                        val sock = DatagramSocket(9002).apply {
                            reuseAddress = true
                            soTimeout = 2000
                        }
                        val buf = ByteArray(128)
                        val packet = DatagramPacket(buf, buf.size)
                        while (!isDestroyed) {
                            try {
                                sock.receive(packet)
                                val msg = String(packet.data, 0, packet.length)
                                if (msg.startsWith("EXOCAM_BEACON:")) {
                                    val foundPort = msg.removePrefix("EXOCAM_BEACON:").trim()
                                    val foundIp = packet.address.hostAddress ?: continue
                                    runOnUiThread {
                                        if (!isLive) {
                                            host = foundIp
                                            port = foundPort
                                            autoFound = true
                                            prefs.edit()
                                                .putString("last_host", foundIp)
                                                .putString("last_port", foundPort)
                                                .apply()
                                        }
                                    }
                                }
                            } catch (_: SocketTimeoutException) {
                            }
                        }
                        sock.close()
                    } catch (_: Exception) {
                    }
                }, "ExoCamDiscovery").start()
            }

            LaunchedEffect(dimScreen) {
                val attrs = window.attributes
                attrs.screenBrightness = if (dimScreen) 0.02f else -1f
                window.attributes = attrs
            }

            if (showSplash) {
                ExoSplashScreen(progress = splashProgress)
                return@setContent
            }

            if (dimScreen) {
                Box(
                    modifier = Modifier
                        .fillMaxSize()
                        .background(Color.Black)
                        .clickable { dimScreen = false },
                    contentAlignment = Alignment.Center,
                ) {
                    Text(
                        text = "Toca para despertar ExoCam",
                        color = Color(0xFF1F242D),
                        fontFamily = OutfitFamily,
                        fontSize = 12.sp,
                    )
                }
                return@setContent
            }

            ExoControlScreen(
                state = ControlUiState(
                    host = host,
                    port = port,
                    autoFound = autoFound,
                    isValidHost = isValidHost,
                    isValidPort = isValidPort,
                    isLive = isLive,
                    is4K = is4K,
                    targetFps = targetFps,
                    useHevc = useHevc,
                    useBack = useBack,
                    torchOn = torchOn,
                    dimScreen = dimScreen,
                    status = status,
                ),
                onHostChange = { host = it; autoFound = false },
                onPortChange = { port = it.filter { c -> c.isDigit() }; autoFound = false },
                onToggle4K = { is4K = it },
                onSelectFps = { targetFps = it },
                onToggleHevc = { useHevc = it },
                onSelectBack = { back ->
                    useBack = back
                    if (!back) torchOn = false
                },
                onToggleTorch = { torchOn = !torchOn },
                onToggleDim = { dimScreen = it },
                onStartStop = {
                    if (!hasCamera.value) {
                        permLauncher.launch(Manifest.permission.CAMERA)
                        return@ExoControlScreen
                    }
                    if (isLive) {
                        streamer.stop()
                        stopService(Intent(this@MainActivity, ExoCamService::class.java))
                        isLive = false
                        status = "Detenido"
                    } else {
                        prefs.edit()
                            .putString("last_host", host.trim())
                            .putString("last_port", port.trim())
                            .apply()
                        startStreamNow()
                    }
                },
            )
        }
    }

    override fun onDestroy() {
        super.onDestroy()
        stopService(Intent(this, ExoCamService::class.java))
        if (::streamer.isInitialized) streamer.stop()
    }
}
