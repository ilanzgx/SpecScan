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

#[derive(Debug, Clone, Copy)]
pub struct MemoryTimings {
    pub dram_mhz: f64,
    pub dram_mhz_estimated: bool,
    pub clock_ratio: (u8, u8),
    pub cas: u8,
    pub trcd_read: u8,
    pub trcd_write: u8,
    pub trp: u8,
    pub tras: u8,
    pub trc: u8,
    pub command_rate: u8,
    pub gear_down: bool,
}
