use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct CpuInfo {
    pub name: String,
    pub vendor: String,
    pub brand: String,
    pub physical_cores: u32,
    pub logical_cores: u32,
    pub base_frequency_mhz: u64,
    pub max_frequency_mhz: u64,
    pub cache_l1_kb: u32,
    pub cache_l2_kb: u32,
    pub cache_l3_kb: u32,
    pub family: String,
    pub signature: Option<CpuSignature>,
    pub revision: Option<u16>,
    pub caches: Vec<CpuCache>,
    pub specifications: CpuSpecifications,
    pub features: Vec<String>,
    pub socket_designation: String,
    pub voltage_v: Option<f64>,
    pub current_clock_mhz: u64,
    pub has_htt: bool,
    pub max_logical_processor_ids: u8,
    pub has_vmx: bool,
    pub has_svm: bool,
    pub has_64bit_mode: bool,
    pub has_execute_disable: bool,
    pub has_1gib_pages: bool,
    pub has_rdtscp: bool,
    pub has_invariant_tsc: bool,
    pub pmu_version: u8,
    pub pmu_counters: u8,
    pub pmu_counter_width: u8,
    pub has_dts: bool,
    pub has_turbo_boost: bool,
    pub has_hwp: bool,
    pub has_hdc: bool,
    pub thermal_thresholds: u8,
    pub has_pln: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct CpuSignature {
    pub family: u8,
    pub extended_family: u8,
    pub model: u8,
    pub extended_model: u8,
    pub display_family: u8,
    pub display_model: u8,
    pub stepping: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub enum CpuCacheKind {
    Data,
    Instruction,
    Unified,
}

#[derive(Debug, Clone, Serialize)]
pub struct CpuCache {
    pub level: u8,
    pub kind: CpuCacheKind,
    pub size_bytes: u64,
    pub logical_processors: Option<u32>,
    pub instances: Option<u32>,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct CpuSpecifications {
    pub code_name: Option<&'static str>,
    pub process: Option<&'static str>,
    pub package: Option<&'static str>,
    pub nominal_tdp_w: Option<u16>,
    pub max_turbo_power_w: Option<u16>,
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct CpuBenchmark {
    pub exact_model: bool,
    pub base_frequency_mhz: Option<u64>,
    pub boost_frequency_mhz: Option<u64>,
    pub multi_score: String,
    pub single_score: String,
    pub price: String,
    pub ranking: String,
    pub release_date: String,
    pub socket: String,
    pub tdp: String,
    pub cores: String,
}
