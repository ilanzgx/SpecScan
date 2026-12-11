use eframe::egui::{self, RichText};
use egui_extras::{Column, TableBuilder};

use crate::core::cpu::{CpuBenchmark, CpuCache, CpuCacheKind, CpuInfo};
use crate::core::telemetry::{SensorStatus, TelemetrySnapshot};
use crate::core::Section;
use crate::format::parse_smbios_value;
use crate::ui::theme::{self, Palette};
use crate::ui::widgets::{
    badge, bold_text, glass_card, kv_bool_row, kv_row, page_title, section_unavailable,
    semibold_text, CARD_GAP, GAP_AFTER_PAGE_HEADING,
};
use crate::ui::Tab;

const UNAVAILABLE: &str = "Indisponível";

pub fn render(
    ui: &mut egui::Ui,
    palette: Palette,
    cpu_section: &Section<CpuInfo>,
    benchmark: Option<&CpuBenchmark>,
    telemetry: &TelemetrySnapshot,
) {
    let cpu = match cpu_section {
        Section::Loading => {
            page_title(ui, "Processador (CPU)");
            ui.label(RichText::new("Carregando CPU…").color(theme::TEXT_MUTED));
            return;
        }
        Section::Unavailable(err) => {
            page_title(ui, "Processador (CPU)");
            section_unavailable(ui, palette, "CPU", err);
            return;
        }
        Section::Loaded(cpu) => cpu,
    };

    let benchmark = benchmark.filter(|b| b.exact_model);
    let spacious = ui.available_width() >= 680.0 && ui.ctx().content_rect().height() >= 760.0;
    if spacious {
        render_desktop(ui, palette, cpu, benchmark, telemetry);
        return;
    }

    compact_card(ui, palette, |ui| {
        processor_heading(ui, cpu, false);
        ui.add_space(3.0);
        inline_metrics(ui, &summary_metrics(cpu, telemetry));
    });

    ui.add_space(CARD_GAP);
    let identity = |ui: &mut egui::Ui| {
        compact_card(ui, palette, |ui| {
            section_title(ui, "Identificação");
            render_identification(ui, cpu, benchmark, false);
            ui.separator();
            section_title(ui, "Instruções");
            render_instructions(ui, cpu);
            ui.separator();
            advanced_disclosure(ui, cpu);
            if let Some(benchmark) = benchmark.filter(|b| known_value(&b.ranking).is_some()) {
                egui::CollapsingHeader::new(semibold_text("Benchmark PassMark", 14.0))
                    .show(ui, |ui| render_benchmark_metrics(ui, benchmark));
            }
        });
    };
    let measurements = |ui: &mut egui::Ui| {
        compact_card(ui, palette, |ui| {
            section_title(ui, "Frequências");
            render_clocks(ui, cpu, benchmark, telemetry, false);
            ui.separator();
            section_title(ui, "Cache");
            render_cache(ui, &cpu.caches, false);
        });
    };
    if ui.available_width() >= 480.0 {
        processor_columns(ui, identity, measurements);
    } else {
        measurements(ui);
        ui.add_space(CARD_GAP);
        identity(ui);
    }
}

