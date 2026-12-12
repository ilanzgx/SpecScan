use std::io::{BufRead, BufReader};
use std::os::windows::io::AsRawHandle;
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{self, Receiver};

use serde::Deserialize;
use windows::core::PCWSTR;
use windows::Win32::Foundation::{CloseHandle, HANDLE};
use windows::Win32::Security::{GetTokenInformation, TokenElevation, TOKEN_ELEVATION, TOKEN_QUERY};
use windows::Win32::System::JobObjects::{
    AssignProcessToJobObject, CreateJobObjectW, JobObjectExtendedLimitInformation,
    SetInformationJobObject, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
    JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
};
use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

use crate::config::app_data_dir;
use crate::core::memory::MemoryTimings;
use crate::core::telemetry::CpuCoreReading;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[derive(Debug, Deserialize)]
struct HelperFanEntry {
    name: String,
    rpm: f64,
    #[serde(default)]
    duty_pct: Option<f64>,
}

#[derive(Debug, Deserialize)]
struct HelperTempEntry {
    name: String,
    celsius: f64,
}

#[derive(Debug, Deserialize)]
struct HelperCpuCore {
    package: String,
    core: u32,
    clock_mhz: Option<f64>,
    bus_mhz: Option<f64>,
    multiplier: Option<f64>,
}

impl HelperCpuCore {
    fn into_reading(self) -> Option<CpuCoreReading> {
        if self.core == 0 || self.package.is_empty() {
            return None;
        }
        let clock_mhz = self
            .clock_mhz
            .and_then(|clock| crate::hardware::cpu::sanitize_cpu_clock_mhz(clock, 0));
        let bus_mhz = self.bus_mhz.filter(|bus| (20.0..=500.0).contains(bus));
        let measured = self
            .multiplier
            .filter(|factor| *factor > 0.0 && *factor <= 200.0);
        let calculated = clock_mhz
            .zip(bus_mhz)
            .map(|(clock, bus)| clock / bus)
            .filter(|factor| *factor <= 200.0);
        Some(CpuCoreReading {
            package: self.package,
            core: self.core,
            clock_mhz,
            bus_mhz,
            multiplier: measured.or(calculated),
            multiplier_calculated: measured.is_none() && calculated.is_some(),
        })
    }
}

#[derive(Debug, Deserialize)]
struct HelperMemoryTimings {
    config: u32,
    timing1: u32,
    timing2: u32,
}

impl HelperMemoryTimings {
    fn into_reading(self, bus_mhz: Option<f64>) -> Option<MemoryTimings> {
        // Zen DDR4 UMC encodes MEMCLK as thirds of the reference clock.
        let divider = (self.config & 0x7f) as u8;
        let cas = (self.timing1 & 0x3f) as u8;
        let trcd_read = ((self.timing1 >> 16) & 0x3f) as u8;
        let trcd_write = ((self.timing1 >> 24) & 0x3f) as u8;
        let tras = ((self.timing1 >> 8) & 0x7f) as u8;
        let trp = ((self.timing2 >> 16) & 0x3f) as u8;
        let trc = (self.timing2 & 0xff) as u8;
        if !(12..=75).contains(&divider)
            || [cas, trcd_read, trcd_write, tras, trp].contains(&0)
            || trc < tras
        {
            return None;
        }

        let bus_mhz = bus_mhz.filter(|mhz| (80.0..=120.0).contains(mhz));
        let clock_ratio = if divider.is_multiple_of(3) {
            (1, divider / 3)
        } else {
            (3, divider)
        };
        Some(MemoryTimings {
            dram_mhz: bus_mhz.unwrap_or(100.0) * f64::from(divider) / 3.0,
            dram_mhz_estimated: bus_mhz.is_none(),
            clock_ratio,
            cas,
            trcd_read,
            trcd_write,
            trp,
            tras,
            trc,
            command_rate: 1 + ((self.config >> 10) & 1) as u8,
            gear_down: self.config & (1 << 11) != 0,
        })
    }
}

