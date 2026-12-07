use std::collections::HashMap;

use eframe::egui::{self, Color32, RichText, Stroke};

use crate::config::AppConfig;
use crate::format::{
    format_bytes, format_rate, format_storage_size, format_uptime, parse_smbios_value,
};
use crate::hardware::disks::{group_disks_by_physical, summarize_storage, DiskInfo};
use crate::hardware::sensors::{friendly_sensor_label, FanState, SensorSeries, SensorStatus};
use crate::hardware::{HardwareSnapshot, Section};
use crate::ui::fan_icon::{
    compute_fan_target_ratio, draw_fan_icon, step_fan_animation, FanAnimState,
};
use crate::ui::theme::{self, Palette};
use crate::ui::widgets::{
    badge_with_tooltip, bold_text, donut_chart, dual_sparkline, glass_card, kv_row, semibold_text,
    sparkline, usage_bar,
};
use crate::ui::Tab;

const SMALL_PARTITION_BYTES: u64 = 1_073_741_824;

pub struct OverviewActions {
    pub export_clicked: bool,
    pub enable_sensors_clicked: bool,
    pub needs_animation_repaint: bool,
}

#[allow(clippy::too_many_arguments)]
pub fn render(
    ui: &mut egui::Ui,
    palette: Palette,
    snapshot: &HardwareSnapshot,
    config: &mut AppConfig,
    editing_sensor: &mut Option<(String, String)>,
    fan_anim_states: &mut HashMap<String, FanAnimState>,
    is_exporting: bool,
    export_feedback: Option<&(bool, String)>,
) -> OverviewActions {
    let mut actions = OverviewActions {
        export_clicked: false,
        enable_sensors_clicked: false,
        needs_animation_repaint: false,
    };

    render_header(ui, snapshot, is_exporting, export_feedback, &mut actions);
    ui.add_space(14.0);

    // Independent two-column masonry layout: each card wraps its own content height.
    ui.columns(2, |cols| {
        // Left column: CPU, RAM, Sensors & Fans
        render_cpu_card(&mut cols[0], palette, snapshot);
        cols[0].add_space(12.0);
        render_ram_card(&mut cols[0], palette, snapshot);
        cols[0].add_space(12.0);
        render_sensors_card(
            &mut cols[0],
            palette,
            snapshot,
            config,
            editing_sensor,
            fan_anim_states,
            &mut actions,
        );

        // Right column: GPU, Storage
        render_gpu_card(&mut cols[1], palette, snapshot);
        cols[1].add_space(12.0);
        render_storage_card(&mut cols[1], palette, snapshot);
    });

    ui.add_space(12.0);

    // Full-width Network card at the bottom
    render_network_card(ui, palette, snapshot);

    actions
}

fn render_header(
    ui: &mut egui::Ui,
    snapshot: &HardwareSnapshot,
    is_exporting: bool,
    export_feedback: Option<&(bool, String)>,
    actions: &mut OverviewActions,
) {
    let accent = theme::accent_primary();
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            let host = snapshot
                .system
                .as_option()
                .map(|s| s.host_name.as_str())
                .unwrap_or("SpecScan");
            ui.label(bold_text(host, 22.0).color(theme::TEXT_PRIMARY));

            let mut subtitle_parts = Vec::new();
            if let Section::Loaded(sys) = &snapshot.system {
                subtitle_parts.push(format!("{} {}", sys.os_name, sys.os_version));
            }
            if let Section::Loaded(mobo) = &snapshot.motherboard {
                let board = mobo.product.trim();
                if !board.is_empty() {
                    subtitle_parts.push(board.to_string());
                }
                let bios = mobo.bios.version.trim();
                if !bios.is_empty() {
                    subtitle_parts.push(format!("BIOS {bios}"));
                }
            }
            if let Section::Loaded(sys) = &snapshot.system {
                subtitle_parts.push(format!("Uptime: {}", format_uptime(sys.uptime_seconds)));
            }
            if !subtitle_parts.is_empty() {
                ui.label(
                    RichText::new(subtitle_parts.join("  ·  "))
                        .size(12.5)
                        .color(theme::TEXT_SECONDARY),
                );
            }
        });

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let label = if is_exporting {
                "Gerando..."
            } else {
                "Gerar Imagem"
            };
            let icon = egui::Image::new(egui::include_image!(
                "../../../assets/icons/svg/download.svg"
            ))
            .max_size(egui::vec2(14.0, 14.0))
            .maintain_aspect_ratio(true)
            .tint(accent);

            let btn = egui::Button::image_and_text(icon, semibold_text(label, 13.0).color(accent))
                .fill(Color32::from_rgba_unmultiplied(
                    accent.r(),
                    accent.g(),
                    accent.b(),
                    28,
                ))
                .stroke(Stroke::new(
                    1.0,
                    Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 85),
                ))
                .corner_radius(egui::CornerRadius::same(8))
                .min_size(egui::vec2(132.0, 32.0));

            if ui.add_enabled(!is_exporting, btn).clicked() {
                actions.export_clicked = true;
            }
        });
    });

    if let Some((ok, msg)) = export_feedback {
        ui.add_space(4.0);
        let color = if *ok {
            theme::COLOR_OK
        } else {
            theme::COLOR_WARN
        };
        ui.label(RichText::new(msg).size(12.0).color(color));
    }
}

