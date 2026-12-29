use crate::theme::{brand_bold, brand_extrabold, lerp_color, ACCENT_CYAN, ACCENT_PINK, TEXT_MUTED, TEXT_PRIMARY};
use eframe::egui::{self, Align2, Color32, CornerRadius, Mesh, Pos2, Rect, Shape, Stroke, TextureHandle, Vec2};

pub fn draw_splash_screen(
    ui: &mut egui::Ui,
    progress: f32,
    stage_text: &str,
    time: f32,
    logo_tex: Option<&TextureHandle>,
) {
    let card_rect = ui.available_rect_before_wrap();
    let card_w = card_rect.width();
    let card_h = card_rect.height();
    let p = ui.painter();

    // Pure dark obsidian gradient background
    let bg_top = Color32::from_rgb(10, 12, 16);
    let bg_bot = Color32::from_rgb(6, 7, 10);
    let mut bg_mesh = Mesh::default();
    bg_mesh.colored_vertex(card_rect.left_top(), bg_top);
    bg_mesh.colored_vertex(card_rect.right_top(), bg_top);
    bg_mesh.colored_vertex(card_rect.right_bottom(), bg_bot);
    bg_mesh.colored_vertex(card_rect.left_bottom(), bg_bot);
    bg_mesh.add_triangle(0, 1, 2);
    bg_mesh.add_triangle(0, 2, 3);
    p.add(Shape::mesh(bg_mesh));

    // Giant 12-vertex ExoWave X on the right
    let x_h = card_h * 0.88;
    let x_w = x_h * 0.72;
    let x_center = Pos2::new(card_rect.min.x + card_w * 0.80, card_rect.center().y - 4.0);
    let x_rect = Rect::from_center_size(x_center, Vec2::new(x_w, x_h));

    let (x0, x1, y0, y1) = (x_rect.min.x, x_rect.max.x, x_rect.min.y, x_rect.max.y);
    let (cx, cy) = (x_center.x, x_center.y);
    let a = x_w * 0.275;
    let notch_dy = x_h * (0.5 * x_w - a) / (x_w - a).max(1.0);

    let pts: [Pos2; 12] = [
        Pos2::new(x0, y0),
        Pos2::new(x0 + a, y0),
        Pos2::new(cx, y0 + notch_dy),
        Pos2::new(x1 - a, y0),
        Pos2::new(x1, y0),
        Pos2::new(cx + 0.5 * a, cy),
        Pos2::new(x1, y1),
        Pos2::new(x1 - a, y1),
        Pos2::new(cx, y1 - notch_dy),
        Pos2::new(x0 + a, y1),
        Pos2::new(x0, y1),
        Pos2::new(cx - 0.5 * a, cy),
    ];

    let mid_alpha = 20u8;
    let mut x_mesh = Mesh::default();
    x_mesh.colored_vertex(x_center, Color32::from_rgba_unmultiplied(115, 110, 175, mid_alpha));
    for &pt in &pts {
        let dist_y = ((pt.y - cy).abs() / (x_h * 0.5)).clamp(0.0, 1.0);
        let alpha = ((1.0 - dist_y.powf(1.35)) * mid_alpha as f32) as u8;
        x_mesh.colored_vertex(pt, Color32::from_rgba_unmultiplied(115, 110, 175, alpha));
    }
    for i in 0..12u32 {
        x_mesh.add_triangle(0, i + 1, ((i + 1) % 12) + 1);
    }
    p.add(Shape::mesh(x_mesh));

    // Animated neon ribbon along edges
    let mut cum_len = [0.0_f32; 13];
    for i in 0..12 {
        cum_len[i + 1] = cum_len[i] + pts[i].distance(pts[(i + 1) % 12]);
    }
    let total_perim = cum_len[12].max(1.0);
    let head_dist = (time * 0.14).fract() * total_perim;
    let tail_len = total_perim * 0.14;

    for i in 0..12 {
        let e0 = cum_len[i];
        let e1 = cum_len[i + 1];
        let edge_len = (e1 - e0).max(0.001);
        let p_start = pts[i];
        let p_end = pts[(i + 1) % 12];
        for shift in [0.0_f32, total_perim] {
            let t_start = (head_dist - tail_len) + shift;
            let t_end = head_dist + shift;
            let ov_a = e0.max(t_start);
            let ov_b = e1.min(t_end);
            if ov_b > ov_a {
                let u0 = (ov_a - e0) / edge_len;
                let u1 = (ov_b - e0) / edge_len;
                let q0 = Pos2::new(p_start.x + (p_end.x - p_start.x) * u0, p_start.y + (p_end.y - p_start.y) * u0);
                let q1 = Pos2::new(p_start.x + (p_end.x - p_start.x) * u1, p_start.y + (p_end.y - p_start.y) * u1);
                let prog = ((ov_b - t_start) / tail_len).clamp(0.0, 1.0);
                let col = lerp_color(ACCENT_CYAN, ACCENT_PINK, prog);
                let alpha = (prog.powf(1.8) * 210.0) as u8;
                p.line_segment([q0, q1], Stroke::new(2.2_f32, Color32::from_rgba_unmultiplied(col.r(), col.g(), col.b(), alpha)));
            }
        }
    }

    // Left-side robot icon + ExoCam branding (matching ExoWave splash composition)
    let left_x = card_rect.min.x + 56.0;
    let mid_y = card_rect.center().y - 24.0;

    if let Some(tex) = logo_tex {
        let icon_size = 76.0;
        let icon_rect = Rect::from_min_size(Pos2::new(left_x, mid_y - 38.0), Vec2::splat(icon_size));
        p.image(tex.id(), icon_rect, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
    }

    let text_x = left_x + 94.0;
    p.text(
        Pos2::new(text_x, mid_y - 12.0),
        Align2::LEFT_CENTER,
        "EXOCAM",
        brand_extrabold(42.0),
        TEXT_PRIMARY,
    );
    p.text(
        Pos2::new(text_x + 2.0, mid_y + 22.0),
        Align2::LEFT_CENTER,
        "STUDIO",
        brand_bold(12.0),
        ACCENT_CYAN,
    );

    // Smooth real-stage progress bar
    let bar_w = 320.0;
    let bar_rect = Rect::from_min_size(Pos2::new(left_x, mid_y + 68.0), Vec2::new(bar_w, 4.0));
    p.rect_filled(bar_rect, CornerRadius::same(2), Color32::from_rgb(28, 32, 42));
    let fill_w = (bar_w * progress.clamp(0.0, 1.0)).max(2.0);
    let fill_rect = Rect::from_min_size(bar_rect.min, Vec2::new(fill_w, 4.0));
    let bar_col = lerp_color(ACCENT_CYAN, ACCENT_PINK, progress);
    p.rect_filled(fill_rect, CornerRadius::same(2), bar_col);

    p.text(
        Pos2::new(left_x, mid_y + 88.0),
        Align2::LEFT_CENTER,
        stage_text,
        egui::FontId::proportional(12.0),
        TEXT_MUTED,
    );
}
