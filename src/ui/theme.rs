use std::sync::Arc;

use eframe::egui::{self, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, Stroke};

pub const ACCENT_SYSTEM: Color32 = Color32::from_rgb(167, 139, 250); // #a78bfa
pub const ACCENT_CPU: Color32 = Color32::from_rgb(96, 165, 250); // #60a5fa
pub const ACCENT_GPU: Color32 = Color32::from_rgb(52, 211, 153); // #34d399
pub const ACCENT_MEMORY: Color32 = Color32::from_rgb(251, 146, 60); // #fb923c
pub const ACCENT_DISK: Color32 = Color32::from_rgb(250, 204, 21); // #facc15
pub const ACCENT_MOBO: Color32 = Color32::from_rgb(244, 114, 182); // #f472b6
pub const ACCENT_NETWORK: Color32 = Color32::from_rgb(34, 211, 238); // #22d3ee

pub const TEXT_PRIMARY: Color32 = Color32::from_rgba_premultiplied(235, 235, 240, 255);
pub const TEXT_SECONDARY: Color32 = Color32::from_rgba_premultiplied(150, 155, 170, 255);
pub const TEXT_MUTED: Color32 = Color32::from_rgba_premultiplied(110, 115, 130, 255);
pub const COLOR_OK: Color32 = Color32::from_rgb(74, 222, 128);
pub const COLOR_WARN: Color32 = Color32::from_rgb(250, 204, 21);

pub const FONT_SEMIBOLD: &str = "outfit_semibold";
pub const FONT_BOLD: &str = "outfit_bold";

#[derive(Debug, Clone, Copy)]
pub struct Palette {
    pub sidebar_bg: Color32,
    pub content_bg: Color32,
    pub card_bg: Color32,
    pub card_border: Color32,
    pub divider: Color32,
}

impl Palette {
    pub fn for_mode(vibrancy_active: bool) -> Self {
        if vibrancy_active {
            Self {
                sidebar_bg: Color32::from_rgba_unmultiplied(10, 10, 14, 165),
                content_bg: Color32::from_rgba_unmultiplied(14, 14, 20, 120),
                card_bg: Color32::from_rgba_unmultiplied(255, 255, 255, 12),
                card_border: Color32::from_rgba_unmultiplied(255, 255, 255, 26),
                divider: Color32::from_rgba_unmultiplied(255, 255, 255, 22),
            }
        } else {
            Self {
                sidebar_bg: Color32::from_rgb(12, 13, 18),
                content_bg: Color32::from_rgb(17, 19, 27),
                card_bg: Color32::from_rgb(24, 27, 38),
                card_border: Color32::from_rgb(42, 47, 64),
                divider: Color32::from_rgb(36, 40, 56),
            }
        }
    }
}

pub fn configure_theme(ctx: &egui::Context, vibrancy_active: bool) {
    let mut fonts = FontDefinitions::default();

    fonts.font_data.insert(
        "outfit_regular".to_owned(),
        Arc::new(FontData::from_static(include_bytes!(
            "../../assets/fonts/Outfit-Regular.ttf"
        ))),
    );
    fonts.font_data.insert(
        FONT_SEMIBOLD.to_owned(),
        Arc::new(FontData::from_static(include_bytes!(
            "../../assets/fonts/Outfit-SemiBold.ttf"
        ))),
    );
    fonts.font_data.insert(
        FONT_BOLD.to_owned(),
        Arc::new(FontData::from_static(include_bytes!(
            "../../assets/fonts/Outfit-Bold.ttf"
        ))),
    );

    if let Some(prop) = fonts.families.get_mut(&FontFamily::Proportional) {
        prop.insert(0, "outfit_regular".to_owned());
    }
    fonts.families.insert(
        FontFamily::Name(FONT_SEMIBOLD.into()),
        vec![FONT_SEMIBOLD.to_owned(), "outfit_regular".to_owned()],
    );
    fonts.families.insert(
        FontFamily::Name(FONT_BOLD.into()),
        vec![FONT_BOLD.to_owned(), "outfit_regular".to_owned()],
    );

    ctx.set_fonts(fonts);

    let palette = Palette::for_mode(vibrancy_active);
    let mut visuals = egui::Visuals::dark();
    visuals.panel_fill = palette.content_bg;
    visuals.window_fill = palette.card_bg;
    visuals.widgets.noninteractive.bg_fill = palette.card_bg;
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, TEXT_PRIMARY);
    visuals.widgets.inactive.corner_radius = CornerRadius::same(8);
    visuals.widgets.hovered.corner_radius = CornerRadius::same(8);
    visuals.widgets.active.corner_radius = CornerRadius::same(8);
    visuals.widgets.inactive.expansion = 0.0;
    visuals.widgets.hovered.expansion = 0.0;
    visuals.widgets.active.expansion = 0.0;
    visuals.widgets.hovered.bg_fill = Color32::from_rgba_unmultiplied(96, 165, 250, 48);
    visuals.widgets.active.bg_fill = Color32::from_rgba_unmultiplied(96, 165, 250, 64);
    ctx.set_visuals(visuals);
}
