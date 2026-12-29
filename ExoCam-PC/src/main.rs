#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod receiver;
mod theme;
mod ui;
mod vcam;
mod ws_server;

use eframe::egui::{self, Color32, ColorImage, IconData, Margin, Pos2, Rect, Sense, Stroke, TextureHandle, Vec2, ViewportCommand};
use receiver::{local_ip, OutputMode, ReceiverHandle};
use theme::{brand_bold, configure_style, install_fonts, ACCENT_RED, BG_VOID, BORDER_SUBTLE, TEXT_MUTED, TEXT_PRIMARY};
use ui::dashboard::draw_dashboard;
use ui::splash::draw_splash_screen;

const ICON_PNG: &[u8] = include_bytes!("../assets/exocam_icon.png");

fn load_window_icon() -> Option<IconData> {
    let img = image::load_from_memory(ICON_PNG).ok()?.to_rgba8();
    let (width, height) = img.dimensions();
    Some(IconData {
        rgba: img.into_raw(),
        width,
        height,
    })
}

fn load_logo_texture(ctx: &egui::Context) -> Option<TextureHandle> {
    let img = image::load_from_memory(ICON_PNG).ok()?.to_rgba8();
    let size = [img.width() as usize, img.height() as usize];
    let color_img = ColorImage::from_rgba_unmultiplied(size, img.as_raw());
    Some(ctx.load_texture("exocam_logo", color_img, egui::TextureOptions::LINEAR))
}

pub struct ExoCamApp {
    splash_stage: u8,
    splash_progress: f32,
    splash_stage_text: String,
    splash_timer: f32,
    dashboard_fade: f32,
    show_splash: bool,
    logo_tex: Option<TextureHandle>,
    pub port: u16,
    pub web_port: u16,
    pub local_ip: String,
    pub receiver: Option<ReceiverHandle>,
    pub copied_until: f64,
    pub remote_dim: bool,
    pub remote_torch: bool,
    pub remote_back: bool,
    pub remote_fps: u8,
    pub output_mode: OutputMode,
}

impl ExoCamApp {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        install_fonts(&cc.egui_ctx);
        configure_style(&cc.egui_ctx);
        let logo_tex = load_logo_texture(&cc.egui_ctx);
        Self {
            splash_stage: 0,
            splash_progress: 0.08,
            splash_stage_text: "Detectando red local...".to_string(),
            splash_timer: 0.0,
            dashboard_fade: 0.0,
            show_splash: true,
            logo_tex,
            port: 9000,
            web_port: 9001,
            local_ip: String::new(),
            receiver: None,
            copied_until: 0.0,
            remote_dim: false,
            remote_torch: false,
            remote_back: true,
            remote_fps: 60,
            output_mode: OutputMode::WebCodecs,
        }
    }

    fn advance_startup(&mut self, dt: f32) {
        self.splash_timer += dt;
        match self.splash_stage {
            0 => {
                self.local_ip = local_ip();
                self.splash_stage = 1;
                self.splash_stage_text = format!("Red lista ({}) — iniciando servidor...", self.local_ip);
                self.splash_progress = 0.42;
            }
            1 if self.splash_timer >= 0.25 => {
                self.receiver = Some(ReceiverHandle::start(self.port, self.web_port));
                self.splash_stage = 2;
                self.splash_stage_text = "Iniciando WebCodecs GPU y cámara virtual...".to_string();
                self.splash_progress = 0.80;
            }
            2 if self.splash_timer >= 0.55 => {
                self.splash_stage = 3;
                self.splash_stage_text = "Listo".to_string();
                self.splash_progress = 1.0;
            }
            3 if self.splash_timer >= 0.78 => {
                self.show_splash = false;
                self.dashboard_fade = 0.0;
            }
            _ => {}
        }
    }

    fn draw_titlebar(&self, ctx: &egui::Context, ui: &mut egui::Ui) {
        let bar_h = 34.0;
        let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), bar_h), Sense::drag());
        if resp.drag_started() {
            ctx.send_viewport_cmd(ViewportCommand::StartDrag);
        }

        let p = ui.painter();
        p.rect_filled(rect, 0.0, BG_VOID);
        p.line_segment(
            [Pos2::new(rect.min.x, rect.max.y), Pos2::new(rect.max.x, rect.max.y)],
            Stroke::new(1.0_f32, BORDER_SUBTLE),
        );

        let mut x = rect.min.x + 12.0;
        if let Some(ref tex) = self.logo_tex {
            let icon_rect = Rect::from_center_size(Pos2::new(x + 9.0, rect.center().y), Vec2::splat(18.0));
            p.image(tex.id(), icon_rect, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
            x += 26.0;
        }
        p.text(
            Pos2::new(x, rect.center().y),
            egui::Align2::LEFT_CENTER,
            "ExoCam Studio",
            brand_bold(12.0),
            TEXT_MUTED,
        );

        // Close button
        let close_rect = Rect::from_min_size(Pos2::new(rect.max.x - 42.0, rect.min.y), Vec2::new(42.0, bar_h));
        let close_resp = ui.interact(close_rect, egui::Id::new("tb_close"), Sense::click());
        if close_resp.hovered() {
            p.rect_filled(close_rect, 0.0, ACCENT_RED);
        }
        p.text(
            close_rect.center(),
            egui::Align2::CENTER_CENTER,
            "×",
            egui::FontId::proportional(17.0),
            if close_resp.hovered() { Color32::WHITE } else { TEXT_PRIMARY },
        );
        if close_resp.clicked() {
            ctx.send_viewport_cmd(ViewportCommand::Close);
        }

        // Minimize button
        let min_rect = Rect::from_min_size(Pos2::new(rect.max.x - 84.0, rect.min.y), Vec2::new(42.0, bar_h));
        let min_resp = ui.interact(min_rect, egui::Id::new("tb_min"), Sense::click());
        if min_resp.hovered() {
            p.rect_filled(min_rect, 0.0, Color32::from_rgb(30, 34, 44));
        }
        p.text(
            min_rect.center(),
            egui::Align2::CENTER_CENTER,
            "—",
            egui::FontId::proportional(12.0),
            TEXT_PRIMARY,
        );
        if min_resp.clicked() {
            ctx.send_viewport_cmd(ViewportCommand::Minimized(true));
        }
    }

    pub fn send_cmd(&self, cmd: &str) {
        if let Some(ref r) = self.receiver {
            r.send_command(cmd);
        }
    }
}

