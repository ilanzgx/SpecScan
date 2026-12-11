use crate::core::{HardwareSnapshot, Section};

pub fn format_bytes(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["Bytes", "KB", "MB", "GB", "TB"];
    if bytes == 0 {
        return "n/a".to_string();
    }
    let idx = ((bytes as f64).log2() / 10.0).floor() as usize;
    let idx = idx.min(UNITS.len() - 1);
    let value = (bytes as f64) / 1024_f64.powi(idx as i32);
    format!("{} {}", value.round() as u64, UNITS[idx])
}

pub fn friendly_sensor_label(
    raw_name: &str,
    aliases: &std::collections::HashMap<String, String>,
) -> String {
    if let Some(custom) = aliases.get(raw_name) {
        let trimmed = custom.trim();
        if !trimmed.is_empty() {
            return trimmed.to_string();
        }
    }
    match raw_name {
        "Temperature #1" => "Placa #1".to_string(),
        "Temperature #2" => "Placa #2".to_string(),
        "Temperature #3" => "Placa #3".to_string(),
        "Temperature #4" => "Placa #4".to_string(),
        "Temperature #5" => "Placa #5".to_string(),
        "Temperature #6" => "Placa #6".to_string(),
        other => other.to_string(),
    }
}

pub fn format_rate(bytes_per_sec: f64) -> String {
    if !bytes_per_sec.is_finite() || bytes_per_sec < 1.0 {
        return "0 B/s".to_string();
    }
    if bytes_per_sec < 1024.0 {
        format!("{:.0} B/s", bytes_per_sec)
    } else if bytes_per_sec < 1024.0 * 1024.0 {
        format!("{:.1} KB/s", bytes_per_sec / 1024.0)
    } else {
        format!("{:.2} MB/s", bytes_per_sec / (1024.0 * 1024.0))
    }
}

pub fn format_uptime(seconds: u64) -> String {
    let h = seconds / 3600;
    let m = (seconds % 3600) / 60;
    let s = seconds % 60;
    let mut parts = Vec::with_capacity(3);
    if h > 0 {
        parts.push(format!("{h}h"));
    }
    if m > 0 {
        parts.push(format!("{m}m"));
    }
    parts.push(format!("{s}s"));
    parts.join(" ")
}

pub fn format_storage_size(bytes: u64) -> String {
    if bytes == 0 {
        return "—".to_string();
    }
    const MIB: f64 = 1024.0 * 1024.0;
    const GIB: f64 = 1024.0 * 1024.0 * 1024.0;
    const TIB: f64 = 1024.0 * 1024.0 * 1024.0 * 1024.0;
    let b = bytes as f64;
    if b < GIB {
        format!("{:.0} MB", (b / MIB).round())
    } else if b < TIB {
        let gb = b / GIB;
        if gb >= 100.0 {
            format!("{:.0} GB", gb)
        } else {
            format!("{:.1} GB", gb)
        }
    } else {
        format!("{:.2} TB", b / TIB)
    }
}

pub fn normalize_memory_type(raw: &str) -> String {
    let upper = raw.trim().to_ascii_uppercase();
    if upper.is_empty() || upper == "UNKNOWN" {
        return String::new();
    }
    match upper.as_str() {
        "DDR" | "DDR2" | "DDR3" | "DDR4" | "DDR5" | "LPDDR" | "LPDDR2" | "LPDDR3" | "LPDDR4"
        | "LPDDR5" | "SDRAM" => upper,
        _ => raw.trim().to_string(),
    }
}

/// Extracts the variant name from `smbios-lib` debug output, e.g.
/// `MemoryTypeData { raw: 26, value: Ddr4 }` -> `"DDR4"`.
pub fn parse_smbios_value(raw: &str) -> String {
    if let Some(pos) = raw.find("value:") {
        let rest = raw[pos + 6..].trim_start();
        let token: String = rest
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
            .collect();
        if !token.is_empty() && token != "Unknown" {
            return normalize_memory_type(&token);
        }
    }
    String::new()
}

pub fn resolve_resource_path(filename: &str) -> Option<std::path::PathBuf> {
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            let candidate = dir.join("resources").join(filename);
            if candidate.exists() {
                return Some(candidate);
            }
        }
    }
    let local = std::path::PathBuf::from("resources").join(filename);
    if local.exists() {
        return Some(local);
    }
    None
}

fn format_dimm_sticks(populated: &[&crate::core::motherboard::MemorySlot]) -> String {
    let sizes_gb: Vec<u64> = populated
        .iter()
        .map(|s| (s.size_mb as f64 / 1024.0).round() as u64)
        .collect();
    if sizes_gb.is_empty() {
        return String::new();
    }
    let first = sizes_gb[0];
    if sizes_gb.iter().all(|&g| g == first) {
        format!("{}×{} GB", sizes_gb.len(), first)
    } else {
        let joined: Vec<String> = sizes_gb.iter().map(|g| g.to_string()).collect();
        format!("{} GB", joined.join(" + "))
    }
}

