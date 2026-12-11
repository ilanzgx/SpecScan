use eframe::egui::{self, RichText};

use crate::core::motherboard::{MemorySlot, MotherboardInfo};
use crate::core::telemetry::{FanState, TelemetrySnapshot};
use crate::core::Section;
use crate::format::{format_bytes, parse_smbios_value};
use crate::ui::theme::{self, Palette};
use crate::ui::widgets::{
    card_header, glass_card, hardware_page_heading, kv_row, metric_tile, section_unavailable,
    semibold_text, CARD_GAP,
};
use crate::ui::Tab;

pub fn render(
    ui: &mut egui::Ui,
    palette: Palette,
    mobo_section: &Section<MotherboardInfo>,
    telemetry: &TelemetrySnapshot,
) {
    hardware_page_heading(ui, Tab::Motherboard, "Placa-mãe");

    let board = match mobo_section {
        Section::Loading => {
            ui.label(RichText::new("Carregando placa-mãe…").color(theme::TEXT_MUTED));
            return;
        }
        Section::Unavailable(error) => {
            section_unavailable(ui, palette, "Placa-mãe", error);
            return;
        }
        Section::Loaded(board) => board,
    };

    glass_card(ui, palette, None, |ui| {
        card_header(
            ui,
            clean_unknown(&board.product),
            theme::TEXT_PRIMARY,
            palette,
        );
        ui.columns(2, |columns| {
            kv_row(
                &mut columns[0],
                "Fabricante",
                clean_unknown(&board.manufacturer),
            );
            kv_row(&mut columns[0], "Versão", clean_unknown(&board.version));
            kv_row(
                &mut columns[1],
                "Número de série",
                clean_unknown(&board.serial_number),
            );
            kv_row(
                &mut columns[1],
                "Etiqueta patrimonial",
                clean_unknown(&board.asset_tag),
            );
        });
    });

    ui.add_space(CARD_GAP);
    glass_card(ui, palette, None, |ui| {
        card_header(ui, "BIOS / UEFI", theme::TEXT_PRIMARY, palette);
        ui.columns(3, |columns| {
            metric_tile(
                &mut columns[0],
                "Fabricante",
                clean_unknown(&board.bios.vendor),
            );
            metric_tile(
                &mut columns[1],
                "Versão",
                clean_unknown(&board.bios.version),
            );
            metric_tile(
                &mut columns[2],
                "Lançamento",
                clean_unknown(&board.bios.release_date),
            );
        });
    });

    if !board.memory_slots.is_empty() {
        ui.add_space(CARD_GAP);
        glass_card(ui, palette, None, |ui| {
            card_header(ui, "Slots de memória", theme::TEXT_PRIMARY, palette);
            for (index, slot) in board.memory_slots.iter().enumerate() {
                if index > 0 {
                    ui.separator();
                }
                memory_slot(ui, slot, index);
            }
        });
    }

    if !telemetry.mobo_temps.is_empty() || !telemetry.fans.is_empty() {
        ui.add_space(CARD_GAP);
        glass_card(ui, palette, None, |ui| {
            egui::CollapsingHeader::new(
                semibold_text("Sensores da placa-mãe", 15.0).color(theme::TEXT_PRIMARY),
            )
            .show(ui, |ui| {
                if !telemetry.mobo_temps.is_empty() {
                    ui.label(semibold_text("Temperaturas", 13.0).color(theme::TEXT_SECONDARY));
                    for (name, temp) in &telemetry.mobo_temps {
                        kv_row(ui, name, &format!("{temp:.1} °C").replace('.', ","));
                    }
                }
                if !telemetry.fans.is_empty() {
                    if !telemetry.mobo_temps.is_empty() {
                        ui.add_space(6.0);
                    }
                    ui.label(semibold_text("Ventoinhas", 13.0).color(theme::TEXT_SECONDARY));
                    for fan in &telemetry.fans {
                        let status = match fan.state() {
                            FanState::Active => format!("{:.0} RPM", fan.rpm),
                            FanState::Stopped => "Parada (0 RPM)".into(),
                            FanState::NoSignal => "Sem sinal".into(),
                        };
                        kv_row(ui, &fan.name, &status);
                    }
                }
            });
        });
    }
}

fn memory_slot(ui: &mut egui::Ui, slot: &MemorySlot, index: usize) {
    let label = if slot.slot_label.trim().is_empty() {
        format!("Slot {}", index + 1)
    } else {
        slot.slot_label.trim().to_owned()
    };
    if slot.size_mb == 0 {
        ui.horizontal_wrapped(|ui| {
            ui.label(semibold_text(&label, 14.0).color(theme::TEXT_PRIMARY));
            ui.label(
                RichText::new("Vazio")
                    .size(13.0)
                    .color(theme::TEXT_SECONDARY),
            );
            if !slot.bank_label.trim().is_empty() {
                ui.label(
                    RichText::new(&slot.bank_label)
                        .size(12.0)
                        .color(theme::TEXT_SECONDARY),
                );
            }
        });
        return;
    }

    let capacity = format_bytes(slot.size_mb.saturating_mul(1 << 20));
    let kind = parse_smbios_value(&slot.memory_type);
    let title = if kind.is_empty() || kind.eq_ignore_ascii_case("unknown") {
        format!("{label}  ·  {capacity}")
    } else {
        format!("{label}  ·  {capacity} {kind}")
    };
    egui::CollapsingHeader::new(semibold_text(title, 14.0).color(theme::TEXT_PRIMARY))
        .id_salt(index)
        .show(ui, |ui| {
            kv_row(ui, "Banco", clean_unknown(&slot.bank_label));
            kv_row(
                ui,
                "Formato",
                clean_unknown(&parse_smbios_value(&slot.form_factor)),
            );
            kv_row(ui, "Fabricante", clean_unknown(&slot.manufacturer));
            kv_row(ui, "Código do módulo", clean_unknown(&slot.part_number));
            kv_row(ui, "Número de série", clean_unknown(&slot.serial_number));
            kv_row(
                ui,
                "Tensão configurada",
                clean_unknown(&slot.configured_voltage),
            );
            if let Some(speed) = slot.configured_speed_mts {
                kv_row(ui, "Taxa configurada", &format!("{speed} MT/s"));
            }
            if slot.speed_mhz > 0 {
                kv_row(ui, "Taxa nominal", &format!("{} MT/s", slot.speed_mhz));
            }
        });
}

fn clean_unknown(value: &str) -> &str {
    let value = value.trim();
    if value.is_empty() || value.eq_ignore_ascii_case("unknown") {
        "—"
    } else {
        value
    }
}
