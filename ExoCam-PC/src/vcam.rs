use openh264::decoder::Decoder;
use openh264::formats::YUVSource;
use std::collections::VecDeque;
use std::ffi::c_void;
use std::ptr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread;

const SYNCHRONIZE: u32 = 0x0010_0000;
const EVENT_MODIFY_STATE: u32 = 0x0002;
const FILE_MAP_WRITE: u32 = 0x0002;
const INFINITE: u32 = 0xFFFF_FFFF;

#[repr(C)]
struct SharedMemHeader {
    max_size: u32,
    width: i32,
    height: i32,
    stride: i32,
    format: i32,
    resize_mode: i32,
    mirror_mode: i32,
    timeout: i32,
}

#[cfg(windows)]
extern "system" {
    fn OpenMutexA(access: u32, inherit: i32, name: *const u8) -> *mut c_void;
    fn CreateEventA(attrs: *mut c_void, manual: i32, initial: i32, name: *const u8) -> *mut c_void;
    fn OpenEventA(access: u32, inherit: i32, name: *const u8) -> *mut c_void;
    fn OpenFileMappingA(access: u32, inherit: i32, name: *const u8) -> *mut c_void;
    fn MapViewOfFile(mapping: *mut c_void, access: u32, off_hi: u32, off_lo: u32, bytes: usize) -> *mut c_void;
    fn UnmapViewOfFile(addr: *const c_void) -> i32;
    fn WaitForSingleObject(handle: *mut c_void, ms: u32) -> u32;
    fn ReleaseMutex(handle: *mut c_void) -> i32;
    fn SetEvent(handle: *mut c_void) -> i32;
    fn CloseHandle(handle: *mut c_void) -> i32;
}

struct UnityCaptureWriter {
    mutex: *mut c_void,
    want_event: *mut c_void,
    sent_event: *mut c_void,
    file_map: *mut c_void,
    view: *mut SharedMemHeader,
}

unsafe impl Send for UnityCaptureWriter {}

impl UnityCaptureWriter {
    fn new() -> Self {
        Self {
            mutex: ptr::null_mut(),
            want_event: ptr::null_mut(),
            sent_event: ptr::null_mut(),
            file_map: ptr::null_mut(),
            view: ptr::null_mut(),
        }
    }

    #[cfg(windows)]
    fn try_open(&mut self) -> bool {
        if !self.view.is_null() {
            return true;
        }
        unsafe {
            if self.mutex.is_null() {
                self.mutex = OpenMutexA(SYNCHRONIZE, 0, b"UnityCapture_Mutx\0".as_ptr());
                if self.mutex.is_null() {
                    return false;
                }
            }
            WaitForSingleObject(self.mutex, INFINITE);

            let ok = (|| {
                if self.want_event.is_null() {
                    self.want_event = CreateEventA(ptr::null_mut(), 0, 0, b"UnityCapture_Want\0".as_ptr());
                    if self.want_event.is_null() {
                        return false;
                    }
                }
                if self.sent_event.is_null() {
                    self.sent_event = OpenEventA(EVENT_MODIFY_STATE, 0, b"UnityCapture_Sent\0".as_ptr());
                    if self.sent_event.is_null() {
                        return false;
                    }
                }
                if self.file_map.is_null() {
                    self.file_map = OpenFileMappingA(FILE_MAP_WRITE, 0, b"UnityCapture_Data\0".as_ptr());
                    if self.file_map.is_null() {
                        return false;
                    }
                }
                let ptr_view = MapViewOfFile(self.file_map, FILE_MAP_WRITE, 0, 0, 0);
                if ptr_view.is_null() {
                    return false;
                }
                self.view = ptr_view as *mut SharedMemHeader;
                true
            })();

            ReleaseMutex(self.mutex);
            ok
        }
    }

    /// Parallel single-pass YUV420p -> bottom-up RGBA8 directly into UnityCapture shared memory.
    #[cfg(windows)]
    fn send_yuv420_parallel(
        &mut self,
        w: usize,
        h: usize,
        y_plane: &[u8],
        u_plane: &[u8],
        v_plane: &[u8],
        y_stride: usize,
        u_stride: usize,
        v_stride: usize,
    ) -> bool {
        if !self.try_open() {
            return false;
        }
        let data_size = w * h * 4;
        unsafe {
            if (*self.view).max_size < data_size as u32 {
                return false;
            }
            WaitForSingleObject(self.mutex, INFINITE);
            (*self.view).width = w as i32;
            (*self.view).height = h as i32;
            (*self.view).stride = w as i32;
            (*self.view).format = 0; // FORMAT_UINT8 (RGBA8)
            (*self.view).resize_mode = 1;
            (*self.view).mirror_mode = 0;
            (*self.view).timeout = 1000;

            let dst_base = (self.view as *mut u8).add(std::mem::size_of::<SharedMemHeader>());
            let dst_slice = std::slice::from_raw_parts_mut(dst_base, data_size);

            // Split into 4 horizontal bands processed in parallel (~1.5 ms total for 1080p!)
            let bands = 4usize;
            let rows_per_band = (h + bands - 1) / bands;
            let row_bytes = w * 4;

            thread::scope(|s| {
                for (band_idx, dst_band) in dst_slice.chunks_mut(rows_per_band * row_bytes).enumerate() {
                    let dst_y_start = band_idx * rows_per_band;
                    let band_rows = dst_band.len() / row_bytes;
                    s.spawn(move || {
                        for local_y in 0..band_rows {
                            let dst_y = dst_y_start + local_y;
                            let src_y = h - 1 - dst_y; // DirectShow bottom-up flip
                            let y_row = &y_plane[src_y * y_stride..src_y * y_stride + w];
                            let uv_y = src_y >> 1;
                            let u_row = &u_plane[uv_y * u_stride..];
                            let v_row = &v_plane[uv_y * v_stride..];
                            let out_row = &mut dst_band[local_y * row_bytes..(local_y + 1) * row_bytes];

                            for x in 0..w {
                                let yv = y_row[x] as i32;
                                let uv_x = x >> 1;
                                let u = u_row[uv_x] as i32 - 128;
                                let v = v_row[uv_x] as i32 - 128;

                                // Fast integer BT.601 YUV -> RGB
                                let c = (yv - 16).max(0) * 298;
                                let r = ((c + 409 * v + 128) >> 8).clamp(0, 255) as u8;
                                let g = ((c - 100 * u - 208 * v + 128) >> 8).clamp(0, 255) as u8;
                                let b = ((c + 516 * u + 128) >> 8).clamp(0, 255) as u8;

                                let o = x * 4;
                                out_row[o] = r;
                                out_row[o + 1] = g;
                                out_row[o + 2] = b;
                                out_row[o + 3] = 255;
                            }
                        }
                    });
                }
            });

            ReleaseMutex(self.mutex);
            SetEvent(self.sent_event);
        }
        true
    }
}

