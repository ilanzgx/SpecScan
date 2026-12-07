use eframe::egui::{self, Color32, RichText};

use crate::format::{format_bytes, format_uptime, parse_smbios_value};
use crate::hardware::{HardwareSnapshot, Section};
use crate::ui::theme::{self, Palette};
use crate::ui::widgets::{badge, bold_text, glass_card, semibold_text};
use crate::ui::Tab;

pub fn render(
    ui: &mut egui::Ui,
    palette: Palette,
    snapshot: &HardwareSnapshot,
    is_exporting: bool,
    export_feedback: Option<&(bool, String)>,
) -> bool {
    let mut export_clicked = false;

    ui.vertical_centered(|ui| {
        ui.set_max_width(700.0);
        ui.add_space(8.0);

        glass_card(ui, palette, None, |ui| {
            ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
                ui.horizontal(|ui| {
                    ui.label(bold_text("Resumo da configuração", 21.0).color(theme::TEXT_PRIMARY));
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
                        .min_size(egui::vec2(128.0, 32.0));

                        if ui.add_enabled(!is_exporting, btn).clicked() {
                            export_clicked = true;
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

                ui.add_space(6.0);
                let (rect, _) = ui.allocate_exact_size(
                    egui::vec2(ui.available_width(), 1.0),
                    egui::Sense::hover(),
                );
                ui.painter().rect_filled(rect, 0.0, palette.divider);
                ui.add_space(12.0);

                section_label(ui, Tab::System, "Sistema:");
                match &snapshot.system {
                    Section::Loaded(sys) => {
                        ui.label(
                            RichText::new(format!(
                                "{} {} {}  •  Uptime: {}",
                                sys.os_name,
                                sys.os_version,
                                sys.cpu_arch,
                                format_uptime(sys.uptime_seconds)
                            ))
                            .size(14.0)
                            .color(theme::TEXT_PRIMARY),
                        );
                    }
                    Section::Unavailable(err) => {
                        ui.label(
                            RichText::new(format!("Indisponível ({err})"))
                                .size(13.0)
                                .color(theme::TEXT_MUTED),
                        );
                    }
                    Section::Loading => {
                        ui.label(RichText::new("Carregando...").color(theme::TEXT_MUTED));
                    }
                }
                ui.add_space(12.0);

                section_label(ui, Tab::Motherboard, "Placa-Mãe:");
                match &snapshot.motherboard {
                    Section::Loaded(mobo) => {
                        ui.label(
                            RichText::new(format!("{} {}", mobo.manufacturer, mobo.product))
                                .size(14.0)
                                .color(theme::TEXT_PRIMARY),
                        );
                    }
                    Section::Unavailable(_) => {
                        ui.label(RichText::new("Indisponível").color(theme::TEXT_MUTED));
                    }
                    Section::Loading => {
                        ui.label(RichText::new("Carregando...").color(theme::TEXT_MUTED));
                    }
                }
                ui.add_space(12.0);

                section_label(ui, Tab::Cpu, "CPU:");
                match &snapshot.cpu {
                    Section::Loaded(cpu) => {
                        ui.horizontal_wrapped(|ui| {
                            ui.label(
                                RichText::new(&cpu.brand)
                                    .size(14.0)
                                    .color(theme::TEXT_PRIMARY),
                            );
                            if let Some(bench) = &snapshot.cpu_benchmark {
                                if !bench.ranking.is_empty() && bench.ranking != "N/A" {
                                    badge(
                                        ui,
                                        &format!("Ranking: #{}", bench.ranking),
                                        theme::ACCENT_CPU,
                                    );
                                }
                            }
                        });
                        if let Some(bench) = &snapshot.cpu_benchmark {
                            if !bench.multi_score.is_empty() {
                                ui.label(
                                    RichText::new(format!(
                                        "    PassMark Score: {} (Multi) / {} (Single)",
                                        bench.multi_score, bench.single_score
                                    ))
                                    .size(12.5)
                                    .color(theme::TEXT_SECONDARY),
                                );
                            }
                            if !bench.release_date.is_empty() {
                                let tdp = if bench.tdp != "NA" {
                                    format!("{}W", bench.tdp)
                                } else {
                                    "N/A".to_string()
                                };
                                ui.label(
                                    RichText::new(format!(
                                        "    Lançamento: {} | Socket: {} | TDP: {} | Núcleos: {}",
                                        bench.release_date, bench.socket, tdp, bench.cores
                                    ))
                                    .size(12.5)
                                    .color(theme::TEXT_SECONDARY),
                                );
                            }
                        }
                    }
                    Section::Unavailable(_) => {
                        ui.label(RichText::new("Indisponível").color(theme::TEXT_MUTED));
                    }
                    Section::Loading => {
                        ui.label(RichText::new("Carregando...").color(theme::TEXT_MUTED));
                    }
                }
                ui.add_space(12.0);

                section_label(ui, Tab::Gpu, "GPU:");
                match &snapshot.gpus {
                    Section::Loaded(gpus) if !gpus.is_empty() => {
                        let gpu = &gpus[0];
                        ui.horizontal_wrapped(|ui| {
                            ui.label(
                                RichText::new(format!(
                                    "{} ({:.1} GB VRAM)",
                                    gpu.name, gpu.adapter_ram_gb
                                ))
                                .size(14.0)
                                .color(theme::TEXT_PRIMARY),
                            );
                            if let Some(bench) = &gpu.benchmark {
                                if !bench.ranking.is_empty() && bench.ranking != "N/A" {
                                    badge(
                                        ui,
                                        &format!("Ranking: #{}", bench.ranking),
                                        theme::ACCENT_NETWORK,
                                    );
                                }
                            }
                        });
                        if let Some(bench) = &gpu.benchmark {
                            if !bench.g3d_score.is_empty() {
                                ui.label(
                                    RichText::new(format!(
                                        "    PassMark Score: {} (G3D) / {} (G2D)",
                                        bench.g3d_score, bench.g2d_score
                                    ))
                                    .size(12.5)
                                    .color(theme::TEXT_SECONDARY),
                                );
                            }
                            if !bench.release_date.is_empty() {
                                ui.label(
                                    RichText::new(format!(
                                        "    Lançamento: {}",
                                        bench.release_date
                                    ))
                                    .size(12.5)
                                    .color(theme::TEXT_SECONDARY),
                                );
                            }
                        }
                    }
                    Section::Loaded(_) => {
                        ui.label(RichText::new("Nenhuma GPU detectada").color(theme::TEXT_MUTED));
                    }
                    Section::Unavailable(_) => {
                        ui.label(RichText::new("Indisponível").color(theme::TEXT_MUTED));
                    }
                    Section::Loading => {
                        ui.label(RichText::new("Carregando...").color(theme::TEXT_MUTED));
                    }
                }
                ui.add_space(12.0);

                section_label(ui, Tab::Memory, "Memória:");
                ui.label(
                    RichText::new(format_summary_memory(snapshot))
                        .size(14.0)
                        .color(theme::TEXT_PRIMARY),
                );
                if let Section::Loaded(mobo) = &snapshot.motherboard {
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
                            let mem_type = parse_smbios_value(&slot.memory_type);
                            let speed = if slot.speed_mhz > 0 {
                                format!(" {}MHz", slot.speed_mhz)
                            } else {
                                String::new()
                            };
                            let mfg = if !slot.manufacturer.trim().is_empty()
                                && slot.manufacturer.trim() != "Unknown"
                            {
                                format!(" ({})", slot.manufacturer.trim())
                            } else {
                                String::new()
                            };
                            format!("{gb}GB {mem_type}{speed}{mfg}")
                        };
                        ui.label(
                            RichText::new(format!("    {label}: {detail}"))
                                .size(12.5)
                                .color(theme::TEXT_SECONDARY),
                        );
                    }
                }
                ui.add_space(12.0);

                section_label(ui, Tab::Disks, "Armazenamento:");
                match &snapshot.physical_disks {
                    Section::Loaded(disks) => {
                        ui.label(
                            RichText::new(format!("{} disco(s)", disks.len()))
                                .size(14.0)
                                .color(theme::TEXT_PRIMARY),
                        );
                        for disk in disks {
                            ui.label(
                                RichText::new(format!(
                                    "    • {} — {:.1} GB",
                                    disk.model, disk.size_gb
                                ))
                                .size(12.5)
                                .color(theme::TEXT_SECONDARY),
                            );
                        }
                    }
                    Section::Unavailable(_) => {
                        ui.label(RichText::new("Indisponível").color(theme::TEXT_MUTED));
                    }
                    Section::Loading => {
                        ui.label(RichText::new("Carregando...").color(theme::TEXT_MUTED));
                    }
                }
            });
        });
    });

    export_clicked
}

fn section_label(ui: &mut egui::Ui, tab: Tab, label: &str) {
    ui.horizontal(|ui| {
        ui.add(
            egui::Image::new(tab.icon_source())
                .max_size(egui::vec2(17.0, 17.0))
                .maintain_aspect_ratio(true)
                .tint(theme::TEXT_PRIMARY),
        );
        ui.label(bold_text(label, 14.5).color(theme::ACCENT_CPU));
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
