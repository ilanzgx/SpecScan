pub mod cpu;
pub mod disks;
pub mod gpu;
pub mod memory;
pub mod motherboard;
pub mod network;
pub mod system;
pub mod telemetry;

use cpu::{CpuBenchmark, CpuInfo};
use disks::{DiskInfo, PartitionLink, PhysicalDiskInfo};
use gpu::GpuInfo;
use memory::{MemoryInfo, PhysicalMemorySlot};
use motherboard::MotherboardInfo;
use network::{NetworkAdapterInfo, NetworkInfo};
use system::SystemInfo;
use telemetry::TelemetrySnapshot;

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