impl Drop for UnityCaptureWriter {
    fn drop(&mut self) {
        #[cfg(windows)]
        unsafe {
            if !self.view.is_null() {
                UnmapViewOfFile(self.view as *const c_void);
            }
            if !self.file_map.is_null() { CloseHandle(self.file_map); }
            if !self.sent_event.is_null() { CloseHandle(self.sent_event); }
            if !self.want_event.is_null() { CloseHandle(self.want_event); }
            if !self.mutex.is_null() { CloseHandle(self.mutex); }
        }
    }
}

pub struct VirtualCamBridge {
    queue: Arc<(Mutex<VecDeque<(bool, Vec<u8>)>>, Condvar)>,
    enabled: Arc<AtomicBool>,
    active_consumer: Arc<AtomicBool>,
    running: Arc<AtomicBool>,
}

impl VirtualCamBridge {
    pub fn start(running: Arc<AtomicBool>) -> Self {
        let queue = Arc::new((Mutex::new(VecDeque::<(bool, Vec<u8>)>::with_capacity(32)), Condvar::new()));
        let enabled = Arc::new(AtomicBool::new(false));
        let active_consumer = Arc::new(AtomicBool::new(false));

        let q_clone = queue.clone();
        let e_clone = enabled.clone();
        let a_clone = active_consumer.clone();
        let r_clone = running.clone();

        thread::spawn(move || {
            let mut decoder = match Decoder::new() {
                Ok(d) => d,
                Err(_) => return,
            };
            let mut writer = UnityCaptureWriter::new();
            let mut wait_key = true;

            while r_clone.load(Ordering::Relaxed) {
                let pkt = {
                    let (lock, cvar) = &*q_clone;
                    let mut guard = lock.lock().unwrap();
                    while guard.is_empty() && r_clone.load(Ordering::Relaxed) {
                        let (g, _) = cvar.wait_timeout(guard, std::time::Duration::from_millis(200)).unwrap();
                        guard = g;
                    }
                    // Strict low-latency cap: if > 5 frames queued, jump straight to latest keyframe
                    if guard.len() > 5 {
                        if let Some(pos) = guard.iter().rposition(|(is_k, _)| *is_k) {
                            for _ in 0..pos {
                                guard.pop_front();
                            }
                        }
                    }
                    guard.pop_front()
                };

                let Some((is_key, nal)) = pkt else { continue };
                if !e_clone.load(Ordering::Relaxed) {
                    a_clone.store(false, Ordering::Relaxed);
                    wait_key = true;
                    continue;
                }
                if wait_key {
                    if !is_key {
                        continue;
                    }
                    wait_key = false;
                }

                if let Ok(Some(yuv)) = decoder.decode(&nal) {
                    let (w, h) = yuv.dimensions();
                    if w > 0 && h > 0 {
                        let (ys, us, vs) = yuv.strides();
                        let sent = writer.send_yuv420_parallel(
                            w, h,
                            yuv.y(), yuv.u(), yuv.v(),
                            ys, us, vs,
                        );
                        a_clone.store(sent, Ordering::Relaxed);
                    }
                }
            }
        });

        Self {
            queue,
            enabled,
            active_consumer,
            running,
        }
    }

    pub fn set_enabled(&self, on: bool) {
        self.enabled.store(on, Ordering::Relaxed);
        if !on {
            self.active_consumer.store(false, Ordering::Relaxed);
            if let Ok(mut q) = self.queue.0.lock() {
                q.clear();
            }
        }
    }

    pub fn is_consumer_active(&self) -> bool {
        self.active_consumer.load(Ordering::Relaxed)
    }

    pub fn push_h264(&self, is_key: bool, nal: &[u8]) {
        if !self.enabled.load(Ordering::Relaxed) {
            return;
        }
        let (lock, cvar) = &*self.queue;
        if let Ok(mut guard) = lock.lock() {
            if guard.len() >= 12 {
                if let Some(pos) = guard.iter().rposition(|(k, _)| *k) {
                    for _ in 0..pos {
                        guard.pop_front();
                    }
                }
            }
            guard.push_back((is_key, nal.to_vec()));
            cvar.notify_one();
        }
    }
}

impl Drop for VirtualCamBridge {
    fn drop(&mut self) {
        self.running.store(false, Ordering::Relaxed);
        let (_, cvar) = &*self.queue;
        cvar.notify_all();
    }
}
