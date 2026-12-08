use super::{card_title_with_icon, OverviewActions};
use crate::config::AppConfig;
use crate::core::telemetry::{FanSensorState, FanState};
use crate::core::HardwareSnapshot;
use crate::format::friendly_sensor_label;
use crate::ui::fan_icon::{
    compute_fan_target_ratio, draw_fan_icon, step_fan_animation, FanAnimState,
};
use crate::ui::theme::{self, Palette};
use crate::ui::widgets::{bold_text, glass_card, kv_row, semibold_text};
use crate::ui::Tab;
use eframe::egui::{self, Color32, RichText, Stroke};
use std::collections::HashMap;

pub(super) fn render_sensors_card(
    ui: &mut egui::Ui,
    palette: Palette,
    snapshot: &HardwareSnapshot,
    config: &mut AppConfig,
    editing_sensor: &mut Option<(String, String)>,
    fan_anim_states: &mut HashMap<String, FanAnimState>,
    actions: &mut OverviewActions,
) {
    let tel = &snapshot.telemetry;
    let accent = theme::accent_primary();

    glass_card(ui, palette, None, |ui| {
        card_title_with_icon(ui, Tab::Motherboard, "Ventoinhas", theme::ACCENT_MOBO);

        if let Some(bat) = &tel.battery {
            let state = if bat.ac_online {
                "Na tomada"
            } else {
                "Bateria"
            };
            kv_row(ui, "Energia", &format!("{}% ({state})", bat.charge_percent));
            ui.add_space(4.0);
        }

        let visible_fans: Vec<_> = tel
            .fans
            .iter()
            .filter(|f| f.state() != FanState::NoSignal)
            .collect();

        if !tel.is_elevated && !tel.lhm_connected {
            ui.label(
                RichText::new("Leitura de ventoinhas requer execução como Administrador.")
                    .size(12.0)
                    .color(theme::TEXT_SECONDARY),
            );
            ui.add_space(8.0);
            let btn = egui::Button::new(semibold_text("Reiniciar como Admin", 12.5).color(accent))
                .fill(Color32::from_rgba_unmultiplied(
                    accent.r(),
                    accent.g(),
                    accent.b(),
                    26,
                ))
                .stroke(Stroke::new(
                    1.0,
                    Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 80),
                ))
                .corner_radius(egui::CornerRadius::same(8))
                .min_size(egui::vec2(175.0, 30.0));
            if ui.add(btn).clicked() {
                actions.enable_sensors_clicked = true;
            }
            return;
        }

        if !tel.lhm_connected {
            ui.label(
                RichText::new("Iniciando serviço de sensores...")
                    .size(12.0)
                    .color(theme::TEXT_MUTED),
            );
            return;
        }

        if !visible_fans.is_empty() {
            let dt = ui.input(|i| i.stable_dt);
            let multi = visible_fans.len() > 1;
            let icon_size = if multi { 48.0 } else { 72.0 };
            let rpm_size = if multi { 18.0 } else { 26.0 };

            let render_fan_tile = |ui: &mut egui::Ui,
                                   fan: &FanSensorState,
                                   config: &mut AppConfig,
                                   editing_sensor: &mut Option<(String, String)>,
                                   fan_anim_states: &mut HashMap<String, FanAnimState>,
                                   needs_repaint: &mut bool| {
                let label = friendly_sensor_label(&fan.name, &config.sensor_aliases);
                let target_ratio = if fan.state() == FanState::Active {
                    compute_fan_target_ratio(
                        fan.rpm,
                        fan.min_observed_rpm,
                        fan.max_observed_rpm,
                        config.fan_max_rpm.get(&fan.name).copied(),
                    )
                } else {
                    0.0
                };

                let anim_state = fan_anim_states.entry(fan.name.clone()).or_default();
                if config.animations_enabled {
                    *anim_state = step_fan_animation(*anim_state, target_ratio, dt);
                    if target_ratio > 0.0 || anim_state.is_moving() {
                        *needs_repaint = true;
                    }
                } else {
                    anim_state.angular_vel_rad = 0.0;
                }

                let icon_color = match fan.state() {
                    FanState::Active => theme::accent_primary(),
                    FanState::Stopped => theme::COLOR_WARN,
                    FanState::NoSignal => theme::TEXT_MUTED,
                };

                ui.horizontal(|ui| {
                    draw_fan_icon(ui, icon_size, anim_state.angle_rad, icon_color);
                    ui.add_space(10.0);
                    ui.vertical(|ui| {
                        match fan.state() {
                            FanState::Active => {
                                ui.label(
                                    bold_text(format!("{:.0} RPM", fan.rpm), rpm_size)
                                        .color(theme::TEXT_PRIMARY),
                                );
                            }
                            FanState::Stopped => {
                                ui.label(bold_text("parada", rpm_size).color(theme::COLOR_WARN));
                            }
                            FanState::NoSignal => {}
                        }
                        render_editable_sensor_name(ui, &fan.name, &label, config, editing_sensor);
                    });
                });
            };

            if multi {
                for pair in visible_fans.chunks(2) {
                    ui.columns(2, |cols| {
                        render_fan_tile(
                            &mut cols[0],
                            pair[0],
                            config,
                            editing_sensor,
                            fan_anim_states,
                            &mut actions.needs_animation_repaint,
                        );
                        if let Some(second) = pair.get(1) {
                            render_fan_tile(
                                &mut cols[1],
                                second,
                                config,
                                editing_sensor,
                                fan_anim_states,
                                &mut actions.needs_animation_repaint,
                            );
                        }
                    });
                    ui.add_space(6.0);
                }
            } else {
                render_fan_tile(
                    ui,
                    visible_fans[0],
                    config,
                    editing_sensor,
                    fan_anim_states,
                    &mut actions.needs_animation_repaint,
                );
            }
        } else {
            ui.label(
                RichText::new("Nenhuma ventoinha ativa (veja todos os sensores na aba Placa-Mãe).")
                    .size(12.0)
                    .color(theme::TEXT_MUTED),
            );
        }
    });
}