fn render_cpu_card(ui: &mut egui::Ui, palette: Palette, snapshot: &HardwareSnapshot) {
    let tel = &snapshot.telemetry;
    let line_color = theme::chart_line_color(theme::ACCENT_CPU);
    glass_card(ui, palette, None, |ui| {
        card_title_with_icon(ui, Tab::Cpu, "Processador (CPU)", theme::ACCENT_CPU);
        if let Section::Loaded(cpu) = &snapshot.cpu {
            ui.horizontal_wrapped(|ui| {
                ui.label(semibold_text(&cpu.brand, 13.5).color(theme::TEXT_PRIMARY));
                if let Some(bench) = &snapshot.cpu_benchmark {
                    if !bench.ranking.is_empty() && bench.ranking != "N/A" {
                        badge_with_tooltip(
                            ui,
                            &format!("#{}", bench.ranking),
                            line_color,
                            "Ranking PassMark",
                        );
                    }
                }
            });
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                sensor_headline(ui, "Uso", &tel.cpu_usage_pct, line_color, 1);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if let Some(t) = tel.cpu_temp_c.value {
                        ui.label(
                            bold_text(format!("{t:.0} °C"), 18.0)
                                .color(theme::temperature_color(t)),
                        );
                    } else {
                        ui.label(
                            RichText::new("Temp: N/A")
                                .size(11.5)
                                .color(theme::TEXT_MUTED),
                        )
                        .on_hover_text(
                            "Requer execução como Administrador para temperatura do pacote CPU",
                        );
                    }
                });
            });
            ui.add_space(4.0);
            sparkline(
                ui,
                &tel.cpu_usage_pct.history,
                line_color,
                Some(100.0),
                42.0,
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
                ui.label(
                    RichText::new("últimos 2 min")
                        .size(11.5)
                        .color(theme::TEXT_MUTED),
                );
            });
            ui.add_space(4.0);
            let clock_str = if let Some(c) = tel.cpu_clock_mhz.value {
                format!("{c:.0} MHz")
            } else {
                format!("~{} MHz", cpu.current_clock_mhz)
            };
            let mut details = vec![
                format!("{}C / {}T", cpu.physical_cores, cpu.logical_cores),
                clock_str,
                cpu.socket_designation.clone(),
            ];
            if let Some(v) = tel.cpu_vcore_v.value.or(cpu.voltage_v) {
                details.push(format!("{v:.3} V"));
            }
            if let Some(w) = tel.cpu_power_w.value {
                details.push(format!("{w:.1} W"));
            }
            ui.label(
                RichText::new(details.join("  ·  "))
                    .size(12.0)
                    .color(theme::TEXT_SECONDARY),
            );
        } else {
            ui.label(RichText::new("Indisponível").color(theme::TEXT_MUTED));
        }
    });
}