pub(crate) fn format_dimm_summary_line(snapshot: &HardwareSnapshot) -> Option<String> {
    let mobo = snapshot.motherboard.as_option()?;
    if mobo.memory_slots.is_empty() {
        return None;
    }
    let total_slots = mobo.memory_slots.len();
    let populated: Vec<_> = mobo.memory_slots.iter().filter(|s| s.size_mb > 0).collect();
    if populated.is_empty() {
        return Some(format!("0 de {total_slots} slots ocupados"));
    }
    let sticks = format_dimm_sticks(&populated);
    let mt = parse_smbios_value(&populated[0].memory_type);
    let spd = if populated[0].speed_mhz > 0 {
        format!("-{}", populated[0].speed_mhz)
    } else {
        String::new()
    };
    let spec = if mt.is_empty() {
        String::new()
    } else {
        format!(" {mt}{spd}")
    };
    Some(format!(
        "{} de {} slots  ·  {sticks}{spec}",
        populated.len(),
        total_slots,
    ))
}

pub fn format_summary_memory(snapshot: &HardwareSnapshot) -> String {
    let usable = snapshot
        .memory
        .as_option()
        .map(|m| format_bytes(m.total_memory))
        .unwrap_or_else(|| "Desconhecido".to_string());

    if let Section::Loaded(mobo) = &snapshot.motherboard {
        let populated: Vec<_> = mobo.memory_slots.iter().filter(|s| s.size_mb > 0).collect();
        if !populated.is_empty() {
            let total_bytes: u64 = mobo
                .memory_slots
                .iter()
                .map(|s| s.size_mb * 1024 * 1024)
                .sum();
            let sticks = format_dimm_sticks(&populated);
            let stick_type = parse_smbios_value(&populated[0].memory_type);
            let stick_speed = if populated[0].speed_mhz > 0 {
                format!("-{}", populated[0].speed_mhz)
            } else {
                String::new()
            };
            let mem_spec = if stick_type.is_empty() {
                String::new()
            } else {
                format!(" {stick_type}{stick_speed}")
            };
            return format!(
                "{}{mem_spec} · {sticks} ({usable} utilizáveis)",
                format_bytes(total_bytes),
            )
            .trim()
            .to_string();
        }
    }
    usable
}

#[cfg(test)]
mod memory_tests {
    use super::*;
    use crate::core::motherboard::MemorySlot;

    #[test]
    fn memory_summary_uses_available_inventory_when_slots_are_missing() {
        let mut snapshot = HardwareSnapshot::default();
        assert_eq!(format_summary_memory(&snapshot), "Desconhecido");
        snapshot.memory = Section::Loaded(crate::core::memory::MemoryInfo {
            total_memory: 16 << 30,
            used_memory: 0,
            free_memory: 16 << 30,
        });
        assert_eq!(format_summary_memory(&snapshot), "16 GB");
        assert_eq!(format_dimm_summary_line(&snapshot), None);
    }

    fn slot(mb: u64) -> MemorySlot {
        MemorySlot {
            slot_label: String::new(),
            bank_label: String::new(),
            manufacturer: String::new(),
            serial_number: String::new(),
            part_number: String::new(),
            size_mb: mb,
            speed_mhz: 3200,
            configured_speed_mts: None,
            memory_type: "DDR4".into(),
            form_factor: "DIMM".into(),
            configured_voltage: String::new(),
        }
    }

    #[test]
    fn test_format_dimm_sticks_identical_and_mixed() {
        let a = slot(16384);
        let b = slot(16384);
        assert_eq!(format_dimm_sticks(&[&a, &b]), "2×16 GB");

        let c = slot(8192);
        assert_eq!(format_dimm_sticks(&[&c, &a]), "8 + 16 GB");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_format_bytes() {
        assert_eq!(format_bytes(0), "n/a");
        assert_eq!(format_bytes(512), "512 Bytes");
        assert_eq!(format_bytes(1024), "1 KB");
        assert_eq!(format_bytes(1024 * 1024 * 16), "16 MB");
        assert_eq!(format_bytes(16 * 1024_u64.pow(3)), "16 GB");
        assert_eq!(format_bytes(2 * 1024_u64.pow(4)), "2 TB");
    }

    #[test]
    fn test_format_uptime() {
        assert_eq!(format_uptime(45), "45s");
        assert_eq!(format_uptime(125), "2m 5s");
        assert_eq!(format_uptime(3661), "1h 1m 1s");
    }

    #[test]
    fn test_parse_smbios_value() {
        assert_eq!(
            parse_smbios_value("MemoryTypeData { raw: 26, value: Ddr4 }"),
            "DDR4"
        );
        assert_eq!(
            parse_smbios_value("MemoryTypeData { raw: 35, value: Lpddr5 }"),
            "LPDDR5"
        );
        assert_eq!(
            parse_smbios_value("MemoryTypeData { raw: 2, value: Unknown }"),
            ""
        );
        assert_eq!(parse_smbios_value(""), "");
    }

    #[test]
    fn test_format_storage_size() {
        assert_eq!(format_storage_size(0), "—");
        assert_eq!(format_storage_size(366_997_504), "350 MB");
        assert_eq!(format_storage_size(15_994_269_696), "14.9 GB");
        assert_eq!(format_storage_size(511_412_744_192), "476 GB");
    }
}
