use sysinfo::System;

pub use crate::core::system::*;

pub fn collect_system_info() -> SystemInfo {
    SystemInfo {
        os_name: System::name().unwrap_or_else(|_| "Unknown".to_string()),
        os_version: System::os_version().unwrap_or_else(|_| "Unknown".to_string()),
        kernel_version: System::kernel_version().unwrap_or_else(|_| "Unknown".to_string()),
        host_name: System::host_name().unwrap_or_else(|_| "Unknown".to_string()),
        cpu_arch: System::cpu_arch(),
        uptime_seconds: System::uptime().unwrap_or(0),
        boot_time_seconds: System::boot_time().unwrap_or(0),
    }
}
