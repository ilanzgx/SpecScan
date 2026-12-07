use eframe::egui::{self, RichText};

use crate::hardware::cpu::{CpuBenchmark, CpuInfo};
use crate::hardware::Section;
use crate::ui::theme::{self, Palette};
use crate::ui::widgets::{
    badge, card_header, glass_card, kv_bool_row, kv_row, metric_tile, page_title,
    section_unavailable, semibold_text,
};

pub fn render(
    ui: &mut egui::Ui,
    palette: Palette,
    cpu_section: &Section<CpuInfo>,
    benchmark: Option<&CpuBenchmark>,
) {
    page_title(ui, "Processador (CPU)");

    let cpu = match cpu_section {
        Section::Loading => {
            ui.label(RichText::new("Carregando CPU...").color(theme::TEXT_MUTED));
            return;
        }
        Section::Unavailable(err) => {
            section_unavailable(ui, palette, "CPU", err);
            return;
        }
        Section::Loaded(c) => c,
    };

    glass_card(ui, palette, None, |ui| {
        ui.label(semibold_text(&cpu.brand, 18.0).color(theme::TEXT_PRIMARY));
        ui.label(
            RichText::new(format!("Fabricante: {}", cpu.vendor))
                .size(13.0)
                .color(theme::TEXT_SECONDARY),
        );
        ui.add_space(12.0);

        ui.columns(4, |cols| {
            metric_tile(
                &mut cols[0],
                "Núcleos (Físicos)",
                &cpu.physical_cores.to_string(),
            );
            metric_tile(
                &mut cols[1],
                "Núcleos (Lógicos)",
                &format!("{} Threads", cpu.logical_cores),
            );
            metric_tile(
                &mut cols[2],
                "Frequência Base",
                &if cpu.base_frequency_mhz > 0 {
                    format!("{} MHz", cpu.base_frequency_mhz)
                } else {
                    "N/A".to_string()
                },
            );
            metric_tile(
                &mut cols[3],
                "Clock (WMI/SO)",
                &if cpu.current_clock_mhz > 0 {
                    format!("{} MHz", cpu.current_clock_mhz)
                } else {
                    "N/A".to_string()
                },
            );
        });

        ui.add_space(12.0);

        ui.columns(4, |cols| {
            metric_tile(
                &mut cols[0],
                "Designação de Soquete",
                &cpu.socket_designation,
            );
            metric_tile(
                &mut cols[1],
                "Voltagem (Vcore)",
                &cpu.voltage_v
                    .map(|v| format!("{v:.3} V"))
                    .unwrap_or_else(|| "N/A".to_string()),
            );
            metric_tile(
                &mut cols[2],
                "Freq. Máxima (Spec)",
                &if cpu.max_frequency_mhz > 0 {
                    format!("{} MHz", cpu.max_frequency_mhz)
                } else {
                    "N/A".to_string()
                },
            );
            metric_tile(
                &mut cols[3],
                "Turbo Boost (CPUID)",
                if cpu.has_turbo_boost {
                    "Suportado"
                } else {
                    "Não"
                },
            );
        });
    });

    ui.add_space(12.0);

    ui.columns(2, |cols| {
        glass_card(&mut cols[0], palette, None, |ui| {
            card_header(ui, "Cache", theme::TEXT_PRIMARY, palette);
            kv_row(
                ui,
                "L1 Cache",
                &if cpu.cache_l1_kb > 0 {
                    format!("{} KB", cpu.cache_l1_kb)
                } else {
                    "N/A".to_string()
                },
            );
            kv_row(
                ui,
                "L2 Cache",
                &if cpu.cache_l2_kb > 0 {
                    format!("{} KB", cpu.cache_l2_kb)
                } else {
                    "N/A".to_string()
                },
            );
            kv_row(
                ui,
                "L3 Cache",
                &if cpu.cache_l3_kb > 0 {
                    format!("{:.1} MB", cpu.cache_l3_kb as f64 / 1024.0)
                } else {
                    "N/A".to_string()
                },
            );
        });

        glass_card(&mut cols[1], palette, None, |ui| {
            card_header(ui, "Detalhes da Arquitetura", theme::TEXT_PRIMARY, palette);
            ui.label(
                RichText::new(&cpu.family)
                    .size(13.0)
                    .color(theme::TEXT_PRIMARY),
            );
            ui.add_space(8.0);
            ui.horizontal_wrapped(|ui| {
                for feat in &cpu.features {
                    badge(ui, feat, theme::ACCENT_CPU);
                }
            });
        });
    });

    ui.add_space(12.0);

    if let Some(bench) = benchmark {
        if !bench.ranking.is_empty() && bench.ranking != "N/A" {
            glass_card(ui, palette, Some(theme::ACCENT_CPU), |ui| {
                card_header(ui, "Benchmark (PassMark)", theme::ACCENT_CPU, palette);
                ui.columns(4, |cols| {
                    metric_tile(&mut cols[0], "Multi-Core", &bench.multi_score);
                    metric_tile(&mut cols[1], "Single-Core", &bench.single_score);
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
                    metric_tile(&mut cols[1], "Socket", &bench.socket);
                    metric_tile(
                        &mut cols[2],
                        "TDP",
                        &if bench.tdp != "NA" {
                            format!("{}W", bench.tdp)
                        } else {
                            "N/A".to_string()
                        },
                    );
                    metric_tile(&mut cols[3], "Núcleos (Score)", &bench.cores);
                });
            });
            ui.add_space(12.0);
        }
    }

    ui.columns(2, |cols| {
        glass_card(&mut cols[0], palette, None, |ui| {
            card_header(
                ui,
                "Topologia, Virtualização e Segurança",
                theme::TEXT_PRIMARY,
                palette,
            );
            kv_bool_row(ui, "Hyper-Threading (HTT)", cpu.has_htt, "Sim", "Não");
            kv_row(
                ui,
                "Max Logical Proc IDs",
                &cpu.max_logical_processor_ids.to_string(),
            );
            kv_bool_row(ui, "Intel VT-x (VMX)", cpu.has_vmx, "Ativo", "Indisponível");
            kv_bool_row(ui, "AMD-V (SVM)", cpu.has_svm, "Ativo", "Indisponível");
            kv_bool_row(ui, "Modo 64-bit (x64)", cpu.has_64bit_mode, "Sim", "Não");
            kv_bool_row(ui, "Segurança NX/XD", cpu.has_execute_disable, "Sim", "Não");
        });

        glass_card(&mut cols[1], palette, None, |ui| {
            card_header(ui, "Power Management & PMU", theme::TEXT_PRIMARY, palette);
            kv_bool_row(ui, "Sensor Digital (DTS)", cpu.has_dts, "Sim", "Não");
            kv_row(
                ui,
                "Limiares de Thermal",
                &cpu.thermal_thresholds.to_string(),
            );
            kv_bool_row(
                ui,
                "Hardware P-States (HWP)",
                cpu.has_hwp,
                "Suportado",
                "Não",
            );
            kv_bool_row(
                ui,
                "Hardware Duty Cycling (HDC)",
                cpu.has_hdc,
                "Suportado",
                "Não",
            );
            kv_bool_row(
                ui,
                "Power Limit Notification (PLN)",
                cpu.has_pln,
                "Sim",
                "Não",
            );
            kv_row(
                ui,
                "PMU",
                &format!(
                    "Versão {} ({} contadores de {} bits)",
                    cpu.pmu_version, cpu.pmu_counters, cpu.pmu_counter_width
                ),
            );
        });
    });
}
