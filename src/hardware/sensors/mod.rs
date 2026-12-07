#[cfg(target_os = "windows")]
pub mod amd_adl;
#[cfg(target_os = "windows")]
pub mod lhm_helper;
#[cfg(target_os = "windows")]
pub mod lhm_wmi;
#[cfg(target_os = "windows")]
pub mod nvidia_nvml;
#[cfg(target_os = "windows")]
pub mod pdh_win;
#[cfg(target_os = "windows")]
pub mod power_win;

use std::collections::VecDeque;

pub const HISTORY_CAPACITY: usize = 120;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SensorStatus {
    Ok,
    WarmingUp,
    Unsupported,
    Unavailable,
    Stale,
}

#[derive(Debug, Clone)]
pub struct SensorSeries {
    pub unit: &'static str,
    pub source: &'static str,
    pub status: SensorStatus,
    pub value: Option<f64>,
    pub min: Option<f64>,
    pub max: Option<f64>,
    pub history: VecDeque<f32>,
}

impl SensorSeries {
    pub fn new(unit: &'static str, source: &'static str) -> Self {
        Self {
            unit,
            source,
            status: SensorStatus::WarmingUp,
            value: None,
            min: None,
            max: None,
            history: VecDeque::with_capacity(HISTORY_CAPACITY),
        }
    }

    pub fn push_sample(&mut self, sample: f64, source: &'static str) {
        if !sample.is_finite() {
            return;
        }
        self.source = source;
        self.status = SensorStatus::Ok;
        self.value = Some(sample);
        self.min = Some(self.min.map_or(sample, |m| m.min(sample)));
        self.max = Some(self.max.map_or(sample, |m| m.max(sample)));
        if self.history.len() == HISTORY_CAPACITY {
            self.history.pop_front();
        }
        self.history.push_back(sample as f32);
    }