#[cfg(test)]
mod payload_tests {
    use super::*;

    #[test]
    fn accepts_legacy_helper_payload() {
        let payload: HelperPayload = serde_json::from_str(r#"{"cpu_clock_mhz":3500}"#)
            .expect("legacy helper payload should deserialize");
        assert!(payload.cpu_cores.is_empty());
        assert!(payload.memory_timings.is_none());
        assert_eq!(payload.cpu_clock_mhz, Some(3500.0));
    }

    #[test]
    fn decodes_ddr4_controller_timings() {
        let payload: HelperPayload = serde_json::from_str(
            r#"{"memory_timings":{"config":3120,"timing1":235677200,"timing2":1048628}}"#,
        )
        .expect("memory timing payload should deserialize");
        let timing = payload
            .memory_timings
            .unwrap()
            .into_reading(Some(99.5))
            .unwrap();
        assert_eq!(
            (timing.dram_mhz, timing.dram_mhz_estimated),
            (1592.0, false)
        );
        assert_eq!(timing.clock_ratio, (1, 16));
        assert_eq!(
            (timing.cas, timing.trcd_read, timing.trcd_write),
            (16, 12, 14)
        );
        assert_eq!((timing.trp, timing.tras, timing.trc), (16, 38, 52));
        assert_eq!(timing.command_rate, 2);
        assert!(timing.gear_down);
    }

    #[test]
    fn rejects_unpopulated_ddr4_controller_registers() {
        let registers = HelperMemoryTimings {
            config: 0x300,
            timing1: 0,
            timing2: 0,
        };
        assert!(registers.into_reading(None).is_none());
    }

    #[test]
    fn prefers_reported_multipliers_and_rejects_invalid_measurements() {
        let payload: HelperPayload = serde_json::from_str(
            r#"{"cpu_cores":[
            {"package":"/cpu/0","core":1,"clock_mhz":3500,"bus_mhz":100,"multiplier":34.5},
            {"package":"/cpu/0","core":2,"clock_mhz":3500,"bus_mhz":100},
            {"package":"/cpu/0","core":3,"clock_mhz":28000,"bus_mhz":0},
            {"package":"/cpu/0","core":0,"clock_mhz":3500}]}"#,
        )
        .expect("per-core payload should deserialize");
        let cores: Vec<_> = payload
            .cpu_cores
            .into_iter()
            .filter_map(HelperCpuCore::into_reading)
            .collect();
        assert_eq!(cores.len(), 3);
        assert_eq!(cores[0].multiplier, Some(34.5));
        assert!(!cores[0].multiplier_calculated);
        assert_eq!(cores[1].multiplier, Some(35.0));
        assert!(cores[1].multiplier_calculated);
        assert_eq!(
            (cores[2].clock_mhz, cores[2].bus_mhz, cores[2].multiplier),
            (None, None, None)
        );
    }
}

#[derive(Debug, Deserialize)]
struct HelperPayload {
    cpu_temp_c: Option<f64>,
    cpu_power_w: Option<f64>,
    cpu_vcore_v: Option<f64>,
    cpu_clock_mhz: Option<f64>,
    #[serde(default)]
    cpu_cores: Vec<HelperCpuCore>,
    memory_timings: Option<HelperMemoryTimings>,
    gpu_temp_c: Option<f64>,
    #[serde(default)]
    mobo_temps: Vec<HelperTempEntry>,
    #[serde(default)]
    fans: Vec<HelperFanEntry>,
}

#[derive(Debug, Default, Clone)]
pub struct HelperSample {
    pub cpu_temp_c: Option<f64>,
    pub cpu_power_w: Option<f64>,
    pub cpu_vcore_v: Option<f64>,
    pub cpu_clock_mhz: Option<f64>,
    pub cpu_cores: Vec<CpuCoreReading>,
    pub memory_timings: Option<MemoryTimings>,
    pub gpu_temp_c: Option<f64>,
    pub mobo_temps: Vec<(String, f64)>,
    pub fans: Vec<(String, f64, Option<f64>)>,
}

