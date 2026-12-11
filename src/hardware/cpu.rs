use csv::ReaderBuilder;
use raw_cpuid::{CacheType, CpuId, CpuIdReader};
use std::fs::File;
use std::io::Read;
use sysinfo::System;

use crate::format::resolve_resource_path;

pub use crate::core::cpu::*;

fn normalized_model(brand: &str) -> String {
    let name = brand
        .to_ascii_lowercase()
        .replace(['™', '®'], "")
        .replace("(tm)", "")
        .replace("(r)", "")
        .replace("(c)", "");
    let name = name.split(" @").next().unwrap_or(&name);
    let name = name
        .split_once(" gen ")
        .filter(|(generation, model)| generation.ends_with("th") && model.starts_with("intel "))
        .map_or(name, |(_, model)| model);
    let name = name.split(" with radeon").next().unwrap_or(name);
    let mut words: Vec<_> = name.split_whitespace().collect();
    while words.last().is_some_and(|word| {
        matches!(*word, "cpu" | "processor")
            || word
                .strip_suffix("-core")
                .is_some_and(|count| count.parse::<u16>().is_ok())
    }) {
        words.pop();
    }
    words.join(" ")
}

fn specifications(model: &str) -> (&'static str, CpuSpecifications) {
    let (name, code_name, process, package, nominal_tdp_w, max_turbo_power_w) = match model {
        "amd ryzen 3 2200g" => (
            "AMD Ryzen 3 2200G",
            "Raven Ridge",
            "14 nm FinFET",
            "AM4",
            65,
            None,
        ),
        "amd ryzen 5 5600x" => (
            "AMD Ryzen 5 5600X",
            "Vermeer",
            "TSMC 7 nm FinFET",
            "AM4",
            65,
            None,
        ),
        "amd ryzen 7 5800x" => (
            "AMD Ryzen 7 5800X",
            "Vermeer",
            "TSMC 7 nm FinFET",
            "AM4",
            105,
            None,
        ),
        "intel core i7-12700k" => (
            "Intel Core i7-12700K",
            "Alder Lake",
            "Intel 7",
            "FCLGA1700",
            125,
            Some(190),
        ),
        _ => return ("", CpuSpecifications::default()),
    };
    (
        name,
        CpuSpecifications {
            code_name: Some(code_name),
            process: Some(process),
            package: Some(package),
            nominal_tdp_w: Some(nominal_tdp_w),
            max_turbo_power_w,
        },
    )
}

fn collect_caches(cpuid: &CpuId<impl CpuIdReader>) -> Vec<CpuCache> {
    #[cfg(target_os = "windows")]
    if let Some(caches) = super::cpu_cache_win::collect() {
        return caches;
    }

    let mut caches = Vec::new();
    for cache in cpuid.get_cache_parameters().into_iter().flatten() {
        let kind = match cache.cache_type() {
            CacheType::Data => CpuCacheKind::Data,
            CacheType::Instruction => CpuCacheKind::Instruction,
            CacheType::Unified => CpuCacheKind::Unified,
            _ => continue,
        };
        let size_bytes = cache.associativity() as u64
            * cache.physical_line_partitions() as u64
            * cache.coherency_line_size() as u64
            * cache.sets() as u64;
        caches.push(CpuCache {
            level: cache.level(),
            kind,
            size_bytes,
            logical_processors: None,
            instances: None,
        });
    }
    caches
}

/// Filters implausible CPU clock spikes (e.g., transient MSR/BusClock glitches > 7.5 GHz
/// or > 1.35x spec max frequency).
pub fn sanitize_cpu_clock_mhz(raw_mhz: f64, spec_max_mhz: u64) -> Option<f64> {
    if !raw_mhz.is_finite() || raw_mhz <= 100.0 || raw_mhz > 7_500.0 {
        return None;
    }
    if spec_max_mhz > 0 {
        let ceiling = (spec_max_mhz as f64 * 1.35).clamp(2_500.0, 7_500.0);
        if raw_mhz > ceiling {
            return None;
        }
    }
    Some(raw_mhz)
}

/// Decodes SMBIOS/CIM `Win32_Processor.CurrentVoltage`: when bit 7 (`0x80`) is set,
/// the lower 7 bits represent voltage in tenths of a Volt.
pub fn decode_wmi_voltage(raw: u16) -> Option<f64> {
    if raw & 0x80 != 0 {
        let tenths = (raw & 0x7F) as f64;
        if tenths > 0.0 {
            return Some(tenths / 10.0);
        }
    }
    None
}

