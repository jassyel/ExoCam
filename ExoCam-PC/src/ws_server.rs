use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, SyncSender, TrySendError};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

const VIEWER_HTML: &str = r#"<!DOCTYPE html>
<html lang="es">
<head>
<meta charset="utf-8">
<title>ExoCam Live — Ultra-Low Latency</title>
<style>
  * { margin: 0; padding: 0; box-sizing: border-box; }
  html, body { width: 100%; height: 100%; background: #000; overflow: hidden; }
  canvas { width: 100vw; height: 100vh; object-fit: contain; display: block; background: #000; }
  #hud {
    position: fixed; top: 12px; left: 12px; padding: 6px 12px;
    background: rgba(16, 18, 23, 0.72); color: #22D3EE;
    font: 600 12px/1.3 system-ui, sans-serif; border-radius: 8px;
    border: 1px solid rgba(52, 58, 69, 0.8); transition: opacity 0.4s;
  }
</style>
</head>
<body>
<canvas id="c"></canvas>
<div id="hud">ExoCam • Conectando...</div>
<script>
const canvas = document.getElementById('c');
const ctx = canvas.getContext('2d', { alpha: false, desynchronized: true });
const hud = document.getElementById('hud');

let decoder = null;
let configuredKey = '';
let waitingForKey = true;
let tsUs = 0;
let lastMsgAt = Date.now();
let activeWs = null;
let pendingFrame = null;
let rafScheduled = false;

function renderLoop() {
  rafScheduled = false;
  if (!pendingFrame) return;
  const frame = pendingFrame;
  pendingFrame = null;
  if (canvas.width !== frame.displayWidth || canvas.height !== frame.displayHeight) {
    canvas.width = frame.displayWidth;
    canvas.height = frame.displayHeight;
  }
  ctx.drawImage(frame, 0, 0, canvas.width, canvas.height);
  frame.close();
  if (hud.style.opacity !== '0') hud.style.opacity = '0';
}

function extractAvcCodec(data) {
  for (let i = 0; i < data.length - 7; i++) {
    let sc = 0;
    if (data[i] === 0 && data[i+1] === 0 && data[i+2] === 1) sc = 3;
    else if (data[i] === 0 && data[i+1] === 0 && data[i+2] === 0 && data[i+3] === 1) sc = 4;
    if (sc > 0) {
      const nalType = data[i + sc] & 0x1f;
      if (nalType === 7 && i + sc + 3 < data.length) {
        const hex = (b) => b.toString(16).padStart(2, '0');
        return 'avc1.' + hex(data[i+sc+1]) + hex(data[i+sc+2]) + hex(data[i+sc+3]);
      }
    }
  }
  return 'avc1.640033';
}

function initDecoder(codecStr, w, h) {
  if (decoder) {
    try { decoder.close(); } catch (_) {}
  }
  canvas.width = w;
  canvas.height = h;
  decoder = new VideoDecoder({
    output: (frame) => {
      if (pendingFrame) pendingFrame.close();
      pendingFrame = frame;
      if (!rafScheduled) {
        rafScheduled = true;
        requestAnimationFrame(renderLoop);
      }
    },
    error: (err) => {
      hud.style.opacity = '1';
      hud.textContent = 'Decoder reset: ' + err.message;
      waitingForKey = true;
      configuredKey = '';
    }
  });
  decoder.configure({
    codec: codecStr,
    codedWidth: w,
    codedHeight: h,
    hardwareAcceleration: 'prefer-hardware',
    optimizeForLatency: true
  });
  waitingForKey = true;
}

function connect() {
  const ws = new WebSocket('ws://' + location.host + '/ws');
  activeWs = ws;
  ws.binaryType = 'arraybuffer';
  ws.onopen = () => {
    lastMsgAt = Date.now();
    hud.style.opacity = '1';
    hud.textContent = 'ExoCam • Esperando video...';
  };
  ws.onmessage = (ev) => {
    lastMsgAt = Date.now();
    const raw = new Uint8Array(ev.data);
    if (raw.length < 7) return;
    const codecId = raw[0];
    const flags = raw[1];
    const w = (raw[2] << 8) | raw[3];
    const h = (raw[4] << 8) | raw[5];
    const payload = raw.subarray(6);
    const isKey = (flags & 1) !== 0;

    const key = codecId + ':' + w + 'x' + h;
    if (key !== configuredKey || !decoder || decoder.state === 'closed') {
      if (!isKey) return;
      const codecStr = codecId === 1 ? 'hev1.1.6.L153.90' : extractAvcCodec(payload);
      configuredKey = key;
      initDecoder(codecStr, w, h);
    }

    if (waitingForKey) {
      if (!isKey) return;
      waitingForKey = false;
    }

    // Only reset on severe stall (>18 frames queued), never on normal 3-6 frame GPU jitter
    if (!isKey && decoder.decodeQueueSize > 18) {
      waitingForKey = true;
      return;
    }

    tsUs += 16667;
    try {
      decoder.decode(new EncodedVideoChunk({
        type: isKey ? 'key' : 'delta',
        timestamp: tsUs,
        data: payload
      }));
    } catch (_) {
      waitingForKey = true;
    }
  };
  ws.onclose = () => {
    hud.style.opacity = '1';
    hud.textContent = 'ExoCam • Reconectando...';
    waitingForKey = true;
    setTimeout(connect, 800);
  };
}

// Watchdog: if stream stalls for >4s, reset waitingForKey so next IDR recovers cleanly
setInterval(() => {
  if (activeWs && activeWs.readyState === WebSocket.OPEN && Date.now() - lastMsgAt > 4000) {
    waitingForKey = true;
  }
}, 2000);
connect();
</script>
</body>
</html>
"#;

struct WsClient {
    tx: SyncSender<Arc<Vec<u8>>>,
    awaiting_key: bool,
}

pub struct WsHub {
    clients: Arc<Mutex<Vec<WsClient>>>,
}

impl WsHub {
    pub fn start(port: u16, running: Arc<AtomicBool>, on_count: Arc<Mutex<usize>>) -> Self {
        let clients: Arc<Mutex<Vec<WsClient>>> = Arc::new(Mutex::new(Vec::new()));
        let clients_accept = clients.clone();

        thread::spawn(move || {
            let Ok(listener) = TcpListener::bind(("127.0.0.1", port)) else {
                return;
            };
            let _ = listener.set_nonblocking(true);

            while running.load(Ordering::Relaxed) {
                match listener.accept() {
                    Ok((mut stream, _)) => {
                        let _ = stream.set_nonblocking(false);
                        let _ = stream.set_nodelay(true);
                        let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
                        let _ = stream.set_write_timeout(Some(Duration::from_millis(500)));

                        let mut req_buf = [0u8; 2048];
                        let Ok(n) = stream.read(&mut req_buf) else {
                            continue;
                        };
                        let req = String::from_utf8_lossy(&req_buf[..n]);

                        if let Some(ws_key) = extract_ws_key(&req) {
                            let accept = ws_accept_key(&ws_key);
                            let resp = format!(
                                "HTTP/1.1 101 Switching Protocols\r\n\
                                 Upgrade: websocket\r\n\
                                 Connection: Upgrade\r\n\
                                 Sec-WebSocket-Accept: {accept}\r\n\r\n"
                            );
                            if stream.write_all(resp.as_bytes()).is_ok() {
                                // Bounded per-client queue (max 8 frames = ~133ms @ 60fps) + dedicated writer thread:
                                // a slow/stalled WebSocket client NEVER blocks receiver.rs from reading Pixel!
                                let (tx, rx) = mpsc::sync_channel::<Arc<Vec<u8>>>(8);
                                thread::spawn(move || {
                                    #[cfg(windows)]
                                    {
                                        extern "system" {
                                            fn GetCurrentThread() -> *mut std::ffi::c_void;
                                            fn SetThreadPriority(thread: *mut std::ffi::c_void, priority: i32) -> i32;
                                        }
                                        unsafe {
                                            SetThreadPriority(GetCurrentThread(), 1); // THREAD_PRIORITY_ABOVE_NORMAL
                                        }
                                    }
                                    while let Ok(frame) = rx.recv() {
                                        if stream.write_all(&frame).is_err() {
                                            break;
                                        }
                                    }
                                });
                                if let Ok(mut list) = clients_accept.lock() {
                                    list.push(WsClient {
                                        tx,
                                        awaiting_key: true,
                                    });
                                    if let Ok(mut cnt) = on_count.lock() {
                                        *cnt = list.len();
                                    }
                                }
                            }
                        } else {
                            let resp = format!(
                                "HTTP/1.1 200 OK\r\n\
                                 Content-Type: text/html; charset=utf-8\r\n\
                                 Cache-Control: no-store\r\n\
                                 Content-Length: {}\r\n\
                                 Connection: close\r\n\r\n{}",
                                VIEWER_HTML.len(),
                                VIEWER_HTML
                            );
                            let _ = stream.write_all(resp.as_bytes());
                        }
                    }
                    Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                        thread::sleep(Duration::from_millis(30));
                    }
                    Err(_) => thread::sleep(Duration::from_millis(100)),
                }
            }
        });

        Self { clients }
    }

    pub fn broadcast_binary(&self, payload: &[u8], is_key: bool, on_count: &Arc<Mutex<usize>>) {
        let frame = Arc::new(build_ws_binary_frame(payload));
        if let Ok(mut list) = self.clients.lock() {
            if list.is_empty() {
                return;
            }
            // Keyframe-safe dropping: if a client's queue overflows, wait for the next IDR keyframe
            // so the downstream H.264/HEVC decoder NEVER receives orphaned P-frames (zero artifacts!).
            list.retain_mut(|client| {
                if client.awaiting_key && !is_key {
                    return true;
                }
                match client.tx.try_send(Arc::clone(&frame)) {
                    Ok(()) => {
                        client.awaiting_key = false;
                        true
                    }
                    Err(TrySendError::Full(_)) => {
                        client.awaiting_key = true;
                        true
                    }
                    Err(TrySendError::Disconnected(_)) => false,
                }
            });
            if let Ok(mut cnt) = on_count.lock() {
                *cnt = list.len();
            }
        }
    }
}

