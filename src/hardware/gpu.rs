use csv::ReaderBuilder;
use std::fs::File;
use std::io::Read;

use crate::format::resolve_resource_path;

pub use crate::core::gpu::*;

#[cfg(any(target_os = "windows", test))]
pub(super) fn parse_gpu_pci_id(raw: &str) -> Option<(GpuPciId, Option<u8>)> {
    let uppercase = raw.trim().to_ascii_uppercase();
    let mut fields = uppercase.split(['&', '\\']);
    let vendor = fields.find_map(|field| {
        let value = field
            .strip_prefix("VEN_")
            .or_else(|| field.strip_prefix("PCI_VEN_"))?;
        u16::from_str_radix(value, 16).ok()
    })?;
    let mut device = None;
    let mut subsystem = None;
    let mut revision = None;
    for field in fields {
        if let Some(value) = field.strip_prefix("DEV_") {
            device = u16::from_str_radix(value, 16).ok();
        } else if let Some(value) = field.strip_prefix("SUBSYS_") {
            subsystem = u32::from_str_radix(value, 16).ok().filter(|id| *id != 0);
        } else if let Some(value) = field.strip_prefix("REV_") {
            revision = u8::from_str_radix(value, 16).ok();
        }
    }
    Some((
        GpuPciId {
            vendor,
            device: device?,
            subsystem,
        },
        revision,
    ))
}

#[cfg(target_os = "windows")]
fn gpu_specifications(name: &str, pci: Option<(GpuPciId, Option<u8>)>) -> GpuSpecifications {
    let mut info = GpuSpecifications::default();
    if let Some((id, revision)) = pci {
        info.revision = revision;
        info.board_manufacturer = match id.subsystem.map(|subsystem| subsystem as u16) {
            Some(0x1002) => Some("AMD"),
            Some(0x1025) => Some("Acer"),
            Some(0x1028) => Some("Dell"),
            Some(0x103C) => Some("HP"),
            Some(0x1043) => Some("ASUS"),
            Some(0x10DE) => Some("NVIDIA"),
            Some(0x17AA) => Some("Lenovo"),
            Some(0x1458) => Some("Gigabyte"),
            Some(0x1462) => Some("MSI"),
            Some(0x148C) => Some("PowerColor"),
            Some(0x1682) | Some(0x1EAE) => Some("XFX"),
            Some(0x1849) => Some("ASRock"),
            Some(0x1DA2) => Some("Sapphire"),
            _ => None,
        };
        if (id.vendor, id.device) == (0x1002, 0x15DD) {
            info.code_name = Some("Raven Ridge (Vega)");
            info.process = Some("14 nm FinFET");
        }
    }

    let normalized = name.trim().to_ascii_lowercase();
    let model = normalized
        .strip_prefix("nvidia ")
        .or_else(|| normalized.strip_prefix("amd "))
        .unwrap_or(&normalized);
    let reference = match model {
        "geforce rtx 4080" | "geforce rtx 4080 super" => Some(("AD103", "TSMC 4N", "GDDR6X", 256)),
        "geforce rtx 4090" => Some(("AD102", "TSMC 4N", "GDDR6X", 384)),
        "radeon rx 7800 xt" => Some(("Navi 32", "TSMC 5 nm / 6 nm", "GDDR6", 256)),
        "radeon rx 7900 xtx" => Some(("Navi 31", "TSMC 5 nm / 6 nm", "GDDR6", 384)),
        _ => None,
    };
    if let Some((chip, process, memory, bus)) = reference {
        info.code_name = Some(chip);
        info.process = Some(process);
        info.memory_type = Some(memory);
        info.memory_bus_bits = Some(bus);
    }
    info
}

#[cfg(target_os = "windows")]
pub fn collect_gpu_info(wmi_con: Option<&wmi::WMIConnection>) -> Vec<GpuInfo> {
    use super::dxgi_win::query_dxgi_vram_map;
    use super::wmi_win::{format_cim_date, WmiVideoController};

    let Some(con) = wmi_con else {
        return Vec::new();
    };

    let dxgi_vram = query_dxgi_vram_map();
    let query = "SELECT Name, PNPDeviceID, AdapterCompatibility, VideoProcessor, DriverVersion, DriverDate, AdapterRAM, AdapterDACType, CurrentHorizontalResolution, CurrentVerticalResolution, CurrentBitsPerPixel, CurrentRefreshRate, MaxRefreshRate, MinRefreshRate, VideoModeDescription FROM Win32_VideoController";

    let controllers: Vec<WmiVideoController> = match con.raw_query(query) {
        Ok(list) => list,
        Err(e) => {
            log::error!("Erro ao consultar Win32_VideoController: {e}");
            return Vec::new();
        }
    };

    controllers
        .into_iter()
        .map(|v| {
            let name = v.name.unwrap_or_else(|| "Unknown".to_string());
            let horiz = v.current_horizontal_resolution.unwrap_or(0);
            let vert = v.current_vertical_resolution.unwrap_or(0);
            let resolution = if horiz > 0 && vert > 0 {
                format!("{horiz}x{vert}")
            } else {
                "Unknown".to_string()
            };

            let vram_bytes = dxgi_vram
                .get(&name.trim().to_lowercase())
                .copied()
                .unwrap_or_else(|| v.adapter_ram.unwrap_or(0) as u64);
            let adapter_ram_gb = (vram_bytes as f64 / 1_073_741_824.0 * 100.0).round() / 100.0;

            let driver_date = v
                .driver_date
                .as_deref()
                .map(format_cim_date)
                .unwrap_or_else(|| "Unknown".to_string());

            let benchmark = lookup_gpu_benchmark(&name);
            let pci = v.pnp_device_id.as_deref().and_then(parse_gpu_pci_id);
            let specifications = gpu_specifications(&name, pci);

            GpuInfo {
                name,
                pci_id: pci.map(|(id, _)| id),
                specifications,
                manufacturer: v
                    .adapter_compatibility
                    .unwrap_or_else(|| "Unknown".to_string()),
                video_processor: v.video_processor.unwrap_or_else(|| "Unknown".to_string()),
                driver_version: v.driver_version.unwrap_or_else(|| "Unknown".to_string()),
                driver_date,
                adapter_ram_gb,
                adapter_dac_type: v.adapter_dac_type.unwrap_or_else(|| "Unknown".to_string()),
                resolution,
                bits_per_pixel: v.current_bits_per_pixel.unwrap_or(0),
                refresh_rate: v.current_refresh_rate.unwrap_or(0),
                max_refresh_rate: v.max_refresh_rate.unwrap_or(0),
                min_refresh_rate: v.min_refresh_rate.unwrap_or(0),
                video_mode_description: v
                    .video_mode_description
                    .unwrap_or_else(|| "Unknown".to_string()),
                benchmark,
            }
        })
        .collect()
}

