use eframe::egui::{self, RichText};

use crate::format::format_bytes;
use crate::hardware::network::{NetworkAdapterInfo, NetworkInfo};
use crate::hardware::Section;
use crate::ui::theme::{self, Palette};
use crate::ui::widgets::{
    card_header, glass_card, kv_row, page_title, section_unavailable, semibold_text,
};

pub fn render(
    ui: &mut egui::Ui,
    palette: Palette,
    adapters_section: &Section<Vec<NetworkAdapterInfo>>,
    interfaces_section: &Section<Vec<NetworkInfo>>,
) {
    page_title(ui, "Rede");

    match adapters_section {
        Section::Loaded(adapters) if !adapters.is_empty() => {
            ui.label(semibold_text("Adaptadores Físicos", 17.0).color(theme::TEXT_PRIMARY));
            ui.add_space(8.0);
            for chunk in adapters.chunks(2) {
                ui.columns(2, |cols| {
                    for (idx, adapter) in chunk.iter().enumerate() {
                        glass_card(&mut cols[idx], palette, None, |ui| {
                            card_header(ui, &adapter.name, theme::TEXT_PRIMARY, palette);
                            kv_row(ui, "Fabricante", &adapter.manufacturer);
                            kv_row(ui, "Tipo de Conexão", &adapter.adapter_type);
                            let speed = if adapter.speed_mbps > 0.0 {
                                format!("{:.0} Mbps", adapter.speed_mbps)
                            } else {
                                "Desconhecida".to_string()
                            };
                            kv_row(ui, "Velocidade Mapeada", &speed);
                            kv_row(ui, "MAC Address", &adapter.mac_address);
                            kv_row(ui, "ID de Conexão", &adapter.connection_id);
                        });
                    }
                });
                ui.add_space(10.0);
            }
            ui.add_space(10.0);
        }
        Section::Unavailable(err) => {
            section_unavailable(ui, palette, "Adaptadores Físicos", err);
            ui.add_space(10.0);
        }
        _ => {}
    }

    match interfaces_section {
        Section::Loading => {
            ui.label(RichText::new("Carregando interfaces de rede...").color(theme::TEXT_MUTED));
        }
        Section::Unavailable(err) => {
            section_unavailable(ui, palette, "Interfaces de Tráfego", err);
        }
        Section::Loaded(interfaces) if !interfaces.is_empty() => {
            ui.label(
                semibold_text("Interfaces de Tráfego Ativas (Ao Vivo)", 17.0)
                    .color(theme::TEXT_PRIMARY),
            );
            ui.add_space(8.0);
            for chunk in interfaces.chunks(2) {
                ui.columns(2, |cols| {
                    for (idx, net) in chunk.iter().enumerate() {
                        glass_card(&mut cols[idx], palette, None, |ui| {
                            card_header(ui, &net.interface_name, theme::TEXT_PRIMARY, palette);
                            kv_row(ui, "MAC Address", &net.mac_address);
                            kv_row(
                                ui,
                                "Dados Recebidos (Download)",
                                &format_bytes(net.received_bytes),
                            );
                            kv_row(
                                ui,
                                "Dados Enviados (Upload)",
                                &format_bytes(net.transmitted_bytes),
                            );
                        });
                    }
                });
                ui.add_space(10.0);
            }
        }
        Section::Loaded(_) => {
            ui.label(RichText::new("Nenhuma interface ativa.").color(theme::TEXT_MUTED));
        }
    }
}