    pub fn mark_status(&mut self, status: SensorStatus) {
        if self.value.is_some() && status == SensorStatus::Unavailable {
            self.status = SensorStatus::Stale;
        } else {
            self.status = status;
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FanState {
    Active,
    Stopped,
    NoSignal,
}

#[derive(Debug, Clone)]
pub struct FanSensorState {
    pub name: String,
    pub rpm: f64,
    pub duty_pct: Option<f64>,
    pub ever_nonzero: bool,
    pub min_observed_rpm: Option<f64>,
    pub max_observed_rpm: f64,
}

impl FanSensorState {
    pub fn state(&self) -> FanState {
        if self.rpm > 0.0 {
            FanState::Active
        } else if self.ever_nonzero {
            FanState::Stopped
        } else {
            FanState::NoSignal
        }
    }
}

#[derive(Debug, Clone)]
pub struct BatteryStatus {
    pub charge_percent: u8,
    pub ac_online: bool,
    pub remaining_seconds: Option<u32>,
}

#[derive(Debug, Clone)]
pub struct TelemetrySnapshot {
    pub cpu_usage_pct: SensorSeries,
    pub cpu_temp_c: SensorSeries,
    pub cpu_power_w: SensorSeries,
    pub cpu_vcore_v: SensorSeries,
    pub cpu_clock_mhz: SensorSeries,
    pub gpu_usage_pct: SensorSeries,
    pub gpu_temp_edge_c: SensorSeries,
    pub gpu_temp_hotspot_c: SensorSeries,
    pub gpu_clock_mhz: SensorSeries,
    pub gpu_mem_clock_mhz: SensorSeries,
    pub gpu_voltage_v: SensorSeries,
    pub gpu_power_w: SensorSeries,
    pub gpu_fan_rpm: SensorSeries,
    pub gpu_vram_dedicated_bytes: SensorSeries,
    pub gpu_vram_shared_bytes: SensorSeries,
    pub ram_usage_pct: SensorSeries,
    pub net_rx_bytes_per_sec: SensorSeries,
    pub net_tx_bytes_per_sec: SensorSeries,
    pub mobo_temps: Vec<(String, f64)>,
    pub fans: Vec<FanSensorState>,
    pub lhm_connected: bool,
    pub is_elevated: bool,
    pub battery: Option<BatteryStatus>,
}

impl Default for TelemetrySnapshot {
    fn default() -> Self {
        Self {
            cpu_usage_pct: SensorSeries::new("%", "pdh"),
            cpu_temp_c: SensorSeries::new("°C", "lhm"),
            cpu_power_w: SensorSeries::new("W", "lhm"),
            cpu_vcore_v: SensorSeries::new("V", "lhm"),
            cpu_clock_mhz: SensorSeries::new("MHz", "lhm"),
            gpu_usage_pct: SensorSeries::new("%", "pdh"),
            gpu_temp_edge_c: SensorSeries::new("°C", "gpu"),
            gpu_temp_hotspot_c: SensorSeries::new("°C", "gpu"),
            gpu_clock_mhz: SensorSeries::new("MHz", "gpu"),
            gpu_mem_clock_mhz: SensorSeries::new("MHz", "gpu"),
            gpu_voltage_v: SensorSeries::new("V", "gpu"),
            gpu_power_w: SensorSeries::new("W", "gpu"),
            gpu_fan_rpm: SensorSeries::new("RPM", "gpu"),
            gpu_vram_dedicated_bytes: SensorSeries::new("bytes", "pdh"),
            gpu_vram_shared_bytes: SensorSeries::new("bytes", "pdh"),
            ram_usage_pct: SensorSeries::new("%", "sysinfo"),
            net_rx_bytes_per_sec: SensorSeries::new("B/s", "sysinfo"),
            net_tx_bytes_per_sec: SensorSeries::new("B/s", "sysinfo"),
            mobo_temps: Vec::new(),
            fans: Vec::new(),
            lhm_connected: false,
            is_elevated: false,
            battery: None,
        }
    }
}

impl TelemetrySnapshot {
    pub fn update_fans(&mut self, incoming: Vec<(String, f64, Option<f64>)>) {
        let mut updated = Vec::with_capacity(incoming.len());
        for (name, rpm, duty_pct) in incoming {
            let prev = self.fans.iter().find(|f| f.name == name);
            let ever_nonzero = prev.is_some_and(|p| p.ever_nonzero) || rpm > 0.0;
            let min_observed_rpm = match (prev.and_then(|p| p.min_observed_rpm), rpm > 0.0) {
                (Some(prev_min), true) => Some(prev_min.min(rpm)),
                (None, true) => Some(rpm),
                (prev_min, false) => prev_min,
            };
            let max_observed_rpm = prev.map_or(rpm, |p| p.max_observed_rpm.max(rpm));
            updated.push(FanSensorState {
                name,
                rpm: rpm.max(0.0),
                duty_pct,
                ever_nonzero,
                min_observed_rpm,
                max_observed_rpm,
            });
        }
        self.fans = updated;
    }
}

/// Deduplicates generic motherboard temperature channels (`Temperature #N`) that echo
/// the current CPU or GPU temperature within `±1.5 °C`.
pub fn deduplicate_mobo_temps(
    mobo_temps: &[(String, f64)],
    cpu_temp_c: Option<f64>,
    gpu_temp_c: Option<f64>,
) -> Vec<(String, f64)> {
    const ECHO_TOLERANCE_C: f64 = 1.5;
    mobo_temps
        .iter()
        .filter(|(name, temp)| {
            let is_generic = name.to_ascii_lowercase().starts_with("temperature #");
            if !is_generic {
                return true;
            }
            let echoes_cpu = cpu_temp_c.is_some_and(|c| (temp - c).abs() <= ECHO_TOLERANCE_C);
            let echoes_gpu = gpu_temp_c.is_some_and(|g| (temp - g).abs() <= ECHO_TOLERANCE_C);
            !echoes_cpu && !echoes_gpu
        })
        .cloned()
        .collect()
}

/// Summarizes motherboard temperatures for the Overview card:
/// 1. Removes generic channels echoing CPU/GPU temp (`deduplicate_mobo_temps`).
/// 2. Hides channels whose reading never varied over the session (with `>= 2` samples)
///    when another kept sensor reports the same value within `0.5 °C`.
/// 3. Groups generic `"Temperature #N"` / `"Placa"` channels into a single board max (`Option<f64>`),
///    returning `(board_max_c, distinct_named_sensors)`.
pub fn summarize_mobo_temps(
    mobo_temps: &[(String, f64)],
    session_ranges: &std::collections::HashMap<String, (f64, f64, u32)>,
    cpu_temp_c: Option<f64>,
    gpu_temp_c: Option<f64>,
) -> (Option<f64>, Vec<(String, f64)>) {
    let deduped = deduplicate_mobo_temps(mobo_temps, cpu_temp_c, gpu_temp_c);

    // Filter out stuck channels (no variation across >= 2 samples) that repeat an earlier channel.
    let mut kept: Vec<(String, f64)> = Vec::with_capacity(deduped.len());
    for (name, val) in deduped {
        let is_static = session_ranges
            .get(&name)
            .is_some_and(|&(min, max, count)| count >= 2 && (max - min).abs() < 0.01);
        let duplicates_existing = kept.iter().any(|(_, v)| (v - val).abs() < 0.5);
        if is_static && duplicates_existing {
            continue;
        }
        kept.push((name, val));
    }

    let mut board_max: Option<f64> = None;
    let mut named: Vec<(String, f64)> = Vec::new();
    for (name, val) in kept {
        let lower = name.to_ascii_lowercase();
        let is_board_generic =
            lower.starts_with("temperature #") || lower.starts_with("placa") || lower == "system";
        if is_board_generic {
            board_max = Some(board_max.map_or(val, |m| m.max(val)));
        } else {
            named.push((name, val));
        }
    }
    (board_max, named)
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_fan_state_distinguishes_empty_header_from_stopped_fan() {
        let mut tel = TelemetrySnapshot::default();
        tel.update_fans(vec![
            ("Fan #1".into(), 1200.0, Some(45.0)),
            ("Fan #2".into(), 0.0, None),
        ]);
        assert_eq!(tel.fans[0].state(), FanState::Active);
        assert_eq!(tel.fans[1].state(), FanState::NoSignal);

        tel.update_fans(vec![
            ("Fan #1".into(), 0.0, Some(0.0)),
            ("Fan #2".into(), 0.0, None),
        ]);
        assert_eq!(tel.fans[0].state(), FanState::Stopped);
        assert_eq!(tel.fans[0].min_observed_rpm, Some(1200.0));
        assert_eq!(tel.fans[0].max_observed_rpm, 1200.0);
        assert_eq!(tel.fans[1].state(), FanState::NoSignal);
        assert_eq!(tel.fans[1].min_observed_rpm, None);
    }

    #[test]
    fn test_deduplicate_mobo_temps_removes_cpu_and_gpu_echoes() {
        let raw = vec![
            ("Temperature #1".into(), 51.0),
            ("Temperature #2".into(), 45.0),
            ("Temperature #3".into(), 38.0),
            ("Chipset".into(), 45.5),
        ];
        let filtered = deduplicate_mobo_temps(&raw, Some(51.0), Some(45.0));
        assert_eq!(filtered.len(), 2);
        assert_eq!(filtered[0].0, "Temperature #3");
        assert_eq!(filtered[1].0, "Chipset");
    }

    #[test]
    fn test_summarize_mobo_temps_groups_board_and_hides_static_duplicates() {
        let raw = vec![
            ("Temperature #3".into(), 53.0),
            ("Temperature #4".into(), 53.0),
            ("Temperature #5".into(), 52.0),
            ("VRM".into(), 58.0),
            ("StuckDup".into(), 58.0),
        ];
        let mut ranges = std::collections::HashMap::new();
        ranges.insert("VRM".to_string(), (54.0, 58.0, 10));
        ranges.insert("StuckDup".to_string(), (58.0, 58.0, 10));

        let (board_max, named) = summarize_mobo_temps(&raw, &ranges, Some(61.0), Some(49.0));
        assert_eq!(board_max, Some(53.0));
        assert_eq!(named.len(), 1);
        assert_eq!(named[0].0, "VRM");
    }

    #[test]
    fn test_sensor_series_minmax_and_ring_buffer() {
        let mut s = SensorSeries::new("°C", "amd_pmlog");
        assert_eq!(s.status, SensorStatus::WarmingUp);
        s.push_sample(f64::NAN, "amd_pmlog");
        assert_eq!(s.status, SensorStatus::WarmingUp);

        for i in 0..(HISTORY_CAPACITY + 10) {
            s.push_sample(30.0 + i as f64, "amd_pmlog");
        }
        assert_eq!(s.status, SensorStatus::Ok);
        assert_eq!(s.history.len(), HISTORY_CAPACITY);
        assert_eq!(s.min, Some(30.0));
        assert_eq!(s.max, Some(30.0 + (HISTORY_CAPACITY + 9) as f64));
    }
}
