use eframe::egui::{
    self, Color32, CornerRadius, FontFamily, FontId, Frame, Margin, RichText, Stroke,
};

use super::theme::{self, Palette, FONT_BOLD, FONT_SEMIBOLD};

pub fn bold_text(text: impl Into<String>, size: f32) -> RichText {
    RichText::new(text).font(FontId::new(size, FontFamily::Name(FONT_BOLD.into())))
}

pub fn semibold_text(text: impl Into<String>, size: f32) -> RichText {
    RichText::new(text).font(FontId::new(size, FontFamily::Name(FONT_SEMIBOLD.into())))
}

pub fn page_title(ui: &mut egui::Ui, title: &str) {
    ui.label(bold_text(title, 22.0).color(theme::TEXT_PRIMARY));
    ui.add_space(10.0);
}

pub fn glass_card(
    ui: &mut egui::Ui,
    palette: Palette,
    accent_tint: Option<Color32>,
    add_contents: impl FnOnce(&mut egui::Ui),
) {
    let (fill, border) = if let Some(accent) = accent_tint {
        (
            Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 24),
            Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 64),
        )
    } else {
        (palette.card_bg, palette.card_border)
    };

    Frame::new()
        .fill(fill)
        .stroke(Stroke::new(1.0, border))
        .corner_radius(CornerRadius::same(14))
        .inner_margin(Margin::same(16))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add_contents(ui);
        });
}

pub fn card_header(ui: &mut egui::Ui, title: &str, color: Color32, palette: Palette) {
    ui.label(semibold_text(title, 16.0).color(color));
    ui.add_space(4.0);
    let (rect, _) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), 1.0), egui::Sense::hover());
    ui.painter().rect_filled(rect, 0.0, palette.divider);
    ui.add_space(8.0);
}

pub fn kv_row(ui: &mut egui::Ui, label: &str, value: &str) {
    ui.horizontal_wrapped(|ui| {
        ui.label(semibold_text(format!("{label}:"), 13.5).color(theme::TEXT_SECONDARY));
        ui.label(RichText::new(value).size(13.5).color(theme::TEXT_PRIMARY));
    });
}

pub fn kv_bool_row(ui: &mut egui::Ui, label: &str, active: bool, yes: &str, no: &str) {
    ui.horizontal_wrapped(|ui| {
        ui.label(semibold_text(format!("{label}:"), 13.5).color(theme::TEXT_SECONDARY));
        let (text, color) = if active {
            (yes, theme::COLOR_OK)
        } else {
            (no, theme::TEXT_MUTED)
        };
        ui.label(semibold_text(text, 13.5).color(color));
    });
}

pub fn metric_tile(ui: &mut egui::Ui, label: &str, value: &str) {
    ui.vertical(|ui| {
        ui.label(RichText::new(label).size(12.0).color(theme::TEXT_SECONDARY));
        ui.label(semibold_text(value, 16.0).color(theme::TEXT_PRIMARY));
    });
}

pub fn badge(ui: &mut egui::Ui, text: &str, color: Color32) {
    Frame::new()
        .fill(Color32::from_rgba_unmultiplied(
            color.r(),
            color.g(),
            color.b(),
            36,
        ))
        .stroke(Stroke::new(
            1.0,
            Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 90),
        ))
        .corner_radius(CornerRadius::same(6))
        .inner_margin(Margin::symmetric(8, 3))
        .show(ui, |ui| {
            ui.add(
                egui::Label::new(semibold_text(text, 11.5).color(color))
                    .wrap_mode(egui::TextWrapMode::Extend),
            );
        });
}

pub fn usage_bar(ui: &mut egui::Ui, fraction: f32, color: Color32) {
    let frac = fraction.clamp(0.0, 1.0);
    let desired = egui::vec2(ui.available_width(), 8.0);
    let (rect, _) = ui.allocate_exact_size(desired, egui::Sense::hover());
    ui.painter().rect_filled(
        rect,
        CornerRadius::same(4),
        Color32::from_rgba_unmultiplied(255, 255, 255, 18),
    );
    let mut fill_rect = rect;
    fill_rect.set_width(rect.width() * frac);
    ui.painter()
        .rect_filled(fill_rect, CornerRadius::same(4), color);
}

pub fn section_unavailable(ui: &mut egui::Ui, palette: Palette, section_name: &str, reason: &str) {
    glass_card(ui, palette, None, |ui| {
        ui.label(
            semibold_text(format!("{section_name}: Indisponível"), 14.0).color(theme::COLOR_WARN),
        );
        ui.add_space(4.0);
        ui.label(RichText::new(reason).size(12.5).color(theme::TEXT_MUTED));
    });
}
