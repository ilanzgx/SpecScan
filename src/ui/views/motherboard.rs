use eframe::egui::{self, RichText};

use crate::format::parse_smbios_value;
use crate::hardware::motherboard::MotherboardInfo;
use crate::hardware::sensors::{FanState, TelemetrySnapshot};
use crate::hardware::Section;
use crate::ui::theme::{self, Palette};
use crate::ui::widgets::{
    card_header, glass_card, kv_row, page_title, section_unavailable, semibold_text,
};

pub fn render(
    ui: &mut egui::Ui,
    palette: Palette,
    mobo_section: &Section<MotherboardInfo>,
    telemetry: &TelemetrySnapshot,
) {
    page_title(ui, "Placa-Mãe");

    let mobo = match mobo_section {
        Section::Loading => {
            ui.label(RichText::new("Carregando placa-mãe...").color(theme::TEXT_MUTED));
            return;
        }
        Section::Unavailable(err) => {
            section_unavailable(ui, palette, "Placa-Mãe", err);
            return;
        }
        Section::Loaded(m) => m,
    };

    ui.columns(2, |cols| {
        glass_card(&mut cols[0], palette, None, |ui| {
            card_header(ui, "Informações Gerais", theme::TEXT_PRIMARY, palette);
            kv_row(ui, "Fabricante", &mobo.manufacturer);
            kv_row(ui, "Modelo", &mobo.product);
            kv_row(ui, "Versão", &mobo.version);
            kv_row(ui, "Número de Série", &mobo.serial_number);
            kv_row(ui, "Asset Tag", &mobo.asset_tag);
        });

        glass_card(&mut cols[1], palette, None, |ui| {
            card_header(ui, "BIOS / UEFI", theme::TEXT_PRIMARY, palette);
            kv_row(ui, "Fabricante", &mobo.bios.vendor);
            kv_row(ui, "Versão", &mobo.bios.version);
            kv_row(ui, "Lançamento", &mobo.bios.release_date);
        });
    });

    ui.add_space(16.0);

    if !mobo.memory_slots.is_empty() {
        ui.label(semibold_text("Slots de RAM na Placa", 17.0).color(theme::TEXT_PRIMARY));
        ui.add_space(8.0);

        for chunk in mobo.memory_slots.chunks(2) {
            ui.columns(2, |cols| {
                for (idx, slot) in chunk.iter().enumerate() {
                    glass_card(&mut cols[idx], palette, None, |ui| {
                        card_header(
                            ui,
                            &format!("Slot {} ({})", slot.slot_label, slot.bank_label),
                            theme::TEXT_PRIMARY,
                            palette,
                        );
                        if slot.size_mb > 0 {
                            let gb = (slot.size_mb as f64 / 1024.0).round() as u64;
                            kv_row(ui, "Capacidade", &format!("{gb} GB ({} MB)", slot.size_mb));
                            let mfg = clean_unknown(&slot.manufacturer);
                            let pn = clean_unknown(&slot.part_number);
                            kv_row(ui, "Fabricante e PN", &format!("{mfg} — {pn}"));

                            let mt = parse_smbios_value(&slot.memory_type);
                            let ff = parse_smbios_value(&slot.form_factor);
                            let mut ram_type = format!("{mt} {ff}").trim().to_string();
                            if ram_type.is_empty() {
                                ram_type = "Desconhecido".to_string();
                            }
                            if slot.speed_mhz > 0 {
                                ram_type.push_str(&format!(" @ {} MHz", slot.speed_mhz));
                            }
                            kv_row(ui, "Tipo de RAM", &ram_type);
                            kv_row(ui, "Número de Série", clean_unknown(&slot.serial_number));
                            kv_row(ui, "Tensão Padrão", clean_unknown(&slot.configured_voltage));
                        } else {
                            ui.label(
                                RichText::new("Slot vazio")
                                    .italics()
                                    .color(theme::TEXT_MUTED),
                            );
                        }
                    });
                }
            });
            ui.add_space(10.0);
        }
    }

    if !telemetry.mobo_temps.is_empty() || !telemetry.fans.is_empty() {
        ui.add_space(8.0);
        glass_card(ui, palette, None, |ui| {
            egui::CollapsingHeader::new(
                semibold_text("Ver todos os sensores", 15.0).color(theme::TEXT_PRIMARY),
            )
            .default_open(false)
            .show(ui, |ui| {
                if !telemetry.mobo_temps.is_empty() {
                    ui.label(
                        semibold_text("Temperaturas da placa:", 13.0).color(theme::TEXT_SECONDARY),
                    );
                    for (name, temp) in &telemetry.mobo_temps {
                        kv_row(ui, name, &format!("{temp:.1} °C"));
                    }
                    ui.add_space(6.0);
                }
                if !telemetry.fans.is_empty() {
                    ui.label(semibold_text("Ventoinhas:", 13.0).color(theme::TEXT_SECONDARY));
                    for fan in &telemetry.fans {
                        let status = match fan.state() {
                            FanState::Active => format!("{:.0} RPM", fan.rpm),
                            FanState::Stopped => "parada (0 RPM)".to_string(),
                            FanState::NoSignal => "sem sinal".to_string(),
                        };
                        kv_row(ui, &fan.name, &status);
                    }
                }
            });
        });
    }
}

fn clean_unknown(s: &str) -> &str {
    let t = s.trim();
    if t.is_empty() || t == "Unknown" {
        "Desconhecido"
    } else {
        t
    }
}