fn render_desktop(
    ui: &mut egui::Ui,
    palette: Palette,
    cpu: &CpuInfo,
    benchmark: Option<&CpuBenchmark>,
    telemetry: &TelemetrySnapshot,
) {
    processor_heading(ui, cpu, true);
    ui.add_space(GAP_AFTER_PAGE_HEADING);

    let [cores, threads, voltage] = summary_metrics(cpu, telemetry);
    let clock = positive_mhz(cpu.current_clock_mhz);
    glass_card(ui, palette, None, |ui| {
        ui.columns(4, |columns| {
            for (column, (label, value)) in columns.iter_mut().zip([
                cores,
                threads,
                voltage,
                ("Clock reportado", clock_text(clock)),
            ]) {
                column.label(RichText::new(label).size(13.0).color(theme::TEXT_SECONDARY));
                column.label(semibold_text(value, 21.0).color(theme::TEXT_PRIMARY));
            }
        });
    });
    ui.add_space(CARD_GAP);

    processor_columns(
        ui,
        |ui| {
            glass_card(ui, palette, None, |ui| {
                desktop_section_title(ui, "Identificação");
                render_identification(ui, cpu, benchmark, true);
                ui.add_space(16.0);
                ui.separator();
                desktop_section_title(ui, "Instruções");
                render_instructions(ui, cpu);
            });
        },
        |ui| {
            glass_card(ui, palette, None, |ui| {
                desktop_section_title(ui, "Frequências");
                render_clocks(ui, cpu, benchmark, telemetry, true);
                ui.add_space(16.0);
                ui.separator();
                desktop_section_title(ui, "Cache");
                render_cache(ui, &cpu.caches, true);
            });
        },
    );

    ui.add_space(CARD_GAP);
    glass_card(ui, palette, None, |ui| {
        if let Some(benchmark) = benchmark.filter(|b| known_value(&b.ranking).is_some()) {
            render_benchmark(ui, benchmark);
            ui.add_space(8.0);
            ui.separator();
        }
        advanced_disclosure(ui, cpu);
    });
}

fn processor_heading(ui: &mut egui::Ui, cpu: &CpuInfo, spacious: bool) {
    let (icon_size, title) = if spacious {
        (42.0, bold_text(&cpu.name, 30.0))
    } else {
        (32.0, semibold_text(&cpu.name, 23.0))
    };
    let title_left = ui
        .allocate_ui_with_layout(
            egui::vec2(ui.available_width(), icon_size),
            egui::Layout::left_to_right(egui::Align::Center),
            |ui| {
                ui.add(
                    egui::Image::new(Tab::Cpu.icon_source())
                        .fit_to_exact_size(egui::vec2(icon_size, icon_size))
                        .tint(theme::card_icon_color(theme::ACCENT_CPU)),
                );
                ui.add_space(4.0);
                ui.add(egui::Label::new(title.color(theme::TEXT_PRIMARY)).wrap())
                    .rect
                    .left()
            },
        )
        .inner;
    if cpu.brand != cpu.name {
        ui.horizontal(|ui| {
            ui.add_space((title_left - ui.cursor().left()).max(0.0));
            ui.add(
                egui::Label::new(
                    RichText::new(&cpu.brand)
                        .size(if spacious { 14.0 } else { 13.0 })
                        .color(theme::TEXT_SECONDARY),
                )
                .wrap(),
            );
        });
    }
}

fn processor_columns(
    ui: &mut egui::Ui,
    identification: impl FnOnce(&mut egui::Ui),
    frequencies: impl FnOnce(&mut egui::Ui),
) {
    let size = ui.available_size_before_wrap();
    let width = ((size.x - ui.spacing().item_spacing.x) * 0.5).floor();
    let column = egui::Layout::top_down(egui::Align::Min);
    ui.horizontal_top(|ui| {
        ui.allocate_ui_with_layout(egui::vec2(width, size.y), column, identification);
        let remaining = ui.available_width();
        ui.allocate_ui_with_layout(egui::vec2(remaining, size.y), column, frequencies);
    });
}

fn desktop_section_title(ui: &mut egui::Ui, title: &str) {
    ui.label(semibold_text(title, 19.0).color(theme::TEXT_PRIMARY));
    ui.add_space(6.0);
}

