use std::ffi::{c_int, c_uint, c_void};
use std::ptr;

use libloading::Library;

use crate::core::gpu::{GpuPciId, GpuReading};

const NVML_SUCCESS: c_int = 0;
const NVML_TEMPERATURE_GPU: c_uint = 0;
const NVML_CLOCK_GRAPHICS: c_uint = 0;
const NVML_CLOCK_SM: c_uint = 1;
const NVML_CLOCK_MEM: c_uint = 2;

type NvmlDevice = *mut c_void;

#[repr(C)]
#[derive(Default)]
struct NvmlUtilization {
    gpu: c_uint,
    memory: c_uint,
}

#[repr(C)]
#[derive(Default)]
struct NvmlPciInfo {
    bus_id_legacy: [u8; 16],
    domain: c_uint,
    bus: c_uint,
    device: c_uint,
    pci_device_id: c_uint,
    pci_subsystem_id: c_uint,
    bus_id: [u8; 32],
}

type FnInit = unsafe extern "C" fn() -> c_int;
type FnShutdown = unsafe extern "C" fn() -> c_int;
type FnDeviceGetHandleByIndex = unsafe extern "C" fn(c_uint, *mut NvmlDevice) -> c_int;
type FnDeviceGetTemperature = unsafe extern "C" fn(NvmlDevice, c_uint, *mut c_uint) -> c_int;
type FnDeviceGetClockInfo = unsafe extern "C" fn(NvmlDevice, c_uint, *mut c_uint) -> c_int;
type FnDeviceGetPowerUsage = unsafe extern "C" fn(NvmlDevice, *mut c_uint) -> c_int;
type FnDeviceGetUtilization = unsafe extern "C" fn(NvmlDevice, *mut NvmlUtilization) -> c_int;
type FnDeviceGetCount = unsafe extern "C" fn(*mut c_uint) -> c_int;
type FnDeviceGetPciInfo = unsafe extern "C" fn(NvmlDevice, *mut NvmlPciInfo) -> c_int;
type FnDeviceGetMemoryBusWidth = unsafe extern "C" fn(NvmlDevice, *mut c_uint) -> c_int;

#[derive(Debug, Default, Clone)]
pub struct NvidiaNvmlSample {
    pub reading: Option<GpuReading>,
    pub temp_c: Option<f64>,
    pub gfx_clock_mhz: Option<f64>,
    pub mem_clock_mhz: Option<f64>,
    pub power_w: Option<f64>,
    pub usage_pct: Option<f64>,
}

pub struct NvidiaNvmlSession {
    lib: Library,
    adapters: Vec<NvmlAdapter>,
}

struct NvmlAdapter {
    device: NvmlDevice,
    pci_id: Option<GpuPciId>,
    memory_bus_bits: Option<u32>,
}

impl NvidiaNvmlSession {
    pub fn open() -> Option<Self> {
        let lib = unsafe { Library::new("nvml.dll") }.ok()?;
        let init: libloading::Symbol<'_, FnInit> = unsafe { lib.get(b"nvmlInit_v2\0").ok()? };
        let get_handle: libloading::Symbol<'_, FnDeviceGetHandleByIndex> =
            unsafe { lib.get(b"nvmlDeviceGetHandleByIndex_v2\0").ok()? };
        if unsafe { init() } != NVML_SUCCESS {
            return None;
        }

        let mut count = 1;
        if let Ok(get_count) = unsafe { lib.get::<FnDeviceGetCount>(b"nvmlDeviceGetCount_v2\0") } {
            let mut reported = 0;
            if unsafe { get_count(&mut reported) } == NVML_SUCCESS {
                count = reported;
            }
        }

        let adapters: Vec<_> = (0..count)
            .filter_map(|index| {
                let mut device: NvmlDevice = ptr::null_mut();
                if unsafe { get_handle(index, &mut device) } != NVML_SUCCESS || device.is_null() {
                    return None;
                }
                Some(NvmlAdapter::new(&lib, device))
            })
            .collect();
        if adapters.is_empty() {
            if let Ok(shutdown) = unsafe { lib.get::<FnShutdown>(b"nvmlShutdown\0") } {
                unsafe {
                    let _ = shutdown();
                }
            }
            return None;
        }

        log::info!("NVIDIA NVML initialized on {} GPU(s)", adapters.len());
        Some(Self { lib, adapters })
    }

