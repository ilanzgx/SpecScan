use std::ffi::{c_int, c_uint, c_void};
use std::ptr;

use libloading::Library;

const NVML_SUCCESS: c_int = 0;
const NVML_TEMPERATURE_GPU: c_uint = 0;
const NVML_CLOCK_GRAPHICS: c_uint = 0;
const NVML_CLOCK_MEM: c_uint = 2;

type NvmlDevice = *mut c_void;

#[repr(C)]
#[derive(Default)]
struct NvmlUtilization {
    gpu: c_uint,
    memory: c_uint,
}

type FnInit = unsafe extern "C" fn() -> c_int;
type FnShutdown = unsafe extern "C" fn() -> c_int;
type FnDeviceGetHandleByIndex = unsafe extern "C" fn(c_uint, *mut NvmlDevice) -> c_int;
type FnDeviceGetTemperature = unsafe extern "C" fn(NvmlDevice, c_uint, *mut c_uint) -> c_int;
type FnDeviceGetClockInfo = unsafe extern "C" fn(NvmlDevice, c_uint, *mut c_uint) -> c_int;
type FnDeviceGetPowerUsage = unsafe extern "C" fn(NvmlDevice, *mut c_uint) -> c_int;
type FnDeviceGetUtilization = unsafe extern "C" fn(NvmlDevice, *mut NvmlUtilization) -> c_int;

#[derive(Debug, Default, Clone)]
pub struct NvidiaNvmlSample {
    pub temp_c: Option<f64>,
    pub gfx_clock_mhz: Option<f64>,
    pub mem_clock_mhz: Option<f64>,
    pub power_w: Option<f64>,
    pub usage_pct: Option<f64>,
}

pub struct NvidiaNvmlSession {
    lib: Library,
    device: NvmlDevice,
}

impl NvidiaNvmlSession {
    pub fn open() -> Option<Self> {
        let lib = unsafe { Library::new("nvml.dll") }.ok()?;
        let init: libloading::Symbol<'_, FnInit> = unsafe { lib.get(b"nvmlInit_v2\0").ok()? };
        if unsafe { init() } != NVML_SUCCESS {
            return None;
        }

        let get_handle: libloading::Symbol<'_, FnDeviceGetHandleByIndex> =
            unsafe { lib.get(b"nvmlDeviceGetHandleByIndex_v2\0").ok()? };
        let mut device: NvmlDevice = ptr::null_mut();
        if unsafe { get_handle(0, &mut device) } != NVML_SUCCESS || device.is_null() {
            if let Ok(shutdown) = unsafe { lib.get::<FnShutdown>(b"nvmlShutdown\0") } {
                unsafe {
                    let _ = shutdown();
                }
            }
            return None;
        }

        log::info!("NVIDIA NVML initialized on GPU 0");
        Some(Self { lib, device })
    }

    pub fn sample(&self) -> NvidiaNvmlSample {
        let mut out = NvidiaNvmlSample::default();

        if let Ok(f) = unsafe {
            self.lib
                .get::<FnDeviceGetTemperature>(b"nvmlDeviceGetTemperature\0")
        } {
            let mut val: c_uint = 0;
            if unsafe { f(self.device, NVML_TEMPERATURE_GPU, &mut val) } == NVML_SUCCESS {
                out.temp_c = Some(val as f64);
            }
        }

        if let Ok(f) = unsafe {
            self.lib
                .get::<FnDeviceGetClockInfo>(b"nvmlDeviceGetClockInfo\0")
        } {
            let mut val: c_uint = 0;
            if unsafe { f(self.device, NVML_CLOCK_GRAPHICS, &mut val) } == NVML_SUCCESS {
                out.gfx_clock_mhz = Some(val as f64);
            }
            let mut mem: c_uint = 0;
            if unsafe { f(self.device, NVML_CLOCK_MEM, &mut mem) } == NVML_SUCCESS {
                out.mem_clock_mhz = Some(mem as f64);
            }
        }

        if let Ok(f) = unsafe {
            self.lib
                .get::<FnDeviceGetPowerUsage>(b"nvmlDeviceGetPowerUsage\0")
        } {
            let mut mw: c_uint = 0;
            if unsafe { f(self.device, &mut mw) } == NVML_SUCCESS {
                out.power_w = Some(mw as f64 / 1000.0);
            }
        }

        if let Ok(f) = unsafe {
            self.lib
                .get::<FnDeviceGetUtilization>(b"nvmlDeviceGetUtilizationRates\0")
        } {
            let mut util = NvmlUtilization::default();
            if unsafe { f(self.device, &mut util) } == NVML_SUCCESS {
                out.usage_pct = Some((util.gpu as f64).clamp(0.0, 100.0));
            }
        }

        out
    }
}

impl Drop for NvidiaNvmlSession {
    fn drop(&mut self) {
        if let Ok(shutdown) = unsafe { self.lib.get::<FnShutdown>(b"nvmlShutdown\0") } {
            unsafe {
                let _ = shutdown();
            }
        }
    }
}
