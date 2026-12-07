pub mod cpu;
pub mod disks;
#[cfg(target_os = "windows")]
pub mod dxgi_win;
pub mod gpu;
pub mod memory;
pub mod motherboard;
pub mod network;
pub mod sensors;
pub mod system;
#[cfg(target_os = "windows")]
pub mod wmi_win;
pub mod worker;

use cpu::{CpuBenchmark, CpuInfo};
use disks::{DiskInfo, PartitionLink, PhysicalDiskInfo};
use gpu::GpuInfo;
use memory::{MemoryInfo, PhysicalMemorySlot};
use motherboard::MotherboardInfo;
use network::{NetworkAdapterInfo, NetworkInfo};
use sensors::TelemetrySnapshot;
use system::SystemInfo;

#[derive(Debug, Clone)]
pub enum Section<T> {
    Loading,
    Loaded(T),
    Unavailable(String),
}

impl<T> Section<T> {
    pub fn as_option(&self) -> Option<&T> {
        match self {
            Self::Loaded(v) => Some(v),
            _ => None,
        }
    }

    pub fn is_loading(&self) -> bool {
        matches!(self, Self::Loading)
    }
}

#[derive(Debug, Clone)]
pub struct HardwareSnapshot {
    pub system: Section<SystemInfo>,
    pub cpu: Section<CpuInfo>,
    pub cpu_benchmark: Option<CpuBenchmark>,
    pub gpus: Section<Vec<GpuInfo>>,
    pub memory: Section<MemoryInfo>,
    pub physical_memory: Section<Vec<PhysicalMemorySlot>>,
    pub disks: Section<Vec<DiskInfo>>,
    pub physical_disks: Section<Vec<PhysicalDiskInfo>>,
    pub partition_links: Vec<PartitionLink>,
    pub motherboard: Section<MotherboardInfo>,
    pub network: Section<Vec<NetworkInfo>>,
    pub network_adapters: Section<Vec<NetworkAdapterInfo>>,
    pub telemetry: TelemetrySnapshot,
}

impl Default for HardwareSnapshot {
    fn default() -> Self {
        Self {
            system: Section::Loading,
            cpu: Section::Loading,
            cpu_benchmark: None,
            gpus: Section::Loading,
            memory: Section::Loading,
            physical_memory: Section::Loading,
            disks: Section::Loading,
            physical_disks: Section::Loading,
            partition_links: Vec::new(),
            motherboard: Section::Loading,
            network: Section::Loading,
            network_adapters: Section::Loading,
            telemetry: TelemetrySnapshot::default(),
        }
    }
}

impl HardwareSnapshot {
    pub fn is_initial_loading(&self) -> bool {
        self.system.is_loading() && self.cpu.is_loading()
    }
}

#[derive(Debug, Clone)]
pub struct LiveMetrics {
    pub memory: MemoryInfo,
    pub network: Vec<NetworkInfo>,
    pub uptime_seconds: u64,
    pub cpu_clock_mhz: u64,
}

pub trait HardwareProvider: Send + Sync {
    fn collect_full(&self) -> HardwareSnapshot;
    fn collect_live(&self) -> LiveMetrics;
}

pub struct RealHardwareProvider;

impl HardwareProvider for RealHardwareProvider {
    fn collect_full(&self) -> HardwareSnapshot {
        #[cfg(target_os = "windows")]
        let wmi_con = wmi_win::open_connection();

        let system = run_section("System", system::collect_system_info);

        let cpu = run_section("CPU", || {
            #[cfg(target_os = "windows")]
            {
                cpu::collect_cpu_info(wmi_con.as_ref())
            }
            #[cfg(not(target_os = "windows"))]
            {
                cpu::collect_cpu_info()
            }
        });

        let cpu_benchmark = cpu
            .as_option()
            .and_then(|c| cpu::lookup_cpu_benchmark(&c.brand));

        let gpus = run_section("GPU", || {
            #[cfg(target_os = "windows")]
            {
                gpu::collect_gpu_info(wmi_con.as_ref())
            }
            #[cfg(not(target_os = "windows"))]
            {
                gpu::collect_gpu_info()
            }
        });

        let memory = run_section("Memory", memory::collect_memory_info);

        let physical_memory = run_section("Physical Memory", || {
            #[cfg(target_os = "windows")]
            {
                memory::collect_physical_memory_info(wmi_con.as_ref())
            }
            #[cfg(not(target_os = "windows"))]
            {
                memory::collect_physical_memory_info()
            }
        });

        let disks = run_section("Disks", disks::collect_disks_info);

        let physical_disks = run_section("Physical Disks", || {
            #[cfg(target_os = "windows")]
            {
                disks::collect_physical_disks_info(wmi_con.as_ref())
            }
            #[cfg(not(target_os = "windows"))]
            {
                disks::collect_physical_disks_info()
            }
        });

        #[cfg(target_os = "windows")]
        let partition_links = disks::collect_partition_links(wmi_con.as_ref());
        #[cfg(not(target_os = "windows"))]
        let partition_links = disks::collect_partition_links();

        let motherboard = run_section("Motherboard", motherboard::collect_motherboard_info);

        let network = run_section("Network", network::collect_network_info);

        let network_adapters = run_section("Network Adapters", || {
            #[cfg(target_os = "windows")]
            {
                network::collect_network_adapters_info(wmi_con.as_ref())
            }
            #[cfg(not(target_os = "windows"))]
            {
                network::collect_network_adapters_info()
            }
        });

        HardwareSnapshot {
            system,
            cpu,
            cpu_benchmark,
            gpus,
            memory,
            physical_memory,
            disks,
            physical_disks,
            partition_links,
            motherboard,
            network,
            network_adapters,
            telemetry: TelemetrySnapshot::default(),
        }
    }

    fn collect_live(&self) -> LiveMetrics {
        let mut sys = match sysinfo::System::new() {
            Ok(s) => s,
            Err(_) => {
                return LiveMetrics {
                    memory: MemoryInfo {
                        total_memory: 0,
                        used_memory: 0,
                        free_memory: 0,
                    },
                    network: Vec::new(),
                    uptime_seconds: 0,
                    cpu_clock_mhz: 0,
                };
            }
        };
        sys.refresh_memory();
        sys.refresh_cpu_frequency();

        let cpu_clock_mhz = sys.cpus().first().map(|c| c.frequency()).unwrap_or(0);
        let memory = MemoryInfo {
            total_memory: sys.total_memory(),
            used_memory: sys.used_memory(),
            free_memory: sys.free_memory(),
        };
        let network = network::collect_network_info();
        let uptime_seconds = sysinfo::System::uptime().unwrap_or(0);

        LiveMetrics {
            memory,
            network,
            uptime_seconds,
            cpu_clock_mhz,
        }
    }
}

fn run_section<T, F>(name: &str, f: F) -> Section<T>
where
    F: FnOnce() -> T + std::panic::UnwindSafe,
{
    match std::panic::catch_unwind(f) {
        Ok(val) => Section::Loaded(val),
        Err(err) => {
            let msg = if let Some(s) = err.downcast_ref::<&str>() {
                (*s).to_string()
            } else if let Some(s) = err.downcast_ref::<String>() {
                s.clone()
            } else {
                format!("Falha inesperada ao coletar {name}")
            };
            log::error!("Coletor {name} entrou em panic: {msg}");
            Section::Unavailable(msg)
        }
    }
}
