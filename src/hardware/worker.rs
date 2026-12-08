use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};

use super::sensors::collector::LiveSensorCollector;

use super::{HardwareProvider, HardwareSnapshot, LiveMetrics};
use crate::core::telemetry::TelemetrySnapshot;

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

pub fn spawn_hardware_worker(
    notify: impl Fn() + Clone + Send + 'static,
    provider: Arc<dyn HardwareProvider>,
) -> (Sender<HardwareCommand>, Receiver<HardwareEvent>) {
    let (cmd_tx, cmd_rx) = mpsc::channel::<HardwareCommand>();
    let (evt_tx, evt_rx) = mpsc::channel::<HardwareEvent>();

    std::thread::Builder::new()
        .name("specscan-hw-worker".to_string())
        .spawn(move || {
            let started = Instant::now();
            // Spawn helper & PDH immediately so they warm up in parallel with WMI snapshot.
            let mut collector = LiveSensorCollector::new(notify.clone());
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
            notify();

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
                        notify();
                    }
                    Ok(HardwareCommand::SetPaused(p)) => {
                        paused = p;
                        if !p {
                            collector.reset_network_baseline();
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
                            notify();
                        }
                    }
                    Err(RecvTimeoutError::Disconnected) => break,
                }
            }
        })
        .expect("Failed to spawn hardware worker thread");

    (cmd_tx, evt_rx)
}
