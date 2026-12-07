use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};

use eframe::egui;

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
    LiveUpdate(LiveMetrics),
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
            let snapshot = provider.collect_full();
            let elapsed_ms = started.elapsed().as_millis();
            log::info!("Coleta inicial de hardware concluída em {elapsed_ms} ms");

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
                match cmd_rx.recv_timeout(Duration::from_secs(2)) {
                    Ok(HardwareCommand::RefreshAll) => {
                        let t0 = Instant::now();
                        let snapshot = provider.collect_full();
                        let elapsed_ms = t0.elapsed().as_millis();
                        log::info!("Recarregamento completo concluído em {elapsed_ms} ms");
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
                    }
                    Err(RecvTimeoutError::Timeout) => {
                        if !paused {
                            let live = provider.collect_live();
                            if evt_tx.send(HardwareEvent::LiveUpdate(live)).is_err() {
                                break;
                            }
                            ctx.request_repaint();
                        }
                    }
                    Err(RecvTimeoutError::Disconnected) => break,
                }
            }
        })
        .expect("Falha ao criar thread de coleta de hardware");

    (cmd_tx, evt_rx)
}
