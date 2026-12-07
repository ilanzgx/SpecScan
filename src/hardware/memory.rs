use serde::Serialize;
use sysinfo::System;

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

pub fn collect_memory_info() -> MemoryInfo {
    let mut sys = System::new().unwrap_or_else(|e| panic!("Falha ao inicializar sysinfo: {e}"));
    sys.refresh_memory();

    MemoryInfo {
        total_memory: sys.total_memory(),
        used_memory: sys.used_memory(),
        free_memory: sys.free_memory(),
    }
}

#[cfg(target_os = "windows")]
pub fn collect_physical_memory_info(
    wmi_con: Option<&wmi::WMIConnection>,
) -> Vec<PhysicalMemorySlot> {
    use super::wmi_win::WmiPhysicalMemory;

    let Some(con) = wmi_con else {
        return Vec::new();
    };

    let query = "SELECT Manufacturer, PartNumber, Capacity, Speed, ConfiguredClockSpeed, ConfiguredVoltage, SMBIOSMemoryType, FormFactor FROM Win32_PhysicalMemory";
    let slots: Vec<WmiPhysicalMemory> = match con.raw_query(query) {
        Ok(list) => list,
        Err(e) => {
            log::error!("Erro ao consultar Win32_PhysicalMemory: {e}");
            return Vec::new();
        }
    };

    slots
        .into_iter()
        .map(|v| {
            let capacity = v.capacity.unwrap_or(0);
            let voltage_mv = v.configured_voltage.unwrap_or(0);
            let configured_voltage = if voltage_mv > 0 {
                voltage_mv as f64 / 1000.0
            } else {
                0.0
            };

            let memory_type = match v.smbios_memory_type.unwrap_or(0) {
                20 => "DDR",
                21 => "DDR2",
                24 => "DDR3",
                26 => "DDR4",
                30 => "LPDDR4",
                34 => "DDR5",
                35 => "LPDDR5",
                _ => "Unknown",
            }
            .to_string();

            let ff_code = v.form_factor.unwrap_or(0);
            let form_factor = match ff_code {
                8 => "DIMM".to_string(),
                12 => "SODIMM".to_string(),
                _ => format!("Unknown({ff_code})"),
            };

            PhysicalMemorySlot {
                manufacturer: v
                    .manufacturer
                    .unwrap_or_else(|| "Unknown".to_string())
                    .trim()
                    .to_string(),
                part_number: v
                    .part_number
                    .unwrap_or_else(|| "Unknown".to_string())
                    .trim()
                    .to_string(),
                capacity_gb: (capacity as f64 / 1_073_741_824.0 * 100.0).round() / 100.0,
                speed_mhz: v.speed.unwrap_or(0),
                configured_clock_speed_mhz: v.configured_clock_speed.unwrap_or(0),
                configured_voltage,
                memory_type,
                form_factor,
            }
        })
        .collect()
}

#[cfg(not(target_os = "windows"))]
pub fn collect_physical_memory_info() -> Vec<PhysicalMemorySlot> {
    Vec::new()
}