fn render_gpu_card(ui: &mut egui::Ui, palette: Palette, snapshot: &HardwareSnapshot) {
    let tel = &snapshot.telemetry;
    let line_color = theme::chart_line_color(theme::ACCENT_GPU);
    glass_card(ui, palette, None, |ui| {
        card_title_with_icon(ui, Tab::Gpu, "Placa de Vídeo (GPU)", theme::ACCENT_GPU);
        if let Section::Loaded(gpus) = &snapshot.gpus {
            if let Some(gpu) = gpus.first() {
                ui.horizontal_wrapped(|ui| {
                    ui.label(semibold_text(&gpu.name, 13.5).color(theme::TEXT_PRIMARY));
                    if let Some(bench) = &gpu.benchmark {
                        if !bench.ranking.is_empty() && bench.ranking != "N/A" {
                            badge_with_tooltip(
                                ui,
                                &format!("#{}", bench.ranking),
                                line_color,
                                "Ranking PassMark",
                            );
                        }
                    }
                });
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    sensor_headline(ui, "Uso", &tel.gpu_usage_pct, line_color, 1);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if let Some(temp) = tel.gpu_temp_edge_c.value {
                            ui.label(
                                bold_text(format!("{temp:.0} °C"), 18.0)
                                    .color(theme::temperature_color(temp)),
                            );
                        } else {
                            ui.label(
                                RichText::new("Temp: N/A")
                                    .size(11.5)
                                    .color(theme::TEXT_MUTED),
                            );
                        }
                    });
                });
                ui.add_space(4.0);
                sparkline(
                    ui,
                    &tel.gpu_usage_pct.history,
                    line_color,
                    Some(100.0),
                    42.0,
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
                    ui.label(
                        RichText::new("últimos 2 min")
                            .size(11.5)
                            .color(theme::TEXT_MUTED),
                    );
                });
                ui.add_space(4.0);
                let mut details = vec![format!("VRAM: {:.1} GB", gpu.adapter_ram_gb)];
                if let Some(ded) = tel.gpu_vram_dedicated_bytes.value {
                    details.push(format!("Em uso: {}", format_bytes(ded as u64)));
                }
                if let Some(clk) = tel.gpu_clock_mhz.value {
                    details.push(format!("{clk:.0} MHz"));
                }
                if let Some(v) = tel.gpu_voltage_v.value {
                    details.push(format!("{v:.3} V"));
                }
                if let Some(rpm) = tel.gpu_fan_rpm.value {
                    details.push(format!("{rpm:.0} RPM"));
                }
                if let Some(w) = tel.gpu_power_w.value {
                    details.push(format!("{w:.0} W"));
                }
                ui.label(
                    RichText::new(details.join("  ·  "))
                        .size(12.0)
                        .color(theme::TEXT_SECONDARY),
                );
            } else {
                ui.label(RichText::new("Nenhuma GPU detectada").color(theme::TEXT_MUTED));
            }
        } else {
            ui.label(RichText::new("Indisponível").color(theme::TEXT_MUTED));
        }
    });
}

fn render_ram_card(ui: &mut egui::Ui, palette: Palette, snapshot: &HardwareSnapshot) {
    let tel = &snapshot.telemetry;
    glass_card(ui, palette, None, |ui| {
        card_title_with_icon(ui, Tab::Memory, "Memória RAM", theme::ACCENT_MEMORY);
        ui.label(semibold_text(format_summary_memory(snapshot), 13.0).color(theme::TEXT_PRIMARY));
        ui.add_space(6.0);
        let ram_pct = tel.ram_usage_pct.value.unwrap_or(0.0);
        let base_color = theme::chart_line_color(theme::ACCENT_MEMORY);
        let ram_color = theme::usage_color(ram_pct, base_color);
        sensor_headline(ui, "Em uso", &tel.ram_usage_pct, ram_color, 1);
        ui.add_space(6.0);
        usage_bar(ui, (ram_pct / 100.0) as f32, ram_color);
        ui.add_space(8.0);
        if let Section::Loaded(mem) = &snapshot.memory {
            ui.label(
                RichText::new(format!(
                    "Usado: {}  ·  Disponível: {}",
                    format_bytes(mem.used_memory),
                    format_bytes(mem.free_memory)
                ))
                .size(12.0)
                .color(theme::TEXT_SECONDARY),
            );
        }
        if let Some(dimm_summary) = format_dimm_summary_line(snapshot) {
            ui.add_space(4.0);
            ui.label(
                RichText::new(dimm_summary)
                    .size(11.5)
                    .color(theme::TEXT_MUTED),
            );
        }
    });
}

