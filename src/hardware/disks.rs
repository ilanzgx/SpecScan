use serde::Serialize;
use sysinfo::{DiskKind, Disks};

#[derive(Debug, Clone, Serialize)]
pub struct DiskInfo {
    pub name: String,
    pub mount_point: String,
    pub kind: String,
    pub file_system: String,
    pub total_gb: f64,
    pub used_gb: f64,
    pub available_gb: f64,
    pub usage_percent: f64,
    pub is_removable: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct PhysicalDiskInfo {
    pub model: String,
    pub serial_number: String,
    pub size_gb: f64,
}

pub fn collect_disks_info() -> Vec<DiskInfo> {
    let disks =
        Disks::new_with_refreshed_list().unwrap_or_else(|e| panic!("Falha ao listar discos: {e}"));

    disks
        .iter()
        .map(|disk| {
            let total = disk.total_space() as f64;
            let available = disk.available_space() as f64;
            let used = (total - available).max(0.0);
            let usage_percent = if total > 0.0 {
                (used / total) * 100.0
            } else {
                0.0
            };

            DiskInfo {
                name: disk.name().to_string_lossy().to_string(),
                mount_point: disk.mount_point().to_string_lossy().to_string(),
                kind: match disk.kind() {
                    DiskKind::HDD => "HDD".to_string(),
                    DiskKind::SSD => "SSD".to_string(),
                    DiskKind::Unknown(v) => format!("Unknown({v})"),
                },
                file_system: disk.file_system().to_string_lossy().to_string(),
                total_gb: (total / 1_073_741_824.0 * 100.0).round() / 100.0,
                used_gb: (used / 1_073_741_824.0 * 100.0).round() / 100.0,
                available_gb: (available / 1_073_741_824.0 * 100.0).round() / 100.0,
                usage_percent: (usage_percent * 100.0).round() / 100.0,
                is_removable: disk.is_removable(),
            }
        })
        .collect()
}

#[cfg(target_os = "windows")]
pub fn collect_physical_disks_info(wmi_con: Option<&wmi::WMIConnection>) -> Vec<PhysicalDiskInfo> {
    use super::wmi_win::WmiDiskDrive;

    let Some(con) = wmi_con else {
        return Vec::new();
    };

    let query = "SELECT Model, SerialNumber, Size FROM Win32_DiskDrive";
    let drives: Vec<WmiDiskDrive> = match con.raw_query(query) {
        Ok(list) => list,
        Err(e) => {
            log::error!("Erro ao consultar Win32_DiskDrive: {e}");
            return Vec::new();
        }
    };

    drives
        .into_iter()
        .map(|v| {
            let size = v.size.unwrap_or(0);
            PhysicalDiskInfo {
                model: v.model.unwrap_or_else(|| "Unknown".to_string()),
                serial_number: v
                    .serial_number
                    .unwrap_or_else(|| "Unknown".to_string())
                    .trim()
                    .to_string(),
                size_gb: (size as f64 / 1_073_741_824.0 * 100.0).round() / 100.0,
            }
        })
        .collect()
}

#[cfg(not(target_os = "windows"))]
pub fn collect_physical_disks_info() -> Vec<PhysicalDiskInfo> {
    Vec::new()
}
