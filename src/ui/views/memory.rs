use eframe::egui::{self, RichText};

use crate::core::memory::{MemoryInfo, MemoryTimings, PhysicalMemorySlot};
use crate::core::{HardwareSnapshot, Section};
use crate::format::{format_bytes, parse_smbios_value};
use crate::ui::theme::{self, Palette};
use crate::ui::widgets::{
    card_header, glass_card, hardware_page_heading, metric_tile, section_unavailable,
    semibold_text, usage_bar, CARD_GAP,
};
use crate::ui::Tab;

const NOT_REPORTED: &str = "—";

pub(crate) fn render(ui: &mut egui::Ui, palette: Palette, snapshot: &HardwareSnapshot) {
    hardware_page_heading(ui, Tab::Memory, "Memória RAM");

    let slots = snapshot
        .physical_memory
        .as_option()
        .map_or(&[][..], Vec::as_slice);
    let memory = MemorySummary::new(snapshot, slots);
    let timings = snapshot.telemetry.memory_timings.as_ref();
    match &snapshot.memory {
        Section::Loading => {
            ui.label(RichText::new("Carregando memória…").color(theme::TEXT_MUTED));
            return;
        }
        Section::Loaded(usage) => render_general(ui, palette, &memory, Some(usage)),
        Section::Unavailable(error) if memory.installed_bytes.is_none() => {
            section_unavailable(ui, palette, "Memória", error);
        }
        Section::Unavailable(_) => render_general(ui, palette, &memory, None),
    }

    ui.add_space(CARD_GAP);
    render_timings(
        ui,
        palette,
        memory.estimated_dram_mhz,
        timings,
        snapshot.telemetry.is_elevated,
    );

    if !slots.is_empty() {
        ui.add_space(CARD_GAP);
        glass_card(ui, palette, None, |ui| {
            egui::CollapsingHeader::new(semibold_text(
                format!("Módulos instalados ({})", slots.len()),
                15.0,
            ))
            .show(ui, |ui| {
                for (index, slot) in slots.iter().enumerate() {
                    if index > 0 {
                        ui.separator();
                    }
                    render_module(ui, slot);
                }
            });
        });
    }
}

struct MemorySummary {
    memory_type: Option<String>,
    installed_bytes: Option<u64>,
    usable_bytes: Option<u64>,
    channels: Option<String>,
    estimated_dram_mhz: Option<f64>,
}

impl MemorySummary {
    fn new(snapshot: &HardwareSnapshot, slots: &[PhysicalMemorySlot]) -> Self {
        let motherboard = snapshot.motherboard.as_option();
        let firmware_slots = motherboard.map_or(&[][..], |board| board.memory_slots.as_slice());
        let installed_slots: Vec<_> = firmware_slots
            .iter()
            .filter(|slot| slot.size_mb > 0)
            .collect();
        let mut types: Vec<_> = slots
            .iter()
            .filter_map(|slot| known(&slot.memory_type).map(str::to_owned))
            .collect();
        if types.is_empty() {
            types.extend(
                installed_slots
                    .iter()
                    .map(|slot| parse_smbios_value(&slot.memory_type))
                    .filter(|kind| known(kind).is_some()),
            );
        }
        types.sort_unstable();
        types.dedup();
        let is_ddr = !types.is_empty()
            && types
                .iter()
                .all(|kind| kind.starts_with("DDR") || kind.starts_with("LPDDR"));
        let memory_type = (!types.is_empty()).then(|| types.join(" / "));

        let firmware_bytes = installed_slots
            .iter()
            .map(|slot| slot.size_mb.saturating_mul(1 << 20))
            .fold(0_u64, u64::saturating_add);
        let wmi_bytes = slots
            .iter()
            .map(|slot| (slot.capacity_gb * ((1_u64 << 30) as f64)).round() as u64)
            .fold(0_u64, u64::saturating_add);
        let installed_bytes = positive(firmware_bytes).or_else(|| positive(wmi_bytes));
        let usable_bytes = snapshot
            .memory
            .as_option()
            .and_then(|memory| positive(memory.total_memory));
        let channels = motherboard
            .and_then(|board| board.populated_memory_channels)
            .map(|count| {
                if count == 1 {
                    "1 canal populado".into()
                } else {
                    format!("{count} canais populados")
                }
            });
        let mut rates: Vec<_> = slots
            .iter()
            .map(|slot| slot.configured_clock_speed_mhz)
            .filter(|rate| *rate > 0)
            .collect();
        if rates.is_empty() {
            rates.extend(
                installed_slots
                    .iter()
                    .filter_map(|slot| slot.configured_speed_mts),
            );
        }
        let estimated_dram_mhz = rates
            .first()
            .copied()
            .filter(|rate| is_ddr && *rate > 0 && rates.iter().all(|other| other == rate))
            .map(|rate| f64::from(rate) / 2.0);

        Self {
            memory_type,
            installed_bytes,
            usable_bytes,
            channels,
            estimated_dram_mhz,
        }
    }
}

