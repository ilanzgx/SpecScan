#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::fs::OpenOptions;
use std::io::Write;
use std::sync::{Arc, Mutex};

use eframe::egui;
use specscan::app::SpecScanApp;
use specscan::config::{app_data_dir, AppConfig};
use specscan::hardware::RealHardwareProvider;
use specscan::ui::theme;

struct FileLogger {
    file: Mutex<std::fs::File>,
}

impl log::Log for FileLogger {
    fn enabled(&self, metadata: &log::Metadata<'_>) -> bool {
        metadata.level() <= log::Level::Info
    }

    fn log(&self, record: &log::Record<'_>) {
        if self.enabled(record.metadata()) {
            if let Ok(mut f) = self.file.lock() {
                let ts = chrono::Local::now().format("%Y-%m-%d %H:%M:%S");
                let _ = writeln!(f, "[{ts}] [{}] {}", record.level(), record.args());
            }
        }
    }

    fn flush(&self) {
        if let Ok(mut f) = self.file.lock() {
            let _ = f.flush();
        }
    }
}

fn init_logging() -> std::path::PathBuf {
    let dir = app_data_dir();
    let _ = std::fs::create_dir_all(&dir);
    let log_path = dir.join("specscan.log");
    if let Ok(file) = OpenOptions::new()
        .create(true)
        .write(true)
        .truncate(true)
        .open(&log_path)
    {
        let logger = Box::new(FileLogger {
            file: Mutex::new(file),
        });
        let _ = log::set_boxed_logger(logger);
        log::set_max_level(log::LevelFilter::Info);
    }
    log_path
}

fn load_window_icon() -> Option<egui::IconData> {
    let bytes = include_bytes!("../assets/icons/icon.png");
    let img = image::load_from_memory(bytes).ok()?.to_rgba8();
    let (width, height) = img.dimensions();
    Some(egui::IconData {
        rgba: img.into_raw(),
        width,
        height,
    })
}

fn main() {
    let log_path = init_logging();
    let log_path_panic = log_path.clone();

    std::panic::set_hook(Box::new(move |info| {
        let msg = format!("Erro crítico inesperado no SpecScan:\n{info}");
        log::error!("{msg}");
        rfd::MessageDialog::new()
            .set_level(rfd::MessageLevel::Error)
            .set_title("SpecScan — Erro Crítico")
            .set_description(format!(
                "{msg}\n\nLog salvo em: {}",
                log_path_panic.display()
            ))
            .show();
    }));

    let config = AppConfig::load();
    let want_vibrancy = cfg!(feature = "vibrancy") && config.vibrancy_enabled;

    let mut viewport = egui::ViewportBuilder::default()
        .with_title("SpecScan")
        .with_inner_size([1120.0, 860.0])
        .with_min_inner_size([780.0, 540.0])
        .with_transparent(want_vibrancy);

    if let Some(icon) = load_window_icon() {
        viewport = viewport.with_icon(Arc::new(icon));
    }

    let options = eframe::NativeOptions {
        renderer: eframe::Renderer::Glow,
        viewport,
        ..Default::default()
    };

    let res = eframe::run_native(
        "SpecScan",
        options,
        Box::new(move |cc| {
            egui_extras::install_image_loaders(&cc.egui_ctx);

            let vibrancy_active = apply_native_vibrancy(cc, want_vibrancy);
            theme::configure_theme(&cc.egui_ctx, vibrancy_active);

            Ok(Box::new(SpecScanApp::new(
                &cc.egui_ctx,
                Arc::new(RealHardwareProvider),
                vibrancy_active,
                config,
            )))
        }),
    );

    if let Err(err) = res {
        log::error!("Falha ao iniciar interface gráfica (Glow/OpenGL): {err}");
        rfd::MessageDialog::new()
            .set_level(rfd::MessageLevel::Error)
            .set_title("SpecScan — Erro de Renderização")
            .set_description(format!(
                "Não foi possível inicializar a janela OpenGL/Glow:\n{err}\n\n\
                 Verifique se os drivers de vídeo suportam OpenGL moderno.\n\
                 Log salvo em: {}",
                log_path.display()
            ))
            .show();
    }
}

#[cfg(feature = "vibrancy")]
fn apply_native_vibrancy(cc: &eframe::CreationContext<'_>, enabled: bool) -> bool {
    if !enabled {
        return false;
    }
    #[cfg(target_os = "windows")]
    {
        if window_vibrancy::apply_mica(cc, Some(true)).is_ok() {
            return true;
        }
        if window_vibrancy::apply_blur(cc, Some((18, 18, 18, 225))).is_ok() {
            return true;
        }
        log::warn!("window-vibrancy indisponível; usando tema dark opaco.");
        false
    }
    #[cfg(target_os = "macos")]
    {
        window_vibrancy::apply_vibrancy(
            cc,
            window_vibrancy::NSVisualEffectMaterial::HudWindow,
            None,
            None,
        )
        .is_ok()
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        let _ = cc;
        false
    }
}

#[cfg(not(feature = "vibrancy"))]
fn apply_native_vibrancy(_cc: &eframe::CreationContext<'_>, _enabled: bool) -> bool {
    false
}
