use serde::Deserialize;
use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};

use super::BatteryStatus;

const BATTERY_FLAG_NO_BATTERY: u8 = 128;

pub fn query_battery_status() -> Option<BatteryStatus> {
    let mut status = SYSTEM_POWER_STATUS::default();
    if unsafe { GetSystemPowerStatus(&mut status) }.is_err() {
        return None;
    }
    if status.BatteryFlag & BATTERY_FLAG_NO_BATTERY != 0 || status.BatteryLifePercent > 100 {
        return None;
    }

    let remaining_seconds = if status.BatteryLifeTime == u32::MAX {
        None
    } else {
        Some(status.BatteryLifeTime)
    };

    Some(BatteryStatus {
        charge_percent: status.BatteryLifePercent,
        ac_online: status.ACLineStatus == 1,
        remaining_seconds,
    })
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct ThermalZoneRow {
    temperature: Option<u32>,
}

/// Reads Windows WMI thermal zone counter (`Temperature` in Kelvin, rejecting <= 273 K).
pub fn query_wmi_thermal_zone_c(con: &wmi::WMIConnection) -> Option<f64> {
    let query = "SELECT Temperature FROM Win32_PerfRawData_Counters_ThermalZoneInformation";
    let rows: Vec<ThermalZoneRow> = con.raw_query(query).ok()?;
    for row in rows {
        if let Some(k) = row.temperature {
            if k > 273 {
                return Some(k as f64 - 273.0);
            }
        }
    }
    None
}
