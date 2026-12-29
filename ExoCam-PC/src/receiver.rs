use crate::vcam::VirtualCamBridge;
use crate::ws_server::WsHub;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream, UdpSocket};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

#[cfg(windows)]
#[repr(C)]
#[derive(Copy, Clone, Default)]
struct FileTime {
    low: u32,
    high: u32,
}

#[cfg(windows)]
extern "system" {
    fn GetSystemTimes(idle: *mut FileTime, kernel: *mut FileTime, user: *mut FileTime) -> i32;
    fn GetCurrentThread() -> *mut std::ffi::c_void;
    fn SetThreadPriority(thread: *mut std::ffi::c_void, priority: i32) -> i32;
}

#[cfg(windows)]
fn ft_to_u64(ft: FileTime) -> u64 {
    ((ft.high as u64) << 32) | (ft.low as u64)
}

#[derive(Clone, Default)]
pub struct StreamStats {
    pub connected: bool,
    pub peer_addr: String,
    pub bitrate_mbps: f32,
    pub fps: f32,
    pub width: u16,
    pub height: u16,
    pub codec_name: String,
    pub status_text: String,
    pub viewer_count: usize,
    pub pixel_temp_c: f32,
    pub pixel_battery_pct: u8,
    pub pixel_charging: bool,
    pub pc_cpu_pct: f32,
    pub pc_gpu_pct: f32,
    pub pc_gpu_temp_c: f32,
    pub vcam_active: bool,
}

#[derive(Copy, Clone, PartialEq, Eq)]
pub enum OutputMode {
    WebCodecs,
    VirtualCam,
    Both,
}

pub struct ReceiverHandle {
    pub stats: Arc<Mutex<StreamStats>>,
    running: Arc<AtomicBool>,
    cmd_tx: Arc<Mutex<Option<TcpStream>>>,
    vcam: Arc<VirtualCamBridge>,
    mode: Arc<Mutex<OutputMode>>,
}

