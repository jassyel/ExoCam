use eframe::egui::{
    self, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Stroke,
};

const FONT_REGULAR: &[u8] = include_bytes!("../assets/fonts/outfit_regular.ttf");
const FONT_BOLD: &[u8] = include_bytes!("../assets/fonts/outfit_bold.ttf");
const FONT_EXTRABOLD: &[u8] = include_bytes!("../assets/fonts/outfit_extrabold.ttf");

// ── ExoWave Carbon Obsidian Design Tokens ─────────────────────────────────────
pub const BG_VOID: Color32 = Color32::from_rgb(16, 18, 23);
pub const BG_PANEL: Color32 = Color32::from_rgb(28, 31, 38);
pub const BG_SURFACE: Color32 = Color32::from_rgb(34, 38, 46);
pub const BG_ELEVATED: Color32 = Color32::from_rgb(44, 49, 59);
pub const BORDER_SUBTLE: Color32 = Color32::from_rgb(52, 58, 69);
pub const BORDER_STRONG: Color32 = Color32::from_rgb(72, 80, 96);
pub const TEXT_PRIMARY: Color32 = Color32::from_rgb(238, 241, 246);
pub const TEXT_SECONDARY: Color32 = Color32::from_rgb(174, 182, 196);
pub const TEXT_MUTED: Color32 = Color32::from_rgb(118, 126, 142);
pub const ACCENT_CYAN: Color32 = Color32::from_rgb(34, 211, 238);
pub const ACCENT_PINK: Color32 = Color32::from_rgb(236, 72, 153);
pub const ACCENT_EMERALD: Color32 = Color32::from_rgb(16, 185, 129);
pub const ACCENT_RED: Color32 = Color32::from_rgb(239, 68, 68);

pub fn install_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    fonts.font_data.insert(
        "outfit_regular".to_owned(),
        FontData::from_static(FONT_REGULAR).into(),
    );
    fonts.font_data.insert(
        "outfit_bold".to_owned(),
        FontData::from_static(FONT_BOLD).into(),
    );
    fonts.font_data.insert(
        "outfit_extrabold".to_owned(),
        FontData::from_static(FONT_EXTRABOLD).into(),
    );
    if let Some(vec) = fonts.families.get_mut(&FontFamily::Proportional) {
        vec.insert(0, "outfit_regular".to_owned());
    }
    fonts.families.insert(
        FontFamily::Name("OutfitBold".into()),
        vec!["outfit_bold".to_owned(), "outfit_regular".to_owned()],
    );
    fonts.families.insert(
        FontFamily::Name("OutfitExtraBold".into()),
        vec!["outfit_extrabold".to_owned(), "outfit_bold".to_owned()],
    );
    ctx.set_fonts(fonts);
}

pub fn brand_extrabold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("OutfitExtraBold".into()))
}

pub fn brand_bold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("OutfitBold".into()))
}

pub fn configure_style(ctx: &egui::Context) {
    ctx.set_theme(egui::Theme::Dark);
    let mut style = (*ctx.style()).clone();
    style.visuals = egui::Visuals::dark();
    style.visuals.dark_mode = true;
    style.visuals.panel_fill = BG_VOID;
    style.visuals.window_fill = BG_PANEL;
    style.visuals.window_stroke = Stroke::new(1.0_f32, BORDER_SUBTLE);
    style.visuals.window_corner_radius = CornerRadius::same(10);
    style.visuals.override_text_color = Some(TEXT_PRIMARY);
    style.visuals.widgets.inactive.bg_fill = BG_ELEVATED;
    style.visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, BORDER_SUBTLE);
    style.visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, TEXT_SECONDARY);
    style.visuals.widgets.inactive.corner_radius = CornerRadius::same(6);
    style.visuals.widgets.hovered.bg_fill = Color32::from_rgb(38, 44, 56);
    style.visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, BORDER_STRONG);
    style.visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, TEXT_PRIMARY);
    style.visuals.widgets.hovered.corner_radius = CornerRadius::same(6);
    style.visuals.widgets.active.bg_fill = Color32::from_rgb(20, 62, 76);
    style.visuals.widgets.active.bg_stroke = Stroke::new(1.0_f32, ACCENT_CYAN);
    style.visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, Color32::WHITE);
    style.visuals.widgets.active.corner_radius = CornerRadius::same(6);
    ctx.set_style(style);
}

pub fn lerp_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    Color32::from_rgba_unmultiplied(
        (a.r() as f32 + (b.r() as f32 - a.r() as f32) * t) as u8,
        (a.g() as f32 + (b.g() as f32 - a.g() as f32) * t) as u8,
        (a.b() as f32 + (b.b() as f32 - a.b() as f32) * t) as u8,
        (a.a() as f32 + (b.a() as f32 - a.a() as f32) * t) as u8,
    )
}
