use eframe::egui::{self, Color32, RichText};

use crate::format::{format_bytes, format_rate, format_uptime, parse_smbios_value};
use crate::hardware::sensors::{SensorSeries, SensorStatus};
use crate::hardware::{HardwareSnapshot, Section};
use crate::ui::theme::{self, Palette};
use crate::ui::widgets::{
    badge, bold_text, card_header, donut_chart, glass_card, kv_row, semibold_text, sparkline,
};
use crate::ui::Tab;

pub struct OverviewActions {
    pub export_clicked: bool,
    pub enable_sensors_clicked: bool,
}

pub fn render(
    ui: &mut egui::Ui,
    palette: Palette,
    snapshot: &HardwareSnapshot,
    is_exporting: bool,
    export_feedback: Option<&(bool, String)>,
) -> OverviewActions {
    let mut actions = OverviewActions {
        export_clicked: false,
        enable_sensors_clicked: false,
    };

    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            let host = snapshot
                .system
                .as_option()
                .map(|s| s.host_name.as_str())
                .unwrap_or("SpecScan");
            ui.label(bold_text(host, 22.0).color(theme::TEXT_PRIMARY));

            if let Section::Loaded(sys) = &snapshot.system {
                ui.label(
                    RichText::new(format!(
                        "{} {} ({})  •  Uptime: {}",
                        sys.os_name,
                        sys.os_version,
                        sys.cpu_arch,
                        format_uptime(sys.uptime_seconds)
                    ))
                    .size(13.0)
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
            .tint(theme::ACCENT_CPU);

            let btn = egui::Button::image_and_text(
                icon,
                semibold_text(label, 13.0).color(theme::ACCENT_CPU),
            )
            .fill(Color32::from_rgba_unmultiplied(59, 130, 246, 28))
            .stroke(egui::Stroke::new(
                1.0,
                Color32::from_rgba_unmultiplied(59, 130, 246, 85),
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

    ui.add_space(14.0);

    let tel = &snapshot.telemetry;

    // Row 1: CPU + GPU
    ui.columns(2, |cols| {
        glass_card(&mut cols[0], palette, None, |ui| {
            card_title_with_icon(ui, Tab::Cpu, "Processador (CPU)", theme::ACCENT_CPU);
            if let Section::Loaded(cpu) = &snapshot.cpu {
                ui.horizontal_wrapped(|ui| {
                    ui.label(semibold_text(&cpu.brand, 13.5).color(theme::TEXT_PRIMARY));
                    if let Some(bench) = &snapshot.cpu_benchmark {
                        if !bench.ranking.is_empty() && bench.ranking != "N/A" {
                            badge(ui, &format!("#{}", bench.ranking), theme::ACCENT_CPU);
                        }
                    }
                });
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    sensor_headline(ui, "Uso", &tel.cpu_usage_pct, theme::ACCENT_CPU, 1);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if let Some(t) = tel.cpu_temp_c.value {
                            ui.label(
                                bold_text(format!("{t:.0} °C"), 18.0).color(theme::COLOR_WARN),
                            );
                        } else {
                            ui.label(
                                RichText::new("Temp: N/A")
                                    .size(11.5)
                                    .color(theme::TEXT_MUTED),
                            )
                            .on_hover_text(
                                "Requer LibreHardwareMonitor em execução (Admin) para temperatura do pacote CPU",
                            );
                        }
                    });
                });
                ui.add_space(4.0);
                sparkline(
                    ui,
                    &tel.cpu_usage_pct.history,
                    theme::ACCENT_CPU,
                    Some(100.0),
                    42.0,
                );
                ui.add_space(8.0);
                let clock = tel
                    .cpu_clock_mhz
                    .value
                    .map(|c| c.round() as u64)
                    .unwrap_or(cpu.current_clock_mhz);
                let mut details = vec![
                    format!("{}C / {}T", cpu.physical_cores, cpu.logical_cores),
                    format!("{clock} MHz"),
                    cpu.socket_designation.clone(),
                ];
                if let Some(v) = tel.cpu_vcore_v.value.or(cpu.voltage_v) {
                    details.push(format!("{v:.3} V"));
                }
                if let Some(w) = tel.cpu_power_w.value {
                    details.push(format!("{w:.1} W"));
                }
                ui.label(
                    RichText::new(details.join("  •  "))
                        .size(12.0)
                        .color(theme::TEXT_SECONDARY),
                );
            } else {
                ui.label(RichText::new("Indisponível").color(theme::TEXT_MUTED));
            }
        });

        glass_card(&mut cols[1], palette, None, |ui| {
            card_title_with_icon(ui, Tab::Gpu, "Placa de Vídeo (GPU)", theme::ACCENT_GPU);
            if let Section::Loaded(gpus) = &snapshot.gpus {
                if let Some(gpu) = gpus.first() {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(semibold_text(&gpu.name, 13.5).color(theme::TEXT_PRIMARY));
                        if let Some(bench) = &gpu.benchmark {
                            if !bench.ranking.is_empty() && bench.ranking != "N/A" {
                                badge(ui, &format!("#{}", bench.ranking), theme::ACCENT_GPU);
                            }
                        }
                    });
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        sensor_headline(ui, "Uso", &tel.gpu_usage_pct, theme::ACCENT_GPU, 1);
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if let Some(temp) = tel.gpu_temp_edge_c.value {
                                ui.label(
                                    bold_text(format!("{temp:.0} °C"), 18.0)
                                        .color(theme::COLOR_WARN),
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
                        theme::ACCENT_GPU,
                        Some(100.0),
                        42.0,
                    );
                    ui.add_space(8.0);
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
                        RichText::new(details.join("  •  "))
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
    });

    ui.add_space(12.0);

    // Row 2: Memory RAM + Storage (Donut charts)
    ui.columns(2, |cols| {
        glass_card(&mut cols[0], palette, None, |ui| {
            card_title_with_icon(ui, Tab::Memory, "Memória RAM", theme::ACCENT_MEMORY);
            ui.label(
                semibold_text(format_summary_memory(snapshot), 13.0).color(theme::TEXT_PRIMARY),
            );
            ui.add_space(6.0);
            sensor_headline(ui, "Em uso", &tel.ram_usage_pct, theme::ACCENT_MEMORY, 1);
            ui.add_space(4.0);
            sparkline(
                ui,
                &tel.ram_usage_pct.history,
                theme::ACCENT_MEMORY,
                Some(100.0),
                42.0,
            );
            ui.add_space(8.0);
            if let Section::Loaded(mem) = &snapshot.memory {
                ui.label(
                    RichText::new(format!(
                        "Usado: {}  •  Disponível: {}",
                        format_bytes(mem.used_memory),
                        format_bytes(mem.free_memory)
                    ))
                    .size(12.0)
                    .color(theme::TEXT_SECONDARY),
                );
            }
            if let Section::Loaded(mobo) = &snapshot.motherboard {
                if !mobo.memory_slots.is_empty() {
                    ui.add_space(8.0);
                    for (idx, slot) in mobo.memory_slots.iter().enumerate() {
                        let label = if slot.slot_label.is_empty() {
                            format!("Slot {}", idx + 1)
                        } else {
                            slot.slot_label.clone()
                        };
                        let detail = if slot.size_mb == 0 {
                            "(Vazio)".to_string()
                        } else {
                            let gb = (slot.size_mb as f64 / 1024.0).round() as u64;
                            let mt = parse_smbios_value(&slot.memory_type);
                            let spd = if slot.speed_mhz > 0 {
                                format!(" {}MHz", slot.speed_mhz)
                            } else {
                                String::new()
                            };
                            format!("{gb}GB {mt}{spd}")
                        };
                        ui.label(
                            RichText::new(format!("{label}: {detail}"))
                                .size(12.0)
                                .color(theme::TEXT_SECONDARY),
                        );
                    }
                }
            }
        });

        glass_card(&mut cols[1], palette, None, |ui| {
            card_title_with_icon(ui, Tab::Disks, "Armazenamento", theme::ACCENT_DISK);
            if let Section::Loaded(disks) = &snapshot.disks {
                let mut visible_disks: Vec<_> =
                    disks.iter().filter(|d| d.total_gb >= 0.1).collect();
                visible_disks.sort_by(|a, b| a.mount_point.cmp(&b.mount_point));

                if !visible_disks.is_empty() {
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = egui::vec2(14.0, 10.0);
                        for disk in visible_disks {
                            let frac = (disk.usage_percent / 100.0) as f32;
                            let ring_color = if disk.usage_percent >= 90.0 {
                                Color32::from_rgb(248, 113, 113)
                            } else if disk.usage_percent >= 75.0 {
                                theme::ACCENT_MEMORY
                            } else {
                                theme::ACCENT_DISK
                            };
                            let mount = disk.mount_point.trim_end_matches('\\');
                            let title = if disk.kind.starts_with("Unknown") {
                                mount.to_string()
                            } else {
                                format!("{mount} ({})", disk.kind)
                            };
                            donut_chart(
                                ui,
                                frac,
                                ring_color,
                                78.0,
                                &format!("{:.0}%", disk.usage_percent),
                                &title,
                                &format!("{:.0}/{:.0} GB", disk.used_gb, disk.total_gb),
                            );
                        }
                    });
                } else {
                    ui.label(RichText::new("Nenhuma partição encontrada").color(theme::TEXT_MUTED));
                }
            }

            if let Section::Loaded(drives) = &snapshot.physical_disks {
                if !drives.is_empty() {
                    ui.add_space(10.0);
                    for d in drives {
                        ui.label(
                            RichText::new(format!("• {} — {:.1} GB", d.model, d.size_gb))
                                .size(12.0)
                                .color(theme::TEXT_SECONDARY),
                        );
                    }
                }
            }
        });
    });

    ui.add_space(12.0);

    // Row 3 (bottom): Motherboard & Fans + Network
    ui.columns(2, |cols| {
        glass_card(&mut cols[0], palette, None, |ui| {
            card_header(ui, "Placa-Mãe & Ventoinhas", theme::ACCENT_MOBO, palette);
            if let Section::Loaded(mobo) = &snapshot.motherboard {
                kv_row(
                    ui,
                    "Placa-Mãe",
                    &format!("{} {}", mobo.manufacturer, mobo.product),
                );
                kv_row(
                    ui,
                    "BIOS",
                    &format!("{} ({})", mobo.bios.version, mobo.bios.release_date),
                );
                if let Some(bat) = &tel.battery {
                    let state = if bat.ac_online {
                        "Na tomada"
                    } else {
                        "Bateria"
                    };
                    kv_row(ui, "Energia", &format!("{}% ({state})", bat.charge_percent));
                }
            } else {
                ui.label(RichText::new("Placa-mãe indisponível").color(theme::TEXT_MUTED));
            }

            ui.add_space(8.0);
            if !tel.mobo_temps.is_empty() {
                let temps_str: Vec<String> = tel
                    .mobo_temps
                    .iter()
                    .map(|(n, c)| format!("{n}: {c:.0} °C"))
                    .collect();
                kv_row(ui, "Temperaturas", &temps_str.join("  •  "));
                ui.add_space(4.0);
            }
            if !tel.fans_rpm.is_empty() {
                ui.label(semibold_text("Ventoinhas:", 12.5).color(theme::TEXT_SECONDARY));
                for (name, rpm) in &tel.fans_rpm {
                    kv_row(ui, name, &format!("{rpm:.0} RPM"));
                }
            } else if !tel.is_elevated && !tel.lhm_connected {
                let btn = egui::Button::new(
                    semibold_text("Reiniciar como Admin", 12.5).color(theme::ACCENT_MOBO),
                )
                .fill(Color32::from_rgba_unmultiplied(244, 114, 182, 26))
                .stroke(egui::Stroke::new(
                    1.0,
                    Color32::from_rgba_unmultiplied(244, 114, 182, 80),
                ))
                .corner_radius(egui::CornerRadius::same(8))
                .min_size(egui::vec2(175.0, 30.0));
                if ui.add(btn).clicked() {
                    actions.enable_sensors_clicked = true;
                }
                ui.add_space(4.0);
                ui.label(
                    RichText::new(
                        "Habilita automaticamente Temp CPU, Vcore, Temps da Placa e RPM.",
                    )
                    .size(11.5)
                    .color(theme::TEXT_MUTED),
                );
            } else if !tel.lhm_connected {
                ui.label(
                    RichText::new("Iniciando sensores de placa-mãe...")
                        .size(12.0)
                        .color(theme::TEXT_MUTED),
                );
            } else {
                ui.label(
                    RichText::new("Nenhuma ventoinha reportada.")
                        .size(12.0)
                        .color(theme::TEXT_MUTED),
                );
            }
        });

        glass_card(&mut cols[1], palette, None, |ui| {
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
                ui.label(
                    bold_text(format!("↓ {}", format_rate(rx)), 16.0).color(theme::ACCENT_NETWORK),
                );
                ui.add_space(12.0);
                ui.label(
                    semibold_text(format!("↑ {}", format_rate(tx)), 14.0)
                        .color(theme::TEXT_SECONDARY),
                );
            });
            ui.add_space(4.0);
            sparkline(
                ui,
                &tel.net_rx_bytes_per_sec.history,
                theme::ACCENT_NETWORK,
                None,
                38.0,
            );
            ui.add_space(6.0);
            let max_rx = tel.net_rx_bytes_per_sec.max.unwrap_or(0.0);
            ui.label(
                RichText::new(format!("Pico de download: {}", format_rate(max_rx)))
                    .size(11.5)
                    .color(theme::TEXT_SECONDARY),
            );
        });
    });

    actions
}

fn card_title_with_icon(ui: &mut egui::Ui, tab: Tab, title: &str, color: Color32) {
    ui.horizontal(|ui| {
        ui.add(
            egui::Image::new(tab.icon_source())
                .max_size(egui::vec2(16.0, 16.0))
                .maintain_aspect_ratio(true)
                .tint(color),
        );
        ui.label(semibold_text(title, 14.5).color(color));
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
                    RichText::new(format!("Mín {min:.decimals$} / Máx {max:.decimals$}"))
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
            let stick_gb = (populated[0].size_mb as f64 / 1024.0).round() as u64;
            let stick_type = parse_smbios_value(&populated[0].memory_type);
            let stick_speed = if populated[0].speed_mhz > 0 {
                format!(" {}MHz", populated[0].speed_mhz)
            } else {
                String::new()
            };
            return format!(
                "{} ({} utilizável) ({}x{}GB {}{})",
                format_bytes(total_bytes),
                usable,
                populated.len(),
                stick_gb,
                stick_type,
                stick_speed
            )
            .trim()
            .to_string();
        }
    }
    usable
}
