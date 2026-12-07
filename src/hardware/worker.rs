use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};

use eframe::egui;

use super::sensors::{SensorStatus, TelemetrySnapshot};
use super::{HardwareProvider, HardwareSnapshot, LiveMetrics};

pub enum HardwareCommand {
    RefreshAll,
    SetPaused(bool),
}

pub enum HardwareEvent {
    FullSnapshot {
        snapshot: Box<HardwareSnapshot>,
        elapsed_ms: u128,
    },
    LiveUpdate {
        metrics: LiveMetrics,
        telemetry: Box<TelemetrySnapshot>,
    },
}

struct LiveSensorCollector {
    telemetry: TelemetrySnapshot,
    prev_net: Option<(Instant, u64, u64)>,
    #[cfg(target_os = "windows")]
    pdh: Option<super::sensors::pdh_win::PdhSession>,
    #[cfg(target_os = "windows")]
    amd_adl: Option<super::sensors::amd_adl::AmdAdlSession>,
    #[cfg(target_os = "windows")]
    nvidia_nvml: Option<super::sensors::nvidia_nvml::NvidiaNvmlSession>,
    #[cfg(target_os = "windows")]
    helper_stream: Option<super::sensors::lhm_helper::ElevatedHelperStream>,
    #[cfg(target_os = "windows")]
    lhm_wmi: Option<super::sensors::lhm_wmi::LhmWmiSession>,
    #[cfg(target_os = "windows")]
    wmi_con: Option<wmi::WMIConnection>,
}

impl LiveSensorCollector {
    fn new(ctx: egui::Context) -> Self {
        let mut telemetry = TelemetrySnapshot::default();

        #[cfg(target_os = "windows")]
        let is_elevated = super::sensors::lhm_helper::is_process_elevated();
        #[cfg(not(target_os = "windows"))]
        let is_elevated = false;

        telemetry.is_elevated = is_elevated;

        // Start elevated helper stream first so LibreHardwareMonitor warms up in parallel with WMI.
        #[cfg(target_os = "windows")]
        let helper_stream = if is_elevated {
            let repaint_ctx = ctx.clone();
            super::sensors::lhm_helper::ElevatedHelperStream::spawn(move || {
                repaint_ctx.request_repaint();
            })
        } else {
            None
        };
        #[cfg(not(target_os = "windows"))]
        let _ = ctx;

        #[cfg(target_os = "windows")]
        let pdh = super::sensors::pdh_win::PdhSession::open();
        #[cfg(target_os = "windows")]
        let amd_adl = super::sensors::amd_adl::AmdAdlSession::open();
        #[cfg(target_os = "windows")]
        let nvidia_nvml = super::sensors::nvidia_nvml::NvidiaNvmlSession::open();
        #[cfg(target_os = "windows")]
        let lhm_wmi = if helper_stream.is_none() {
            super::sensors::lhm_wmi::LhmWmiSession::open()
        } else {
            None
        };
        #[cfg(target_os = "windows")]
        let wmi_con = super::wmi_win::open_connection();

        Self {
            telemetry,
            prev_net: None,
            #[cfg(target_os = "windows")]
            pdh,
            #[cfg(target_os = "windows")]
            amd_adl,
            #[cfg(target_os = "windows")]
            nvidia_nvml,
            #[cfg(target_os = "windows")]
            helper_stream,
            #[cfg(target_os = "windows")]
            lhm_wmi,
            #[cfg(target_os = "windows")]
            wmi_con,
        }
    }

    fn update(&mut self, live: &LiveMetrics) -> TelemetrySnapshot {
        if live.memory.total_memory > 0 {
            let pct = (live.memory.used_memory as f64 / live.memory.total_memory as f64) * 100.0;
            self.telemetry.ram_usage_pct.push_sample(pct, "sysinfo");
        }

        let total_rx: u64 = live.network.iter().map(|n| n.received_bytes).sum();
        let total_tx: u64 = live.network.iter().map(|n| n.transmitted_bytes).sum();
        let now = Instant::now();
        if let Some((prev_t, prev_rx, prev_tx)) = self.prev_net {
            let dt = now.duration_since(prev_t).as_secs_f64();
            if dt > 0.1 {
                let rx_rate = total_rx.saturating_sub(prev_rx) as f64 / dt;
                let tx_rate = total_tx.saturating_sub(prev_tx) as f64 / dt;
                self.telemetry
                    .net_rx_bytes_per_sec
                    .push_sample(rx_rate, "sysinfo");
                self.telemetry
                    .net_tx_bytes_per_sec
                    .push_sample(tx_rate, "sysinfo");
            }
        }
        self.prev_net = Some((now, total_rx, total_tx));

        #[cfg(target_os = "windows")]
        self.sample_windows();

        self.telemetry.clone()
    }

