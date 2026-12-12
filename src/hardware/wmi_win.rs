use serde::Deserialize;
use wmi::WMIConnection;

pub fn open_connection() -> Option<WMIConnection> {
    match WMIConnection::new() {
        Ok(con) => Some(con),
        Err(e) => {
            log::error!("Falha ao abrir conexão WMI nativa: {e}");
            None
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct WmiProcessor {
    pub max_clock_speed: Option<u32>,
    pub current_clock_speed: Option<u32>,
    pub current_voltage: Option<u16>,
    pub socket_designation: Option<String>,
    pub revision: Option<u16>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct WmiVideoController {
    pub name: Option<String>,
    #[serde(rename = "PNPDeviceID")]
    pub pnp_device_id: Option<String>,
    pub adapter_compatibility: Option<String>,
    pub video_processor: Option<String>,
    pub driver_version: Option<String>,
    pub driver_date: Option<String>,
    #[serde(rename = "AdapterRAM")]
    pub adapter_ram: Option<u32>,
    #[serde(rename = "AdapterDACType")]
    pub adapter_dac_type: Option<String>,
    pub current_horizontal_resolution: Option<u32>,
    pub current_vertical_resolution: Option<u32>,
    pub current_bits_per_pixel: Option<u32>,
    pub current_refresh_rate: Option<u32>,
    pub max_refresh_rate: Option<u32>,
    pub min_refresh_rate: Option<u32>,
    pub video_mode_description: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct WmiPhysicalMemory {
    pub manufacturer: Option<String>,
    pub part_number: Option<String>,
    pub capacity: Option<u64>,
    pub speed: Option<u32>,
    pub configured_clock_speed: Option<u32>,
    pub configured_voltage: Option<u32>,
    #[serde(rename = "SMBIOSMemoryType")]
    pub smbios_memory_type: Option<u32>,
    pub form_factor: Option<u16>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct WmiDiskDrive {
    #[serde(rename = "DeviceID")]
    pub device_id: Option<String>,
    pub model: Option<String>,
    pub serial_number: Option<String>,
    pub size: Option<u64>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct WmiAssociation {
    pub antecedent: Option<String>,
    pub dependent: Option<String>,
}

/// Extracts the unescaped `DeviceID` value from a WMI object reference path,
/// e.g. `...Win32_DiskDrive.DeviceID="\\\\.\\PHYSICALDRIVE0"` -> `\\.\PHYSICALDRIVE0`.
pub fn extract_wmi_device_id(ref_path: &str) -> Option<String> {
    let marker = "DeviceID=\"";
    let start = ref_path.find(marker)? + marker.len();
    let rest = &ref_path[start..];
    let end = rest.rfind('"')?;
    Some(rest[..end].replace("\\\\", "\\"))
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct WmiNetworkAdapter {
    pub name: Option<String>,
    pub manufacturer: Option<String>,
    #[serde(rename = "MACAddress")]
    pub mac_address: Option<String>,
    pub speed: Option<u64>,
    #[serde(rename = "NetConnectionID")]
    pub net_connection_id: Option<String>,
    pub adapter_type: Option<String>,
}

/// Converts CIM/WMI date (`YYYYMMDDHHMMSS.mmmmmm+UUU`) to `YYYY-MM-DD`.
pub fn format_cim_date(raw: &str) -> String {
    if raw.len() >= 8 && raw.as_bytes()[..8].iter().all(|b| b.is_ascii_digit()) {
        return format!("{}-{}-{}", &raw[0..4], &raw[4..6], &raw[6..8]);
    }
    raw.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_format_cim_date() {
        assert_eq!(format_cim_date("20250306000000.000000-000"), "2025-03-06");
        assert_eq!(format_cim_date("Unknown"), "Unknown");
    }
}
