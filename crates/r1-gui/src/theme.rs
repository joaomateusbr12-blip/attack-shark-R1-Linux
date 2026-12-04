use egui::{Color32, CornerRadius, Margin, Sense, Stroke, Style, Visuals};

// OLED-black and purple palette with high-contrast gray controls.
// AMOLED black and vivid purple palette.
pub const BG_CANVAS: Color32 = Color32::from_rgb(0, 0, 0);
pub const BG_CARD: Color32 = Color32::from_rgb(3, 0, 7);
pub const BG_SURFACE: Color32 = Color32::from_rgb(10, 0, 20);
pub const BG_TILE: Color32 = Color32::from_rgb(20, 0, 38);
pub const BG_TILE_HOVER: Color32 = Color32::from_rgb(65, 0, 125);
pub const BORDER_SUBTLE: Color32 = Color32::from_rgb(110, 35, 180);
pub const ACCENT_CRIMSON: Color32 = Color32::from_rgb(180, 0, 255);
pub const ACCENT_CRIMSON_HOVER: Color32 = Color32::from_rgb(225, 70, 255);
pub const TEXT_PRIMARY: Color32 = Color32::from_rgb(255, 255, 255);
pub const TEXT_MUTED: Color32 = Color32::from_rgb(205, 190, 220);
pub const STATUS_OK: Color32 = Color32::from_rgb(46, 204, 113);
pub const STATUS_WARN: Color32 = Color32::from_rgb(243, 156, 18);

/// Apply the dark Attack Shark R1 theme to an [`egui::Context`].
pub fn apply_theme(ctx: &egui::Context) {
    let mut style = Style::default();
    let mut visuals = Visuals::dark();

    visuals.panel_fill = BG_CANVAS;
    visuals.window_fill = BG_CARD;
    visuals.extreme_bg_color = Color32::from_rgb(0, 0, 0);
    visuals.faint_bg_color = BG_SURFACE;

    visuals.widgets.noninteractive.bg_fill = BG_CARD;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, BORDER_SUBTLE);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, TEXT_PRIMARY);

    visuals.widgets.inactive.bg_fill = Color32::from_rgb(74, 74, 82);
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, Color32::from_rgb(190, 186, 198));
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, TEXT_PRIMARY);

    visuals.widgets.hovered.bg_fill = Color32::from_rgb(104, 82, 118);
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, ACCENT_CRIMSON_HOVER);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.5_f32, TEXT_PRIMARY);

    visuals.widgets.active.bg_fill = ACCENT_CRIMSON;
    visuals.widgets.active.bg_stroke = Stroke::new(1.0_f32, ACCENT_CRIMSON_HOVER);
    visuals.widgets.active.fg_stroke = Stroke::new(1.5_f32, Color32::WHITE);

    visuals.selection.bg_fill = ACCENT_CRIMSON;
    visuals.selection.stroke = Stroke::new(1.0_f32, Color32::WHITE);

    visuals.window_corner_radius = CornerRadius::same(14);
    visuals.widgets.noninteractive.corner_radius = CornerRadius::same(10);
    visuals.widgets.inactive.corner_radius = CornerRadius::same(10);
    visuals.widgets.hovered.corner_radius = CornerRadius::same(10);
    visuals.widgets.active.corner_radius = CornerRadius::same(10);

    style.visuals = visuals;
    // Slightly larger typography for readability.
    for size in style.text_styles.values_mut() {
        size.size += 0.5;
    }
    style.spacing.item_spacing = egui::vec2(8.0, 8.0);
    style.spacing.button_padding = egui::vec2(10.0, 6.0);
    style.spacing.window_margin = Margin::same(12);
    ctx.set_style(style);
}

/// Draw a styled section card container.
pub fn card_frame() -> egui::Frame {
    egui::Frame::NONE
        .fill(BG_CARD)
        .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
        .corner_radius(CornerRadius::same(14))
        .inner_margin(Margin::same(16))
}

/// Paint an antialiased vector circle status dot (avoids Unicode font tofu glyphs).
pub fn draw_status_dot(ui: &mut egui::Ui, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(10.0, 14.0), Sense::hover());
    ui.painter().circle_filled(rect.center(), 4.5_f32, color);
}