#[cfg(target_os = "windows")]
pub fn collect_cpu_info(wmi_con: Option<&wmi::WMIConnection>) -> CpuInfo {
    collect_cpu_info_impl(wmi_con)
}

#[cfg(not(target_os = "windows"))]
pub fn collect_cpu_info() -> CpuInfo {
    collect_cpu_info_impl()
}

fn collect_cpu_info_impl(
    #[cfg(target_os = "windows")] wmi_con: Option<&wmi::WMIConnection>,
) -> CpuInfo {
    let mut sys = System::new().unwrap_or_else(|e| panic!("Falha ao inicializar sysinfo: {e}"));
    sys.refresh_cpu_all();

    let cpuid = CpuId::new();

    let vendor = cpuid
        .get_vendor_info()
        .map(|vi| vi.as_str().to_string())
        .unwrap_or_else(|| "Unknown".to_string());

    let brand = cpuid
        .get_processor_brand_string()
        .map(|s| s.as_str().trim().to_string())
        .unwrap_or_else(|| {
            sys.cpus()
                .first()
                .map(|c| c.brand().to_string())
                .unwrap_or_else(|| "Unknown CPU".to_string())
        });

    let (catalog_name, specifications) = specifications(&normalized_model(&brand));
    let name = if catalog_name.is_empty() {
        brand.split(" @").next().unwrap_or(&brand).trim().to_owned()
    } else {
        catalog_name.to_owned()
    };
    let caches = collect_caches(&cpuid);

    let (mut cache_l1_kb, mut cache_l2_kb, mut cache_l3_kb) = (0u32, 0u32, 0u32);
    if let Some(cparams) = cpuid.get_cache_parameters() {
        for cache in cparams {
            let size = (cache.associativity()
                * cache.physical_line_partitions()
                * cache.coherency_line_size()
                * cache.sets()) as u32;
            match cache.level() {
                1 => cache_l1_kb += size / 1024,
                2 => cache_l2_kb += size / 1024,
                3 => cache_l3_kb += size / 1024,
                _ => {}
            }
        }
    }

    let mut features = Vec::new();
    let mut family_str = "Family N/A - Model N/A - Stepping N/A".to_string();
    let mut signature = None;
    let mut has_htt = false;
    let mut max_logical_processor_ids = 0;
    let mut has_vmx = false;

    if let Some(fi) = cpuid.get_feature_info() {
        family_str = format!(
            "Family {} - Model {} - Stepping {}",
            fi.family_id(),
            fi.model_id(),
            fi.stepping_id()
        );
        signature = Some(CpuSignature {
            family: fi.base_family_id(),
            extended_family: fi.extended_family_id(),
            model: fi.base_model_id(),
            extended_model: fi.extended_model_id(),
            display_family: fi.family_id(),
            display_model: fi.model_id(),
            stepping: fi.stepping_id(),
        });
        has_htt = fi.has_htt();
        max_logical_processor_ids = fi.max_logical_processor_ids();
        has_vmx = fi.has_vmx();

        let flags = [
            (fi.has_mmx(), "MMX"),
            (fi.has_sse(), "SSE"),
            (fi.has_sse2(), "SSE2"),
            (fi.has_sse3(), "SSE3"),
            (fi.has_ssse3(), "SSSE3"),
            (fi.has_sse41(), "SSE4.1"),
            (fi.has_sse42(), "SSE4.2"),
            (fi.has_avx(), "AVX"),
            (fi.has_fma(), "FMA"),
            (fi.has_aesni(), "AES"),
        ];
        for (present, label) in flags {
            if present {
                features.push(label.to_string());
            }
        }
    }

    if let Some(ext) = cpuid.get_extended_feature_info() {
        if ext.has_avx2() {
            features.push("AVX2".to_string());
        }
        if ext.has_avx512f() {
            features.push("AVX-512F".to_string());
        }
    }

    let mut has_svm = false;
    let mut has_64bit_mode = false;
    let mut has_execute_disable = false;
    let mut has_1gib_pages = false;
    let mut has_rdtscp = false;
    let mut has_invariant_tsc = false;
    if let Some(ext) = cpuid.get_extended_processor_and_feature_identifiers() {
        if ext.has_sse4a() {
            features.push("SSE4a".to_string());
        }
        has_svm = ext.has_svm();
        has_64bit_mode = ext.has_64bit_mode();
        has_execute_disable = ext.has_execute_disable();
        has_1gib_pages = ext.has_1gib_pages();
        has_rdtscp = ext.has_rdtscp();
    }
    if let Some(apm) = cpuid.get_advanced_power_mgmt_info() {
        has_invariant_tsc = apm.has_invariant_tsc();
    }

    let (mut pmu_version, mut pmu_counters, mut pmu_counter_width) = (0, 0, 0);
    if let Some(pmu) = cpuid.get_performance_monitoring_info() {
        pmu_version = pmu.version_id();
        pmu_counters = pmu.number_of_counters();
        pmu_counter_width = pmu.counter_bit_width();
    }

    let (
        mut has_dts,
        mut has_turbo_boost,
        mut has_hwp,
        mut has_hdc,
        mut thermal_thresholds,
        mut has_pln,
    ) = (false, false, false, false, 0, false);
    if let Some(tpi) = cpuid.get_thermal_power_info() {
        has_dts = tpi.has_dts();
        has_turbo_boost = tpi.has_turbo_boost();
        has_hwp = tpi.has_hwp();
        has_hdc = tpi.has_hdc();
        thermal_thresholds = tpi.dts_irq_threshold();
        has_pln = tpi.has_pln();
    }

    let base_frequency_mhz = cpuid
        .get_processor_frequency_info()
        .map(|f| f.processor_base_frequency() as u64)
        .unwrap_or(0);
    let mut max_frequency_mhz = cpuid
        .get_processor_frequency_info()
        .map(|f| f.processor_max_frequency() as u64)
        .unwrap_or(0);

    let mut voltage_v: Option<f64> = None;
    let mut socket_designation = "Unknown".to_string();
    let mut current_clock_mhz = 0u64;
    #[cfg(target_os = "windows")]
    let mut revision = None;
    #[cfg(not(target_os = "windows"))]
    let revision = None;

    #[cfg(target_os = "windows")]
    if let Some(con) = wmi_con {
        use super::wmi_win::WmiProcessor;
        let query = "SELECT MaxClockSpeed, CurrentClockSpeed, CurrentVoltage, SocketDesignation, Revision FROM Win32_Processor";
        if let Ok(procs) = con.raw_query::<WmiProcessor>(query) {
            if let Some(p) = procs.first() {
                revision = p.revision;
                if let Some(s) = &p.socket_designation {
                    if !s.trim().is_empty() {
                        socket_designation = s.trim().to_string();
                    }
                }
                if let Some(raw_v) = p.current_voltage {
                    voltage_v = decode_wmi_voltage(raw_v);
                }
                let max_clock = p.max_clock_speed.unwrap_or(0) as u64;
                current_clock_mhz = p.current_clock_speed.unwrap_or(0) as u64;
                if max_frequency_mhz == 0 && max_clock > 0 {
                    max_frequency_mhz = max_clock;
                }
            }
        }
    }

    let logical_cores = sys.cpus().len() as u32;
    let physical_cores =
        sysinfo::System::physical_core_count().unwrap_or(logical_cores as usize) as u32;

    let sys_curr_freq = sys.cpus().first().map(|cpu| cpu.frequency()).unwrap_or(0);
    if current_clock_mhz == 0 {
        current_clock_mhz = sys_curr_freq;
    }

    CpuInfo {
        name,
        vendor,
        brand,
        physical_cores,
        logical_cores,
        base_frequency_mhz,
        max_frequency_mhz,
        cache_l1_kb,
        cache_l2_kb,
        cache_l3_kb,
        family: family_str,
        signature,
        revision,
        caches,
        specifications,
        features,
        socket_designation,
        voltage_v,
        current_clock_mhz,
        has_htt,
        max_logical_processor_ids,
        has_vmx,
        has_svm,
        has_64bit_mode,
        has_execute_disable,
        has_1gib_pages,
        has_rdtscp,
        has_invariant_tsc,
        pmu_version,
        pmu_counters,
        pmu_counter_width,
        has_dts,
        has_turbo_boost,
        has_hwp,
        has_hdc,
        thermal_thresholds,
        has_pln,
    }
}

