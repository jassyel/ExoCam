<div align="center">

<img src="docs/images/banner-exocam.svg" alt="ExoCam — Ultra-Low-Latency Android to Windows Camera Engine" width="100%" />

<br />

[![Android](https://img.shields.io/badge/Android-Kotlin_%2B_Camera2-18181B?style=flat-square&logo=android&logoColor=34D399)](#android-capture-client)
[![Desktop](https://img.shields.io/badge/Desktop-Rust_2021-18181B?style=flat-square&logo=rust&logoColor=white)](#windows-desktop-receiver)
[![Codecs](https://img.shields.io/badge/Hardware-H.264_%2F_HEVC_60_FPS-18181B?style=flat-square)](#architecture)
[![Outputs](https://img.shields.io/badge/Output-WebCodecs_%2B_Virtual_Cam-18181B?style=flat-square)](#dual-output-pipelines--telemetry)
[![License](https://img.shields.io/badge/License-Proprietary_Source--Available-18181B?style=flat-square)](LICENSE)

</div>

---

## Overview

**ExoCam** is an ultra-low-latency smartphone-to-PC camera system developed by **ExoLive**. It pairs a native **Android Camera2 + hardware MediaCodec** capture application (`ExoCam-Android`) with a lightweight **Rust** Windows desktop receiver (`ExoCam-PC`) designed for live broadcasting and video conferencing.

Video is encoded directly from the Android camera hardware surface into **H.264 / HEVC** and transmitted over **raw `TCP_NODELAY`** across Wi-Fi LAN, Windows Mobile Hotspot, or USB (`adb reverse`) — eliminating cloud relays, RTSP buffering, and software capture overhead.

---

## Architecture

<p align="center">
  <img src="docs/images/pipeline-architecture.svg" alt="ExoCam — 4-Stage End-to-End Pipeline" width="100%" />
</p>

### Android Capture Client (`ExoCam-Android`)
- **Direct Camera2 + MediaCodec Pipeline:** Zero-copy hardware surface encoding to **H.264 (AVC)** or **HEVC (H.265)** up to **1080p at 60 FPS** with configurable bitrate, resolution, front/rear lens selection, and torch toggle.
- **Uninterrupted Background Operation:** Runs inside an Android Foreground Service (`ExoCamService`) backed by `WakeLock` and high-performance `WifiLock`.
- **Automatic PC Discovery:** Listens for the desktop receiver's **UDP LAN beacon (`EXOCAM_BEACON`, port 9002)** for instant pairing without manual IP entry, while supporting manual IP/USB connections (`192.168.137.1` / `127.0.0.1`).
- **Live Device Telemetry:** Streams battery percentage, charging state, and thermal temperature (`°C`) alongside video and accepts live remote control commands from the desktop app.

### Windows Desktop Receiver (`ExoCam-PC`)
- **Native Rust Engine:** Built on `eframe` / `egui` in Dark Obsidian styling with high-priority Windows ingest threads (`SetThreadPriority`) and minimal host CPU/GPU footprint.
- **UDP Discovery Beacon:** Periodically broadcasts `EXOCAM_BEACON:<port>` on LAN (`255.255.255.255:9002`) so mobile devices locate the workstation automatically.
- **ExoCast Studio Native Integration:** Streams directly into **ExoCast Studio's** hardware **NVDEC NV12** receiver with GPU BT.709 color conversion.

---

## Dual Output Pipelines & Telemetry

<p align="center">
  <img src="docs/images/dual-output-modes.svg" alt="ExoCam — Dual Output Modes and Live Hardware Telemetry" width="100%" />
</p>

| Output Mode | How It Works | Ideal Use Case |
|---|---|---|
| **WebCodecs Browser Source** | Built-in local HTTP + WebSocket hub (`127.0.0.1`) feeding a zero-buffer HTML5 `VideoDecoder` canvas. | **ExoCast Studio** and **OBS Studio** Browser Sources (lowest possible latency). |
| **DirectShow Virtual Camera** | Decodes stream via **OpenH264** into shared memory for `UnityCaptureFilter32/64.dll` (32-bit & 64-bit). | **Discord**, **Zoom**, **Google Meet**, **Microsoft Teams**, and any standard webcam app. |
| **Both (Simultaneous)** | Runs WebCodecs and DirectShow Virtual Camera pipelines concurrently. | Broadcasting while simultaneously using the camera in voice/video calls. |

---

## Repository Structure

```text
ExoCam/
├── ExoCam-Android/                  # Native Android capture client (Kotlin + Jetpack Compose)
│   └── app/src/main/java/com/exowave/exocam/
│       ├── MainActivity.kt          # Entry activity, permissions & saved connection preferences
│       ├── ExoCamService.kt         # Persistent Foreground Service for background streaming
│       ├── CameraStreamer.kt        # Camera2 + MediaCodec H.264/HEVC encoder, TCP transport & telemetry
│       ├── SplashScreen.kt          # Animated launch screen
│       ├── Theme.kt                 # Dark Obsidian Material 3 theme tokens
│       └── ui/
│           ├── ControlScreen.kt     # Live camera controls, UDP auto-discovery & connection UI
│           └── Components.kt        # Reusable Compose UI components
├── ExoCam-PC/                       # Native Windows desktop receiver (Rust 2021)
│   ├── src/
│   │   ├── main.rs                  # eframe bootstrap, window icon & receiver lifecycle
│   │   ├── receiver.rs              # High-priority TCP ingest, UDP beacon, stats & remote commands
│   │   ├── ws_server.rs             # Embedded HTTP/WebSocket WebCodecs zero-buffer viewer hub
│   │   ├── vcam.rs                  # OpenH264 decoder & shared-memory DirectShow virtual cam writer
│   │   ├── theme.rs                 # Dark Obsidian visual tokens & fonts
│   │   └── ui/                      # Dashboard, telemetry widgets & splash overlay
│   └── vcam/
│       ├── Instalar_CamaraVirtual.bat
│       ├── Desinstalar_CamaraVirtual.bat
│       ├── UnityCaptureFilter32.dll
│       └── UnityCaptureFilter64.dll
├── docs/images/                     # Technical diagrams & brand graphics
├── LICENSE                          # Proprietary Source-Available License
├── THIRD_PARTY_NOTICES.txt          # Third-party attributions
└── SECURITY.md                      # Security architecture & disclosure policy
```

---

## Getting Started

### Prerequisites
- **PC:** Windows 10 / 11 (64-bit) · Rust stable (`1.80+`, MSVC toolchain) to build `ExoCam-PC`
- **Phone:** Android 10+ (API 29+) · Android Studio / Gradle (JDK 17) to build `ExoCam-Android`

### Build Desktop Receiver (`ExoCam-PC`)

```powershell
cd ExoCam-PC
cargo build --release
# Output: .\target\release\exocam.exe
```

### Register Optional DirectShow Virtual Camera (Admin)

```powershell
# Run as Administrator to register the 32-bit / 64-bit DirectShow filter
.\ExoCam-PC\vcam\Instalar_CamaraVirtual.bat
```

### Build Android App (`ExoCam-Android`)

```powershell
cd ExoCam-Android
.\gradlew.bat assembleRelease
```

### USB Zero-Latency Tunnel (Optional)

```powershell
# Forward phone port 9000 directly over USB cable to ExoCam-PC
adb reverse tcp:9000 tcp:9000
# Then connect in ExoCam-Android to host: 127.0.0.1, port: 9000
```

---

## License & Intellectual Property

**ExoCam** is **proprietary source-available software** owned exclusively by **ExoLive / Jassyel**. All rights reserved.

Viewing the source code and compiling for personal, non-redistributed use is permitted under [LICENSE](LICENSE). Unauthorized redistribution, resale, rebranding, or competing commercial packaging is strictly prohibited. See [THIRD_PARTY_NOTICES.txt](THIRD_PARTY_NOTICES.txt) for third-party component licenses and [SECURITY.md](SECURITY.md) for security policy details.
