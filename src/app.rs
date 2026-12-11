use std::collections::HashMap;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;
use std::time::Duration;

use eframe::egui::{self, Frame, Margin, RichText};

use crate::config::AppConfig;
use crate::core::{HardwareProvider, HardwareSnapshot, Section};
use crate::export::summary_card::{spawn_export_summary, ExportEvent};
use crate::hardware::worker::{spawn_hardware_worker, HardwareCommand, HardwareEvent};
use crate::ui::fan_icon::FanAnimState;
use crate::ui::sidebar::render_sidebar;
use crate::ui::theme::{self, Palette};
use crate::ui::{views, Tab};
use crate::updater::{should_check_now, spawn_check_update, spawn_install_update, UpdaterStatus};

fn repaint_notifier(ctx: &egui::Context) -> impl Fn() + Clone + Send + 'static {
    let ctx = ctx.clone();
    move || ctx.request_repaint()
}

pub struct SpecScanApp {
    pub active_tab: Tab,
    pub snapshot: HardwareSnapshot,
    pub vibrancy_active: bool,
    config: AppConfig,
    hw_cmd_tx: Option<Sender<HardwareCommand>>,
    hw_evt_rx: Option<Receiver<HardwareEvent>>,
    is_refreshing: bool,
    was_minimized: bool,
    updater_status: UpdaterStatus,
    updater_tx: Sender<UpdaterStatus>,
    updater_rx: Receiver<UpdaterStatus>,
    is_exporting: bool,
    export_tx: Sender<ExportEvent>,
    export_rx: Receiver<ExportEvent>,
    export_feedback: Option<(bool, String)>,
    editing_sensor: Option<(String, String)>,
    fan_anim_states: HashMap<String, FanAnimState>,
}

impl SpecScanApp {
    pub fn new(
        ctx: &egui::Context,
        provider: Arc<dyn HardwareProvider>,
        vibrancy_active: bool,
        config: AppConfig,
    ) -> Self {
        let (hw_cmd_tx, hw_evt_rx) = spawn_hardware_worker(repaint_notifier(ctx), provider);
        let (updater_tx, updater_rx) = mpsc::channel();
        let (export_tx, export_rx) = mpsc::channel();

        if should_check_now(&config) {
            spawn_check_update(repaint_notifier(ctx), updater_tx.clone());
        }

        Self {
            active_tab: Tab::System,
            snapshot: HardwareSnapshot::default(),
            vibrancy_active,
            config,
            hw_cmd_tx: Some(hw_cmd_tx),
            hw_evt_rx: Some(hw_evt_rx),
            is_refreshing: true,
            was_minimized: false,
            updater_status: UpdaterStatus::Idle,
            updater_tx,
            updater_rx,
            is_exporting: false,
            export_tx,
            export_rx,
            export_feedback: None,
            editing_sensor: None,
            fan_anim_states: HashMap::new(),
        }
    }

    pub fn from_snapshot_for_test(snapshot: HardwareSnapshot) -> Self {
        let (updater_tx, updater_rx) = mpsc::channel();
        let (export_tx, export_rx) = mpsc::channel();
        Self {
            active_tab: Tab::System,
            snapshot,
            vibrancy_active: false,
            config: AppConfig::default(),
            hw_cmd_tx: None,
            hw_evt_rx: None,
            is_refreshing: false,
            was_minimized: false,
            updater_status: UpdaterStatus::UpToDate,
            updater_tx,
            updater_rx,
            is_exporting: false,
            export_tx,
            export_rx,
            export_feedback: None,
            editing_sensor: None,
            fan_anim_states: HashMap::new(),
        }
    }

