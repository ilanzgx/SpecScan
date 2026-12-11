use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct GpuPciId {
    pub vendor: u16,
    pub device: u16,
    pub subsystem: Option<u32>,
}

impl GpuPciId {
    pub fn matches(self, other: Self) -> bool {
        self.vendor == other.vendor
            && self.device == other.device
            && (self.subsystem.is_none()
                || other.subsystem.is_none()
                || self.subsystem == other.subsystem)
    }
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct GpuSpecifications {
    pub board_manufacturer: Option<&'static str>,
    pub code_name: Option<&'static str>,
    pub process: Option<&'static str>,
    pub revision: Option<u8>,
    pub memory_type: Option<&'static str>,
    pub memory_bus_bits: Option<u32>,
}

#[derive(Debug, Clone)]
pub struct GpuReading {
    pub pci_id: GpuPciId,
    pub core_mhz: Option<f64>,
    pub shader_soc_mhz: Option<f64>,
    pub memory_mhz: Option<f64>,
    pub memory_type: Option<String>,
    pub memory_vendor: Option<&'static str>,
    pub memory_bus_bits: Option<u32>,
}

impl GpuReading {
    pub fn for_adapter<'a>(
        readings: &'a [Self],
        adapter: &GpuInfo,
        inventory: &[GpuInfo],
    ) -> Option<&'a Self> {
        let id = adapter.pci_id?;
        let mut matching = readings.iter().filter(|reading| reading.pci_id.matches(id));
        let reading = matching.next()?;
        if matching.next().is_some()
            || inventory
                .iter()
                .filter(|gpu| gpu.pci_id.is_some_and(|id| reading.pci_id.matches(id)))
                .take(2)
                .count()
                != 1
        {
            return None;
        }
        Some(reading)
    }
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct GpuBenchmark {
    pub exact_model: bool,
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
    pub pci_id: Option<GpuPciId>,
    pub specifications: GpuSpecifications,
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
