pub mod fan_icon;
pub mod sidebar;
pub mod theme;
pub mod views;
pub mod widgets;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    System,
    Cpu,
    Gpu,
    Memory,
    Disks,
    Motherboard,
    Network,
}

impl Tab {
    pub const ALL: [Tab; 7] = [
        Tab::System,
        Tab::Cpu,
        Tab::Gpu,
        Tab::Memory,
        Tab::Disks,
        Tab::Motherboard,
        Tab::Network,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Tab::System => "Visão Geral",
            Tab::Cpu => "CPU",
            Tab::Gpu => "GPU",
            Tab::Memory => "Memória",
            Tab::Disks => "Discos",
            Tab::Motherboard => "Placa-Mãe",
            Tab::Network => "Rede",
        }
    }

    pub fn accent(self) -> eframe::egui::Color32 {
        match self {
            Tab::System => theme::ACCENT_SYSTEM,
            Tab::Cpu => theme::ACCENT_CPU,
            Tab::Gpu => theme::ACCENT_GPU,
            Tab::Memory => theme::ACCENT_MEMORY,
            Tab::Disks => theme::ACCENT_DISK,
            Tab::Motherboard => theme::ACCENT_MOBO,
            Tab::Network => theme::ACCENT_NETWORK,
        }
    }

    pub fn icon_source(self) -> eframe::egui::ImageSource<'static> {
        match self {
            Tab::System => eframe::egui::include_image!("../../assets/icons/svg/system.svg"),
            Tab::Cpu => eframe::egui::include_image!("../../assets/icons/svg/cpu.svg"),
            Tab::Gpu => eframe::egui::include_image!("../../assets/icons/svg/gpu.svg"),
            Tab::Memory => eframe::egui::include_image!("../../assets/icons/svg/memory.svg"),
            Tab::Disks => eframe::egui::include_image!("../../assets/icons/svg/disk.svg"),
            Tab::Motherboard => {
                eframe::egui::include_image!("../../assets/icons/svg/motherboard.svg")
            }
            Tab::Network => eframe::egui::include_image!("../../assets/icons/svg/network.svg"),
        }
    }
}