fn render_general(
    ui: &mut egui::Ui,
    palette: Palette,
    memory: &MemorySummary,
    usage: Option<&MemoryInfo>,
) {
    glass_card(ui, palette, None, |ui| {
        card_header(ui, "Geral", theme::TEXT_PRIMARY, palette);
        let capacity = memory
            .installed_bytes
            .or(memory.usable_bytes)
            .map(format_bytes);
        let capacity_label = if memory.installed_bytes.is_some() {
            "Capacidade instalada"
        } else {
            "Capacidade utilizável"
        };
        metric_grid(
            ui,
            &[
                ("Tipo", memory.memory_type.as_deref()),
                (capacity_label, capacity.as_deref()),
                ("Canais", memory.channels.as_deref()),
                ("Frequência Uncore", None),
            ],
        );
        if let Some(usage) = usage.filter(|usage| usage.total_memory > 0) {
            ui.add_space(12.0);
            let ratio = (usage.used_memory as f32 / usage.total_memory as f32).clamp(0.0, 1.0);
            ui.horizontal_wrapped(|ui| {
                ui.label(
                    semibold_text(format!("{} em uso", format_bytes(usage.used_memory)), 13.0)
                        .color(theme::TEXT_PRIMARY),
                );
                ui.label(
                    RichText::new(format!(
                        "de {} utilizáveis",
                        format_bytes(usage.total_memory)
                    ))
                    .size(13.0)
                    .color(theme::TEXT_SECONDARY),
                );
            });
            ui.add_space(4.0);
            usage_bar(ui, ratio, theme::ACCENT_MEMORY);
        }
    });
}

