use eframe::egui::{
    self, Color32, CornerRadius, FontFamily, FontId, Frame, Margin, RichText, Stroke,
};

use super::theme::{self, Palette, FONT_BOLD, FONT_SEMIBOLD};
use super::Tab;

pub(super) const CARD_GAP: f32 = 12.0;
pub(super) const GAP_AFTER_PAGE_HEADING: f32 = 14.0;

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

pub(super) fn hardware_page_heading(ui: &mut egui::Ui, tab: Tab, title: &str) {
    ui.allocate_ui_with_layout(
        egui::vec2(ui.available_width(), 40.0),
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| {
            ui.add(
                egui::Image::new(tab.icon_source())
                    .fit_to_exact_size(egui::vec2(36.0, 36.0))
                    .tint(theme::card_icon_color(tab.accent())),
            );
            ui.add_space(4.0);
            ui.label(bold_text(title, 27.0).color(theme::TEXT_PRIMARY));
        },
    );
    ui.add_space(GAP_AFTER_PAGE_HEADING);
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
    let desired = egui::vec2(ui.available_width(), 10.0);
    let (rect, _) = ui.allocate_exact_size(desired, egui::Sense::hover());
    ui.painter().rect_filled(
        rect,
        CornerRadius::same(5),
        Color32::from_rgba_unmultiplied(255, 255, 255, 18),
    );
    let mut fill_rect = rect;
    fill_rect.set_width(rect.width() * frac);
    ui.painter()
        .rect_filled(fill_rect, CornerRadius::same(5), color);
}

pub fn sparkline(
    ui: &mut egui::Ui,
    samples: &std::collections::VecDeque<f32>,
    color: Color32,
    fixed_max: Option<f32>,
    height: f32,
) {
    let desired = egui::vec2(ui.available_width(), height);
    let (rect, _) = ui.allocate_exact_size(desired, egui::Sense::hover());
    let painter = ui.painter();

    painter.rect_filled(
        rect,
        CornerRadius::same(6),
        Color32::from_rgba_unmultiplied(255, 255, 255, 8),
    );

    if samples.len() < 2 {
        return;
    }

    let max_val =
        fixed_max.unwrap_or_else(|| samples.iter().copied().fold(1.0_f32, f32::max).max(1.0));

    let pad = 4.0;
    let inner_w = (rect.width() - pad * 2.0).max(1.0);
    let inner_h = (rect.height() - pad * 2.0).max(1.0);
    let step = inner_w / (samples.len() - 1) as f32;

    let points: Vec<egui::Pos2> = samples
        .iter()
        .enumerate()
        .map(|(i, &v)| {
            let norm = (v / max_val).clamp(0.0, 1.0);
            let x = rect.left() + pad + i as f32 * step;
            let y = rect.bottom() - pad - norm * inner_h;
            egui::pos2(x, y)
        })
        .collect();

    painter.add(egui::Shape::line(points, Stroke::new(1.8, color)));
}

pub fn dual_sparkline(
    ui: &mut egui::Ui,
    primary: &std::collections::VecDeque<f32>,
    primary_color: Color32,
    secondary: &std::collections::VecDeque<f32>,
    secondary_color: Color32,
    height: f32,
) {
    let desired = egui::vec2(ui.available_width(), height);
    let (rect, _) = ui.allocate_exact_size(desired, egui::Sense::hover());
    let painter = ui.painter();

    painter.rect_filled(
        rect,
        CornerRadius::same(6),
        Color32::from_rgba_unmultiplied(255, 255, 255, 8),
    );

    let max_val = primary
        .iter()
        .chain(secondary.iter())
        .copied()
        .fold(1.0_f32, f32::max)
        .max(1.0);

    let pad = 4.0;
    let inner_w = (rect.width() - pad * 2.0).max(1.0);
    let inner_h = (rect.height() - pad * 2.0).max(1.0);

    for (samples, color, width, dashed) in [
        (secondary, secondary_color, 1.6, true),
        (primary, primary_color, 2.0, false),
    ] {
        if samples.len() < 2 {
            continue;
        }
        let step = inner_w / (samples.len() - 1) as f32;
        let points: Vec<egui::Pos2> = samples
            .iter()
            .enumerate()
            .map(|(i, &v)| {
                let norm = (v / max_val).clamp(0.0, 1.0);
                let x = rect.left() + pad + i as f32 * step;
                let y = rect.bottom() - pad - norm * inner_h;
                egui::pos2(x, y)
            })
            .collect();
        if dashed {
            painter.add(egui::Shape::dashed_line(
                &points,
                Stroke::new(width, color),
                6.0,
                4.0,
            ));
        } else {
            painter.add(egui::Shape::line(points, Stroke::new(width, color)));
        }
    }
}

pub fn badge_with_tooltip(ui: &mut egui::Ui, text: &str, color: Color32, tooltip: &str) {
    let frame = egui::Frame::NONE
        .fill(Color32::from_rgba_unmultiplied(
            color.r(),
            color.g(),
            color.b(),
            30,
        ))
        .corner_radius(CornerRadius::same(6))
        .inner_margin(egui::Margin::symmetric(8, 2));
    frame
        .show(ui, |ui| {
            ui.add(
                egui::Label::new(semibold_text(text, 11.5).color(color))
                    .wrap_mode(egui::TextWrapMode::Extend),
            )
            .on_hover_text(tooltip);
        })
        .response
        .on_hover_text(tooltip);
}

pub fn donut_chart(
    ui: &mut egui::Ui,
    fraction: f32,
    color: Color32,
    diameter: f32,
    center_text: &str,
    title: &str,
    subtitle: &str,
) {
    let frac = fraction.clamp(0.0, 1.0);
    let thickness = (diameter * 0.14).max(6.0);
    let radius = (diameter - thickness) * 0.5;

    ui.vertical(|ui| {
        ui.set_width(diameter.max(88.0));
        ui.with_layout(egui::Layout::top_down(egui::Align::Center), |ui| {
            let (rect, _) =
                ui.allocate_exact_size(egui::vec2(diameter, diameter), egui::Sense::hover());
            let center = rect.center();
            let painter = ui.painter();

            painter.circle_stroke(
                center,
                radius,
                Stroke::new(
                    thickness,
                    Color32::from_rgba_unmultiplied(255, 255, 255, 18),
                ),
            );

            if frac > 0.005 {
                let segments = ((frac * 48.0).ceil() as usize).max(4);
                let start_angle = -std::f32::consts::FRAC_PI_2;
                let sweep = frac * std::f32::consts::TAU;
                let pts: Vec<egui::Pos2> = (0..=segments)
                    .map(|i| {
                        let a = start_angle + sweep * (i as f32 / segments as f32);
                        egui::pos2(center.x + radius * a.cos(), center.y + radius * a.sin())
                    })
                    .collect();
                painter.add(egui::Shape::line(pts, Stroke::new(thickness, color)));
            }

            painter.text(
                center,
                egui::Align2::CENTER_CENTER,
                center_text,
                FontId::new(14.0, FontFamily::Name(FONT_BOLD.into())),
                theme::TEXT_PRIMARY,
            );

            ui.add_space(4.0);
            ui.label(semibold_text(title, 12.5).color(theme::TEXT_PRIMARY));
            ui.label(
                RichText::new(subtitle)
                    .size(11.0)
                    .color(theme::TEXT_SECONDARY),
            );
        });
    });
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
