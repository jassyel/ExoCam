# Security Policy — ExoCam

## Network & Local Security Model

- **Local Network Transport:** ExoCam streams video directly over your local LAN, Windows Mobile Hotspot, or USB (`adb reverse`) with zero cloud relay servers or external telemetry.
- **Localhost WebCodecs Endpoint:** The built-in WebCodecs viewer binds locally (`127.0.0.1`) for browser-source ingestion in ExoCast Studio and OBS Studio.
- **No Credential Storage:** ExoCam does not collect accounts, cloud tokens, or personal analytics.

## Reporting a Security Issue

Please do not publish security vulnerabilities or exploits in public issues. Report findings privately to the **ExoLive** engineering team with ExoCam version, Android/Windows build numbers, and minimal reproduction steps.