    #[cfg(target_os = "windows")]
    fn sample_windows(&mut self) {
        if let Some(pdh) = &mut self.pdh {
            let s = pdh.sample();
            if let Some(cpu) = s.cpu_usage_pct {
                self.telemetry.cpu_usage_pct.push_sample(cpu, "pdh");
            }
            if let Some(gpu) = s.gpu_usage_pct {
                self.telemetry.gpu_usage_pct.push_sample(gpu, "pdh");
            }
            if let Some(ded) = s.gpu_dedicated_bytes {
                self.telemetry
                    .gpu_vram_dedicated_bytes
                    .push_sample(ded, "pdh");
            }
            if let Some(shared) = s.gpu_shared_bytes {
                self.telemetry
                    .gpu_vram_shared_bytes
                    .push_sample(shared, "pdh");
            }
        } else {
            self.telemetry
                .cpu_usage_pct
                .mark_status(SensorStatus::Unavailable);
            self.telemetry
                .gpu_usage_pct
                .mark_status(SensorStatus::Unavailable);
        }

        let mut got_gpu_sdk = false;
        if let Some(adl) = &self.amd_adl {
            if let Some(s) = adl.sample() {
                got_gpu_sdk = true;
                if let Some(t) = s.temp_edge_c {
                    self.telemetry.gpu_temp_edge_c.push_sample(t, "amd_pmlog");
                }
                if let Some(t) = s.temp_hotspot_c {
                    self.telemetry
                        .gpu_temp_hotspot_c
                        .push_sample(t, "amd_pmlog");
                }
                if let Some(t) = s.temp_cpu_c {
                    self.telemetry.cpu_temp_c.push_sample(t, "amd_pmlog");
                }
                if let Some(c) = s.gfx_clock_mhz {
                    self.telemetry.gpu_clock_mhz.push_sample(c, "amd_pmlog");
                }
                if let Some(c) = s.mem_clock_mhz {
                    self.telemetry.gpu_mem_clock_mhz.push_sample(c, "amd_pmlog");
                }
                if let Some(v) = s.gfx_voltage_v {
                    self.telemetry.gpu_voltage_v.push_sample(v, "amd_pmlog");
                }
                if let Some(r) = s.fan_rpm {
                    self.telemetry.gpu_fan_rpm.push_sample(r, "amd_pmlog");
                }
                if let Some(w) = s.power_w {
                    self.telemetry.gpu_power_w.push_sample(w, "amd_pmlog");
                }
                if self.telemetry.gpu_usage_pct.value.is_none() {
                    if let Some(u) = s.gfx_activity_pct {
                        self.telemetry.gpu_usage_pct.push_sample(u, "amd_pmlog");
                    }
                }
            }
        }

        if !got_gpu_sdk {
            if let Some(nvml) = &self.nvidia_nvml {
                let s = nvml.sample();
                if let Some(t) = s.temp_c {
                    self.telemetry.gpu_temp_edge_c.push_sample(t, "nvidia_nvml");
                }
                if let Some(c) = s.gfx_clock_mhz {
                    self.telemetry.gpu_clock_mhz.push_sample(c, "nvidia_nvml");
                }
                if let Some(c) = s.mem_clock_mhz {
                    self.telemetry
                        .gpu_mem_clock_mhz
                        .push_sample(c, "nvidia_nvml");
                }
                if let Some(w) = s.power_w {
                    self.telemetry.gpu_power_w.push_sample(w, "nvidia_nvml");
                }
                if self.telemetry.gpu_usage_pct.value.is_none() {
                    if let Some(u) = s.usage_pct {
                        self.telemetry.gpu_usage_pct.push_sample(u, "nvidia_nvml");
                    }
                }
            } else {
                self.telemetry
                    .gpu_temp_edge_c
                    .mark_status(SensorStatus::Unsupported);
            }
        }

        if let Some(stream) = &self.helper_stream {
            if let Some(s) = stream.drain_latest() {
                self.telemetry.lhm_connected = true;
                if let Some(t) = s.cpu_temp_c {
                    self.telemetry.cpu_temp_c.push_sample(t, "lhm_stream");
                }
                if let Some(w) = s.cpu_power_w {
                    self.telemetry.cpu_power_w.push_sample(w, "lhm_stream");
                }
                if let Some(v) = s.cpu_vcore_v {
                    self.telemetry.cpu_vcore_v.push_sample(v, "lhm_stream");
                }
                if let Some(c) = s.cpu_clock_mhz {
                    if let Some(valid) = super::cpu::sanitize_cpu_clock_mhz(c, 0) {
                        self.telemetry
                            .cpu_clock_mhz
                            .push_sample(valid, "lhm_stream");
                    }
                }
                if self.telemetry.gpu_temp_edge_c.value.is_none() {
                    if let Some(t) = s.gpu_temp_c {
                        self.telemetry.gpu_temp_edge_c.push_sample(t, "lhm_stream");
                    }
                }
                self.telemetry.mobo_temps = s.mobo_temps;
                self.telemetry.update_fans(s.fans);
            }
        } else if let Some(lhm) = &self.lhm_wmi {
            if let Some(s) = lhm.sample() {
                self.telemetry.lhm_connected = true;
                if let Some(t) = s.cpu_temp_c {
                    self.telemetry.cpu_temp_c.push_sample(t, "lhm_wmi");
                }
                if let Some(w) = s.cpu_power_w {
                    self.telemetry.cpu_power_w.push_sample(w, "lhm_wmi");
                }
                if self.telemetry.gpu_temp_edge_c.value.is_none() {
                    if let Some(t) = s.gpu_temp_c {
                        self.telemetry.gpu_temp_edge_c.push_sample(t, "lhm_wmi");
                    }
                }
                self.telemetry
                    .update_fans(s.fans_rpm.into_iter().map(|(n, r)| (n, r, None)).collect());
            }
        }

        if self.telemetry.cpu_temp_c.value.is_none() {
            if let Some(con) = &self.wmi_con {
                if let Some(t) = super::sensors::power_win::query_wmi_thermal_zone_c(con) {
                    self.telemetry.cpu_temp_c.push_sample(t, "wmi_thermal");
                }
            }
        }

        self.telemetry.battery = super::sensors::power_win::query_battery_status();
    }
}

