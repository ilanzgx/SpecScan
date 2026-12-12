mod sensors;
pub use crate::format::format_summary_memory;
use sensors::render_sensors_card;
use std::collections::HashMap;

use eframe::egui::{self, Color32, RichText, Stroke};

use crate::config::AppConfig;
use crate::core::disks::{group_disks_by_physical, summarize_storage, DiskInfo};
use crate::core::telemetry::{SensorSeries, SensorStatus};
use crate::core::{HardwareSnapshot, Section};
use crate::format::{
    format_bytes, format_dimm_summary_line, format_rate, format_storage_size, format_uptime,
};
use crate::ui::fan_icon::FanAnimState;
use crate::ui::theme::{self, Palette};
use crate::ui::widgets::{
    badge_with_tooltip, bold_text, donut_chart, dual_sparkline, glass_card, semibold_text,
    sparkline, usage_bar, CARD_GAP, GAP_AFTER_PAGE_HEADING,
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
    ui.add_space(GAP_AFTER_PAGE_HEADING);

    // Independent two-column masonry layout: each card wraps its own content height.
    ui.columns(2, |cols| {
        // Left column: CPU, RAM, Sensors & Fans
        render_cpu_card(&mut cols[0], palette, snapshot);
        cols[0].add_space(CARD_GAP);
        render_ram_card(&mut cols[0], palette, snapshot);
        cols[0].add_space(CARD_GAP);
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
        cols[1].add_space(CARD_GAP);
        render_storage_card(&mut cols[1], palette, snapshot);
    });

    ui.add_space(CARD_GAP);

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