fn render_timings(
    ui: &mut egui::Ui,
    palette: Palette,
    estimated_dram: Option<f64>,
    timings: Option<&MemoryTimings>,
    elevated: bool,
) {
    glass_card(ui, palette, None, |ui| {
        card_header(ui, "Temporizações", theme::TEXT_PRIMARY, palette);

        let cas = timings.map(|data| data.cas.to_string());
        let trcd = timings.map(|data| {
            if data.trcd_read == data.trcd_write {
                data.trcd_read.to_string()
            } else {
                format!("{} / {}", data.trcd_read, data.trcd_write)
            }
        });
        let trp = timings.map(|data| data.trp.to_string());
        let tras = timings.map(|data| data.tras.to_string());
        metric_grid(
            ui,
            &[
                ("Latência CAS · CL", cas.as_deref()),
                ("RAS a CAS · tRCD", trcd.as_deref()),
                ("Pré-carga RAS · tRP", trp.as_deref()),
                ("Tempo de ciclo · tRAS", tras.as_deref()),
            ],
        );

        ui.add_space(8.0);
        ui.separator();
        ui.add_space(5.0);
        let dram = timings
            .map(|data| (data.dram_mhz, data.dram_mhz_estimated))
            .or_else(|| estimated_dram.map(|mhz| (mhz, true)))
            .map(|(mhz, estimated)| {
                format!("{}{} MHz", if estimated { "~" } else { "" }, decimal(mhz))
            });
        let ratio = timings.map(|data| format!("{}:{}", data.clock_ratio.0, data.clock_ratio.1));
        let trc = timings.map(|data| format!("{} ciclos", data.trc));
        let command_rate = timings.map(|data| {
            format!(
                "{}T{}",
                data.command_rate,
                if data.gear_down { " · GDM" } else { "" }
            )
        });
        metric_grid(
            ui,
            &[
                ("Frequência DRAM", dram.as_deref()),
                ("Relação BCLK:DRAM", ratio.as_deref()),
                ("Ciclo do banco · tRC", trc.as_deref()),
                ("Taxa de comando · CR", command_rate.as_deref()),
            ],
        );

        ui.add_space(8.0);
        let status = match timings {
            Some(_) => "Temporizações em ciclos. tRCD mostra leitura / gravação quando diferem.",
            None if !elevated && cfg!(target_os = "windows") => {
                "A leitura do controlador de memória requer execução como administrador."
            }
            None => "O controlador de memória não forneceu as temporizações.",
        };
        ui.label(
            RichText::new(status)
                .size(12.0)
                .color(theme::TEXT_SECONDARY),
        );
    });
}

fn metric_grid(ui: &mut egui::Ui, metrics: &[(&str, Option<&str>)]) {
    let columns = if ui.available_width() >= 440.0 { 4 } else { 2 };
    for row in metrics.chunks(columns) {
        ui.columns(columns, |cells| {
            for (cell, &(label, value)) in cells.iter_mut().zip(row) {
                metric_tile(cell, label, value.unwrap_or(NOT_REPORTED));
            }
        });
    }
}

fn render_module(ui: &mut egui::Ui, slot: &PhysicalMemorySlot) {
    let capacity = (slot.capacity_gb > 0.0).then(|| format!("{} GB", decimal(slot.capacity_gb)));
    property(ui, "Capacidade", capacity.as_deref());
    property(ui, "Fabricante", known(&slot.manufacturer));
    property(ui, "Tipo", known(&slot.memory_type));
    property(ui, "Formato", known(&slot.form_factor));
    let configured = (slot.configured_clock_speed_mhz > 0)
        .then(|| format!("{} MT/s", slot.configured_clock_speed_mhz));
    let rated = (slot.speed_mhz > 0).then(|| format!("{} MT/s", slot.speed_mhz));
    property(ui, "Taxa configurada", configured.as_deref());
    property(ui, "Taxa nominal", rated.as_deref());
    let voltage = (slot.configured_voltage > 0.0)
        .then(|| format!("{:.2} V", slot.configured_voltage).replace('.', ","));
    property(ui, "Tensão configurada", voltage.as_deref());
    property(ui, "Código do módulo", known(&slot.part_number));
}

fn property(ui: &mut egui::Ui, label: &str, value: Option<&str>) {
    ui.horizontal(|ui| {
        ui.add(
            egui::Label::new(
                RichText::new(format!("{label}:"))
                    .size(13.5)
                    .color(theme::TEXT_SECONDARY),
            )
            .truncate(),
        );
        ui.add(
            egui::Label::new(
                semibold_text(value.unwrap_or(NOT_REPORTED), 13.5).color(theme::TEXT_PRIMARY),
            )
            .truncate(),
        );
    });
}

fn positive(value: u64) -> Option<u64> {
    (value > 0).then_some(value)
}

fn decimal(value: f64) -> String {
    format!("{value:.1}")
        .trim_end_matches(".0")
        .replace('.', ",")
}

fn known(value: &str) -> Option<&str> {
    let value = value.trim();
    (!value.is_empty() && !value.to_ascii_lowercase().starts_with("unknown")).then_some(value)
}
