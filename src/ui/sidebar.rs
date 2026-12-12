use eframe::egui::{self, Color32, CornerRadius, Frame, Margin, RichText, Stroke};

use crate::updater::UpdaterStatus;

use super::theme::{self, Palette};
use super::widgets::{bold_text, semibold_text};
use super::Tab;

pub struct SidebarActions {
    pub refresh_clicked: bool,
    pub install_update_clicked: bool,
    pub toggle_auto_update: Option<bool>,
    pub toggle_animations: Option<bool>,
}

#[allow(clippy::too_many_arguments)]
pub fn render_sidebar(
    ui: &mut egui::Ui,
    palette: Palette,
    active_tab: &mut Tab,
    updater_status: &UpdaterStatus,
    auto_update_enabled: bool,
    animations_enabled: bool,
    is_refreshing: bool,
) -> SidebarActions {
    let mut actions = SidebarActions {
        refresh_clicked: false,
        install_update_clicked: false,
        toggle_auto_update: None,
        toggle_animations: None,
    };

    egui::Panel::left("specscan_sidebar")
        .resizable(false)
        .exact_size(210.0)
        .frame(
            Frame::new()
                .fill(palette.sidebar_bg)
                .stroke(Stroke::new(1.0, palette.divider))
                .inner_margin(Margin::symmetric(14, 18)),
        )
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.add(
                    egui::Image::new(egui::include_image!("../../assets/icons/specscan.png"))
                        .fit_to_exact_size(egui::vec2(28.0, 28.0)),
                );
                ui.add_space(4.0);
                ui.label(bold_text("SpecScan", 19.0).color(theme::TEXT_PRIMARY));
            });
            ui.add_space(10.0);
            let (rect, _) =
                ui.allocate_exact_size(egui::vec2(ui.available_width(), 1.0), egui::Sense::hover());
            ui.painter().rect_filled(rect, 0.0, palette.divider);
            ui.add_space(12.0);

            for tab in Tab::ALL {
                let selected = *active_tab == tab;
                let bg = if selected {
                    Color32::from_rgba_unmultiplied(255, 255, 255, 24)
                } else {
                    Color32::TRANSPARENT
                };
                let text_color = if selected {
                    theme::TEXT_PRIMARY
                } else {
                    theme::TEXT_SECONDARY
                };
                let icon_tint = if selected {
                    theme::tab_accent(tab.accent())
                } else {
                    text_color
                };

                let resp = Frame::new()
                    .fill(bg)
                    .corner_radius(CornerRadius::same(8))
                    .inner_margin(Margin::symmetric(12, 9))
                    .show(ui, |ui| {
                        ui.set_min_width(ui.available_width());
                        ui.horizontal(|ui| {
                            ui.add(
                                egui::Image::new(tab.icon_source())
                                    .max_size(egui::vec2(18.0, 18.0))
                                    .maintain_aspect_ratio(true)
                                    .tint(icon_tint),
                            );
                            ui.add_space(6.0);
                            ui.label(semibold_text(tab.label(), 14.5).color(text_color));
                        });
                    })
                    .response
                    .interact(egui::Sense::click());

                if resp.hovered() && !selected {
                    ui.painter().rect_filled(
                        resp.rect,
                        CornerRadius::same(8),
                        Color32::from_rgba_unmultiplied(255, 255, 255, 10),
                    );
                }
                if resp.clicked() {
                    *active_tab = tab;
                }
                ui.add_space(3.0);
            }

            ui.with_layout(egui::Layout::bottom_up(egui::Align::Center), |ui| {
                ui.label(
                    RichText::new(format!("v{}", env!("CARGO_PKG_VERSION")))
                        .size(11.5)
                        .color(theme::TEXT_MUTED),
                );
                ui.add_space(4.0);

                let mut anim = animations_enabled;
                if ui
                    .checkbox(
                        &mut anim,
                        RichText::new("Animações")
                            .size(11.5)
                            .color(theme::TEXT_MUTED),
                    )
                    .changed()
                {
                    actions.toggle_animations = Some(anim);
                }
                ui.add_space(2.0);

                let mut enabled = auto_update_enabled;
                if ui
                    .checkbox(
                        &mut enabled,
                        RichText::new("Checar updates (24h)")
                            .size(11.5)
                            .color(theme::TEXT_MUTED),
                    )
                    .changed()
                {
                    actions.toggle_auto_update = Some(enabled);
                }
                ui.add_space(6.0);

                match updater_status {
                    UpdaterStatus::Checking => {
                        ui.horizontal(|ui| {
                            ui.spinner();
                            ui.label(
                                RichText::new("Procurando updates...")
                                    .size(11.0)
                                    .color(theme::TEXT_MUTED),
                            );
                        });
                    }
                    UpdaterStatus::Available { version, .. } => {
                        let btn = egui::Button::new(
                            semibold_text(format!("Nova versão ({version})"), 12.0)
                                .color(theme::ACCENT_CPU),
                        )
                        .fill(Color32::from_rgba_unmultiplied(96, 165, 250, 40))
                        .min_size(egui::vec2(ui.available_width(), 30.0));
                        if ui.add(btn).clicked() {
                            actions.install_update_clicked = true;
                        }
                    }
                    UpdaterStatus::Installing | UpdaterStatus::Installed => {
                        ui.horizontal(|ui| {
                            ui.spinner();
                            ui.label(
                                RichText::new("Instalando...")
                                    .size(11.5)
                                    .color(theme::ACCENT_CPU),
                            );
                        });
                    }
                    UpdaterStatus::Error(msg) => {
                        ui.label(
                            RichText::new("Update indisponível")
                                .size(11.0)
                                .color(theme::TEXT_MUTED),
                        )
                        .on_hover_text(msg);
                    }
                    UpdaterStatus::Idle | UpdaterStatus::UpToDate => {}
                }

                ui.add_space(6.0);

                let refresh_btn = egui::Button::new(
                    semibold_text(
                        if is_refreshing {
                            "Atualizando..."
                        } else {
                            "Atualizar Hardware"
                        },
                        12.0,
                    )
                    .color(theme::TEXT_PRIMARY),
                )
                .fill(Color32::from_rgba_unmultiplied(255, 255, 255, 14))
                .min_size(egui::vec2(ui.available_width(), 28.0));
                if ui.add_enabled(!is_refreshing, refresh_btn).clicked() {
                    actions.refresh_clicked = true;
                }

                ui.add_space(8.0);
                let (rect, _) = ui.allocate_exact_size(
                    egui::vec2(ui.available_width(), 1.0),
                    egui::Sense::hover(),
                );
                ui.painter().rect_filled(rect, 0.0, palette.divider);
            });
        });

    actions
}