fn summary_metrics(cpu: &CpuInfo, telemetry: &TelemetrySnapshot) -> [(&'static str, String); 3] {
    let live_voltage = (telemetry.cpu_vcore_v.status == SensorStatus::Ok)
        .then_some(telemetry.cpu_vcore_v.value)
        .flatten();
    let voltage_label = if live_voltage.is_some() || cpu.voltage_v.is_none() {
        "Vcore"
    } else {
        "Tensão (firmware)"
    };
    let voltage = live_voltage
        .or(cpu.voltage_v)
        .map_or_else(|| UNAVAILABLE.to_owned(), |v| format!("{v:.3} V"));
    [
        ("Núcleos físicos", cpu.physical_cores.to_string()),
        ("Threads", cpu.logical_cores.to_string()),
        (voltage_label, voltage),
    ]
}

fn render_instructions(ui: &mut egui::Ui, cpu: &CpuInfo) {
    if cpu.features.is_empty() {
        ui.label(RichText::new(UNAVAILABLE).color(theme::TEXT_MUTED));
    } else {
        ui.horizontal_wrapped(|ui| {
            for feature in &cpu.features {
                badge(ui, feature, theme::chart_line_color(theme::ACCENT_CPU));
            }
        });
    }
}

fn advanced_disclosure(ui: &mut egui::Ui, cpu: &CpuInfo) {
    egui::CollapsingHeader::new(semibold_text("Recursos avançados", 14.0))
        .show(ui, |ui| render_advanced(ui, cpu));
}

fn compact_card(ui: &mut egui::Ui, palette: Palette, content: impl FnOnce(&mut egui::Ui)) {
    let short_window = ui.ctx().content_rect().height() < 640.0;
    egui::Frame::new()
        .fill(palette.card_bg)
        .stroke(egui::Stroke::new(1.0, palette.card_border))
        .corner_radius(14)
        .inner_margin(egui::Margin::symmetric(
            14,
            if short_window { 10 } else { 12 },
        ))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = if short_window { 3.0 } else { 4.0 };
            content(ui);
        });
}

fn section_title(ui: &mut egui::Ui, title: &str) {
    ui.label(semibold_text(title, 16.0).color(theme::TEXT_PRIMARY));
}

fn inline_metrics(ui: &mut egui::Ui, metrics: &[(&str, String)]) {
    ui.horizontal_wrapped(|ui| {
        for (label, value) in metrics {
            let mut job = egui::text::LayoutJob::default();
            job.wrap.max_width = ui.available_width();
            job.append(
                label,
                0.0,
                egui::TextFormat {
                    font_id: egui::FontId::proportional(12.0),
                    color: theme::TEXT_SECONDARY,
                    ..Default::default()
                },
            );
            job.append(
                &format!(" {value}"),
                0.0,
                egui::TextFormat {
                    font_id: egui::FontId::new(
                        13.5,
                        egui::FontFamily::Name(theme::FONT_SEMIBOLD.into()),
                    ),
                    color: theme::TEXT_PRIMARY,
                    ..Default::default()
                },
            );
            let galley = ui.fonts_mut(|fonts| fonts.layout_job(job));
            ui.label(galley);
        }
    });
}

fn render_benchmark(ui: &mut egui::Ui, benchmark: &CpuBenchmark) {
    section_title(ui, "Benchmark PassMark");
    render_benchmark_metrics(ui, benchmark);
}

fn render_benchmark_metrics(ui: &mut egui::Ui, benchmark: &CpuBenchmark) {
    inline_metrics(
        ui,
        &[
            ("Multinúcleo", benchmark.multi_score.clone()),
            ("Núcleo único", benchmark.single_score.clone()),
            ("Posição", format!("#{}", benchmark.ranking)),
            (
                "Lançamento",
                known_value(&benchmark.release_date)
                    .unwrap_or(UNAVAILABLE)
                    .to_owned(),
            ),
            (
                "Preço de referência",
                known_value(&benchmark.price)
                    .unwrap_or(UNAVAILABLE)
                    .to_owned(),
            ),
        ],
    );
}

