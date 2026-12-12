use std::collections::HashSet;
use std::ffi::{c_int, c_void, CStr};
use std::ptr;

use libloading::Library;

use crate::core::gpu::{GpuPciId, GpuReading};
use crate::hardware::gpu::parse_gpu_pci_id;

const ADL_OK: c_int = 0;
const ADL_MAX_PATH: usize = 256;
const ADL_PMLOG_MAX_SENSORS: usize = 256;

const PMLOG_CLK_GFXCLK: usize = 1;
const PMLOG_CLK_MEMCLK: usize = 2;
const PMLOG_CLK_SOCCLK: usize = 3;
const PMLOG_TEMPERATURE_EDGE: usize = 8;
const PMLOG_FAN_RPM: usize = 14;
const PMLOG_INFO_ACTIVITY_GFX: usize = 19;
const PMLOG_GFX_VOLTAGE: usize = 21;
const PMLOG_ASIC_POWER: usize = 23;
const PMLOG_TEMPERATURE_HOTSPOT: usize = 27;
const PMLOG_TEMPERATURE_CPU: usize = 32;

type AdlContextHandle = *mut c_void;
type AdlMainMallocCallback = extern "C" fn(c_int) -> *mut c_void;

type FnMainControlCreate =
    unsafe extern "C" fn(AdlMainMallocCallback, c_int, *mut AdlContextHandle) -> c_int;
type FnMainControlDestroy = unsafe extern "C" fn(AdlContextHandle) -> c_int;
type FnNumberOfAdaptersGet = unsafe extern "C" fn(AdlContextHandle, *mut c_int) -> c_int;
type FnAdapterInfoGet = unsafe extern "C" fn(AdlContextHandle, *mut AdapterInfo, c_int) -> c_int;
type FnAdapterActiveGet = unsafe extern "C" fn(AdlContextHandle, c_int, *mut c_int) -> c_int;
type FnNewQueryPmLogDataGet =
    unsafe extern "C" fn(AdlContextHandle, c_int, *mut AdlPmLogDataOutput) -> c_int;
type FnMemoryInfoGet = unsafe extern "C" fn(AdlContextHandle, c_int, *mut AdlMemoryInfoX4) -> c_int;

#[repr(C)]
struct AdlMemoryInfoX4 {
    size_bytes: i64,
    memory_type: [u8; ADL_MAX_PATH],
    memory_bandwidth: i64,
    hyper_memory_size: i64,
    invisible_memory_size: i64,
    visible_memory_size: i64,
    vram_vendor_revision_id: i64,
    memory_bandwidth_x2: i64,
    memory_bit_rate_x2: i64,
}

#[repr(C)]
#[derive(Clone)]
struct AdapterInfo {
    size: c_int,
    adapter_index: c_int,
    udid: [u8; ADL_MAX_PATH],
    bus_number: c_int,
    device_number: c_int,
    function_number: c_int,
    vendor_id: c_int,
    adapter_name: [u8; ADL_MAX_PATH],
    display_name: [u8; ADL_MAX_PATH],
    present: c_int,
    exist: c_int,
    driver_path: [u8; ADL_MAX_PATH],
    driver_path_ext: [u8; ADL_MAX_PATH],
    pnp_string: [u8; ADL_MAX_PATH],
    os_display_index: c_int,
}