fn render_storage_card(ui: &mut egui::Ui, palette: Palette, snapshot: &HardwareSnapshot) {
    glass_card(ui, palette, None, |ui| {
        card_title_with_icon(ui, Tab::Disks, "Armazenamento", theme::ACCENT_DISK);
        if let Section::Loaded(disks) = &snapshot.disks {
            let summary = summarize_storage(disks);
            let physical = snapshot
                .physical_disks
                .as_option()
                .map(|v| v.as_slice())
                .unwrap_or(&[]);
            let groups = group_disks_by_physical(physical, disks, &snapshot.partition_links);

            ui.horizontal_top(|ui| {
                if let Some(summary) = summary {
                    let ring_color =
                        theme::usage_color(summary.used_percent, theme::accent_primary());
                    ui.allocate_ui_with_layout(
                        egui::vec2(126.0, 0.0),
                        egui::Layout::top_down(egui::Align::Center),
                        |ui| {
                            ui.add_space(4.0);
                            donut_chart(
                                ui,
                                (summary.used_percent / 100.0) as f32,
                                ring_color,
                                96.0,
                                &format!("{:.0}%", summary.used_percent),
                                &format!("{} livres", format_storage_size(summary.available_bytes)),
                                &format!("de {}", format_storage_size(summary.total_bytes)),
                            );
                        },
                    );
                    ui.add_space(12.0);
                }

                ui.vertical(|ui| {
                    let mut small_partitions: Vec<&DiskInfo> = Vec::new();
                    let mut rendered_any_group = false;

                    for group in &groups {
                        let main_parts: Vec<&DiskInfo> = group
                            .partitions
                            .iter()
                            .filter(|d| d.total_bytes >= SMALL_PARTITION_BYTES)
                            .collect();
                        for d in group
                            .partitions
                            .iter()
                            .filter(|d| d.total_bytes < SMALL_PARTITION_BYTES)
                        {
                            small_partitions.push(d);
                        }

                        if main_parts.is_empty() {
                            continue;
                        }
                        if rendered_any_group {
                            ui.add_space(8.0);
                        }
                        rendered_any_group = true;

                        if let Some(phys) = &group.physical {
                            ui.label(
                                semibold_text(
                                    format!("{} — {:.1} GB", phys.model, phys.size_gb),
                                    12.0,
                                )
                                .color(theme::TEXT_SECONDARY),
                            );
                            ui.add_space(4.0);
                        }
                        for disk in main_parts {
                            render_partition_bar_row(ui, disk);
                        }
                    }

                    if !small_partitions.is_empty() {
                        ui.add_space(4.0);
                        let header_label = if small_partitions.len() == 1 {
                            "+1 partição pequena".to_string()
                        } else {
                            format!("+{} partições pequenas", small_partitions.len())
                        };
                        egui::CollapsingHeader::new(
                            RichText::new(header_label)
                                .size(11.5)
                                .color(theme::TEXT_MUTED),
                        )
                        .id_salt("overview_small_partitions")
                        .show(ui, |ui| {
                            for disk in small_partitions {
                                render_partition_bar_row(ui, disk);
                            }
                        });
                    }

                    if !rendered_any_group && groups.is_empty() {
                        ui.label(
                            RichText::new("Nenhuma partição encontrada").color(theme::TEXT_MUTED),
                        );
                    }
                });
            });
        } else {
            ui.label(RichText::new("Indisponível").color(theme::TEXT_MUTED));
        }
    });
}

fn render_partition_bar_row(ui: &mut egui::Ui, disk: &DiskInfo) {
    let mount = disk.mount_point.trim_end_matches('\\');
    let free_str = format_storage_size(disk.available_bytes);
    let total_str = format_storage_size(disk.total_bytes);
    let bar_color = theme::usage_color(disk.usage_percent, theme::accent_primary());
    let is_critical = disk.usage_percent >= 90.0;
    let free_color = if is_critical {
        theme::COLOR_DANGER
    } else if disk.usage_percent >= 80.0 {
        theme::COLOR_WARN
    } else {
        theme::TEXT_PRIMARY
    };

    ui.horizontal(|ui| {
        ui.label(semibold_text(mount, 12.5).color(theme::TEXT_PRIMARY));
        ui.label(semibold_text(format!("{free_str} livres"), 12.0).color(free_color));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(
                RichText::new(&total_str)
                    .size(11.5)
                    .color(theme::TEXT_SECONDARY),
            );
            if is_critical {
                ui.label(
                    semibold_text(format!("{:.0}%", disk.usage_percent), 11.5)
                        .color(theme::COLOR_DANGER),
                );
            }
        });
    });
    usage_bar(ui, (disk.usage_percent / 100.0) as f32, bar_color);
    ui.add_space(5.0);
}

