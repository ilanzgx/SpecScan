use eframe::egui::{self, RichText};

use crate::hardware::gpu::GpuInfo;
use crate::hardware::Section;
use crate::ui::theme::{self, Palette};
use crate::ui::widgets::{
    card_header, glass_card, kv_row, metric_tile, page_title, section_unavailable,
};

pub fn render(ui: &mut egui::Ui, palette: Palette, gpus_section: &Section<Vec<GpuInfo>>) {
    page_title(ui, "Placa de Vídeo / GPU");

    let gpus = match gpus_section {
        Section::Loading => {
            ui.label(RichText::new("Carregando GPUs...").color(theme::TEXT_MUTED));
            return;
        }
        Section::Unavailable(err) => {
            section_unavailable(ui, palette, "GPU", err);
            return;
        }
        Section::Loaded(list) if list.is_empty() => {
            ui.label(RichText::new("Nenhuma GPU encontrada.").color(theme::TEXT_MUTED));
            return;
        }
        Section::Loaded(list) => list,
    };

    for (i, gpu) in gpus.iter().enumerate() {
        glass_card(ui, palette, None, |ui| {
            card_header(
                ui,
                &format!("GPU {}: {}", i + 1, gpu.name),
                theme::TEXT_PRIMARY,
                palette,
            );
            kv_row(ui, "Fabricante", &gpu.manufacturer);
            kv_row(ui, "Processador de Vídeo", &gpu.video_processor);
            kv_row(ui, "VRAM", &format!("{:.2} GB", gpu.adapter_ram_gb));
            kv_row(ui, "DAC", &gpu.adapter_dac_type);
            kv_row(
                ui,
                "Driver",
                &format!("{} ({})", gpu.driver_version, gpu.driver_date),
            );
            kv_row(ui, "Resolução", &gpu.video_mode_description);
            kv_row(
                ui,
                "Taxa de Atualização",
                &format!(
                    "{}Hz ({}–{}Hz)",
                    gpu.refresh_rate, gpu.min_refresh_rate, gpu.max_refresh_rate
                ),
            );
            kv_row(
                ui,
                "Profundidade de Cor",
                &format!("{} bpp", gpu.bits_per_pixel),
            );
        });

        if let Some(bench) = &gpu.benchmark {
            if !bench.ranking.is_empty() && bench.ranking != "N/A" {
                ui.add_space(10.0);
                glass_card(ui, palette, Some(theme::ACCENT_NETWORK), |ui| {
                    card_header(ui, "Benchmark (PassMark)", theme::ACCENT_NETWORK, palette);
                    ui.columns(4, |cols| {
                        metric_tile(&mut cols[0], "G3D Score", &bench.g3d_score);
                        metric_tile(&mut cols[1], "G2D Score", &bench.g2d_score);
                        metric_tile(
                            &mut cols[2],
                            "Ranking Global",
                            &format!("#{}", bench.ranking),
                        );
                        metric_tile(
                            &mut cols[3],
                            "Preço Est.",
                            if bench.price != "NA" {
                                &bench.price
                            } else {
                                "N/A"
                            },
                        );
                    });
                    ui.add_space(12.0);
                    ui.columns(4, |cols| {
                        metric_tile(&mut cols[0], "Lançamento", &bench.release_date);
                        metric_tile(
                            &mut cols[1],
                            "Clock",
                            if bench.core_clock != "NA" {
                                &bench.core_clock
                            } else {
                                "N/A"
                            },
                        );
                        metric_tile(
                            &mut cols[2],
                            "TDP",
                            &if bench.tdp != "NA" {
                                format!("{}W", bench.tdp)
                            } else {
                                "N/A".to_string()
                            },
                        );
                        metric_tile(&mut cols[3], "Memória (Score)", &bench.vram);
                    });
                });
            }
        }
        ui.add_space(16.0);
    }
}