impl Default for AdapterInfo {
    fn default() -> Self {
        Self {
            size: std::mem::size_of::<Self>() as c_int,
            adapter_index: 0,
            udid: [0; ADL_MAX_PATH],
            bus_number: 0,
            device_number: 0,
            function_number: 0,
            vendor_id: 0,
            adapter_name: [0; ADL_MAX_PATH],
            display_name: [0; ADL_MAX_PATH],
            present: 0,
            exist: 0,
            driver_path: [0; ADL_MAX_PATH],
            driver_path_ext: [0; ADL_MAX_PATH],
            pnp_string: [0; ADL_MAX_PATH],
            os_display_index: 0,
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct AdlSingleSensorData {
    supported: c_int,
    value: c_int,
}

#[repr(C)]
struct AdlPmLogDataOutput {
    size: c_int,
    sensors: [AdlSingleSensorData; ADL_PMLOG_MAX_SENSORS],
}

impl Default for AdlPmLogDataOutput {
    fn default() -> Self {
        Self {
            size: std::mem::size_of::<Self>() as c_int,
            sensors: [AdlSingleSensorData::default(); ADL_PMLOG_MAX_SENSORS],
        }
    }
}

extern "C" fn adl_malloc(size: c_int) -> *mut c_void {
    if size <= 0 {
        return ptr::null_mut();
    }
    let layout = std::alloc::Layout::from_size_align(size as usize, 8).unwrap();
    unsafe { std::alloc::alloc_zeroed(layout) as *mut c_void }
}

#[derive(Debug, Default, Clone)]
pub struct AmdPmLogSample {
    pub reading: Option<GpuReading>,
    pub pm_log_available: bool,
    pub temp_edge_c: Option<f64>,
    pub temp_hotspot_c: Option<f64>,
    pub temp_cpu_c: Option<f64>,
    pub gfx_clock_mhz: Option<f64>,
    pub mem_clock_mhz: Option<f64>,
    pub gfx_voltage_v: Option<f64>,
    pub fan_rpm: Option<f64>,
    pub power_w: Option<f64>,
    pub gfx_activity_pct: Option<f64>,
}

pub struct AmdAdlSession {
    lib: Library,
    ctx: AdlContextHandle,
    adapters: Vec<AdlAdapter>,
}

struct AdlAdapter {
    adapter_index: c_int,
    pci_id: Option<GpuPciId>,
    memory_type: Option<String>,
    memory_vendor: Option<&'static str>,
}

impl AmdAdlSession {
    pub fn open() -> Option<Self> {
        let lib = unsafe { Library::new("atiadlxx.dll").or_else(|_| Library::new("atiadlxy.dll")) }
            .ok()?;

        let create: libloading::Symbol<'_, FnMainControlCreate> =
            unsafe { lib.get(b"ADL2_Main_Control_Create\0").ok()? };
        let num_adapters_fn: libloading::Symbol<'_, FnNumberOfAdaptersGet> =
            unsafe { lib.get(b"ADL2_Adapter_NumberOfAdapters_Get\0").ok()? };
        let adapter_info_fn: libloading::Symbol<'_, FnAdapterInfoGet> =
            unsafe { lib.get(b"ADL2_Adapter_AdapterInfo_Get\0").ok()? };
        let active_get_fn: libloading::Symbol<'_, FnAdapterActiveGet> =
            unsafe { lib.get(b"ADL2_Adapter_Active_Get\0").ok()? };

        let mut ctx: AdlContextHandle = ptr::null_mut();
        if unsafe { create(adl_malloc, 1, &mut ctx) } != ADL_OK || ctx.is_null() {
            return None;
        }

        let mut count: c_int = 0;
        if unsafe { num_adapters_fn(ctx, &mut count) } != ADL_OK || count <= 0 {
            destroy_ctx(&lib, ctx);
            return None;
        }

        let mut infos = vec![AdapterInfo::default(); count as usize];
        let buf_bytes = (count as usize * std::mem::size_of::<AdapterInfo>()) as c_int;
        if unsafe { adapter_info_fn(ctx, infos.as_mut_ptr(), buf_bytes) } != ADL_OK {
            destroy_ctx(&lib, ctx);
            return None;
        }

        let mut infos: Vec<_> = infos
            .iter()
            .map(|info| {
                let mut active = 0;
                let active = unsafe { active_get_fn(ctx, info.adapter_index, &mut active) }
                    == ADL_OK
                    && active != 0;
                (active, info)
            })
            .collect();
        infos.sort_by_key(|(active, _)| !active);
        let mut seen = HashSet::new();
        let adapters: Vec<_> = infos
            .into_iter()
            .filter_map(|(_, info)| {
                let pci_id = [&info.pnp_string, &info.udid]
                    .into_iter()
                    .filter_map(|buffer| CStr::from_bytes_until_nul(buffer).ok()?.to_str().ok())
                    .find_map(|value| parse_gpu_pci_id(value).map(|(id, _)| id));
                if pci_id.is_some_and(|id| id.vendor != 0x1002) {
                    return None;
                }
                let location = (info.bus_number, info.device_number, info.function_number);
                if info.bus_number >= 0 && !seen.insert(location) {
                    return None;
                }
                Some(AdlAdapter::new(&lib, ctx, info.adapter_index, pci_id))
            })
            .collect();
        if adapters.is_empty() {
            destroy_ctx(&lib, ctx);
            return None;
        }

        log::info!("AMD ADL2 initialized on {} GPU(s)", adapters.len());
        Some(Self { lib, ctx, adapters })
    }

    pub fn samples(&self) -> impl Iterator<Item = AmdPmLogSample> + '_ {
        self.adapters.iter().map(|adapter| self.sample(adapter))
    }

    fn sample(&self, adapter: &AdlAdapter) -> AmdPmLogSample {
        let mut out = AdlPmLogDataOutput::default();
        // SAFETY: ADL writes the PMLog output for this adapter in the current context.
        let available = unsafe {
            self.lib
                .get::<FnNewQueryPmLogDataGet>(b"ADL2_New_QueryPMLogData_Get\0")
                .is_ok_and(|query| query(self.ctx, adapter.adapter_index, &mut out) == ADL_OK)
        };

        let get = |idx: usize| -> Option<f64> {
            let s = out.sensors.get(idx)?;
            if available && s.supported != 0 {
                Some(s.value as f64)
            } else {
                None
            }
        };

        let clock = |index| get(index).filter(|clock| *clock > 0.0);
        let gfx_clock_mhz = clock(PMLOG_CLK_GFXCLK);
        let mem_clock_mhz = clock(PMLOG_CLK_MEMCLK);
        AmdPmLogSample {
            reading: adapter.pci_id.map(|pci_id| GpuReading {
                pci_id,
                core_mhz: gfx_clock_mhz,
                shader_soc_mhz: clock(PMLOG_CLK_SOCCLK),
                memory_mhz: mem_clock_mhz,
                memory_type: adapter.memory_type.clone(),
                memory_vendor: adapter.memory_vendor,
                memory_bus_bits: None,
            }),
            pm_log_available: available,
            temp_edge_c: get(PMLOG_TEMPERATURE_EDGE),
            temp_hotspot_c: get(PMLOG_TEMPERATURE_HOTSPOT),
            temp_cpu_c: get(PMLOG_TEMPERATURE_CPU),
            gfx_clock_mhz,
            mem_clock_mhz,
            gfx_voltage_v: get(PMLOG_GFX_VOLTAGE).map(|mv| mv / 1000.0),
            fan_rpm: get(PMLOG_FAN_RPM),
            power_w: get(PMLOG_ASIC_POWER),
            gfx_activity_pct: get(PMLOG_INFO_ACTIVITY_GFX).map(|v| v.clamp(0.0, 100.0)),
        }
    }
}

impl AdlAdapter {
    fn new(
        lib: &Library,
        ctx: AdlContextHandle,
        adapter_index: c_int,
        pci_id: Option<GpuPciId>,
    ) -> Self {
        let mut adapter = Self {
            adapter_index,
            pci_id,
            memory_type: None,
            memory_vendor: None,
        };
        // SAFETY: ADLMemoryInfoX4 is the C output of this versioned query and has only integer fields.
        unsafe {
            let Ok(query) = lib.get::<FnMemoryInfoGet>(b"ADL2_Adapter_MemoryInfoX4_Get\0") else {
                return adapter;
            };
            let mut info: AdlMemoryInfoX4 = std::mem::zeroed();
            if query(ctx, adapter_index, &mut info) != ADL_OK {
                return adapter;
            }
            adapter.memory_type = CStr::from_bytes_until_nul(&info.memory_type)
                .ok()
                .and_then(|value| value.to_str().ok())
                .map(str::trim)
                .filter(|value| !value.is_empty() && !value.eq_ignore_ascii_case("unknown"))
                .map(str::to_owned);
            adapter.memory_vendor = match info.vram_vendor_revision_id {
                1 => Some("Samsung"),
                2 => Some("Infineon"),
                3 => Some("Elpida"),
                4 => Some("Etron"),
                5 => Some("Nanya"),
                6 => Some("SK Hynix"),
                7 => Some("Mosel"),
                8 => Some("Winbond"),
                9 => Some("ESMT"),
                0xF => Some("Micron"),
                _ => None,
            };
        }
        adapter
    }
}

fn destroy_ctx(lib: &Library, ctx: AdlContextHandle) {
    if let Ok(destroy) = unsafe { lib.get::<FnMainControlDestroy>(b"ADL2_Main_Control_Destroy\0") }
    {
        unsafe {
            let _ = destroy(ctx);
        }
    }
}

impl Drop for AmdAdlSession {
    fn drop(&mut self) {
        destroy_ctx(&self.lib, self.ctx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_amd_adl_probe_does_not_crash() {
        if let Some(session) = AmdAdlSession::open() {
            let sample = session.samples().next();
            println!("AMD ADL2 sample: {sample:?}");
        }
    }
}
