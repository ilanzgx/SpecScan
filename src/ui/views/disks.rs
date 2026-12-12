use eframe::egui::{self, RichText};

use crate::core::disks::{DiskInfo, PhysicalDiskInfo};
use crate::core::Section;
use crate::format::format_storage_size;
use crate::ui::theme::{self, Palette};
use crate::ui::widgets::{
    card_header, glass_card, hardware_page_heading, kv_row, section_unavailable, semibold_text,
    usage_bar, CARD_GAP,
};
use crate::ui::Tab;

pub fn render(
    ui: &mut egui::Ui,
    palette: Palette,
    disks_section: &Section<Vec<DiskInfo>>,
    physical_section: &Section<Vec<PhysicalDiskInfo>>,
) {
    hardware_page_heading(ui, Tab::Disks, "Discos");

    match disks_section {
        Section::Loading => {
            ui.label(RichText::new("Carregando volumes…").color(theme::TEXT_MUTED));
        }
        Section::Unavailable(error) => section_unavailable(ui, palette, "Volumes", error),
        Section::Loaded(disks) if disks.is_empty() => {
            ui.label(RichText::new("Nenhum volume encontrado.").color(theme::TEXT_MUTED));
        }
        Section::Loaded(disks) => glass_card(ui, palette, None, |ui| {
            card_header(ui, "Volumes", theme::TEXT_PRIMARY, palette);
            for (index, disk) in disks.iter().enumerate() {
                if index > 0 {
                    ui.add_space(5.0);
                    ui.separator();
                    ui.add_space(5.0);
                }
                volume_row(ui, disk);
            }
        }),
    }

    ui.add_space(CARD_GAP);
    match physical_section {
        Section::Loading => {
            ui.label(RichText::new("Carregando unidades físicas…").color(theme::TEXT_MUTED));
        }
        Section::Unavailable(error) => section_unavailable(ui, palette, "Unidades físicas", error),
        Section::Loaded(drives) if !drives.is_empty() => glass_card(ui, palette, None, |ui| {
            card_header(ui, "Unidades físicas", theme::TEXT_PRIMARY, palette);
            for (index, drive) in drives.iter().enumerate() {
                if index > 0 {
                    ui.separator();
                }
                let model = if drive.model.trim().is_empty() {
                    &drive.device_id
                } else {
                    &drive.model
                };
                ui.label(semibold_text(model, 15.0).color(theme::TEXT_PRIMARY));
                let capacity = if drive.size_gb > 0.0 {
                    format!("{:.2} GB", drive.size_gb).replace('.', ",")
                } else {
                    "—".into()
                };
                kv_row(ui, "Capacidade", &capacity);
                kv_row(ui, "Número de série", &drive.serial_number);
            }
        }),
        Section::Loaded(_) => {}
    }
}

fn volume_row(ui: &mut egui::Ui, disk: &DiskInfo) {
    let name = disk.name.trim();
    let mount = disk.mount_point.trim();
    ui.horizontal_wrapped(|ui| {
        if name.is_empty() {
            ui.label(semibold_text(mount, 15.0).color(theme::TEXT_PRIMARY));
        } else {
            ui.label(semibold_text(name, 15.0).color(theme::TEXT_PRIMARY));
            if !mount.is_empty() && mount != name {
                ui.label(RichText::new(mount).size(13.0).color(theme::TEXT_SECONDARY));
            }
        }
    });
    ui.horizontal_wrapped(|ui| {
        for detail in [
            disk.file_system.as_str(),
            disk.kind.as_str(),
            if disk.is_removable { "Removível" } else { "" },
        ] {
            if !detail.trim().is_empty() {
                ui.label(
                    RichText::new(detail)
                        .size(12.0)
                        .color(theme::TEXT_SECONDARY),
                );
            }
        }
    });
    if disk.has_media() {
        let free = disk.available_bytes.min(disk.total_bytes);
        let used = disk.total_bytes - free;
        let fraction = used as f64 / disk.total_bytes as f64;
        let size = |bytes| {
            if bytes == 0 {
                "0 B".into()
            } else {
                format_storage_size(bytes).replace('.', ",")
            }
        };
        ui.add_space(4.0);
        usage_bar(ui, fraction as f32, theme::ACCENT_DISK);
        ui.horizontal_wrapped(|ui| {
            ui.label(
                semibold_text(
                    format!("{} em uso de {}", size(used), size(disk.total_bytes)),
                    13.0,
                )
                .color(theme::TEXT_PRIMARY),
            );
            ui.label(
                RichText::new(format!("{} livres", size(free)))
                    .size(13.0)
                    .color(theme::TEXT_SECONDARY),
            );
            ui.label(
                RichText::new(format!("{:.1}%", fraction * 100.0).replace('.', ","))
                    .size(13.0)
                    .color(theme::TEXT_SECONDARY),
            );
        });
    } else {
        ui.label(
            RichText::new("Sem mídia")
                .size(13.0)
                .color(theme::TEXT_SECONDARY),
        );
    }
}
