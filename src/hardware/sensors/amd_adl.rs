use std::ffi::{c_int, c_void};
use std::ptr;

use libloading::Library;

const ADL_OK: c_int = 0;
const ADL_MAX_PATH: usize = 256;
const ADL_PMLOG_MAX_SENSORS: usize = 256;

const PMLOG_CLK_GFXCLK: usize = 1;
const PMLOG_CLK_MEMCLK: usize = 2;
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
    adapter_index: c_int,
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

        let mut chosen = None;
        for info in &infos {
            let mut active: c_int = 0;
            if unsafe { active_get_fn(ctx, info.adapter_index, &mut active) } == ADL_OK
                && active != 0
            {
                chosen = Some(info.adapter_index);
                break;
            }
        }

        let Some(adapter_index) = chosen.or_else(|| infos.first().map(|i| i.adapter_index)) else {
            destroy_ctx(&lib, ctx);
            return None;
        };

        // Verify PMLog entrypoint exists before keeping session alive.
        if unsafe { lib.get::<FnNewQueryPmLogDataGet>(b"ADL2_New_QueryPMLogData_Get\0") }.is_err() {
            destroy_ctx(&lib, ctx);
            return None;
        }

        log::info!("AMD ADL2 PMLog initialized on adapter index {adapter_index}");
        Some(Self {
            lib,
            ctx,
            adapter_index,
        })
    }

    pub fn sample(&self) -> Option<AmdPmLogSample> {
        let query_fn: libloading::Symbol<'_, FnNewQueryPmLogDataGet> =
            unsafe { self.lib.get(b"ADL2_New_QueryPMLogData_Get\0").ok()? };

        let mut out = AdlPmLogDataOutput::default();
        let rc = unsafe { query_fn(self.ctx, self.adapter_index, &mut out) };
        if rc != ADL_OK {
            log::warn!("ADL2_New_QueryPMLogData_Get returned {rc}");
            return None;
        }

        let get = |idx: usize| -> Option<f64> {
            let s = out.sensors.get(idx)?;
            if s.supported != 0 {
                Some(s.value as f64)
            } else {
                None
            }
        };

        Some(AmdPmLogSample {
            temp_edge_c: get(PMLOG_TEMPERATURE_EDGE),
            temp_hotspot_c: get(PMLOG_TEMPERATURE_HOTSPOT),
            temp_cpu_c: get(PMLOG_TEMPERATURE_CPU),
            gfx_clock_mhz: get(PMLOG_CLK_GFXCLK),
            mem_clock_mhz: get(PMLOG_CLK_MEMCLK),
            gfx_voltage_v: get(PMLOG_GFX_VOLTAGE).map(|mv| mv / 1000.0),
            fan_rpm: get(PMLOG_FAN_RPM),
            power_w: get(PMLOG_ASIC_POWER),
            gfx_activity_pct: get(PMLOG_INFO_ACTIVITY_GFX).map(|v| v.clamp(0.0, 100.0)),
        })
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
            let sample = session.sample();
            println!("AMD ADL2 sample: {sample:?}");
        }
    }
}
