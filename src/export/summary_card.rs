use std::path::PathBuf;
use std::sync::mpsc::Sender;

use resvg::{tiny_skia, usvg};

use crate::core::{HardwareSnapshot, Section};
use crate::format::format_summary_memory;
use crate::format::parse_smbios_value;

pub enum ExportEvent {
    Cancelled,
    Saved(PathBuf),
    Failed(String),
}

pub fn spawn_export_summary(
    notify: impl Fn() + Send + 'static,
    snapshot: HardwareSnapshot,
    tx: Sender<ExportEvent>,
) {
    std::thread::Builder::new()
        .name("specscan-export".to_string())
        .spawn(move || {
            let today = chrono::Local::now().format("%Y-%m-%d");
            let default_name = format!("SpecScan-{today}.png");

            let mut dialog = rfd::FileDialog::new()
                .add_filter("Imagem PNG", &["png"])
                .set_file_name(default_name);
            if let Some(downloads) = dirs::download_dir().filter(|path| path.is_dir()) {
                dialog = dialog.set_directory(downloads);
            }

            let Some(path) = dialog.save_file() else {
                let _ = tx.send(ExportEvent::Cancelled);
                notify();
                return;
            };

            match render_summary_png(&snapshot, env!("CARGO_PKG_VERSION")) {
                Ok(png_bytes) => match std::fs::write(&path, png_bytes) {
                    Ok(()) => {
                        let _ = tx.send(ExportEvent::Saved(path));
                    }
                    Err(e) => {
                        let _ =
                            tx.send(ExportEvent::Failed(format!("Erro ao salvar arquivo: {e}")));
                    }
                },
                Err(e) => {
                    let _ = tx.send(ExportEvent::Failed(e));
                }
            }
            notify();
        })
        .expect("Falha ao criar thread de exportação PNG");
}

pub fn render_summary_png(
    snapshot: &HardwareSnapshot,
    app_version: &str,
) -> Result<Vec<u8>, String> {
    let (svg_str, width, height) = build_summary_svg(snapshot, app_version);

    let mut fontdb = usvg::fontdb::Database::new();
    fontdb.load_font_data(include_bytes!("../../assets/fonts/Outfit-Regular.ttf").to_vec());
    fontdb.load_font_data(include_bytes!("../../assets/fonts/Outfit-SemiBold.ttf").to_vec());
    fontdb.load_font_data(include_bytes!("../../assets/fonts/Outfit-Bold.ttf").to_vec());

    let opt = usvg::Options {
        font_family: "Outfit".to_string(),
        fontdb: std::sync::Arc::new(fontdb),
        ..Default::default()
    };

    let tree = usvg::Tree::from_str(&svg_str, &opt)
        .map_err(|e| format!("Falha ao analisar SVG de resumo: {e}"))?;

    let scale = 2.0f32;
    let px_w = (width as f32 * scale).ceil() as u32;
    let px_h = (height as f32 * scale).ceil() as u32;

    let mut pixmap = tiny_skia::Pixmap::new(px_w, px_h)
        .ok_or_else(|| "Falha ao alocar Pixmap para PNG".to_string())?;

    resvg::render(
        &tree,
        tiny_skia::Transform::from_scale(scale, scale),
        &mut pixmap.as_mut(),
    );

    pixmap
        .encode_png()
        .map_err(|e| format!("Falha ao codificar PNG: {e}"))
}

fn xml_escape(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for c in input.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            _ => out.push(c),
        }
    }
    out
}

fn truncate_chars(input: &str, max_chars: usize) -> String {
    if input.chars().count() <= max_chars {
        input.to_string()
    } else {
        let mut s: String = input.chars().take(max_chars.saturating_sub(1)).collect();
        s.push('…');
        s
    }
}

