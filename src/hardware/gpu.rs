use csv::ReaderBuilder;
use serde::Serialize;
use std::fs::File;
use std::io::Read;

use crate::format::resolve_resource_path;

#[derive(Debug, Clone, Serialize, Default)]
pub struct GpuBenchmark {
    pub ranking: String,
    pub g3d_score: String,
    pub g2d_score: String,
    pub price: String,
    pub release_date: String,
    pub tdp: String,
    pub core_clock: String,
    pub memory_clock: String,
    pub vram: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct GpuInfo {
    pub name: String,
    pub manufacturer: String,
    pub video_processor: String,
    pub driver_version: String,
    pub driver_date: String,
    pub adapter_ram_gb: f64,
    pub adapter_dac_type: String,
    pub resolution: String,
    pub bits_per_pixel: u32,
    pub refresh_rate: u32,
    pub max_refresh_rate: u32,
    pub min_refresh_rate: u32,
    pub video_mode_description: String,
    pub benchmark: Option<GpuBenchmark>,
}

#[cfg(target_os = "windows")]
pub fn collect_gpu_info(wmi_con: Option<&wmi::WMIConnection>) -> Vec<GpuInfo> {
    use super::dxgi_win::query_dxgi_vram_map;
    use super::wmi_win::{format_cim_date, WmiVideoController};

    let Some(con) = wmi_con else {
        return Vec::new();
    };

    let dxgi_vram = query_dxgi_vram_map();
    let query = "SELECT Name, AdapterCompatibility, VideoProcessor, DriverVersion, DriverDate, AdapterRAM, AdapterDACType, CurrentHorizontalResolution, CurrentVerticalResolution, CurrentBitsPerPixel, CurrentRefreshRate, MaxRefreshRate, MinRefreshRate, VideoModeDescription FROM Win32_VideoController";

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

            GpuInfo {
                name,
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
    let search_name = name
        .to_lowercase()
        .replace("(tm)", "")
        .replace("(r)", "")
        .replace("(c)", "")
        .replace(" graphics", "");

    if search_name.trim().is_empty() {
        return None;
    }

    for record in rdr.records().flatten() {
        let model_name = record.get(1).unwrap_or("").to_lowercase();
        if model_name.is_empty() {
            continue;
        }
        if search_name.contains(&model_name) || model_name.contains(&search_name) {
            return Some(GpuBenchmark {
                ranking: record.get(0).unwrap_or("N/A").to_string(),
                g3d_score: record.get(4).unwrap_or("0").to_string(),
                g2d_score: record.get(5).unwrap_or("0").to_string(),
                price: record.get(6).unwrap_or("NA").to_string(),
                release_date: record.get(3).unwrap_or("N/A").to_string(),
                tdp: record.get(8).unwrap_or("NA").to_string(),
                core_clock: record.get(9).unwrap_or("N/A").to_string(),
                memory_clock: record.get(10).unwrap_or("N/A").to_string(),
                vram: record.get(11).unwrap_or("N/A").to_string(),
            });
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_gpu_benchmark_streaming() {
        let csv_data = "Ranking,Nome,Categoria,Lançamento,G3D,G2D,Preço,Interface,Tdp,Clock,MemClock,VRAM\n\
                        3,GeForce RTX 5090,Desktop,Jan 2025,\"38,949\",\"1,413\",$3730,PCIe 5.0,575,2017 MHz,2017 MHz,32768 MB\n";
        let found =
            lookup_gpu_benchmark_from_reader(csv_data.as_bytes(), "NVIDIA GeForce RTX 5090")
                .expect("should match GPU");
        assert_eq!(found.ranking, "3");
        assert_eq!(found.g3d_score, "38,949");
        assert_eq!(found.vram, "32768 MB");
    }
}