impl ReceiverHandle {
    pub fn start(port: u16, web_port: u16) -> Self {
        let stats = Arc::new(Mutex::new(StreamStats {
            status_text: format!("Esperando Pixel en 0.0.0.0:{port}"),
            codec_name: "—".to_string(),
            ..Default::default()
        }));
        let running = Arc::new(AtomicBool::new(true));
        let cmd_tx: Arc<Mutex<Option<TcpStream>>> = Arc::new(Mutex::new(None));
        let viewer_count = Arc::new(Mutex::new(0usize));
        let ws_hub = Arc::new(WsHub::start(web_port, running.clone(), viewer_count.clone()));
        let vcam = Arc::new(VirtualCamBridge::start(running.clone()));
        let mode = Arc::new(Mutex::new(OutputMode::WebCodecs));

        // UDP LAN discovery beacon so Android auto-detects this PC
        let r_beacon = running.clone();
        thread::spawn(move || {
            let Ok(sock) = UdpSocket::bind("0.0.0.0:0") else {
                return;
            };
            let _ = sock.set_broadcast(true);
            let msg = format!("EXOCAM_BEACON:{port}");
            while r_beacon.load(Ordering::Relaxed) {
                let _ = sock.send_to(msg.as_bytes(), "255.255.255.255:9002");
                thread::sleep(Duration::from_millis(1500));
            }
        });

        // Lightweight PC CPU + NVIDIA GPU telemetry sampler (runs every 3s, ~0% overhead)
        let s_sys = stats.clone();
        let r_sys = running.clone();
        thread::spawn(move || {
            #[cfg(windows)]
            let mut prev_times: Option<(u64, u64, u64)> = None;

            while r_sys.load(Ordering::Relaxed) {
                #[cfg(windows)]
                {
                    let (mut idle, mut kernel, mut user) = (FileTime::default(), FileTime::default(), FileTime::default());
                    let ok = unsafe { GetSystemTimes(&mut idle, &mut kernel, &mut user) };
                    if ok != 0 {
                        let cur = (ft_to_u64(idle), ft_to_u64(kernel), ft_to_u64(user));
                        if let Some(prev) = prev_times {
                            let d_idle = cur.0.saturating_sub(prev.0);
                            let d_total = cur.1.saturating_sub(prev.1) + cur.2.saturating_sub(prev.2);
                            if d_total > 0 {
                                let cpu = (1.0 - (d_idle as f64 / d_total as f64)) * 100.0;
                                if let Ok(mut s) = s_sys.lock() {
                                    s.pc_cpu_pct = cpu.clamp(0.0, 100.0) as f32;
                                }
                            }
                        }
                        prev_times = Some(cur);
                    }

                    // NOTE: Do NOT spawn `nvidia-smi.exe` in a loop!
                    // Polling nvidia-smi on Windows triggers nvlddmkm.sys DPC latency spikes
                    // under heavy game load, causing WASAPI audio crackling/dropouts on stream.
                }
                thread::sleep(Duration::from_secs(3));
            }
        });

        let s_clone = stats.clone();
        let r_clone = running.clone();
        let vc_clone = viewer_count.clone();
        let cmd_clone = cmd_tx.clone();
        let vcam_clone = vcam.clone();
        let mode_clone = mode.clone();

        thread::spawn(move || {
            #[cfg(windows)]
            unsafe {
                // THREAD_PRIORITY_ABOVE_NORMAL (1) so incoming Pixel frames aren't starved by games
                SetThreadPriority(GetCurrentThread(), 1);
            }
            let listener = match TcpListener::bind(("0.0.0.0", port)) {
                Ok(l) => l,
                Err(e) => {
                    if let Ok(mut s) = s_clone.lock() {
                        s.status_text = format!("Error en puerto {port}: {e}");
                    }
                    return;
                }
            };
            let _ = listener.set_nonblocking(true);

            while r_clone.load(Ordering::Relaxed) {
                if let Ok(cnt) = vc_clone.lock() {
                    if let Ok(mut s) = s_clone.lock() {
                        s.viewer_count = *cnt;
                    }
                }
                match listener.accept() {
                    Ok((mut stream, addr)) => {
                        let _ = stream.set_nonblocking(false);
                        let _ = stream.set_nodelay(true);
                        let _ = stream.set_read_timeout(Some(Duration::from_secs(6)));
                        if let Ok(writer) = stream.try_clone() {
                            let _ = writer.set_write_timeout(Some(Duration::from_millis(500)));
                            if let Ok(mut tx) = cmd_clone.lock() {
                                *tx = Some(writer);
                            }
                        }

                        if let Ok(mut s) = s_clone.lock() {
                            s.connected = true;
                            s.peer_addr = addr.to_string();
                            s.status_text = "Conectado — WebCodecs GPU < 50ms".to_string();
                        }

                        // Wire format from Android:
                        // [0] codec (0=H264, 1=HEVC)
                        // [1] flags (bit0=keyframe)
                        // [2..4] width (u16 BE)
                        // [4..6] height (u16 BE)
                        // [6..10] payload_len (u32 BE)
                        // [10..10+len] Annex-B NAL unit bytes
                        let mut hdr = [0u8; 10];
                        let mut last_tick = Instant::now();
                        let mut window_bytes = 0u64;
                        let mut window_frames = 0u32;

                        while r_clone.load(Ordering::Relaxed) {
                            if stream.read_exact(&mut hdr).is_err() {
                                break;
                            }
                            let codec_id = hdr[0];
                            if codec_id == 2 {
                                // Telemetry packet from Pixel (battery %, temp in tenths °C, charging)
                                let pct = hdr[1];
                                let temp_tenths = u16::from_be_bytes([hdr[2], hdr[3]]);
                                let charging = u16::from_be_bytes([hdr[4], hdr[5]]) != 0;
                                if let Ok(mut s) = s_clone.lock() {
                                    s.pixel_battery_pct = pct;
                                    s.pixel_temp_c = temp_tenths as f32 / 10.0;
                                    s.pixel_charging = charging;
                                }
                                continue;
                            }
                            let flags = hdr[1];
                            let width = u16::from_be_bytes([hdr[2], hdr[3]]);
                            let height = u16::from_be_bytes([hdr[4], hdr[5]]);
                            let len = u32::from_be_bytes([hdr[6], hdr[7], hdr[8], hdr[9]]) as usize;
                            if len == 0 || len > 8 * 1024 * 1024 {
                                break;
                            }

                            let mut ws_msg = vec![0u8; 6 + len];
                            ws_msg[0] = codec_id;
                            ws_msg[1] = flags;
                            ws_msg[2..4].copy_from_slice(&hdr[2..4]);
                            ws_msg[4..6].copy_from_slice(&hdr[4..6]);

                            if stream.read_exact(&mut ws_msg[6..]).is_err() {
                                break;
                            }

                            let is_key = (flags & 1) != 0;
                            let cur_mode = mode_clone.lock().map(|m| *m).unwrap_or(OutputMode::WebCodecs);
                            if cur_mode == OutputMode::WebCodecs || cur_mode == OutputMode::Both {
                                ws_hub.broadcast_binary(&ws_msg, is_key, &vc_clone);
                            }
                            if (cur_mode == OutputMode::VirtualCam || cur_mode == OutputMode::Both) && codec_id == 0 {
                                vcam_clone.push_h264(is_key, &ws_msg[6..]);
                            }

                            window_bytes += (10 + len) as u64;
                            window_frames += 1;
                            let elapsed = last_tick.elapsed().as_secs_f32();
                            if elapsed >= 0.5 {
                                let mbps = (window_bytes as f32 * 8.0) / (elapsed * 1_000_000.0);
                                let fps = window_frames as f32 / elapsed;
                                let vc = vc_clone.lock().map(|v| *v).unwrap_or(0);
                                let vcam_on = vcam_clone.is_consumer_active();
                                if let Ok(mut s) = s_clone.lock() {
                                    s.bitrate_mbps = mbps;
                                    s.fps = fps;
                                    s.width = width;
                                    s.height = height;
                                    s.codec_name = if codec_id == 1 { "HEVC".into() } else { "H.264".into() };
                                    s.viewer_count = vc;
                                    s.vcam_active = vcam_on;
                                }
                                window_bytes = 0;
                                window_frames = 0;
                                last_tick = Instant::now();
                            }
                        }

                        if let Ok(mut tx) = cmd_clone.lock() {
                            *tx = None;
                        }
                        if let Ok(mut s) = s_clone.lock() {
                            s.connected = false;
                            s.bitrate_mbps = 0.0;
                            s.fps = 0.0;
                            s.peer_addr.clear();
                            s.status_text = format!("Desconectado — esperando Pixel en 0.0.0.0:{port}");
                        }
                    }
                    Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                        thread::sleep(Duration::from_millis(40));
                    }
                    Err(_) => thread::sleep(Duration::from_millis(120)),
                }
            }
        });