pub fn lookup_cpu_benchmark(brand: &str) -> Option<CpuBenchmark> {
    let path = resolve_resource_path("cpus.csv")?;
    let file = File::open(path).ok()?;
    lookup_cpu_benchmark_from_reader(file, brand)
}

pub fn lookup_cpu_benchmark_from_reader<R: Read>(reader: R, brand: &str) -> Option<CpuBenchmark> {
    let mut rdr = ReaderBuilder::new().from_reader(reader);
    let exact_name = normalized_model(brand);
    let search_name = brand
        .to_lowercase()
        .replace("(tm)", "")
        .replace("(r)", "")
        .replace("(c)", "")
        .replace(" graphics", "");

    if search_name.trim().is_empty() {
        return None;
    }

    let mut fallback = None;
    for record in rdr.records().flatten() {
        let model = record.get(1).unwrap_or("");
        let model_name = model.to_lowercase();
        if model_name.is_empty() {
            continue;
        }
        let exact_model = normalized_model(model) == exact_name;
        if exact_model
            || (fallback.is_none()
                && (search_name.contains(&model_name) || model_name.contains(&search_name)))
        {
            let benchmark = CpuBenchmark {
                exact_model,
                base_frequency_mhz: record
                    .get(12)
                    .and_then(|mhz| mhz.parse().ok())
                    .filter(|mhz| *mhz > 0),
                boost_frequency_mhz: record
                    .get(13)
                    .and_then(|mhz| mhz.parse().ok())
                    .filter(|mhz| *mhz > 0),
                ranking: record.get(0).unwrap_or("N/A").to_string(),
                multi_score: record.get(4).unwrap_or("0").to_string(),
                single_score: record.get(5).unwrap_or("0").to_string(),
                price: record.get(6).unwrap_or("NA").to_string(),
                release_date: record.get(3).unwrap_or("N/A").to_string(),
                socket: record.get(7).unwrap_or("N/A").to_string(),
                tdp: record.get(8).unwrap_or("NA").to_string(),
                cores: record.get(10).unwrap_or("N/A").to_string(),
            };
            if exact_model {
                return Some(benchmark);
            }
            fallback = Some(benchmark);
        }
    }
    fallback
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_sanitize_cpu_clock_rejects_msr_spike() {
        assert_eq!(sanitize_cpu_clock_mhz(28799.0, 3700), None);
        assert_eq!(sanitize_cpu_clock_mhz(5650.0, 3500), None);
        assert_eq!(sanitize_cpu_clock_mhz(28799.0, 0), None);
        assert_eq!(sanitize_cpu_clock_mhz(50.0, 3700), None);
        assert_eq!(sanitize_cpu_clock_mhz(f64::NAN, 3700), None);
        assert_eq!(sanitize_cpu_clock_mhz(3650.0, 3700), Some(3650.0));
        assert_eq!(sanitize_cpu_clock_mhz(1467.0, 3500), Some(1467.0));
    }

    #[test]
    fn test_decode_wmi_voltage() {
        assert_eq!(decode_wmi_voltage(0x80 | 12), Some(1.2));
        assert_eq!(decode_wmi_voltage(0x05), None);
        assert_eq!(decode_wmi_voltage(0x80), None);
    }

    #[test]
    fn test_cpu_benchmark_streaming() {
        let csv_data = "Ranking,Nome,Categoria,Lançamento,Multi,Single,Preço,Socket,Tdp,cpuCounts,Núcleos\n\
                        10,AMD Ryzen 7 5800X3D,Desktop,Apr 2022,30000,3500,$299.00,AM4,105,1,8\n\
                        42,AMD Ryzen 7 5800X,Desktop,Nov 2020,\"28,450\",\"3,490\",$249.00,AM4,105,1,8\n";
        let found =
            lookup_cpu_benchmark_from_reader(csv_data.as_bytes(), "AMD Ryzen 7 5800X 8-Core")
                .expect("should match CPU");
        assert_eq!(found.ranking, "42");
        assert_eq!(found.multi_score, "28,450");
        assert_eq!(found.socket, "AM4");
        assert!(found.exact_model);
        assert!(lookup_cpu_benchmark_from_reader(csv_data.as_bytes(), "NonExistent CPU").is_none());
    }

    #[test]
    fn model_catalog_does_not_inherit_specs_from_a_similar_sku() {
        let name = normalized_model("AMD Ryzen 3 2200G with Radeon Vega Graphics");
        let (_, specs) = specifications(&name);
        assert_eq!(specs.code_name, Some("Raven Ridge"));
        assert_eq!(specs.nominal_tdp_w, Some(65));
        assert_eq!(specifications("amd ryzen 3 2200ge").1.nominal_tdp_w, None);

        let name = normalized_model("12th Gen Intel(R) Core(TM) i7-12700K");
        assert_eq!(specifications(&name).1.max_turbo_power_w, Some(190));
    }
}
