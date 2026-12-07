use eframe::egui::{self, RichText};

use crate::hardware::disks::{DiskInfo, PhysicalDiskInfo};
use crate::hardware::Section;
use crate::ui::theme::{self, Palette};
use crate::ui::widgets::{
    card_header, glass_card, kv_row, page_title, section_unavailable, semibold_text, usage_bar,
};

pub fn render(
    ui: &mut egui::Ui,
    palette: Palette,
    disks_section: &Section<Vec<DiskInfo>>,
    physical_section: &Section<Vec<PhysicalDiskInfo>>,
) {
    page_title(ui, "Discos");

    match physical_section {
        Section::Loaded(drives) if !drives.is_empty() => {
            ui.label(semibold_text("Drives Físicos", 17.0).color(theme::TEXT_PRIMARY));
            ui.add_space(8.0);
            for drive in drives {
                glass_card(ui, palette, None, |ui| {
                    kv_row(ui, "Modelo", &drive.model);
                    kv_row(ui, "Capacidade", &format!("{:.2} GB", drive.size_gb));
                    kv_row(ui, "Número de Série", &drive.serial_number);
                });
                ui.add_space(8.0);
            }
            ui.add_space(10.0);
        }
        Section::Unavailable(err) => {
            section_unavailable(ui, palette, "Drives Físicos", err);
            ui.add_space(10.0);
        }
        _ => {}
    }

    match disks_section {
        Section::Loading => {
            ui.label(RichText::new("Carregando volumes...").color(theme::TEXT_MUTED));
        }
        Section::Unavailable(err) => {
            section_unavailable(ui, palette, "Volumes Lógicos", err);
        }
        Section::Loaded(disks) if !disks.is_empty() => {
            ui.label(semibold_text("Volumes Lógicos (Partições)", 17.0).color(theme::TEXT_PRIMARY));
            ui.add_space(8.0);

            for chunk in disks.chunks(2) {
                ui.columns(2, |cols| {
                    for (idx, disk) in chunk.iter().enumerate() {
                        glass_card(&mut cols[idx], palette, None, |ui| {
                            card_header(
                                ui,
                                &format!("{} ({})", disk.name, disk.mount_point),
                                theme::TEXT_PRIMARY,
                                palette,
                            );
                            usage_bar(ui, (disk.usage_percent / 100.0) as f32, theme::ACCENT_DISK);
                            ui.add_space(8.0);
                            kv_row(ui, "Tipo", &format!("{} — {}", disk.kind, disk.file_system));
                            kv_row(
                                ui,
                                "Uso",
                                &format!(
                                    "{:.1}% (Usado: {:.1} GB | Disp: {:.1} GB)",
                                    disk.usage_percent, disk.used_gb, disk.available_gb
                                ),
                            );
                            kv_row(ui, "Tamanho Total", &format!("{:.1} GB", disk.total_gb));
                            if disk.is_removable {
                                ui.label(
                                    semibold_text("Nota: Mídia Removível", 12.5)
                                        .color(theme::COLOR_WARN),
                                );
                            }
                        });
                    }
                });
                ui.add_space(10.0);
            }
        }
        Section::Loaded(_) => {
            ui.label(RichText::new("Nenhum volume encontrado.").color(theme::TEXT_MUTED));
        }
    }
}
