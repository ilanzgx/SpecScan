use sysinfo::{DiskKind, Disks};

pub use crate::core::disks::*;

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
                total_bytes: disk.total_space(),
                available_bytes: disk.available_space(),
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

    let query = "SELECT DeviceID, Model, SerialNumber, Size FROM Win32_DiskDrive";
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
                device_id: v.device_id.unwrap_or_default(),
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

#[cfg(target_os = "windows")]
pub fn collect_partition_links(wmi_con: Option<&wmi::WMIConnection>) -> Vec<PartitionLink> {
    use super::wmi_win::{extract_wmi_device_id, WmiAssociation};
    use std::collections::HashMap;

    let Some(con) = wmi_con else {
        return Vec::new();
    };

    let drive_to_part: Vec<WmiAssociation> = con
        .raw_query("SELECT Antecedent, Dependent FROM Win32_DiskDriveToDiskPartition")
        .unwrap_or_default();
    let part_to_logical: Vec<WmiAssociation> = con
        .raw_query("SELECT Antecedent, Dependent FROM Win32_LogicalDiskToPartition")
        .unwrap_or_default();

    let mut part_to_drive: HashMap<String, String> = HashMap::new();
    for assoc in drive_to_part {
        if let (Some(ant), Some(dep)) = (assoc.antecedent, assoc.dependent) {
            if let (Some(drive_id), Some(part_id)) =
                (extract_wmi_device_id(&ant), extract_wmi_device_id(&dep))
            {
                part_to_drive.insert(part_id, drive_id);
            }
        }
    }

    let mut links = Vec::new();
    for assoc in part_to_logical {
        if let (Some(ant), Some(dep)) = (assoc.antecedent, assoc.dependent) {
            if let (Some(part_id), Some(mount)) =
                (extract_wmi_device_id(&ant), extract_wmi_device_id(&dep))
            {
                if let Some(drive_id) = part_to_drive.get(&part_id) {
                    links.push(PartitionLink {
                        mount_point: mount,
                        physical_device_id: drive_id.clone(),
                    });
                }
            }
        }
    }
    links
}

#[cfg(not(target_os = "windows"))]
pub fn collect_physical_disks_info() -> Vec<PhysicalDiskInfo> {
    Vec::new()
}

#[cfg(not(target_os = "windows"))]
pub fn collect_partition_links() -> Vec<PartitionLink> {
    Vec::new()
}
