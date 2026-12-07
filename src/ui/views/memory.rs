use eframe::egui::{self, RichText};

use crate::format::format_bytes;
use crate::hardware::memory::{MemoryInfo, PhysicalMemorySlot};
use crate::hardware::Section;
use crate::ui::theme::{self, Palette};
use crate::ui::widgets::{
    card_header, glass_card, kv_row, page_title, section_unavailable, semibold_text, usage_bar,
};

pub fn render(
    ui: &mut egui::Ui,
    palette: Palette,
    memory_section: &Section<MemoryInfo>,
    slots_section: &Section<Vec<PhysicalMemorySlot>>,
) {
    page_title(ui, "Memória RAM");

    match memory_section {
        Section::Loading => {
            ui.label(RichText::new("Carregando memória...").color(theme::TEXT_MUTED));
        }
        Section::Unavailable(err) => {
            section_unavailable(ui, palette, "Memória", err);
        }
        Section::Loaded(mem) => {
            glass_card(ui, palette, None, |ui| {
                card_header(ui, "Uso Geral (Ao Vivo)", theme::TEXT_PRIMARY, palette);
                let frac = if mem.total_memory > 0 {
                    mem.used_memory as f32 / mem.total_memory as f32
                } else {
                    0.0
                };
                usage_bar(ui, frac, theme::ACCENT_MEMORY);
                ui.add_space(8.0);
                kv_row(ui, "Total", &format_bytes(mem.total_memory));
                kv_row(
                    ui,
                    "Em uso",
                    &format!("{} ({:.1}%)", format_bytes(mem.used_memory), frac * 100.0),
                );
                kv_row(ui, "Disponível", &format_bytes(mem.free_memory));
            });
        }
    }

    ui.add_space(16.0);

    if let Section::Loaded(slots) = slots_section {
        if !slots.is_empty() {
            ui.label(semibold_text("Pentes Instalados", 17.0).color(theme::TEXT_PRIMARY));
            ui.add_space(8.0);
            for slot in slots {
                glass_card(ui, palette, None, |ui| {
                    card_header(
                        ui,
                        &format!("Slot: {:.0} GB - {}", slot.capacity_gb, slot.manufacturer),
                        theme::TEXT_PRIMARY,
                        palette,
                    );
                    kv_row(
                        ui,
                        "Tipo / Formato",
                        &format!("{} {}", slot.memory_type, slot.form_factor),
                    );
                    let speed_label = if slot.configured_clock_speed_mhz > 0
                        && slot.configured_clock_speed_mhz != slot.speed_mhz
                    {
                        format!(
                            "{} MHz (Base {} MHz)",
                            slot.configured_clock_speed_mhz, slot.speed_mhz
                        )
                    } else if slot.configured_clock_speed_mhz > 0 {
                        format!("{} MHz", slot.configured_clock_speed_mhz)
                    } else {
                        format!("{} MHz", slot.speed_mhz)
                    };
                    kv_row(ui, "Velocidade", &speed_label);
                    kv_row(
                        ui,
                        "Tensão Operacional",
                        &format!("{:.2} V", slot.configured_voltage),
                    );
                    kv_row(ui, "Part Number", &slot.part_number);
                });
                ui.add_space(10.0);
            }
        }
    }
}