fn render_clocks(
    ui: &mut egui::Ui,
    cpu: &CpuInfo,
    benchmark: Option<&CpuBenchmark>,
    telemetry: &TelemetrySnapshot,
    spacious: bool,
) {
    inline_metrics(
        ui,
        &[
            (
                "Base",
                clock_text(positive_mhz(cpu.base_frequency_mhz).or_else(|| {
                    benchmark
                        .and_then(|b| b.base_frequency_mhz)
                        .and_then(positive_mhz)
                })),
            ),
            (
                "Máxima (especificação)",
                clock_text(
                    benchmark
                        .and_then(|b| b.boost_frequency_mhz)
                        .and_then(positive_mhz)
                        .or_else(|| positive_mhz(cpu.max_frequency_mhz)),
                ),
            ),
        ],
    );
    ui.add_space(4.0);
    ui.label(semibold_text("Clocks por núcleo", 14.0).color(theme::TEXT_PRIMARY));

    let readings = &telemetry.cpu_cores;
    if readings.is_empty() {
        let message = if cfg!(target_os = "windows") && !telemetry.is_elevated {
            "Execute como administrador para tentar ler os clocks por núcleo."
        } else {
            "Sem leituras por núcleo disponíveis neste momento."
        };
        ui.label(RichText::new(message).color(theme::TEXT_MUTED));
        if let Some(clock) = positive_mhz(cpu.current_clock_mhz).filter(|_| !spacious) {
            kv_row(ui, "Último clock reportado", &clock_text(Some(clock)));
        }
        return;
    }

    let mut packages: Vec<_> = readings
        .iter()
        .map(|reading| reading.package.as_str())
        .collect();
    packages.sort_unstable();
    packages.dedup();
    let grouped = packages.len() > 1;
    let wide = ui.available_width() >= 390.0;
    let column_titles = if wide {
        ["Núcleo", "Clock", "Multiplicador", "Barramento"]
    } else {
        ["Núcleo", "Clock", "Fator", "Bus"]
    };

    let mut rows: Vec<_> = readings
        .iter()
        .map(|reading| {
            let package = packages
                .binary_search(&reading.package.as_str())
                .unwrap_or_default();
            (package, reading.core, Some(reading))
        })
        .collect();
    if !grouped {
        rows.extend(
            (1..=cpu.physical_cores)
                .filter(|core| !readings.iter().any(|reading| reading.core == *core))
                .map(|core| (0, core, None)),
        );
    }
    rows.sort_unstable_by_key(|(package, core, _)| (*package, *core));

    let table_height = if ui.ctx().content_rect().height() < 640.0 {
        96.0
    } else {
        198.0
    };
    let row_height = if spacious { 24.0 } else { 21.0 };
    TableBuilder::new(ui)
        .striped(true)
        .columns(Column::remainder().clip(true), 4)
        .min_scrolled_height(0.0)
        .max_scroll_height(table_height)
        .header(row_height, |mut header| {
            for title in column_titles {
                header.col(|ui| {
                    ui.label(semibold_text(title, 12.0).color(theme::TEXT_SECONDARY));
                });
            }
        })
        .body(|body| {
            body.rows(row_height, rows.len(), |mut row| {
                let (package, core, reading) = rows[row.index()];
                let label = if grouped {
                    format!("CPU {} / {core:02}", package + 1)
                } else {
                    format!("{core:02}")
                };
                row.col(|ui| {
                    ui.label(semibold_text(label, 13.0));
                });
                row.col(|ui| {
                    ui.label(table_clock(reading.and_then(|r| r.clock_mhz), 0));
                });
                row.col(|ui| {
                    let factor = reading
                        .and_then(|r| r.multiplier.map(|value| (value, r.multiplier_calculated)));
                    match factor {
                        Some((value, true)) => {
                            ui.label(format!("~{value:.1}×"))
                                .on_hover_text("Calculado a partir do clock e do barramento");
                        }
                        Some((value, false)) => {
                            ui.label(format!("{value:.1}×"));
                        }
                        None => {
                            ui.label("—").on_hover_text(UNAVAILABLE);
                        }
                    }
                });
                row.col(|ui| {
                    ui.label(table_clock(reading.and_then(|r| r.bus_mhz), 1));
                });
            })
        });
    if readings.iter().any(|reading| reading.multiplier_calculated) {
        ui.label(
            RichText::new("~ Multiplicador calculado")
                .size(12.0)
                .color(theme::TEXT_MUTED),
        );
    }
}

