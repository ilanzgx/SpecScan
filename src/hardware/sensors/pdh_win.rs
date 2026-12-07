use std::collections::HashMap;
use windows::core::PCWSTR;
use windows::Win32::System::Performance::{
    PdhAddEnglishCounterW, PdhCloseQuery, PdhCollectQueryData, PdhGetFormattedCounterArrayW,
    PdhGetFormattedCounterValue, PdhOpenQueryW, PDH_FMT_COUNTERVALUE, PDH_FMT_COUNTERVALUE_ITEM_W,
    PDH_FMT_DOUBLE, PDH_HCOUNTER, PDH_HQUERY,
};

const PDH_MORE_DATA: u32 = 0x8000_07D2;
const PDH_CSTATUS_VALID_DATA: u32 = 0;
const PDH_CSTATUS_NEW_DATA: u32 = 1;
const MAX_ARRAY_BUFFER_BYTES: u32 = 16 * 1024 * 1024;

#[derive(Debug, Default, Clone)]
pub struct PdhSample {
    pub cpu_usage_pct: Option<f64>,
    pub gpu_usage_pct: Option<f64>,
    pub gpu_dedicated_bytes: Option<f64>,
    pub gpu_shared_bytes: Option<f64>,
}

pub struct PdhSession {
    query: PDH_HQUERY,
    cpu_time: Option<PDH_HCOUNTER>,
    gpu_engine: Option<PDH_HCOUNTER>,
    gpu_dedicated: Option<PDH_HCOUNTER>,
    gpu_shared: Option<PDH_HCOUNTER>,
    warmed_up: bool,
}

impl PdhSession {
    pub fn open() -> Option<Self> {
        let mut query = PDH_HQUERY::default();
        let status = unsafe { PdhOpenQueryW(PCWSTR::null(), 0, &mut query) };
        if status != 0 {
            log::warn!("PdhOpenQueryW failed: 0x{status:08x}");
            return None;
        }

        let cpu_time = add_counter(query, r"\Processor Information(_Total)\% Processor Time");
        let gpu_engine = add_counter(query, r"\GPU Engine(*)\Utilization Percentage");
        let gpu_dedicated = add_counter(query, r"\GPU Adapter Memory(*)\Dedicated Usage");
        let gpu_shared = add_counter(query, r"\GPU Adapter Memory(*)\Shared Usage");

        if cpu_time.is_none()
            && gpu_engine.is_none()
            && gpu_dedicated.is_none()
            && gpu_shared.is_none()
        {
            unsafe {
                let _ = PdhCloseQuery(query);
            }
            return None;
        }

        let mut session = Self {
            query,
            cpu_time,
            gpu_engine,
            gpu_dedicated,
            gpu_shared,
            warmed_up: false,
        };
        let _ = session.collect_raw();
        Some(session)
    }

    fn collect_raw(&mut self) -> bool {
        let status = unsafe { PdhCollectQueryData(self.query) };
        if status == 0 {
            true
        } else {
            log::debug!("PdhCollectQueryData failed: 0x{status:08x}");
            false
        }
    }

    pub fn sample(&mut self) -> PdhSample {
        if !self.collect_raw() {
            return PdhSample::default();
        }
        if !self.warmed_up {
            self.warmed_up = true;
            return PdhSample::default();
        }

        let cpu_usage_pct = self
            .cpu_time
            .and_then(read_scalar)
            .map(|v| v.clamp(0.0, 100.0));

        let gpu_usage_pct = self.gpu_engine.and_then(read_gpu_engine_max);
        let gpu_dedicated_bytes = self.gpu_dedicated.and_then(read_array_max);
        let gpu_shared_bytes = self.gpu_shared.and_then(read_array_max);

        PdhSample {
            cpu_usage_pct,
            gpu_usage_pct,
            gpu_dedicated_bytes,
            gpu_shared_bytes,
        }
    }
}

impl Drop for PdhSession {
    fn drop(&mut self) {
        unsafe {
            let _ = PdhCloseQuery(self.query);
        }
    }
}

fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn add_counter(query: PDH_HQUERY, path: &str) -> Option<PDH_HCOUNTER> {
    let wide = to_wide(path);
    let mut counter = PDH_HCOUNTER::default();
    let status = unsafe { PdhAddEnglishCounterW(query, PCWSTR(wide.as_ptr()), 0, &mut counter) };
    if status == 0 {
        Some(counter)
    } else {
        log::debug!("PDH counter {path} unavailable: 0x{status:08x}");
        None
    }
}

fn is_valid_cstatus(cstatus: u32) -> bool {
    cstatus == PDH_CSTATUS_VALID_DATA || cstatus == PDH_CSTATUS_NEW_DATA
}

fn read_scalar(counter: PDH_HCOUNTER) -> Option<f64> {
    let mut val = PDH_FMT_COUNTERVALUE::default();
    let status = unsafe { PdhGetFormattedCounterValue(counter, PDH_FMT_DOUBLE, None, &mut val) };
    if status == 0 && is_valid_cstatus(val.CStatus) {
        let d = unsafe { val.Anonymous.doubleValue };
        if d.is_finite() {
            return Some(d);
        }
    }
    None
}

fn read_array_items(counter: PDH_HCOUNTER) -> Option<Vec<(String, f64)>> {
    let mut buf_size = 0u32;
    let mut item_count = 0u32;

    let status = unsafe {
        PdhGetFormattedCounterArrayW(
            counter,
            PDH_FMT_DOUBLE,
            &mut buf_size,
            &mut item_count,
            None,
        )
    };
    if status != PDH_MORE_DATA || buf_size == 0 || buf_size > MAX_ARRAY_BUFFER_BYTES {
        return None;
    }

    let mut buffer = vec![0u8; buf_size as usize];
    let ptr = buffer.as_mut_ptr() as *mut PDH_FMT_COUNTERVALUE_ITEM_W;
    let status = unsafe {
        PdhGetFormattedCounterArrayW(
            counter,
            PDH_FMT_DOUBLE,
            &mut buf_size,
            &mut item_count,
            Some(ptr),
        )
    };
    if status != 0 {
        return None;
    }

    let max_items = buffer.len() / std::mem::size_of::<PDH_FMT_COUNTERVALUE_ITEM_W>();
    let count = (item_count as usize).min(max_items);
    let slice = unsafe { std::slice::from_raw_parts(ptr, count) };

    let mut out = Vec::with_capacity(count);
    for item in slice {
        if is_valid_cstatus(item.FmtValue.CStatus) {
            let d = unsafe { item.FmtValue.Anonymous.doubleValue };
            if d.is_finite() {
                let name = unsafe { item.szName.to_string().unwrap_or_default() };
                out.push((name, d));
            }
        }
    }
    Some(out)
}

/// Aggregates per-process GPU engine slices by engine key (`luid_..._eng_..._engtype_...`)
/// and returns the busiest engine percentage, matching Windows Task Manager semantics.
fn read_gpu_engine_max(counter: PDH_HCOUNTER) -> Option<f64> {
    let items = read_array_items(counter)?;
    let mut by_engine: HashMap<String, f64> = HashMap::new();
    for (name, val) in items {
        let key = if let Some(idx) = name.find("luid_") {
            name[idx..].to_string()
        } else {
            name
        };
        *by_engine.entry(key).or_insert(0.0) += val;
    }
    by_engine
        .values()
        .copied()
        .fold(None, |acc: Option<f64>, v| {
            let clamped = v.clamp(0.0, 100.0);
            Some(acc.map_or(clamped, |m| m.max(clamped)))
        })
}

fn read_array_max(counter: PDH_HCOUNTER) -> Option<f64> {
    let items = read_array_items(counter)?;
    items
        .into_iter()
        .map(|(_, v)| v.max(0.0))
        .fold(None, |acc: Option<f64>, v| {
            Some(acc.map_or(v, |m| m.max(v)))
        })
}