        Self { stats, running, cmd_tx, vcam, mode }
    }

    pub fn set_output_mode(&self, new_mode: OutputMode) {
        if let Ok(mut m) = self.mode.lock() {
            *m = new_mode;
        }
        let use_vcam = new_mode == OutputMode::VirtualCam || new_mode == OutputMode::Both;
        self.vcam.set_enabled(use_vcam);
        if use_vcam {
            // VirtualCam decodes H.264, so automatically switch Pixel to H.264 if connected
            self.send_command("CODEC:H264");
        }
    }

    pub fn send_command(&self, cmd: &str) {
        if let Ok(mut guard) = self.cmd_tx.lock() {
            if let Some(ref mut stream) = *guard {
                let line = format!("{cmd}\n");
                if stream.write_all(line.as_bytes()).is_err() {
                    *guard = None;
                }
            }
        }
    }

    pub fn stop(&self) {
        self.running.store(false, Ordering::Relaxed);
    }
}

impl Drop for ReceiverHandle {
    fn drop(&mut self) {
        self.stop();
    }
}

pub fn local_ip() -> String {
    UdpSocket::bind("0.0.0.0:0")
        .and_then(|s| {
            s.connect("8.8.8.8:80")?;
            s.local_addr()
        })
        .map(|a| a.ip().to_string())
        .unwrap_or_else(|_| "127.0.0.1".to_string())
}
