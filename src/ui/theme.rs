use std::sync::Arc;

use eframe::egui::{self, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, Stroke};

pub const ACCENT_SYSTEM: Color32 = Color32::from_rgb(167, 139, 250); // #a78bfa
pub const ACCENT_CPU: Color32 = Color32::from_rgb(96, 165, 250); // #60a5fa
pub const ACCENT_GPU: Color32 = Color32::from_rgb(52, 211, 153); // #34d399
pub const ACCENT_MEMORY: Color32 = Color32::from_rgb(251, 146, 60); // #fb923c
pub const ACCENT_DISK: Color32 = Color32::from_rgb(250, 204, 21); // #facc15
pub const ACCENT_MOBO: Color32 = Color32::from_rgb(244, 114, 182); // #f472b6
pub const ACCENT_NETWORK: Color32 = Color32::from_rgb(34, 211, 238); // #22d3ee

/// Switch between the sober single-accent Variant A (`Sober`) and the legacy
/// per-category accent palette (`MultiAccent`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThemeVariant {
    Sober,
    MultiAccent,
}

pub const ACTIVE_VARIANT: ThemeVariant = ThemeVariant::Sober;

pub const TEXT_PRIMARY: Color32 = Color32::from_rgba_premultiplied(238, 240, 246, 255);
pub const TEXT_TITLE: Color32 = Color32::from_rgba_premultiplied(214, 219, 230, 255);
pub const TEXT_SECONDARY: Color32 = Color32::from_rgba_premultiplied(176, 182, 196, 255);
pub const TEXT_MUTED: Color32 = Color32::from_rgba_premultiplied(148, 154, 170, 255);
pub const ICON_SUBTLE: Color32 = Color32::from_rgba_premultiplied(164, 172, 188, 255);
pub const COLOR_OK: Color32 = Color32::from_rgb(74, 222, 128);
pub const COLOR_WARN: Color32 = Color32::from_rgb(250, 204, 21);
pub const COLOR_DANGER: Color32 = Color32::from_rgb(248, 113, 113);

/// Distinct network series colors (solid blue vs dashed violet, never colliding with warn/danger).
pub const NET_DOWNLOAD_COLOR: Color32 = ACCENT_CPU;
pub const NET_UPLOAD_COLOR: Color32 = Color32::from_rgb(192, 132, 252); // #c084fc

pub fn accent_primary() -> Color32 {
    ACCENT_CPU
}

pub fn card_title_color(category_accent: Color32) -> Color32 {
    match ACTIVE_VARIANT {
        ThemeVariant::Sober => TEXT_TITLE,
        ThemeVariant::MultiAccent => category_accent,
    }
}

pub fn card_icon_color(category_accent: Color32) -> Color32 {
    match ACTIVE_VARIANT {
        ThemeVariant::Sober => ICON_SUBTLE,
        ThemeVariant::MultiAccent => category_accent,
    }
}

pub fn chart_line_color(category_accent: Color32) -> Color32 {
    match ACTIVE_VARIANT {
        ThemeVariant::Sober => accent_primary(),
        ThemeVariant::MultiAccent => category_accent,
    }
}

pub fn tab_accent(category_accent: Color32) -> Color32 {
    match ACTIVE_VARIANT {
        ThemeVariant::Sober => accent_primary(),
        ThemeVariant::MultiAccent => category_accent,
    }
}

pub fn temperature_color(celsius: f64) -> Color32 {
    if celsius > 85.0 {
        COLOR_DANGER
    } else if celsius > 70.0 {
        COLOR_WARN
    } else {
        TEXT_PRIMARY
    }
}

pub fn usage_color(percent: f64, normal_accent: Color32) -> Color32 {
    if percent >= 90.0 {
        COLOR_DANGER
    } else if percent >= 80.0 {
        COLOR_WARN
    } else {
        normal_accent
    }
}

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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_temperature_color_thresholds() {
        assert_eq!(temperature_color(45.0), TEXT_PRIMARY);
        assert_eq!(temperature_color(70.0), TEXT_PRIMARY);
        assert_eq!(temperature_color(70.01), COLOR_WARN);
        assert_eq!(temperature_color(85.0), COLOR_WARN);
        assert_eq!(temperature_color(85.01), COLOR_DANGER);
    }

    #[test]
    fn test_usage_color_thresholds() {
        assert_eq!(usage_color(50.0, ACCENT_CPU), ACCENT_CPU);
        assert_eq!(usage_color(79.99, ACCENT_CPU), ACCENT_CPU);
        assert_eq!(usage_color(80.0, ACCENT_CPU), COLOR_WARN);
        assert_eq!(usage_color(89.99, ACCENT_CPU), COLOR_WARN);
        assert_eq!(usage_color(90.0, ACCENT_CPU), COLOR_DANGER);
        assert_eq!(usage_color(98.0, ACCENT_CPU), COLOR_DANGER);
    }

    fn relative_luminance(c: Color32) -> f64 {
        let lin = |ch: u8| {
            let s = ch as f64 / 255.0;
            if s <= 0.03928 {
                s / 12.92
            } else {
                ((s + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * lin(c.r()) + 0.7152 * lin(c.g()) + 0.0722 * lin(c.b())
    }

    fn contrast_ratio(fg: Color32, bg: Color32) -> f64 {
        let l1 = relative_luminance(fg);
        let l2 = relative_luminance(bg);
        let (hi, lo) = if l1 > l2 { (l1, l2) } else { (l2, l1) };
        (hi + 0.05) / (lo + 0.05)
    }

    #[test]
    fn test_secondary_text_contrast_wcag_aa() {
        let card_bg = Palette::for_mode(false).card_bg;
        assert!(contrast_ratio(TEXT_SECONDARY, card_bg) >= 4.5);
        assert!(contrast_ratio(TEXT_MUTED, card_bg) >= 4.5);
        assert!(contrast_ratio(TEXT_TITLE, card_bg) >= 4.5);
    }
}
