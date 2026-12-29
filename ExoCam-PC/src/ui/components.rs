use crate::theme::{
    brand_bold, brand_extrabold, BG_PANEL, BG_SURFACE, BORDER_STRONG, BORDER_SUBTLE, TEXT_MUTED,
    TEXT_PRIMARY, TEXT_SECONDARY,
};
use eframe::egui::{self, Color32, CornerRadius, Margin, RichText, Stroke, Vec2};

pub fn card_frame() -> egui::Frame {
    egui::Frame::NONE
        .fill(BG_PANEL)
        .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::same(14))
}

pub fn pill_badge(ui: &mut egui::Ui, label: &str, color: Color32) {
    egui::Frame::NONE
        .fill(BG_SURFACE)
        .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
        .corner_radius(CornerRadius::same(16))
        .inner_margin(Margin::symmetric(12, 5))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                let (rect, _) = ui.allocate_exact_size(Vec2::splat(7.0), egui::Sense::hover());
                ui.painter().circle_filled(rect.center(), 3.5, color);
                ui.label(RichText::new(label).font(brand_bold(11.0)).color(color));
            });
        });
}

pub fn status_dot_label(ui: &mut egui::Ui, text: &str, color: Color32, size: f32) {
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(Vec2::splat(8.0), egui::Sense::hover());
        ui.painter().circle_filled(rect.center(), 3.5, color);
        ui.label(RichText::new(text).font(brand_bold(size)).color(color));
    });
}

pub fn metric_card(ui: &mut egui::Ui, title: &str, value: &str, sub: &str, color: Color32) {
    card_frame().show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        ui.label(RichText::new(title).font(brand_bold(10.0)).color(TEXT_MUTED));
        ui.add_space(3.0);
        ui.label(RichText::new(value).font(brand_extrabold(18.0)).color(color));
        if !sub.is_empty() {
            ui.add_space(1.0);
            ui.label(RichText::new(sub).size(10.5).color(TEXT_MUTED));
        }
    });
}

pub fn toggle_chip(ui: &mut egui::Ui, selected: bool, label: &str, active_color: Color32) -> egui::Response {
    let enabled = ui.is_enabled();
    let bg = if selected && enabled {
        Color32::from_rgba_unmultiplied(active_color.r(), active_color.g(), active_color.b(), 58)
    } else if selected {
        Color32::from_rgba_unmultiplied(active_color.r(), active_color.g(), active_color.b(), 28)
    } else {
        BG_SURFACE
    };
    let stroke_col = if selected && enabled {
        active_color
    } else if selected {
        Color32::from_rgba_unmultiplied(active_color.r(), active_color.g(), active_color.b(), 140)
    } else {
        BORDER_STRONG
    };
    let text_col = if selected && enabled {
        Color32::WHITE
    } else if enabled {
        TEXT_PRIMARY
    } else {
        TEXT_SECONDARY
    };
    let btn = egui::Button::new(RichText::new(label).font(brand_bold(11.5)).color(text_col))
        .fill(bg)
        .stroke(Stroke::new(1.0_f32, stroke_col))
        .corner_radius(CornerRadius::same(7))
        .min_size(Vec2::new(0.0, 29.0));
    ui.add(btn)
}

pub fn action_button(ui: &mut egui::Ui, label: &str, bg: Color32, fg: Color32, min_w: f32) -> egui::Response {
    let btn = egui::Button::new(RichText::new(label).font(brand_bold(11.5)).color(fg))
        .fill(bg)
        .corner_radius(CornerRadius::same(8))
        .min_size(Vec2::new(min_w, 34.0));
    ui.add(btn)
}