pub fn is_process_elevated() -> bool {
    let mut token = HANDLE::default();
    if unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) }.is_err() {
        return false;
    }
    let mut elevation = TOKEN_ELEVATION::default();
    let mut ret_len = 0u32;
    let ok = unsafe {
        GetTokenInformation(
            token,
            TokenElevation,
            Some(&mut elevation as *mut _ as *mut _),
            std::mem::size_of::<TOKEN_ELEVATION>() as u32,
            &mut ret_len,
        )
    }
    .is_ok();
    unsafe {
        let _ = CloseHandle(token);
    }
    ok && elevation.TokenIsElevated != 0
}

#[cfg(specscan_embedded_helper)]
fn extract_embedded_helper() -> Option<PathBuf> {
    use flate2::read::GzDecoder;
    use std::io::Read;

    let bin_dir = app_data_dir().join("bin");
    let _ = std::fs::create_dir_all(&bin_dir);
    let target = bin_dir.join(format!(
        "specscan-sensors-{}-{}.exe",
        env!("CARGO_PKG_VERSION"),
        env!("SPECSCAN_HELPER_HASH")
    ));
    if target.exists() {
        return Some(target);
    }

    let compressed: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/specscan-sensors.exe.gz"));
    let mut decoder = GzDecoder::new(compressed);
    let mut raw = Vec::new();
    decoder.read_to_end(&mut raw).ok()?;

    let tmp = target.with_extension("exe.tmp");
    std::fs::write(&tmp, raw).ok()?;
    let _ = std::fs::rename(&tmp, &target);
    if target.exists() {
        Some(target)
    } else {
        None
    }
}

pub fn find_or_extract_helper_exe() -> Option<PathBuf> {
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            let sibling = dir.join("specscan-sensors.exe");
            if sibling.exists() {
                return Some(sibling);
            }
        }
    }

    #[cfg(specscan_embedded_helper)]
    if let Some(extracted) = extract_embedded_helper() {
        return Some(extracted);
    }

    if let Ok(cwd) = std::env::current_dir() {
        let dev_release = cwd
            .join("helper")
            .join("specscan-sensors")
            .join("bin")
            .join("Release")
            .join("net9.0-windows")
            .join("specscan-sensors.exe");
        if dev_release.exists() {
            return Some(dev_release);
        }

        let dev_debug = cwd
            .join("helper")
            .join("specscan-sensors")
            .join("bin")
            .join("Debug")
            .join("net9.0-windows")
            .join("specscan-sensors.exe");
        if dev_debug.exists() {
            return Some(dev_debug);
        }
    }

    let _ = app_data_dir;
    None
}

struct JobGuard(HANDLE);

impl JobGuard {
    fn create_kill_on_close() -> Option<Self> {
        let job = unsafe { CreateJobObjectW(None, PCWSTR::null()) }.ok()?;
        let mut info = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
        info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        let ok = unsafe {
            SetInformationJobObject(
                job,
                JobObjectExtendedLimitInformation,
                &info as *const _ as *const _,
                std::mem::size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
            )
        }
        .is_ok();
        if !ok {
            unsafe {
                let _ = CloseHandle(job);
            }
            return None;
        }
        Some(Self(job))
    }

    fn assign(&self, child: &Child) {
        let raw = HANDLE(child.as_raw_handle());
        unsafe {
            let _ = AssignProcessToJobObject(self.0, raw);
        }
    }
}

impl Drop for JobGuard {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}

pub struct ElevatedHelperStream {
    rx: Receiver<HelperSample>,
    child: Child,
    _job: Option<JobGuard>,
}