fn render_identification(
    ui: &mut egui::Ui,
    cpu: &CpuInfo,
    benchmark: Option<&CpuBenchmark>,
    aligned: bool,
) {
    detail_rows(ui, "cpu_identification", aligned, |ui, row| {
        let spec = &cpu.specifications;
        let firmware_socket = parse_smbios_value(&cpu.socket_designation);
        let package = spec
            .package
            .or_else(|| benchmark.and_then(|b| known_value(&b.socket)))
            .or_else(|| known_value(firmware_socket.as_ref()))
            .unwrap_or(UNAVAILABLE);
        row(
            ui,
            "Fabricante",
            match cpu.vendor.as_str() {
                "AuthenticAMD" => "AMD",
                "GenuineIntel" => "Intel",
                vendor => known_value(vendor).unwrap_or(UNAVAILABLE),
            },
        );
        row(ui, "Nome de código", spec.code_name.unwrap_or(UNAVAILABLE));
        row(ui, "Encapsulamento / soquete", package);
        row(
            ui,
            "Tecnologia de fabricação",
            spec.process.unwrap_or(UNAVAILABLE),
        );
        if let Some(watts) = spec.nominal_tdp_w {
            let label = if spec.max_turbo_power_w.is_some() {
                "Potência base"
            } else {
                "TDP nominal"
            };
            row(ui, label, &format!("{watts} W"));
        }
        if let Some(watts) = spec.max_turbo_power_w {
            row(ui, "Potência turbo máxima", &format!("{watts} W"));
        } else if spec.nominal_tdp_w.is_none() {
            let watts = benchmark
                .and_then(|b| b.tdp.parse::<u16>().ok())
                .filter(|watts| *watts > 0);
            row(
                ui,
                "TDP (PassMark)",
                &watts.map_or_else(|| UNAVAILABLE.to_owned(), |w| format!("{w} W")),
            );
        }
        if let Some(signature) = &cpu.signature {
            row(
                ui,
                "Família / Ext. família",
                &format!("{:X}h / {:X}h", signature.family, signature.extended_family),
            );
            row(
                ui,
                "Modelo / Ext. modelo",
                &format!("{:X}h / {:X}h", signature.model, signature.extended_model),
            );
            row(
                ui,
                "Família / modelo efetivos",
                &format!(
                    "{:X}h / {:X}h",
                    signature.display_family, signature.display_model
                ),
            );
            row(ui, "Stepping", &signature.stepping.to_string());
        } else {
            for label in ["Família / Ext. família", "Modelo / Ext. modelo", "Stepping"] {
                row(ui, label, UNAVAILABLE);
            }
        }
        let revision = cpu
            .revision
            .map_or_else(|| UNAVAILABLE.to_owned(), |value| format!("{value:04X}h"));
        row(ui, "Revisão (WMI)", &revision);
    });
}

fn render_cache(ui: &mut egui::Ui, caches: &[CpuCache], aligned: bool) {
    detail_rows(ui, "cpu_cache", aligned, |ui, row| {
        for (label, level, kind) in [
            ("L1 de dados", 1, Some(CpuCacheKind::Data)),
            ("L1 de instruções", 1, Some(CpuCacheKind::Instruction)),
            ("L1 unificado", 1, Some(CpuCacheKind::Unified)),
            ("L2", 2, None),
            ("L3", 3, None),
        ] {
            let mut entries = caches
                .iter()
                .filter(|cache| cache.level == level && kind.is_none_or(|kind| cache.kind == kind))
                .peekable();
            if entries.peek().is_none() && kind != Some(CpuCacheKind::Unified) {
                row(ui, label, UNAVAILABLE);
            }
            for cache in entries {
                let size = cache_size(cache.size_bytes);
                let size = match cache.instances {
                    Some(count) => format!("{count} × {size}"),
                    None => size,
                };
                let detail = match cache.logical_processors {
                    Some(threads) => format!("{size} · {threads} threads por instância"),
                    None => size,
                };
                row(ui, label, &detail);
            }
        }
    });
}

fn detail_rows(
    ui: &mut egui::Ui,
    id: &'static str,
    aligned: bool,
    render: impl FnOnce(&mut egui::Ui, fn(&mut egui::Ui, &str, &str)),
) {
    if aligned {
        let column_width = (ui.available_width() - 18.0) * 0.5;
        egui::Grid::new(id)
            .num_columns(2)
            .spacing([18.0, 6.0])
            .max_col_width(column_width)
            .show(ui, |ui| render(ui, detail_row));
    } else {
        render(ui, wrapped_detail_row);
    }
}