#[allow(clippy::too_many_arguments)]
fn render_sensors_card(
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
                                   fan: &crate::hardware::sensors::FanSensorState,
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

fn render_network_card(ui: &mut egui::Ui, palette: Palette, snapshot: &HardwareSnapshot) {
    let tel = &snapshot.telemetry;
    let dl_color = theme::NET_DOWNLOAD_COLOR;
    let ul_color = theme::NET_UPLOAD_COLOR;

    glass_card(ui, palette, None, |ui| {
        card_title_with_icon(ui, Tab::Network, "Rede (Ao Vivo)", theme::ACCENT_NETWORK);
        let adapter_name = snapshot
            .network_adapters
            .as_option()
            .and_then(|list| list.first())
            .map(|a| a.name.as_str())
            .unwrap_or("Interfaces ativas");
        ui.label(semibold_text(adapter_name, 13.0).color(theme::TEXT_PRIMARY));
        ui.add_space(6.0);

        let rx = tel.net_rx_bytes_per_sec.value.unwrap_or(0.0);
        let tx = tel.net_tx_bytes_per_sec.value.unwrap_or(0.0);
        ui.horizontal(|ui| {
            ui.label(bold_text(format!("↓ {}", format_rate(rx)), 16.0).color(dl_color));
            ui.add_space(14.0);
            ui.label(semibold_text(format!("↑ {}", format_rate(tx)), 14.5).color(ul_color));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(
                    RichText::new("últimos 2 min")
                        .size(11.5)
                        .color(theme::TEXT_MUTED),
                );
            });
        });
        ui.add_space(4.0);
        dual_sparkline(
            ui,
            &tel.net_rx_bytes_per_sec.history,
            dl_color,
            &tel.net_tx_bytes_per_sec.history,
            ul_color,
            46.0,
        );
        ui.add_space(6.0);
        let max_rx = tel.net_rx_bytes_per_sec.max.unwrap_or(0.0);
        let max_tx = tel.net_tx_bytes_per_sec.max.unwrap_or(0.0);
        ui.horizontal(|ui| {
            draw_legend_swatch(ui, dl_color, false);
            ui.label(semibold_text("Download", 11.5).color(dl_color));
            ui.add_space(10.0);
            draw_legend_swatch(ui, ul_color, true);
            ui.label(semibold_text("Upload", 11.5).color(ul_color));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(
                    RichText::new(format!(
                        "Pico sessão: ↓ {}  ·  ↑ {}",
                        format_rate(max_rx),
                        format_rate(max_tx)
                    ))
                    .size(11.5)
                    .color(theme::TEXT_SECONDARY),
                );
            });
        });
    });
}

fn draw_legend_swatch(ui: &mut egui::Ui, color: Color32, dashed: bool) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(16.0, 10.0), egui::Sense::hover());
    let y = rect.center().y;
    let p = ui.painter();
    if dashed {
        let pts = [egui::pos2(rect.left(), y), egui::pos2(rect.right(), y)];
        p.add(egui::Shape::dashed_line(
            &pts,
            Stroke::new(2.0, color),
            4.0,
            3.0,
        ));
    } else {
        p.line_segment(
            [egui::pos2(rect.left(), y), egui::pos2(rect.right(), y)],
            Stroke::new(2.0, color),
        );
    }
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

fn card_title_with_icon(ui: &mut egui::Ui, tab: Tab, title: &str, category_accent: Color32) {
    let icon_color = theme::card_icon_color(category_accent);
    let title_color = theme::card_title_color(category_accent);
    ui.horizontal(|ui| {
        ui.add(
            egui::Image::new(tab.icon_source())
                .max_size(egui::vec2(16.0, 16.0))
                .maintain_aspect_ratio(true)
                .tint(icon_color),
        );
        ui.label(semibold_text(title, 14.5).color(title_color));
    });
    ui.add_space(4.0);
}