fn extract_ws_key(req: &str) -> Option<String> {
    for line in req.lines() {
        let lower = line.to_ascii_lowercase();
        if lower.starts_with("sec-websocket-key:") {
            return Some(line.split_once(':')?.1.trim().to_string());
        }
    }
    None
}

fn build_ws_binary_frame(payload: &[u8]) -> Vec<u8> {
    let len = payload.len();
    let mut out = Vec::with_capacity(len + 10);
    out.push(0x82); // FIN + binary opcode
    if len <= 125 {
        out.push(len as u8);
    } else if len <= 65535 {
        out.push(126);
        out.push((len >> 8) as u8);
        out.push((len & 0xff) as u8);
    } else {
        out.push(127);
        out.extend_from_slice(&(len as u64).to_be_bytes());
    }
    out.extend_from_slice(payload);
    out
}

fn ws_accept_key(client_key: &str) -> String {
    let mut input = client_key.as_bytes().to_vec();
    input.extend_from_slice(b"258EAFA5-E914-47DA-95CA-C5AB0DC85B11");
    base64_encode(&sha1(&input))
}

fn sha1(data: &[u8]) -> [u8; 20] {
    let mut h0: u32 = 0x67452301;
    let mut h1: u32 = 0xEFCDAB89;
    let mut h2: u32 = 0x98BADCFE;
    let mut h3: u32 = 0x10325476;
    let mut h4: u32 = 0xC3D2E1F0;

    let bit_len = (data.len() as u64) * 8;
    let mut msg = data.to_vec();
    msg.push(0x80);
    while (msg.len() % 64) != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_be_bytes());

    for chunk in msg.chunks_exact(64) {
        let mut w = [0u32; 80];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                chunk[i * 4],
                chunk[i * 4 + 1],
                chunk[i * 4 + 2],
                chunk[i * 4 + 3],
            ]);
        }
        for i in 16..80 {
            w[i] = (w[i - 3] ^ w[i - 8] ^ w[i - 14] ^ w[i - 16]).rotate_left(1);
        }
        let (mut a, mut b, mut c, mut d, mut e) = (h0, h1, h2, h3, h4);
        for (i, &wi) in w.iter().enumerate() {
            let (f, k) = match i {
                0..=19 => ((b & c) | ((!b) & d), 0x5A827999),
                20..=39 => (b ^ c ^ d, 0x6ED9EBA1),
                40..=59 => ((b & c) | (b & d) | (c & d), 0x8F1BBCDC),
                _ => (b ^ c ^ d, 0xCA62C1D6),
            };
            let temp = a
                .rotate_left(5)
                .wrapping_add(f)
                .wrapping_add(e)
                .wrapping_add(k)
                .wrapping_add(wi);
            e = d;
            d = c;
            c = b.rotate_left(30);
            b = a;
            a = temp;
        }
        h0 = h0.wrapping_add(a);
        h1 = h1.wrapping_add(b);
        h2 = h2.wrapping_add(c);
        h3 = h3.wrapping_add(d);
        h4 = h4.wrapping_add(e);
    }

    let mut out = [0u8; 20];
    out[0..4].copy_from_slice(&h0.to_be_bytes());
    out[4..8].copy_from_slice(&h1.to_be_bytes());
    out[8..12].copy_from_slice(&h2.to_be_bytes());
    out[12..16].copy_from_slice(&h3.to_be_bytes());
    out[16..20].copy_from_slice(&h4.to_be_bytes());
    out
}

fn base64_encode(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity((input.len() + 2) / 3 * 4);
    for chunk in input.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = if chunk.len() > 1 { chunk[1] as u32 } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] as u32 } else { 0 };
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((n >> 18) & 63) as usize] as char);
        out.push(TABLE[((n >> 12) & 63) as usize] as char);
        out.push(if chunk.len() > 1 { TABLE[((n >> 6) & 63) as usize] as char } else { '=' });
        out.push(if chunk.len() > 2 { TABLE[(n & 63) as usize] as char } else { '=' });
    }
    out
}