fn build_summary_svg(snapshot: &HardwareSnapshot, app_version: &str) -> (String, u32, u32) {
    let width: u32 = 680;
    let pad_x = 36;
    let mut y = 52;
    let mut body = String::new();

    body.push_str(&format!(
        r##"<text x="{pad_x}" y="{y}" font-family="Outfit" font-weight="700" font-size="22" fill="#f1f5f9">Resumo da configuração</text>"##
    ));
    y += 18;
    body.push_str(&format!(
        r##"<line x1="{pad_x}" y1="{y}" x2="{}" y2="{y}" stroke="rgba(255,255,255,0.12)" stroke-width="1"/>"##,
        width - pad_x as u32
    ));
    y += 30;

    let push_section = |body: &mut String,
                        y: &mut i32,
                        title: &str,
                        primary: &str,
                        details: &[String]| {
        body.push_str(&format!(
            r##"<text x="{pad_x}" y="{}" font-family="Outfit" font-weight="700" font-size="14" fill="#93c5fd">{}</text>"##,
            *y,
            xml_escape(title)
        ));
        *y += 22;
        let primary_safe = xml_escape(&truncate_chars(primary, 78));
        body.push_str(&format!(
            r##"<text x="{pad_x}" y="{}" font-family="Outfit" font-weight="400" font-size="14" fill="#f8fafc">{primary_safe}</text>"##,
            *y
        ));
        *y += 20;
        for d in details {
            let d_safe = xml_escape(&truncate_chars(d, 86));
            body.push_str(&format!(
                r##"<text x="{}" y="{}" font-family="Outfit" font-weight="400" font-size="12" fill="#94a3b8">{d_safe}</text>"##,
                pad_x + 14,
                *y
            ));
            *y += 18;
        }
        *y += 12;
    };

    let sys_text = match &snapshot.system {
        Section::Loaded(s) => format!("{} {} {}", s.os_name, s.os_version, s.cpu_arch),
        _ => "Indisponível".to_string(),
    };
    push_section(&mut body, &mut y, "Sistema", &sys_text, &[]);

    let mobo_text = match &snapshot.motherboard {
        Section::Loaded(m) => format!("{} {}", m.manufacturer, m.product),
        _ => "Indisponível".to_string(),
    };
    push_section(&mut body, &mut y, "Placa-Mãe", &mobo_text, &[]);

    let mut cpu_details = Vec::new();
    let cpu_text = match &snapshot.cpu {
        Section::Loaded(c) => {
            if let Some(b) = &snapshot.cpu_benchmark {
                if !b.multi_score.is_empty() {
                    cpu_details.push(format!(
                        "PassMark: {} (Multi) / {} (Single)  •  Ranking #{}",
                        b.multi_score, b.single_score, b.ranking
                    ));
                }
            }
            c.brand.clone()
        }
        _ => "Indisponível".to_string(),
    };
    push_section(&mut body, &mut y, "CPU", &cpu_text, &cpu_details);

    let mut gpu_details = Vec::new();
    let gpu_text = match &snapshot.gpus {
        Section::Loaded(gpus) if !gpus.is_empty() => {
            let g = &gpus[0];
            if let Some(b) = &g.benchmark {
                if !b.g3d_score.is_empty() {
                    gpu_details.push(format!(
                        "PassMark: {} (G3D) / {} (G2D)  •  Ranking #{}",
                        b.g3d_score, b.g2d_score, b.ranking
                    ));
                }
            }
            format!("{} ({:.1} GB VRAM)", g.name, g.adapter_ram_gb)
        }
        _ => "Indisponível".to_string(),
    };
    push_section(&mut body, &mut y, "GPU", &gpu_text, &gpu_details);

    let mut mem_details = Vec::new();
    if let Section::Loaded(mobo) = &snapshot.motherboard {
        for (i, slot) in mobo.memory_slots.iter().enumerate() {
            let label = if slot.slot_label.is_empty() {
                format!("Slot {}", i + 1)
            } else {
                slot.slot_label.clone()
            };
            if slot.size_mb == 0 {
                mem_details.push(format!("{label}: (Vazio)"));
            } else {
                let gb = (slot.size_mb as f64 / 1024.0).round() as u64;
                let mt = parse_smbios_value(&slot.memory_type);
                let spd = if slot.speed_mhz > 0 {
                    format!(" {}MHz", slot.speed_mhz)
                } else {
                    String::new()
                };
                mem_details.push(format!("{label}: {gb}GB {mt}{spd}"));
            }
        }
    }
    push_section(
        &mut body,
        &mut y,
        "Memória",
        &format_summary_memory(snapshot),
        &mem_details,
    );

    let mut disk_details = Vec::new();
    let disk_text = match &snapshot.physical_disks {
        Section::Loaded(disks) => {
            for d in disks {
                disk_details.push(format!("• {} — {:.1} GB", d.model, d.size_gb));
            }
            format!("{} disco(s)", disks.len())
        }
        _ => "Indisponível".to_string(),
    };
    push_section(
        &mut body,
        &mut y,
        "Armazenamento",
        &disk_text,
        &disk_details,
    );

    let height = (y + 36).max(320) as u32;
    let wm_y = height - 16;
    let wm_x = width - 28;

    let svg = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="{height}" viewBox="0 0 {width} {height}">
  <rect width="{width}" height="{height}" fill="#0f172a"/>
  <rect x="16" y="16" width="{}" height="{}" rx="14" fill="rgba(255,255,255,0.05)" stroke="rgba(255,255,255,0.12)" stroke-width="1"/>
  {body}
  <text x="{wm_x}" y="{wm_y}" text-anchor="end" font-family="Outfit" font-weight="600" font-size="11" fill="rgba(255,255,255,0.4)">SpecScan v{}</text>
</svg>"##,
        width - 32,
        height - 32,
        xml_escape(app_version)
    );

    (svg, width, height)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::cpu::CpuInfo;
    use crate::core::system::SystemInfo;

    #[test]
    fn test_render_summary_png_with_extreme_strings() {
        let snap = HardwareSnapshot {
            system: Section::Loaded(SystemInfo {
                os_name: "Windows <11> & \"Pro\"".to_string(),
                os_version: "24H2".to_string(),
                kernel_version: "10.0".to_string(),
                host_name: "WORKSTATION".to_string(),
                cpu_arch: "x86_64".to_string(),
                uptime_seconds: 3600,
                boot_time_seconds: 0,
            }),
            cpu: Section::Loaded(CpuInfo {
                name: "cpu0".to_string(),
                vendor: "AuthenticAMD".to_string(),
                brand: "A".repeat(140) + " <script>&\"test\"</script>",
                physical_cores: 8,
                logical_cores: 16,
                base_frequency_mhz: 3800,
                max_frequency_mhz: 4700,
                cache_l1_kb: 512,
                cache_l2_kb: 4096,
                cache_l3_kb: 32768,
                family: "Family 25".to_string(),
                signature: None,
                revision: None,
                caches: Vec::new(),
                specifications: Default::default(),
                features: vec!["AVX2".to_string()],
                socket_designation: "AM4".to_string(),
                voltage_v: Some(1.2),
                current_clock_mhz: 3800,
                has_htt: true,
                max_logical_processor_ids: 16,
                has_vmx: false,
                has_svm: true,
                has_64bit_mode: true,
                has_execute_disable: true,
                has_1gib_pages: true,
                has_rdtscp: true,
                has_invariant_tsc: true,
                pmu_version: 0,
                pmu_counters: 0,
                pmu_counter_width: 0,
                has_dts: false,
                has_turbo_boost: true,
                has_hwp: false,
                has_hdc: false,
                thermal_thresholds: 0,
                has_pln: false,
            }),
            gpus: Section::Unavailable("Sem DXGI".to_string()),
            ..Default::default()
        };

        let png = render_summary_png(&snap, "0.3.0").expect("PNG deve ser gerado");
        assert!(png.starts_with(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]));
        assert!(png.len() > 1000);
    }
}
