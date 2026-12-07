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

pub const HISTORY_CAPACITY: usize = 60;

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
    pub fans_rpm: Vec<(String, f64)>,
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
            fans_rpm: Vec::new(),
            lhm_connected: false,
            is_elevated: false,
            battery: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