    fn poll_channels(&mut self, ctx: &egui::Context) {
        if let Some(rx) = &self.hw_evt_rx {
            while let Ok(evt) = rx.try_recv() {
                match evt {
                    HardwareEvent::FullSnapshot { snapshot, .. } => {
                        self.snapshot = *snapshot;
                        self.is_refreshing = false;
                    }
                    HardwareEvent::LiveUpdate { metrics, telemetry } => {
                        self.snapshot.memory = Section::Loaded(metrics.memory);
                        self.snapshot.network = Section::Loaded(metrics.network);
                        let live_clock = telemetry
                            .cpu_clock_mhz
                            .value
                            .map(|c| c.round() as u64)
                            .unwrap_or(metrics.cpu_clock_mhz);
                        self.snapshot.telemetry = *telemetry;
                        if let Section::Loaded(sys) = &mut self.snapshot.system {
                            sys.uptime_seconds = metrics.uptime_seconds;
                        }
                        if let Section::Loaded(cpu) = &mut self.snapshot.cpu {
                            if live_clock > 0 {
                                cpu.current_clock_mhz = live_clock;
                            }
                        }
                    }
                }
            }
        }

        while let Ok(status) = self.updater_rx.try_recv() {
            if matches!(status, UpdaterStatus::Installed) {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            self.updater_status = status;
        }

        while let Ok(evt) = self.export_rx.try_recv() {
            self.is_exporting = false;
            match evt {
                ExportEvent::Cancelled => {}
                ExportEvent::Saved(path) => {
                    self.export_feedback =
                        Some((true, format!("Imagem salva em {}", path.display())));
                }
                ExportEvent::Failed(err) => {
                    self.export_feedback = Some((false, err));
                }
            }
        }
    }

    pub fn render_ui(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        self.poll_channels(&ctx);

        let minimized = ctx.input(|i| i.viewport().minimized == Some(true));
        if minimized != self.was_minimized {
            self.was_minimized = minimized;
            if let Some(tx) = &self.hw_cmd_tx {
                let _ = tx.send(HardwareCommand::SetPaused(minimized));
            }
        }

        let palette = Palette::for_mode(self.vibrancy_active);

        let actions = render_sidebar(
            ui,
            palette,
            &mut self.active_tab,
            &self.updater_status,
            self.config.auto_update_enabled,
            self.config.animations_enabled,
            self.is_refreshing,
        );

        if actions.refresh_clicked {
            if let Some(tx) = &self.hw_cmd_tx {
                self.is_refreshing = true;
                let _ = tx.send(HardwareCommand::RefreshAll);
            }
        }
        if let Some(enabled) = actions.toggle_auto_update {
            self.config.auto_update_enabled = enabled;
            self.config.save();
        }
        if let Some(enabled) = actions.toggle_animations {
            self.config.animations_enabled = enabled;
            self.config.save();
        }
        if actions.install_update_clicked {
            if let UpdaterStatus::Available {
                download_url,
                checksums_url,
                sig_url,
                ..
            } = self.updater_status.clone()
            {
                spawn_install_update(
                    repaint_notifier(&ctx),
                    download_url,
                    checksums_url,
                    sig_url,
                    self.updater_tx.clone(),
                );
            }
        }

        egui::CentralPanel::default()
            .frame(
                Frame::new()
                    .fill(palette.content_bg)
                    .inner_margin(Margin::same(24)),
            )
            .show(ui, |ui| {
                if self.snapshot.is_initial_loading() {
                    let avail = ui.max_rect();
                    let box_size = egui::vec2(300.0, 96.0);
                    let centered = egui::Rect::from_center_size(avail.center(), box_size);
                    ui.scope_builder(egui::UiBuilder::new().max_rect(centered), |ui| {
                        ui.vertical_centered(|ui| {
                            ui.label(
                                crate::ui::widgets::semibold_text("Lendo hardware…", 17.0)
                                    .color(theme::TEXT_PRIMARY),
                            );
                            ui.add_space(12.0);

                            // Smooth indeterminate sweeping progress bar
                            let bar_w = 240.0;
                            let bar_h = 6.0;
                            let (bar_rect, _) = ui.allocate_exact_size(
                                egui::vec2(bar_w, bar_h),
                                egui::Sense::hover(),
                            );
                            let painter = ui.painter();
                            painter.rect_filled(
                                bar_rect,
                                egui::CornerRadius::same(3),
                                egui::Color32::from_rgba_unmultiplied(255, 255, 255, 20),
                            );
                            let t = ui.input(|i| i.time) as f32;
                            let phase = (t * 0.85).fract();
                            let seg_w = bar_w * 0.34;
                            let x_start = bar_rect.left() - seg_w + (bar_w + seg_w) * phase;
                            let seg_rect = egui::Rect::from_min_max(
                                egui::pos2(x_start.max(bar_rect.left()), bar_rect.top()),
                                egui::pos2(
                                    (x_start + seg_w).min(bar_rect.right()),
                                    bar_rect.bottom(),
                                ),
                            );
                            if seg_rect.width() > 0.5 {
                                painter.rect_filled(
                                    seg_rect,
                                    egui::CornerRadius::same(3),
                                    theme::accent_primary(),
                                );
                            }

                            ui.add_space(10.0);
                            ui.label(
                                RichText::new("Coletando CPU, GPU, memória, discos e sensores")
                                    .size(12.0)
                                    .color(theme::TEXT_MUTED),
                            );
                        });
                    });
                    if !self.was_minimized {
                        ctx.request_repaint_after(Duration::from_millis(33));
                    }
                    return;
                }

                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| match self.active_tab {
                        Tab::System => {
                            let overview = views::system::render(
                                ui,
                                palette,
                                &self.snapshot,
                                &mut self.config,
                                &mut self.editing_sensor,
                                &mut self.fan_anim_states,
                                self.is_exporting,
                                self.export_feedback.as_ref(),
                            );
                            if overview.needs_animation_repaint && !self.was_minimized {
                                ctx.request_repaint_after(Duration::from_millis(33));
                            }
                            if overview.export_clicked {
                                self.is_exporting = true;
                                self.export_feedback = None;
                                spawn_export_summary(
                                    repaint_notifier(&ctx),
                                    self.snapshot.clone(),
                                    self.export_tx.clone(),
                                );
                            }
                            #[cfg(target_os = "windows")]
                            if overview.enable_sensors_clicked {
                                match crate::hardware::sensors::lhm_helper::relaunch_self_elevated()
                                {
                                    Ok(()) => {
                                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                                    }
                                    Err(err) => {
                                        self.export_feedback = Some((false, err));
                                    }
                                }
                            }
                        }
                        Tab::Cpu => views::cpu::render(
                            ui,
                            palette,
                            &self.snapshot.cpu,
                            self.snapshot.cpu_benchmark.as_ref(),
                            &self.snapshot.telemetry,
                        ),
                        Tab::Gpu => views::gpu::render(
                            ui,
                            palette,
                            &self.snapshot.gpus,
                            &self.snapshot.telemetry.gpu_adapters,
                        ),
                        Tab::Memory => views::memory::render(
                            ui,
                            palette,
                            &self.snapshot.memory,
                            &self.snapshot.physical_memory,
                        ),
                        Tab::Disks => views::disks::render(
                            ui,
                            palette,
                            &self.snapshot.disks,
                            &self.snapshot.physical_disks,
                        ),
                        Tab::Motherboard => views::motherboard::render(
                            ui,
                            palette,
                            &self.snapshot.motherboard,
                            &self.snapshot.telemetry,
                        ),
                        Tab::Network => views::network::render(
                            ui,
                            palette,
                            &self.snapshot.network_adapters,
                            &self.snapshot.network,
                        ),
                    });
            });
    }
}

impl eframe::App for SpecScanApp {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        if self.vibrancy_active {
            [0.0, 0.0, 0.0, 0.0]
        } else {
            let c = Palette::for_mode(false).content_bg;
            c.to_normalized_gamma_f32()
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.render_ui(ui);
    }
}
