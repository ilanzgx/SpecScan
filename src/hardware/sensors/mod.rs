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

pub(super) mod collector;
pub use crate::core::telemetry::*;
pub use crate::format::friendly_sensor_label;