#[cfg(not(target_os = "windows"))]
pub fn collect_gpu_info() -> Vec<GpuInfo> {
    Vec::new()
}

pub fn lookup_gpu_benchmark(name: &str) -> Option<GpuBenchmark> {
    let path = resolve_resource_path("gpus.csv")?;
    let file = File::open(path).ok()?;
    lookup_gpu_benchmark_from_reader(file, name)
}

pub fn lookup_gpu_benchmark_from_reader<R: Read>(reader: R, name: &str) -> Option<GpuBenchmark> {
    let mut rdr = ReaderBuilder::new().flexible(true).from_reader(reader);
    let search_name = gpu_model_name(name);

    if search_name.trim().is_empty() {
        return None;
    }

    let mut fallback = None;
    for record in rdr.records().flatten() {
        let model_name = gpu_model_name(record.get(1).unwrap_or(""));
        if model_name.is_empty() {
            continue;
        }
        let exact_model = search_name == model_name;
        if exact_model
            || (fallback.is_none()
                && (search_name.contains(&model_name) || model_name.contains(&search_name)))
        {
            let benchmark = GpuBenchmark {
                exact_model,
                ranking: record.get(0).unwrap_or("N/A").to_string(),
                g3d_score: record.get(4).unwrap_or("0").to_string(),
                g2d_score: record.get(5).unwrap_or("0").to_string(),
                price: record.get(6).unwrap_or("NA").to_string(),
                release_date: record.get(3).unwrap_or("N/A").to_string(),
                tdp: record.get(8).unwrap_or("NA").to_string(),
                core_clock: record.get(9).unwrap_or("N/A").to_string(),
                memory_clock: record.get(10).unwrap_or("N/A").to_string(),
                vram: record.get(11).unwrap_or("N/A").to_string(),
            };
            if exact_model {
                return Some(benchmark);
            }
            fallback = Some(benchmark);
        }
    }
    fallback
}

fn gpu_model_name(name: &str) -> String {
    let name = name
        .to_ascii_lowercase()
        .replace(['™', '®'], "")
        .replace("(tm)", "")
        .replace("(r)", "")
        .replace("(c)", "");
    let name = name.trim();
    let name = name
        .strip_prefix("amd ")
        .or_else(|| name.strip_prefix("nvidia "))
        .unwrap_or(name);
    name.strip_suffix(" graphics")
        .unwrap_or(name)
        .trim()
        .to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_gpu_benchmark_streaming() {
        let csv_data = "Ranking,Nome,Categoria,Lançamento,G3D,G2D,Preço,Interface,Tdp,Clock,MemClock,VRAM\n\
                        1,GeForce RTX 5090 D,Desktop,Jan 2025,41000,1400,NA,PCIe 5.0,575,2000 MHz,2000 MHz,32768 MB\n\
                        3,GeForce RTX 5090,Desktop,Jan 2025,\"38,949\",\"1,413\",$3730,PCIe 5.0,575,2017 MHz,2017 MHz,32768 MB\n";
        let found =
            lookup_gpu_benchmark_from_reader(csv_data.as_bytes(), "NVIDIA GeForce RTX 5090")
                .expect("should match GPU");
        assert_eq!(found.ranking, "3");
        assert_eq!(found.g3d_score, "38,949");
        assert_eq!(found.vram, "32768 MB");
        assert!(found.exact_model);
    }

    #[test]
    fn parses_pci_subsystem_and_keeps_adapter_variants_distinct() {
        let (pci, revision) =
            parse_gpu_pci_id(r"PCI\VEN_1002&DEV_15DD&SUBSYS_876B1043&REV_C8\5&0123")
                .expect("Windows PCI identity");
        assert_eq!(pci.vendor, 0x1002);
        assert_eq!(pci.device, 0x15DD);
        assert_eq!(pci.subsystem, Some(0x876B1043));
        assert_eq!(revision, Some(0xC8));
        assert!(!pci.matches(GpuPciId {
            subsystem: Some(0x876B1462),
            ..pci
        }));
        assert!(parse_gpu_pci_id("ROOT\\DISPLAY").is_none());
    }
}