pub fn spawn_hardware_worker(
    ctx: egui::Context,
    provider: Arc<dyn HardwareProvider>,
) -> (Sender<HardwareCommand>, Receiver<HardwareEvent>) {
    let (cmd_tx, cmd_rx) = mpsc::channel::<HardwareCommand>();
    let (evt_tx, evt_rx) = mpsc::channel::<HardwareEvent>();

    std::thread::Builder::new()
        .name("specscan-hw-worker".to_string())
        .spawn(move || {
            let started = Instant::now();
            // Spawn helper & PDH immediately so they warm up in parallel with WMI snapshot.
            let mut collector = LiveSensorCollector::new(ctx.clone());
            let mut snapshot = provider.collect_full();
            let initial_live = provider.collect_live();
            snapshot.telemetry = collector.update(&initial_live);

            let elapsed_ms = started.elapsed().as_millis();
            log::info!("Initial hardware snapshot completed in {elapsed_ms} ms");

            if evt_tx
                .send(HardwareEvent::FullSnapshot {
                    snapshot: Box::new(snapshot),
                    elapsed_ms,
                })
                .is_err()
            {
                return;
            }
            ctx.request_repaint();

            let mut paused = false;

            loop {
                match cmd_rx.recv_timeout(Duration::from_secs(1)) {
                    Ok(HardwareCommand::RefreshAll) => {
                        let t0 = Instant::now();
                        let mut snapshot = provider.collect_full();
                        let live = provider.collect_live();
                        snapshot.telemetry = collector.update(&live);
                        let elapsed_ms = t0.elapsed().as_millis();
                        log::info!("Full hardware refresh completed in {elapsed_ms} ms");
                        if evt_tx
                            .send(HardwareEvent::FullSnapshot {
                                snapshot: Box::new(snapshot),
                                elapsed_ms,
                            })
                            .is_err()
                        {
                            break;
                        }
                        ctx.request_repaint();
                    }
                    Ok(HardwareCommand::SetPaused(p)) => {
                        paused = p;
                        if !p {
                            collector.prev_net = None;
                        }
                    }
                    Err(RecvTimeoutError::Timeout) => {
                        if !paused {
                            let metrics = provider.collect_live();
                            let telemetry = collector.update(&metrics);
                            if evt_tx
                                .send(HardwareEvent::LiveUpdate {
                                    metrics,
                                    telemetry: Box::new(telemetry),
                                })
                                .is_err()
                            {
                                break;
                            }
                            ctx.request_repaint();
                        }
                    }
                    Err(RecvTimeoutError::Disconnected) => break,
                }
            }
        })
        .expect("Failed to spawn hardware worker thread");

    (cmd_tx, evt_rx)
}