fn render_editable_sensor_name(
    ui: &mut egui::Ui,
    raw_name: &str,
    display_name: &str,
    config: &mut AppConfig,
    editing_sensor: &mut Option<(String, String)>,
) {
    let is_editing = editing_sensor
        .as_ref()
        .is_some_and(|(key, _)| key == raw_name);

    if is_editing {
        if let Some((_, buf)) = editing_sensor.as_mut() {
            let resp = ui.add(
                egui::TextEdit::singleline(buf)
                    .desired_width(110.0)
                    .font(egui::FontId::proportional(12.5)),
            );
            let enter = resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            let escape = ui.input(|i| i.key_pressed(egui::Key::Escape));
            if escape {
                *editing_sensor = None;
            } else if enter || resp.lost_focus() {
                let trimmed = buf.trim().to_string();
                if trimmed.is_empty() || trimmed == raw_name {
                    config.sensor_aliases.remove(raw_name);
                } else {
                    config.sensor_aliases.insert(raw_name.to_string(), trimmed);
                }
                config.save();
                *editing_sensor = None;
            }
        }
    } else {
        let resp = ui.horizontal(|ui| {
            let lbl = ui
                .add(
                    egui::Label::new(
                        RichText::new(display_name)
                            .size(12.5)
                            .color(theme::TEXT_SECONDARY),
                    )
                    .sense(egui::Sense::click()),
                )
                .on_hover_text(format!("Clique para renomear (original: {raw_name})"));
            if lbl.hovered() {
                draw_edit_pencil_icon(ui, 11.0, theme::TEXT_MUTED);
            }
            lbl
        });
        if resp.inner.clicked() {
            *editing_sensor = Some((raw_name.to_string(), display_name.to_string()));
        }
    }
}

fn draw_edit_pencil_icon(ui: &mut egui::Ui, size: f32, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(size, size), egui::Sense::hover());
    let p = ui.painter();
    let stroke = Stroke::new(1.3, color);
    let bl = egui::pos2(rect.left() + 1.5, rect.bottom() - 1.5);
    let tr = egui::pos2(rect.right() - 1.5, rect.top() + 1.5);
    p.line_segment([bl, tr], stroke);
    p.line_segment(
        [
            egui::pos2(rect.left() + 1.5, rect.bottom() - 1.5),
            egui::pos2(rect.left() + 4.0, rect.bottom() - 1.5),
        ],
        stroke,
    );
}
