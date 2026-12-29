package com.exowave.exocam

import android.annotation.SuppressLint
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.hardware.camera2.*
import android.media.MediaCodec
import android.media.MediaCodecInfo
import android.media.MediaFormat
import android.net.wifi.WifiManager
import android.os.BatteryManager
import android.os.Build
import android.os.Handler
import android.os.HandlerThread
import android.os.Looper
import android.os.PowerManager
import android.util.Range
import android.view.Surface
import java.io.BufferedReader
import java.io.InputStreamReader
import java.io.OutputStream
import java.net.InetSocketAddress
import java.net.Socket
import java.nio.ByteBuffer
import java.nio.ByteOrder
import java.util.concurrent.atomic.AtomicBoolean

data class StreamConfig(
    val host: String,
    val port: Int,
    val width: Int,
    val height: Int,
    val fps: Int,
    val bitrateBps: Int,
    val useHevc: Boolean,
    val useBackCamera: Boolean,
    val torchOn: Boolean = false,
)

class CameraStreamer(
    private val context: Context,
    private val onStatus: (String, Boolean) -> Unit,
    private val onRemoteCommand: (String) -> Unit = {},
) {
    private val shouldKeepStreaming = AtomicBoolean(false)
    private val sessionActive = AtomicBoolean(false)
    private val mainHandler = Handler(Looper.getMainLooper())

    private var bgThread: HandlerThread? = null
    private var bgHandler: Handler? = null
    private var encoder: MediaCodec? = null
    private var encoderSurface: Surface? = null
    private var cameraDevice: CameraDevice? = null
    private var session: CameraCaptureSession? = null
    private var socket: Socket? = null
    private var output: OutputStream? = null
    private val writeLock = Any()
    private var codecConfigBytes: ByteArray? = null
    private var activeConfig: StreamConfig? = null

    private var wakeLock: PowerManager.WakeLock? = null
    private var wifiLock: WifiManager.WifiLock? = null

    fun start(config: StreamConfig) {
        activeConfig = config
        shouldKeepStreaming.set(true)
        acquireLocks()
        startSession(config)
    }

    private fun startSession(config: StreamConfig) {
        if (!sessionActive.compareAndSet(false, true)) return
        codecConfigBytes = null
        bgThread = HandlerThread("ExoCamThread").also { it.start() }
        bgHandler = Handler(bgThread!!.looper)

        bgHandler?.post {
            try {
                onStatus("Conectando a ${config.host}:${config.port}...", false)
                val sock = Socket()
                sock.tcpNoDelay = true
                sock.keepAlive = true
                sock.sendBufferSize = 256 * 1024
                sock.connect(InetSocketAddress(config.host, config.port), 4000)
                socket = sock
                output = sock.getOutputStream()

                // Listen for remote control commands from ExoCam-PC
                Thread({
                    try {
                        val reader = BufferedReader(InputStreamReader(sock.getInputStream()))
                        while (sessionActive.get()) {
                            val line = reader.readLine() ?: break
                            val cmd = line.trim()
                            if (cmd.isNotEmpty()) {
                                onRemoteCommand(cmd)
                            }
                        }
                    } catch (_: Exception) {
                    }
                }, "ExoCamRemoteCmd").start()

                // Send lightweight Pixel battery & temperature telemetry every 3 seconds (10 bytes, 0% CPU)
                Thread({
                    while (sessionActive.get()) {
                        try {
                            sendTelemetryPacket()
                            Thread.sleep(3000)
                        } catch (_: Exception) {
                            break
                        }
                    }
                }, "ExoCamTelemetry").start()

                setupEncoder(config)
                openCamera(config)
                onStatus("EN VIVO (<50ms) • ${config.width}x${config.height} @ ${config.fps}fps", true)
            } catch (e: Exception) {
                handleUnexpectedDrop("Reconectando (${e.message ?: "red"})...")
            }
        }
    }

    private fun handleUnexpectedDrop(reason: String) {
        tearDownSession()
        if (shouldKeepStreaming.get()) {
            onStatus(reason, false)
            mainHandler.postDelayed({
                val cfg = activeConfig
                if (shouldKeepStreaming.get() && cfg != null) {
                    startSession(cfg)
                }
            }, 1500)
        }
    }

    private fun setupEncoder(config: StreamConfig) {
        val mime = if (config.useHevc) MediaFormat.MIMETYPE_VIDEO_HEVC else MediaFormat.MIMETYPE_VIDEO_AVC
        val format = MediaFormat.createVideoFormat(mime, config.width, config.height).apply {
            setInteger(MediaFormat.KEY_COLOR_FORMAT, MediaCodecInfo.CodecCapabilities.COLOR_FormatSurface)
            setInteger(MediaFormat.KEY_BIT_RATE, config.bitrateBps)
            setInteger(MediaFormat.KEY_BITRATE_MODE, MediaCodecInfo.EncoderCapabilities.BITRATE_MODE_CBR)
            setInteger(MediaFormat.KEY_FRAME_RATE, config.fps)
            setInteger(MediaFormat.KEY_OPERATING_RATE, config.fps)
            setInteger(MediaFormat.KEY_I_FRAME_INTERVAL, 1)
            setInteger(MediaFormat.KEY_COMPLEXITY, 0)
            setInteger(MediaFormat.KEY_PRIORITY, 0)
            setInteger(MediaFormat.KEY_LATENCY, 0)
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.N) {
                setInteger(MediaFormat.KEY_INTRA_REFRESH_PERIOD, 15)
            }
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
                setInteger(MediaFormat.KEY_MAX_B_FRAMES, 0)
            }
        }

        val codec = MediaCodec.createEncoderByType(mime)
        codec.setCallback(object : MediaCodec.Callback() {
            override fun onInputBufferAvailable(codec: MediaCodec, index: Int) {}

            override fun onOutputBufferAvailable(
                codec: MediaCodec,
                index: Int,
                info: MediaCodec.BufferInfo,
            ) {
                if (!sessionActive.get()) {
                    try { codec.releaseOutputBuffer(index, false) } catch (_: Exception) {}
                    return
                }
                try {
                    val buf = codec.getOutputBuffer(index)
                    if (buf != null && info.size > 0) {
                        val raw = ByteArray(info.size)
                        buf.position(info.offset)
                        buf.limit(info.offset + info.size)
                        buf.get(raw)

                        val isConfig = (info.flags and MediaCodec.BUFFER_FLAG_CODEC_CONFIG) != 0
                        val isKey = (info.flags and MediaCodec.BUFFER_FLAG_KEY_FRAME) != 0

                        if (isConfig) {
                            codecConfigBytes = raw
                        } else {
                            val payload = if (isKey && codecConfigBytes != null) {
                                val cfg = codecConfigBytes!!
                                ByteArray(cfg.size + raw.size).also {
                                    System.arraycopy(cfg, 0, it, 0, cfg.size)
                                    System.arraycopy(raw, 0, it, cfg.size, raw.size)
                                }
                            } else {
                                raw
                            }
                            sendFramedPacket(config, isKey, payload)
                        }
                    }
                } catch (_: Exception) {
                    handleUnexpectedDrop("Micro-corte de red — reconectando...")
                } finally {
                    try { codec.releaseOutputBuffer(index, false) } catch (_: Exception) {}
                }
            }

            override fun onError(codec: MediaCodec, e: MediaCodec.CodecException) {
                handleUnexpectedDrop("Reiniciando encoder (${e.message})...")
            }

            override fun onOutputFormatChanged(codec: MediaCodec, format: MediaFormat) {}
        }, bgHandler)

        codec.configure(format, null, null, MediaCodec.CONFIGURE_FLAG_ENCODE)
        encoderSurface = codec.createInputSurface()
        codec.start()
        encoder = codec
    }

    private fun sendFramedPacket(config: StreamConfig, isKey: Boolean, payload: ByteArray) {
        val out = output ?: return
        val hdr = ByteBuffer.allocate(10).order(ByteOrder.BIG_ENDIAN).apply {
            put(if (config.useHevc) 1.toByte() else 0.toByte())
            put(if (isKey) 1.toByte() else 0.toByte())
            putShort(config.width.toShort())
            putShort(config.height.toShort())
            putInt(payload.size)
        }.array()
        synchronized(writeLock) {
            out.write(hdr)
            out.write(payload)
        }
    }

    private fun sendTelemetryPacket() {
        val out = output ?: return
        val intent = context.registerReceiver(null, IntentFilter(Intent.ACTION_BATTERY_CHANGED)) ?: return
        val level = intent.getIntExtra(BatteryManager.EXTRA_LEVEL, -1)
        val scale = intent.getIntExtra(BatteryManager.EXTRA_SCALE, 100).coerceAtLeast(1)
        val pct = ((level * 100) / scale).coerceIn(0, 100)
        val tempTenths = intent.getIntExtra(BatteryManager.EXTRA_TEMPERATURE, 0).coerceAtLeast(0)
        val status = intent.getIntExtra(BatteryManager.EXTRA_STATUS, -1)
        val charging = if (status == BatteryManager.BATTERY_STATUS_CHARGING || status == BatteryManager.BATTERY_STATUS_FULL) 1 else 0

        val hdr = ByteBuffer.allocate(10).order(ByteOrder.BIG_ENDIAN).apply {
            put(2.toByte()) // 2 = telemetry packet
            put(pct.toByte())
            putShort(tempTenths.toShort())
            putShort(charging.toShort())
            putInt(0) // payload len = 0
        }.array()
        synchronized(writeLock) {
            out.write(hdr)
        }
    }

    @SuppressLint("MissingPermission")
    private fun openCamera(config: StreamConfig) {
        val manager = context.getSystemService(Context.CAMERA_SERVICE) as CameraManager
        val targetFacing = if (config.useBackCamera) {
            CameraCharacteristics.LENS_FACING_BACK
        } else {
            CameraCharacteristics.LENS_FACING_FRONT
        }
        val camId = manager.cameraIdList.firstOrNull { id ->
            manager.getCameraCharacteristics(id).get(CameraCharacteristics.LENS_FACING) == targetFacing
        } ?: manager.cameraIdList.first()

        manager.openCamera(camId, object : CameraDevice.StateCallback() {
            override fun onOpened(device: CameraDevice) {
                cameraDevice = device
                val surface = encoderSurface ?: return
                try {
                    val req = device.createCaptureRequest(CameraDevice.TEMPLATE_RECORD).apply {
                        addTarget(surface)
                        set(CaptureRequest.CONTROL_AE_TARGET_FPS_RANGE, Range(config.fps, config.fps))
                        set(CaptureRequest.CONTROL_AF_MODE, CaptureRequest.CONTROL_AF_MODE_CONTINUOUS_VIDEO)
                        if (config.useBackCamera && config.torchOn) {
                            set(CaptureRequest.FLASH_MODE, CaptureRequest.FLASH_MODE_TORCH)
                        }
                    }
                    device.createCaptureSession(
                        listOf(surface),
                        object : CameraCaptureSession.StateCallback() {
                            override fun onConfigured(s: CameraCaptureSession) {
                                session = s
                                try {
                                    s.setRepeatingRequest(req.build(), null, bgHandler)
                                } catch (e: Exception) {
                                    handleUnexpectedDrop("Reiniciando captura...")
                                }
                            }
                            override fun onConfigureFailed(s: CameraCaptureSession) {
                                handleUnexpectedDrop("Reintentando sesión Camera2...")
                            }
                        },
                        bgHandler
                    )
                } catch (e: Exception) {
                    handleUnexpectedDrop("Reiniciando Camera2...")
                }
            }

            override fun onDisconnected(device: CameraDevice) {
                device.close()
                handleUnexpectedDrop("Cámara desconectada — reconectando...")
            }

            override fun onError(device: CameraDevice, error: Int) {
                device.close()
                handleUnexpectedDrop("Reiniciando cámara ($error)...")
            }
        }, bgHandler)
    }

    @SuppressLint("WakelockTimeout")
    private fun acquireLocks() {
        try {
            if (wakeLock == null) {
                val pm = context.getSystemService(Context.POWER_SERVICE) as PowerManager
                wakeLock = pm.newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "ExoCam::StreamWakeLock").apply {
                    acquire()
                }
            }
            if (wifiLock == null) {
                val wm = context.applicationContext.getSystemService(Context.WIFI_SERVICE) as WifiManager
                val mode = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
                    WifiManager.WIFI_MODE_FULL_LOW_LATENCY
                } else {
                    @Suppress("DEPRECATION")
                    WifiManager.WIFI_MODE_FULL_HIGH_PERF
                }
                wifiLock = wm.createWifiLock(mode, "ExoCam::WifiLock").apply {
                    acquire()
                }
            }
        } catch (_: Exception) {
        }
    }

    private fun releaseLocks() {
        try {
            if (wakeLock?.isHeld == true) wakeLock?.release()
            if (wifiLock?.isHeld == true) wifiLock?.release()
        } catch (_: Exception) {
        }
        wakeLock = null
        wifiLock = null
    }

    private fun tearDownSession() {
        if (!sessionActive.getAndSet(false)) return
        try { session?.close() } catch (_: Exception) {}
        try { cameraDevice?.close() } catch (_: Exception) {}
        try { encoder?.stop(); encoder?.release() } catch (_: Exception) {}
        try { encoderSurface?.release() } catch (_: Exception) {}
        try { output?.close(); socket?.close() } catch (_: Exception) {}
        bgThread?.quitSafely()
        session = null
        cameraDevice = null
        encoder = null
        encoderSurface = null
        socket = null
        output = null
        bgThread = null
        bgHandler = null
    }

    fun stop() {
        shouldKeepStreaming.set(false)
        mainHandler.removeCallbacksAndMessages(null)
        tearDownSession()
        releaseLocks()
    }
}