impl eframe::App for ExoCamApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let (time, dt) = ctx.input(|i| (i.time, i.predicted_dt.min(0.05)));

        if self.show_splash {
            self.advance_startup(dt);
            egui::CentralPanel::default()
                .frame(egui::Frame::NONE.fill(BG_VOID))
                .show(ctx, |ui| {
                    draw_splash_screen(
                        ui,
                        self.splash_progress,
                        &self.splash_stage_text,
                        time as f32,
                        self.logo_tex.as_ref(),
                    );
                });
            ctx.request_repaint();
            return;
        }

        // Smooth fade-in transition from splash → dashboard
        if self.dashboard_fade < 1.0 {
            self.dashboard_fade = (self.dashboard_fade + dt * 3.8).min(1.0);
            ctx.request_repaint();
        }

        let stats = self
            .receiver
            .as_ref()
            .and_then(|r| r.stats.lock().ok().map(|s| s.clone()))
            .unwrap_or_default();

        egui::TopBottomPanel::top("custom_titlebar")
            .exact_height(34.0)
            .frame(egui::Frame::NONE.fill(BG_VOID))
            .show(ctx, |ui| {
                self.draw_titlebar(ctx, ui);
            });

        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(BG_VOID).inner_margin(Margin::same(20)))
            .show(ctx, |ui| {
                ui.multiply_opacity(self.dashboard_fade);
                draw_dashboard(self, ctx, ui, &stats, time);
            });

        ctx.request_repaint_after(std::time::Duration::from_millis(120));
    }
}

#[cfg(windows)]
fn harden_process_priority() {
    use std::ffi::c_void;
    #[repr(C)]
    struct ProcessPowerThrottlingState {
        version: u32,
        control_mask: u32,
        state_mask: u32,
    }
    #[link(name = "kernel32")]
    extern "system" {
        fn GetCurrentProcess() -> *mut c_void;
        fn SetPriorityClass(process: *mut c_void, priority_class: u32) -> i32;
        fn SetProcessInformation(
            process: *mut c_void,
            info_class: u32,
            info: *const c_void,
            info_size: u32,
        ) -> i32;
    }
    #[link(name = "winmm")]
    extern "system" {
        fn timeBeginPeriod(period: u32) -> u32;
    }
    const ABOVE_NORMAL_PRIORITY_CLASS: u32 = 0x0000_8000;
    const PROCESS_POWER_THROTTLING: u32 = 4;
    const POWER_THROTTLING_CURRENT_VERSION: u32 = 1;
    const EXECUTION_SPEED: u32 = 0x1;
    const IGNORE_TIMER_RESOLUTION: u32 = 0x4;

    unsafe {
        let proc = GetCurrentProcess();
        // Prevent Windows 11 Efficiency Mode (EcoQoS) & background timer throttling when a game has focus
        let state = ProcessPowerThrottlingState {
            version: POWER_THROTTLING_CURRENT_VERSION,
            control_mask: EXECUTION_SPEED | IGNORE_TIMER_RESOLUTION,
            state_mask: 0,
        };
        let _ = SetProcessInformation(
            proc,
            PROCESS_POWER_THROTTLING,
            &state as *const _ as *const c_void,
            std::mem::size_of::<ProcessPowerThrottlingState>() as u32,
        );
        let _ = SetPriorityClass(proc, ABOVE_NORMAL_PRIORITY_CLASS);
        let _ = timeBeginPeriod(1);
    }
}

fn main() -> eframe::Result<()> {
    #[cfg(windows)]
    harden_process_priority();

    let mut viewport = egui::ViewportBuilder::default()
        .with_inner_size([720.0, 655.0])
        .with_min_inner_size([720.0, 655.0])
        .with_max_inner_size([720.0, 655.0])
        .with_resizable(false)
        .with_decorations(false)
        .with_maximize_button(false)
        .with_title("ExoCam Studio");

    if let Some(icon) = load_window_icon() {
        viewport = viewport.with_icon(icon);
    }

    let options = eframe::NativeOptions {
        viewport,
        centered: true,
        ..Default::default()
    };
    eframe::run_native(
        "ExoCam Studio",
        options,
        Box::new(|cc| Ok(Box::new(ExoCamApp::new(cc)))),
    )
}