impl ElevatedHelperStream {
    pub fn spawn(on_sample: impl Fn() + Send + 'static) -> Option<Self> {
        let exe_path = find_or_extract_helper_exe()?;
        let pid = std::process::id();

        let mut cmd = Command::new(&exe_path);
        cmd.args(["--stream", "--parent-pid", &pid.to_string()])
            .creation_flags(CREATE_NO_WINDOW)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        if let Some(dir) = exe_path.parent() {
            cmd.current_dir(dir);
        }

        let mut child = match cmd.spawn() {
            Ok(c) => c,
            Err(e) => {
                log::warn!("Failed to spawn specscan-sensors stream: {e}");
                return None;
            }
        };

        let job = JobGuard::create_kill_on_close();
        if let Some(j) = &job {
            j.assign(&child);
        }

        let stdout = child.stdout.take()?;
        let (tx, rx) = mpsc::channel();

        std::thread::Builder::new()
            .name("specscan-lhm-reader".to_string())
            .spawn(move || {
                let reader = BufReader::new(stdout);
                for line in reader.lines().map_while(Result::ok) {
                    if let Ok(payload) = serde_json::from_str::<HelperPayload>(&line) {
                        let memory_bus_mhz = payload.cpu_cores.iter().find_map(|core| {
                            core.bus_mhz.filter(|mhz| (80.0..=120.0).contains(mhz))
                        });
                        let sample = HelperSample {
                            cpu_temp_c: payload.cpu_temp_c.filter(|v| v.is_finite()),
                            cpu_power_w: payload.cpu_power_w.filter(|v| v.is_finite()),
                            cpu_vcore_v: payload.cpu_vcore_v.filter(|v| v.is_finite()),
                            cpu_clock_mhz: payload
                                .cpu_clock_mhz
                                .and_then(|c| crate::hardware::cpu::sanitize_cpu_clock_mhz(c, 0)),
                            cpu_cores: payload
                                .cpu_cores
                                .into_iter()
                                .filter_map(HelperCpuCore::into_reading)
                                .collect(),
                            memory_timings: payload
                                .memory_timings
                                .and_then(|timings| timings.into_reading(memory_bus_mhz)),
                            gpu_temp_c: payload.gpu_temp_c.filter(|v| v.is_finite()),
                            mobo_temps: payload
                                .mobo_temps
                                .into_iter()
                                .filter(|t| t.celsius.is_finite())
                                .map(|t| (t.name, t.celsius))
                                .collect(),
                            fans: payload
                                .fans
                                .into_iter()
                                .filter(|f| f.rpm.is_finite() && f.rpm >= 0.0)
                                .map(|f| (f.name, f.rpm, f.duty_pct.filter(|d| d.is_finite())))
                                .collect(),
                        };
                        if tx.send(sample).is_err() {
                            break;
                        }
                        on_sample();
                    }
                }
            })
            .ok()?;

        log::info!(
            "Started specscan-sensors NDJSON stream: {}",
            exe_path.display()
        );
        Some(Self {
            rx,
            child,
            _job: job,
        })
    }

    pub fn drain_latest(&self) -> Option<HelperSample> {
        let mut latest = None;
        while let Ok(s) = self.rx.try_recv() {
            latest = Some(s);
        }
        latest
    }
}

impl Drop for ElevatedHelperStream {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

pub fn relaunch_self_elevated() -> Result<(), String> {
    let exe_path = std::env::current_exe()
        .map_err(|e| format!("Não foi possível localizar o executável atual: {e}"))?;
    let cwd = std::env::current_dir().ok();

    let verb = to_wide("runas");
    let file = to_wide(&exe_path.to_string_lossy());
    let dir_wide = cwd.as_ref().map(|p| to_wide(&p.to_string_lossy()));
    let dir_ptr = dir_wide
        .as_ref()
        .map(|w| PCWSTR(w.as_ptr()))
        .unwrap_or(PCWSTR::null());

    let res = unsafe {
        ShellExecuteW(
            None,
            PCWSTR(verb.as_ptr()),
            PCWSTR(file.as_ptr()),
            PCWSTR::null(),
            dir_ptr,
            SW_SHOWNORMAL,
        )
    };

    let code = res.0 as isize;
    if code <= 32 {
        return Err(format!("Elevação cancelada ou falhou (código {code})"));
    }
    Ok(())
}