fn sensor_headline(
    ui: &mut egui::Ui,
    label: &str,
    series: &SensorSeries,
    color: Color32,
    decimals: usize,
) {
    ui.horizontal(|ui| match series.value {
        Some(val) => {
            ui.label(bold_text(format!("{val:.decimals$}{}", series.unit), 20.0).color(color));
            if let (Some(min), Some(max)) = (series.min, series.max) {
                ui.label(
                    RichText::new(format!(
                        "Sessão · Mín {min:.decimals$} / Máx {max:.decimals$}"
                    ))
                    .size(11.5)
                    .color(theme::TEXT_MUTED),
                );
            }
        }
        None => {
            let status_str = match series.status {
                SensorStatus::WarmingUp => "Coletando...",
                SensorStatus::Unsupported => "Sem suporte",
                _ => "Indisponível",
            };
            ui.label(
                RichText::new(format!("{label}: {status_str}"))
                    .size(13.0)
                    .color(theme::TEXT_MUTED),
            );
        }
    });
}

fn format_dimm_sticks(populated: &[&crate::hardware::motherboard::MemorySlot]) -> String {
    let sizes_gb: Vec<u64> = populated
        .iter()
        .map(|s| (s.size_mb as f64 / 1024.0).round() as u64)
        .collect();
    if sizes_gb.is_empty() {
        return String::new();
    }
    let first = sizes_gb[0];
    if sizes_gb.iter().all(|&g| g == first) {
        format!("{}×{} GB", sizes_gb.len(), first)
    } else {
        let joined: Vec<String> = sizes_gb.iter().map(|g| g.to_string()).collect();
        format!("{} GB", joined.join(" + "))
    }
}

fn format_dimm_summary_line(snapshot: &HardwareSnapshot) -> Option<String> {
    let mobo = snapshot.motherboard.as_option()?;
    if mobo.memory_slots.is_empty() {
        return None;
    }
    let total_slots = mobo.memory_slots.len();
    let populated: Vec<_> = mobo.memory_slots.iter().filter(|s| s.size_mb > 0).collect();
    if populated.is_empty() {
        return Some(format!("0 de {total_slots} slots ocupados"));
    }
    let sticks = format_dimm_sticks(&populated);
    let mt = parse_smbios_value(&populated[0].memory_type);
    let spd = if populated[0].speed_mhz > 0 {
        format!("-{}", populated[0].speed_mhz)
    } else {
        String::new()
    };
    let spec = if mt.is_empty() {
        String::new()
    } else {
        format!(" {mt}{spd}")
    };
    Some(format!(
        "{} de {} slots  ·  {sticks}{spec}",
        populated.len(),
        total_slots,
    ))
}

pub fn format_summary_memory(snapshot: &HardwareSnapshot) -> String {
    let usable = snapshot
        .memory
        .as_option()
        .map(|m| format_bytes(m.total_memory))
        .unwrap_or_else(|| "Desconhecido".to_string());

    if let Section::Loaded(mobo) = &snapshot.motherboard {
        let populated: Vec<_> = mobo.memory_slots.iter().filter(|s| s.size_mb > 0).collect();
        if !populated.is_empty() {
            let total_bytes: u64 = mobo
                .memory_slots
                .iter()
                .map(|s| s.size_mb * 1024 * 1024)
                .sum();
            let sticks = format_dimm_sticks(&populated);
            let stick_type = parse_smbios_value(&populated[0].memory_type);
            let stick_speed = if populated[0].speed_mhz > 0 {
                format!("-{}", populated[0].speed_mhz)
            } else {
                String::new()
            };
            let mem_spec = if stick_type.is_empty() {
                String::new()
            } else {
                format!(" {stick_type}{stick_speed}")
            };
            return format!(
                "{}{mem_spec} · {sticks} ({usable} utilizáveis)",
                format_bytes(total_bytes),
            )
            .trim()
            .to_string();
        }
    }
    usable
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hardware::motherboard::MemorySlot;

    fn slot(mb: u64) -> MemorySlot {
        MemorySlot {
            slot_label: String::new(),
            bank_label: String::new(),
            manufacturer: String::new(),
            serial_number: String::new(),
            part_number: String::new(),
            size_mb: mb,
            speed_mhz: 3200,
            memory_type: "DDR4".into(),
            form_factor: "DIMM".into(),
            configured_voltage: String::new(),
        }
    }

    #[test]
    fn test_format_dimm_sticks_identical_and_mixed() {
        let a = slot(16384);
        let b = slot(16384);
        assert_eq!(format_dimm_sticks(&[&a, &b]), "2×16 GB");

        let c = slot(8192);
        assert_eq!(format_dimm_sticks(&[&c, &a]), "8 + 16 GB");
    }
}
