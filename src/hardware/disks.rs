use serde::Serialize;
use sysinfo::{DiskKind, Disks};

#[derive(Debug, Clone, Serialize)]
pub struct DiskInfo {
    pub name: String,
    pub mount_point: String,
    pub kind: String,
    pub file_system: String,
    pub total_bytes: u64,
    pub available_bytes: u64,
    pub total_gb: f64,
    pub used_gb: f64,
    pub available_gb: f64,
    pub usage_percent: f64,
    pub is_removable: bool,
}

impl DiskInfo {
    pub fn has_media(&self) -> bool {
        self.total_bytes > 0
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct PhysicalDiskInfo {
    pub device_id: String,
    pub model: String,
    pub serial_number: String,
    pub size_gb: f64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PartitionLink {
    pub mount_point: String,
    pub physical_device_id: String,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StorageSummary {
    pub total_bytes: u64,
    pub available_bytes: u64,
    pub used_percent: f64,
}

/// Sums total and free capacity across all mounted volumes with media (`total_bytes > 0`).
pub fn summarize_storage(disks: &[DiskInfo]) -> Option<StorageSummary> {
    let mut total_bytes: u64 = 0;
    let mut available_bytes: u64 = 0;
    for d in disks {
        if !d.has_media() {
            continue;
        }
        total_bytes = total_bytes.saturating_add(d.total_bytes);
        available_bytes = available_bytes.saturating_add(d.available_bytes.min(d.total_bytes));
    }
    if total_bytes == 0 {
        return None;
    }
    let used = total_bytes.saturating_sub(available_bytes) as f64;
    let used_percent = ((used / total_bytes as f64) * 100.0).clamp(0.0, 100.0);
    Some(StorageSummary {
        total_bytes,
        available_bytes,
        used_percent,
    })
}

#[derive(Debug, Clone)]
pub struct StorageGroup {
    pub physical: Option<PhysicalDiskInfo>,
    pub partitions: Vec<DiskInfo>,
}

/// Groups logical partitions under their physical disk using WMI association links.
/// Partitions without media (`total_bytes == 0`) are excluded.
/// Falls back to a single flat group when no links match.
/// Both partitions within each group and groups themselves are sorted by urgency
/// (highest `usage_percent` / least relative free space first).
pub fn group_disks_by_physical(
    physical: &[PhysicalDiskInfo],
    logical: &[DiskInfo],
    links: &[PartitionLink],
) -> Vec<StorageGroup> {
    let mut active_logical: Vec<DiskInfo> =
        logical.iter().filter(|d| d.has_media()).cloned().collect();
    let sort_by_urgency = |a: &DiskInfo, b: &DiskInfo| {
        b.usage_percent
            .partial_cmp(&a.usage_percent)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| a.mount_point.cmp(&b.mount_point))
    };

    if physical.is_empty() || links.is_empty() {
        active_logical.sort_by(sort_by_urgency);
        return if active_logical.is_empty() {
            Vec::new()
        } else {
            vec![StorageGroup {
                physical: None,
                partitions: active_logical,
            }]
        };
    }

    let normalize_mount = |m: &str| {
        m.trim()
            .trim_end_matches('\\')
            .trim_end_matches('/')
            .to_ascii_uppercase()
    };

    let mut groups: Vec<StorageGroup> = physical
        .iter()
        .map(|p| StorageGroup {
            physical: Some(p.clone()),
            partitions: Vec::new(),
        })
        .collect();
    let mut unmatched: Vec<DiskInfo> = Vec::new();
    let mut matched_any = false;

    for disk in active_logical {
        let norm_mount = normalize_mount(&disk.mount_point);
        let phys_id = links
            .iter()
            .find(|l| normalize_mount(&l.mount_point) == norm_mount)
            .map(|l| l.physical_device_id.as_str());

        if let Some(pid) = phys_id {
            if let Some(group) = groups.iter_mut().find(|g| {
                g.physical
                    .as_ref()
                    .is_some_and(|p| p.device_id.eq_ignore_ascii_case(pid))
            }) {
                group.partitions.push(disk);
                matched_any = true;
                continue;
            }
        }
        unmatched.push(disk);
    }

    if !matched_any {
        unmatched.sort_by(sort_by_urgency);
        return if unmatched.is_empty() {
            Vec::new()
        } else {
            vec![StorageGroup {
                physical: None,
                partitions: unmatched,
            }]
        };
    }

    groups.retain(|g| !g.partitions.is_empty());
    for g in &mut groups {
        g.partitions.sort_by(sort_by_urgency);
    }
    groups.sort_by(|a, b| {
        let a_max = a.partitions.first().map(|d| d.usage_percent).unwrap_or(0.0);
        let b_max = b.partitions.first().map(|d| d.usage_percent).unwrap_or(0.0);
        b_max
            .partial_cmp(&a_max)
            .unwrap_or(std::cmp::Ordering::Equal)
    });

    if !unmatched.is_empty() {
        unmatched.sort_by(sort_by_urgency);
        groups.push(StorageGroup {
            physical: None,
            partitions: unmatched,
        });
    }

    groups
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

#[cfg(test)]
mod tests {
    use super::*;

    fn make_disk(mount: &str, total_bytes: u64, usage_percent: f64) -> DiskInfo {
        let available_bytes = ((total_bytes as f64) * (1.0 - usage_percent / 100.0))
            .max(0.0)
            .round() as u64;
        DiskInfo {
            name: String::new(),
            mount_point: mount.to_string(),
            kind: "SSD".to_string(),
            file_system: "NTFS".to_string(),
            total_bytes,
            available_bytes,
            total_gb: total_bytes as f64 / 1_073_741_824.0,
            used_gb: (total_bytes - available_bytes) as f64 / 1_073_741_824.0,
            available_gb: available_bytes as f64 / 1_073_741_824.0,
            usage_percent,
            is_removable: false,
        }
    }

    #[test]
    fn test_group_disks_by_physical_multi_partition_and_no_media() {
        let physical = vec![
            PhysicalDiskInfo {
                device_id: r"\\.\PHYSICALDRIVE0".into(),
                model: "XrayDisk 512GB SSD".into(),
                serial_number: "AAA".into(),
                size_gb: 476.9,
            },
            PhysicalDiskInfo {
                device_id: r"\\.\PHYSICALDRIVE1".into(),
                model: "SAMSUNG HD161GJ".into(),
                serial_number: "BBB".into(),
                size_gb: 149.1,
            },
        ];
        let logical = vec![
            make_disk("C:\\", 512_000_000_000, 97.0),
            make_disk("E:\\", 0, 0.0), // No media — must be excluded
            make_disk("F:\\", 55_000_000_000, 98.0),
            make_disk("G:\\", 104_000_000_000, 46.0),
        ];
        let links = vec![
            PartitionLink {
                mount_point: "C:".into(),
                physical_device_id: r"\\.\PHYSICALDRIVE0".into(),
            },
            PartitionLink {
                mount_point: "F:".into(),
                physical_device_id: r"\\.\PHYSICALDRIVE1".into(),
            },
            PartitionLink {
                mount_point: "G:".into(),
                physical_device_id: r"\\.\PHYSICALDRIVE1".into(),
            },
        ];

        let groups = group_disks_by_physical(&physical, &logical, &links);
        assert_eq!(groups.len(), 2);
        // PHYSICALDRIVE1 has F: at 98% (most urgent), so it comes first
        assert_eq!(
            groups[0].physical.as_ref().unwrap().model,
            "SAMSUNG HD161GJ"
        );
        assert_eq!(groups[0].partitions.len(), 2);
        assert_eq!(groups[0].partitions[0].mount_point, "F:\\");
        assert_eq!(groups[0].partitions[1].mount_point, "G:\\");

        assert_eq!(
            groups[1].physical.as_ref().unwrap().model,
            "XrayDisk 512GB SSD"
        );
        assert_eq!(groups[1].partitions.len(), 1);
        assert_eq!(groups[1].partitions[0].mount_point, "C:\\");
    }

    #[test]
    fn test_group_disks_flat_fallback_when_links_missing() {
        let logical = vec![
            make_disk("G:\\", 100_000_000_000, 46.0),
            make_disk("C:\\", 500_000_000_000, 97.0),
        ];
        let groups = group_disks_by_physical(&[], &logical, &[]);
        assert_eq!(groups.len(), 1);
        assert!(groups[0].physical.is_none());
        assert_eq!(groups[0].partitions[0].mount_point, "C:\\");
        assert_eq!(groups[0].partitions[1].mount_point, "G:\\");
    }

    #[test]
    fn test_summarize_storage_totals_and_edge_cases() {
        assert_eq!(summarize_storage(&[]), None);

        let no_media_only = vec![make_disk("E:\\", 0, 0.0)];
        assert_eq!(summarize_storage(&no_media_only), None);

        let mut removable_empty = make_disk("H:\\", 0, 0.0);
        removable_empty.is_removable = true;

        let disks = vec![
            make_disk("C:\\", 1_000, 80.0), // 200 free
            make_disk("D:\\", 3_000, 50.0), // 1500 free
            removable_empty,
        ];
        let summary = summarize_storage(&disks).expect("should compute summary");
        assert_eq!(summary.total_bytes, 4_000);
        assert_eq!(summary.available_bytes, 1_700);
        assert!((summary.used_percent - 57.5).abs() < 0.1);
    }
}
