use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct MemoryInfo {
    pub total_memory: u64,
    pub used_memory: u64,
    pub free_memory: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct PhysicalMemorySlot {
    pub manufacturer: String,
    pub part_number: String,
    pub capacity_gb: f64,
    pub speed_mhz: u32,
    pub configured_clock_speed_mhz: u32,
    pub configured_voltage: f64,
    pub memory_type: String,
    pub form_factor: String,
}