    pub fn samples(&self) -> impl Iterator<Item = NvidiaNvmlSample> + '_ {
        self.adapters.iter().map(|adapter| self.sample(adapter))
    }

    fn sample(&self, adapter: &NvmlAdapter) -> NvidiaNvmlSample {
        let device = adapter.device;
        let mut out = NvidiaNvmlSample::default();
        let mut shader = None;

        if let Ok(f) = unsafe {
            self.lib
                .get::<FnDeviceGetTemperature>(b"nvmlDeviceGetTemperature\0")
        } {
            let mut val: c_uint = 0;
            if unsafe { f(device, NVML_TEMPERATURE_GPU, &mut val) } == NVML_SUCCESS {
                out.temp_c = Some(val as f64);
            }
        }

        if let Ok(f) = unsafe {
            self.lib
                .get::<FnDeviceGetClockInfo>(b"nvmlDeviceGetClockInfo\0")
        } {
            let clock = |domain| {
                let mut value = 0;
                (unsafe { f(device, domain, &mut value) } == NVML_SUCCESS && value > 0)
                    .then_some(f64::from(value))
            };
            out.gfx_clock_mhz = clock(NVML_CLOCK_GRAPHICS);
            out.mem_clock_mhz = clock(NVML_CLOCK_MEM);
            shader = clock(NVML_CLOCK_SM);
        }

        if let Ok(f) = unsafe {
            self.lib
                .get::<FnDeviceGetPowerUsage>(b"nvmlDeviceGetPowerUsage\0")
        } {
            let mut mw: c_uint = 0;
            if unsafe { f(device, &mut mw) } == NVML_SUCCESS {
                out.power_w = Some(mw as f64 / 1000.0);
            }
        }

        if let Ok(f) = unsafe {
            self.lib
                .get::<FnDeviceGetUtilization>(b"nvmlDeviceGetUtilizationRates\0")
        } {
            let mut util = NvmlUtilization::default();
            if unsafe { f(device, &mut util) } == NVML_SUCCESS {
                out.usage_pct = Some((util.gpu as f64).clamp(0.0, 100.0));
            }
        }

        out.reading = adapter.pci_id.map(|pci_id| GpuReading {
            pci_id,
            core_mhz: out.gfx_clock_mhz,
            shader_soc_mhz: shader,
            memory_mhz: out.mem_clock_mhz,
            memory_type: None,
            memory_vendor: None,
            memory_bus_bits: adapter.memory_bus_bits,
        });
        out
    }
}

impl NvmlAdapter {
    fn new(lib: &Library, device: NvmlDevice) -> Self {
        // SAFETY: These are the NVML v3 PCI-info and memory-bus queries for a live device.
        let pci_id = unsafe {
            lib.get::<FnDeviceGetPciInfo>(b"nvmlDeviceGetPciInfo_v3\0")
                .ok()
                .and_then(|query| {
                    let mut info = NvmlPciInfo::default();
                    if query(device, &mut info) != NVML_SUCCESS || info.pci_device_id == 0 {
                        return None;
                    }
                    Some(GpuPciId {
                        vendor: info.pci_device_id as u16,
                        device: (info.pci_device_id >> 16) as u16,
                        subsystem: (info.pci_subsystem_id != 0).then_some(info.pci_subsystem_id),
                    })
                })
        };
        let memory_bus_bits = unsafe {
            lib.get::<FnDeviceGetMemoryBusWidth>(b"nvmlDeviceGetMemoryBusWidth\0")
                .ok()
                .and_then(|query| {
                    let mut width = 0;
                    (query(device, &mut width) == NVML_SUCCESS && width > 0).then_some(width)
                })
        };
        Self {
            device,
            pci_id,
            memory_bus_bits,
        }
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
