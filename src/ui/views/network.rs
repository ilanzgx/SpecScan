use eframe::egui::{self, RichText};

use crate::core::network::{NetworkAdapterInfo, NetworkInfo};
use crate::core::Section;
use crate::format::format_bytes;
use crate::ui::theme::{self, Palette};
use crate::ui::widgets::{
    card_header, glass_card, hardware_page_heading, kv_row, metric_tile, section_unavailable,
    semibold_text, CARD_GAP,
};
use crate::ui::Tab;

pub fn render(
    ui: &mut egui::Ui,
    palette: Palette,
    adapters_section: &Section<Vec<NetworkAdapterInfo>>,
    interfaces_section: &Section<Vec<NetworkInfo>>,
) {
    hardware_page_heading(ui, Tab::Network, "Rede");

    match interfaces_section {
        Section::Loading => {
            ui.label(RichText::new("Carregando interfaces de rede…").color(theme::TEXT_MUTED));
        }
        Section::Unavailable(error) => {
            section_unavailable(ui, palette, "Tráfego por interface", error);
        }
        Section::Loaded(interfaces) if interfaces.is_empty() => {
            ui.label(RichText::new("Nenhuma interface ativa.").color(theme::TEXT_MUTED));
        }
        Section::Loaded(interfaces) => glass_card(ui, palette, None, |ui| {
            card_header(ui, "Tráfego por interface", theme::TEXT_PRIMARY, palette);
            for (index, interface) in interfaces.iter().enumerate() {
                if index > 0 {
                    ui.add_space(5.0);
                    ui.separator();
                    ui.add_space(5.0);
                }
                ui.label(semibold_text(&interface.interface_name, 15.0).color(theme::TEXT_PRIMARY));
                ui.columns(2, |columns| {
                    metric_tile(
                        &mut columns[0],
                        "Total recebido",
                        &format_bytes(interface.received_bytes),
                    );
                    metric_tile(
                        &mut columns[1],
                        "Total enviado",
                        &format_bytes(interface.transmitted_bytes),
                    );
                });
                kv_row(ui, "Endereço MAC", &interface.mac_address);
            }
        }),
    }

    ui.add_space(CARD_GAP);
    match adapters_section {
        Section::Loading => {
            ui.label(RichText::new("Carregando adaptadores…").color(theme::TEXT_MUTED));
        }
        Section::Unavailable(error) => {
            section_unavailable(ui, palette, "Adaptadores físicos", error)
        }
        Section::Loaded(adapters) if !adapters.is_empty() => glass_card(ui, palette, None, |ui| {
            card_header(ui, "Adaptadores físicos", theme::TEXT_PRIMARY, palette);
            for (index, adapter) in adapters.iter().enumerate() {
                if index > 0 {
                    ui.add_space(5.0);
                    ui.separator();
                    ui.add_space(5.0);
                }
                ui.label(semibold_text(&adapter.name, 15.0).color(theme::TEXT_PRIMARY));
                let speed = if adapter.speed_mbps > 0.0 {
                    format!("{:.0} Mbps", adapter.speed_mbps)
                } else {
                    "—".into()
                };
                ui.columns(2, |columns| {
                    kv_row(&mut columns[0], "Fabricante", &adapter.manufacturer);
                    kv_row(&mut columns[0], "Tipo", &adapter.adapter_type);
                    kv_row(&mut columns[0], "Conexão", &adapter.connection_id);
                    kv_row(&mut columns[1], "Velocidade informada", &speed);
                    kv_row(&mut columns[1], "Endereço MAC", &adapter.mac_address);
                });
            }
        }),
        Section::Loaded(_) => {}
    }
}