fn detail_row(ui: &mut egui::Ui, label: &str, value: &str) {
    ui.add(egui::Label::new(RichText::new(label).size(13.5).color(theme::TEXT_SECONDARY)).wrap());
    ui.add(egui::Label::new(semibold_text(value, 13.5).color(theme::TEXT_PRIMARY)).truncate());
    ui.end_row();
}

fn wrapped_detail_row(ui: &mut egui::Ui, label: &str, value: &str) {
    ui.horizontal(|ui| {
        ui.label(semibold_text(format!("{label}:"), 13.5).color(theme::TEXT_SECONDARY));
        ui.add(
            egui::Label::new(RichText::new(value).size(13.5).color(theme::TEXT_PRIMARY)).truncate(),
        );
    });
}

fn cache_size(bytes: u64) -> String {
    const KIB: u64 = 1024;
    const MIB: u64 = KIB * 1024;
    if bytes >= MIB && bytes.is_multiple_of(MIB) {
        format!("{} MB", bytes / MIB)
    } else if bytes >= KIB && bytes.is_multiple_of(KIB) {
        format!("{} KB", bytes / KIB)
    } else {
        format!("{bytes} B")
    }
}

fn render_advanced(ui: &mut egui::Ui, cpu: &CpuInfo) {
    ui.add_space(6.0);
    kv_bool_row(
        ui,
        "Hyper-Threading (HTT)",
        cpu.has_htt,
        "Detectado",
        "Indisponível",
    );
    kv_row(
        ui,
        "Máx. de IDs de processadores lógicos",
        &cpu.max_logical_processor_ids.to_string(),
    );
    kv_bool_row(
        ui,
        "Intel VT-x (VMX)",
        cpu.has_vmx,
        "Suportado",
        "Indisponível",
    );
    kv_bool_row(ui, "AMD-V (SVM)", cpu.has_svm, "Suportado", "Indisponível");
    kv_bool_row(ui, "Modo de 64 bits", cpu.has_64bit_mode, "Sim", "Não");
    kv_bool_row(ui, "Segurança NX/XD", cpu.has_execute_disable, "Sim", "Não");
    kv_bool_row(ui, "Sensor digital (DTS)", cpu.has_dts, "Sim", "Não");
    kv_bool_row(
        ui,
        "Turbo Boost (CPUID)",
        cpu.has_turbo_boost,
        "Detectado",
        "Indisponível",
    );
    kv_bool_row(
        ui,
        "Hardware P-States (HWP)",
        cpu.has_hwp,
        "Suportado",
        "Indisponível",
    );
    kv_bool_row(
        ui,
        "Hardware Duty Cycling (HDC)",
        cpu.has_hdc,
        "Suportado",
        "Indisponível",
    );
    kv_bool_row(
        ui,
        "Notificação de limite de potência (PLN)",
        cpu.has_pln,
        "Sim",
        "Não",
    );
    kv_row(ui, "Limiares térmicos", &cpu.thermal_thresholds.to_string());
    kv_row(
        ui,
        "PMU",
        &format!(
            "Versão {} · {} contadores de {} bits",
            cpu.pmu_version, cpu.pmu_counters, cpu.pmu_counter_width
        ),
    );
}

fn known_value(value: &str) -> Option<&str> {
    let value = value.trim();
    (!value.is_empty()
        && !["NA", "N/A", "Unknown", "Not Specified", "Default string"]
            .iter()
            .any(|missing| value.eq_ignore_ascii_case(missing)))
    .then_some(value)
}

fn positive_mhz(mhz: u64) -> Option<f64> {
    (mhz > 0).then_some(mhz as f64)
}

fn clock_text(mhz: Option<f64>) -> String {
    mhz.map_or_else(|| UNAVAILABLE.to_owned(), |mhz| format!("{mhz:.0} MHz"))
}

fn table_clock(mhz: Option<f64>, decimals: usize) -> String {
    mhz.map_or_else(|| "—".to_owned(), |mhz| format!("{mhz:.decimals$} MHz"))
}
