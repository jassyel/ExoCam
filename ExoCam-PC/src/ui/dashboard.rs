use crate::receiver::{OutputMode, StreamStats};
use crate::theme::{
    brand_bold, brand_extrabold, ACCENT_CYAN, ACCENT_EMERALD, ACCENT_PINK, ACCENT_RED, BG_SURFACE,
    BORDER_SUBTLE, TEXT_MUTED, TEXT_PRIMARY, TEXT_SECONDARY,
};
use crate::ui::components::{action_button, card_frame, metric_card, pill_badge, status_dot_label, toggle_chip};
use crate::ExoCamApp;
use eframe::egui::{self, Color32, CornerRadius, RichText, Stroke, Vec2};
use std::process::Command;

pub fn draw_dashboard(app: &mut ExoCamApp, ctx: &egui::Context, ui: &mut egui::Ui, stats: &StreamStats, time: f64) {
    let obs_url = format!("http://127.0.0.1:{}", app.web_port);

    // ── Header ───────────────────────────────────────────────────────────────
    ui.horizontal(|ui| {
        ui.label(RichText::new("EXOCAM").font(brand_extrabold(26.0)).color(TEXT_PRIMARY));
        ui.add_space(6.0);
        ui.label(RichText::new("STUDIO").font(brand_bold(11.0)).color(ACCENT_CYAN));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let (dot_col, badge_text) = if stats.connected {
                (ACCENT_EMERALD, "EN VIVO")
            } else {
                (ACCENT_RED, "STANDBY")
            };
            pill_badge(ui, badge_text, dot_col);
        });
    });

    ui.add_space(14.0);

    // ── Connection strip ─────────────────────────────────────────────────────
    card_frame().show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(RichText::new("ENDPOINT LOCAL").font(brand_bold(10.0)).color(ACCENT_CYAN));
                ui.add_space(2.0);
                ui.label(
                    RichText::new(format!("{}:{}", app.local_ip, app.port))
                        .font(brand_extrabold(18.0))
                        .color(TEXT_PRIMARY),
                );
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if stats.connected {
                    ui.vertical(|ui| {
                        ui.label(
                            RichText::new(&stats.peer_addr)
                                .font(brand_bold(12.5))
                                .color(ACCENT_EMERALD),
                        );
                        ui.label(RichText::new("Pixel sincronizado").size(10.5).color(TEXT_MUTED));
                    });
                } else {
                    ui.label(RichText::new("Esperando conexión").size(11.5).color(TEXT_MUTED));
                }
            });
        });
    });

    ui.add_space(10.0);

    // ── Stream Telemetry ─────────────────────────────────────────────────────
    ui.columns(3, |cols| {
        let fps_val = if stats.connected { format!("{:.0} fps", stats.fps) } else { "—".into() };
        let res_val = if stats.width > 0 { format!("{}×{}", stats.width, stats.height) } else { "—".into() };
        let br_val = if stats.connected { format!("{:.2} Mbps", stats.bitrate_mbps) } else { "0.00 Mbps".into() };

        metric_card(&mut cols[0], "FLUIDEZ", &fps_val, &stats.codec_name, ACCENT_EMERALD);
        metric_card(&mut cols[1], "BITRATE", &br_val, "LAN / Hotspot", ACCENT_CYAN);
        metric_card(&mut cols[2], "RESOLUCIÓN", &res_val, &format!("{} fps target", app.remote_fps), ACCENT_PINK);
    });

    ui.add_space(10.0);

    // ── Hardware Health ──────────────────────────────────────────────────────
    ui.columns(3, |cols| {
        let (pixel_val, pixel_sub, pixel_col) = if stats.connected && stats.pixel_temp_c > 0.0 {
            let state = if stats.pixel_charging { "Cargando" } else { "Batería" };
            let col = if stats.pixel_temp_c >= 45.0 {
                ACCENT_RED
            } else if stats.pixel_temp_c >= 41.0 {
                Color32::from_rgb(250, 204, 21)
            } else {
                ACCENT_EMERALD
            };
            (format!("{:.1}°C", stats.pixel_temp_c), format!("{}% • {}", stats.pixel_battery_pct, state), col)
        } else {
            ("—".into(), "Sin lectura".into(), TEXT_MUTED)
        };

        let cpu_col = if stats.pc_cpu_pct >= 85.0 { ACCENT_RED } else { ACCENT_PINK };

        metric_card(&mut cols[0], "DISPOSITIVO", &pixel_val, &pixel_sub, pixel_col);
        metric_card(&mut cols[1], "PC CPU", &format!("{:.0}%", stats.pc_cpu_pct), "Total sistema", cpu_col);
        metric_card(
            &mut cols[2],
            "MODO DPC",
            "0 LAG",
            "Sin polling GPU",
            ACCENT_EMERALD,
        );
    });

    ui.add_space(10.0);

    // ── Remote Control (Organized 2-row grid) ────────────────────────────────
    card_frame().show(ui, |ui| {
        ui.add_enabled_ui(stats.connected, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new("CONTROL REMOTO").font(brand_bold(10.0)).color(ACCENT_CYAN));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(
                        RichText::new(if stats.connected { "En línea" } else { "Desconectado" })
                            .size(10.5)
                            .color(if stats.connected { ACCENT_EMERALD } else { TEXT_MUTED }),
                    );
                });
            });
            ui.add_space(10.0);

            // Row 1: Video (Resolución • FPS • Códec)
            ui.horizontal(|ui| {
                let is_4k = stats.width >= 3840;
                let is_hevc = stats.codec_name == "HEVC";

                ui.label(RichText::new("Res").size(10.5).color(TEXT_MUTED));
                if toggle_chip(ui, !is_4k, "1080p", ACCENT_CYAN).clicked() {
                    app.send_cmd("RES:1080");
                }
                if toggle_chip(ui, is_4k, "4K", ACCENT_CYAN).clicked() {
                    app.send_cmd("RES:4K");
                }

                ui.add_space(12.0);
                ui.label(RichText::new("FPS").size(10.5).color(TEXT_MUTED));
                if toggle_chip(ui, app.remote_fps == 30, "30", ACCENT_EMERALD).clicked() {
                    app.remote_fps = 30;
                    app.send_cmd("FPS:30");
                }
                if toggle_chip(ui, app.remote_fps == 60, "60", ACCENT_EMERALD).clicked() {
                    app.remote_fps = 60;
                    app.send_cmd("FPS:60");
                }

                ui.add_space(12.0);
                ui.label(RichText::new("Códec").size(10.5).color(TEXT_MUTED));
                if toggle_chip(ui, !is_hevc, "H.264", ACCENT_PINK).clicked() {
                    app.send_cmd("CODEC:H264");
                }
                if toggle_chip(ui, is_hevc, "HEVC", ACCENT_PINK).clicked() {
                    app.send_cmd("CODEC:HEVC");
                }
            });

            ui.add_space(8.0);

            // Row 2: Camera & Device
            ui.horizontal(|ui| {
                ui.label(RichText::new("Lente").size(10.5).color(TEXT_MUTED));
                if toggle_chip(ui, app.remote_back, "Trasera", ACCENT_EMERALD).clicked() {
                    app.remote_back = true;
                    app.send_cmd("CAM:BACK");
                }
                if toggle_chip(ui, !app.remote_back, "Frontal", ACCENT_EMERALD).clicked() {
                    app.remote_back = false;
                    app.remote_torch = false;
                    app.send_cmd("CAM:FRONT");
                }

                ui.add_space(12.0);
                ui.label(RichText::new("Dispositivo").size(10.5).color(TEXT_MUTED));
                if toggle_chip(ui, app.remote_dim, "AMOLED Negro", ACCENT_CYAN).clicked() {
                    app.remote_dim = !app.remote_dim;
                    app.send_cmd(if app.remote_dim { "DIM:ON" } else { "DIM:OFF" });
                }
                if toggle_chip(ui, app.remote_torch, "Flash", Color32::from_rgb(250, 204, 21)).clicked() {
                    app.remote_torch = !app.remote_torch;
                    app.send_cmd(if app.remote_torch { "TORCH:ON" } else { "TORCH:OFF" });
                }
            });
        });
    });

    ui.add_space(10.0);

    // ── Output Mode ──────────────────────────────────────────────────────────
    card_frame().show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.label(RichText::new("SALIDA").font(brand_bold(10.0)).color(ACCENT_PINK));
            ui.add_space(8.0);
            for (m, label) in [
                (OutputMode::WebCodecs, "WebCodecs OBS"),
                (OutputMode::VirtualCam, "Cámara Virtual"),
                (OutputMode::Both, "Ambos"),
            ] {
                if toggle_chip(ui, app.output_mode == m, label, ACCENT_PINK).clicked() {
                    app.output_mode = m;
                    if let Some(ref r) = app.receiver {
                        r.set_output_mode(m);
                    }
                }
            }
        });
        ui.add_space(10.0);
        ui.horizontal(|ui| {
            if app.output_mode == OutputMode::VirtualCam {
                if stats.vcam_active {
                    status_dot_label(ui, "Unity Video Capture activo", ACCENT_EMERALD, 12.0);
                } else {
                    ui.label(RichText::new("Unity Video Capture (H.264)").color(TEXT_SECONDARY).size(12.0));
                }
            } else if stats.viewer_count > 0 {
                status_dot_label(ui, &format!("{} • OBS ({})", obs_url, stats.viewer_count), ACCENT_EMERALD, 12.5);
            } else {
                ui.label(RichText::new(&obs_url).font(brand_bold(12.5)).color(TEXT_PRIMARY));
            }

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if app.output_mode == OutputMode::VirtualCam || app.output_mode == OutputMode::Both {
                    if action_button(ui, "DRIVER", ACCENT_EMERALD, Color32::from_rgb(10, 12, 16), 78.0).clicked() {
                        let _ = Command::new("cmd")
                            .args(["/C", "start", "", r"F:\ExoCam\ExoCam-PC\vcam\Instalar_CamaraVirtual.bat"])
                            .spawn();
                    }
                }
                if app.output_mode != OutputMode::VirtualCam {
                    let copied = time < app.copied_until;
                    let col = if copied { ACCENT_EMERALD } else { ACCENT_CYAN };
                    if action_button(ui, if copied { "COPIADO" } else { "COPIAR URL" }, col, Color32::from_rgb(10, 12, 16), 98.0).clicked() {
                        ctx.copy_text(obs_url.clone());
                        app.copied_until = time + 2.0;
                    }
                    let btn = egui::Button::new(RichText::new("PROBAR").font(brand_bold(11.5)).color(TEXT_PRIMARY))
                        .fill(BG_SURFACE)
                        .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
                        .corner_radius(CornerRadius::same(8))
                        .min_size(Vec2::new(72.0, 34.0));
                    if ui.add(btn).clicked() {
                        let _ = Command::new("cmd").args(["/C", "start", "", &obs_url]).spawn();
                    }
                }
            });
        });
    });
}
