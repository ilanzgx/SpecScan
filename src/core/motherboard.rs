use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct BiosInfo {
    pub vendor: String,
    pub version: String,
    pub release_date: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct MemorySlot {
    pub slot_label: String,
    pub bank_label: String,
    pub manufacturer: String,
    pub serial_number: String,
    pub part_number: String,
    pub size_mb: u64,
    pub speed_mhz: u32,
    pub configured_speed_mts: Option<u32>,
    pub memory_type: String,
    pub form_factor: String,
    pub configured_voltage: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct MotherboardInfo {
    pub manufacturer: String,
    pub product: String,
    pub version: String,
    pub serial_number: String,
    pub asset_tag: String,
    pub bios: BiosInfo,
    pub memory_slots: Vec<MemorySlot>,
    pub populated_memory_channels: Option<usize>,
}
