use serde::Serialize;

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
