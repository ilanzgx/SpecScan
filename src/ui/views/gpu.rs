use eframe::egui::{self, RichText};

use crate::core::gpu::{GpuBenchmark, GpuInfo, GpuReading};
use crate::core::Section;
use crate::ui::theme::{self, Palette};
use crate::ui::widgets::{
    bold_text, glass_card, metric_tile, page_title, section_unavailable, semibold_text, CARD_GAP,
    GAP_AFTER_PAGE_HEADING,
};
use crate::ui::Tab;

const UNAVAILABLE: &str = "Indisponível";

pub fn render(
    ui: &mut egui::Ui,
    palette: Palette,
    gpus_section: &Section<Vec<GpuInfo>>,
    readings: &[GpuReading],
) {
    let gpus = match gpus_section {
        Section::Loading => {
            page_title(ui, "Placa de vídeo");
            ui.label(RichText::new("Carregando GPUs…").color(theme::TEXT_MUTED));
            return;
        }
        Section::Unavailable(err) => {
            page_title(ui, "Placa de vídeo");
            section_unavailable(ui, palette, "GPU", err);
            return;
        }
        Section::Loaded(list) if list.is_empty() => {
            page_title(ui, "Placa de vídeo");
            ui.label(RichText::new("Nenhuma GPU encontrada.").color(theme::TEXT_MUTED));
            return;
        }
        Section::Loaded(list) => list,
    };

    let id = ui.make_persistent_id("gpu_adapter");
    let mut selected = ui
        .data(|data| data.get_temp::<usize>(id))
        .unwrap_or_default()
        .min(gpus.len() - 1);
    if gpus.len() > 1 {
        egui::ComboBox::from_id_salt(id)
            .width(ui.available_width().min(380.0))
            .selected_text(format!("GPU {} · {}", selected + 1, gpus[selected].name))
            .show_ui(ui, |ui| {
                for (index, gpu) in gpus.iter().enumerate() {
                    ui.selectable_value(
                        &mut selected,
                        index,
                        format!("GPU {} · {}", index + 1, gpu.name),
                    );
                }
            });
        ui.data_mut(|data| data.insert_temp(id, selected));
        ui.add_space(8.0);
    }

    let gpu = &gpus[selected];
    let reading = GpuReading::for_adapter(readings, gpu, gpus);
    let tall = ui.ctx().content_rect().height() >= 740.0;
    let icon_size = if tall { 42.0 } else { 32.0 };
    ui.allocate_ui_with_layout(
        egui::vec2(ui.available_width(), icon_size),
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| {
            ui.add(
                egui::Image::new(Tab::Gpu.icon_source())
                    .fit_to_exact_size(egui::vec2(icon_size, icon_size))
                    .tint(theme::card_icon_color(theme::ACCENT_GPU)),
            );
            ui.add_space(4.0);
            ui.add(
                egui::Label::new(
                    bold_text(&gpu.name, if tall { 30.0 } else { 23.0 }).color(theme::TEXT_PRIMARY),
                )
                .wrap(),
            );
        },
    );

    ui.add_space(GAP_AFTER_PAGE_HEADING);
    render_clocks(ui, palette, reading);
    ui.add_space(CARD_GAP);

    if ui.available_width() >= 480.0 {
        ui.columns(2, |columns| {
            render_identification(&mut columns[0], palette, gpu);
            render_memory(&mut columns[1], palette, gpu, reading);
        });
    } else {
        render_identification(ui, palette, gpu);
        ui.add_space(CARD_GAP);
        render_memory(ui, palette, gpu, reading);
    }

    ui.add_space(CARD_GAP);
    glass_card(ui, palette, None, |ui| {
        if let Some(benchmark) = gpu
            .benchmark
            .as_ref()
            .filter(|b| known(&b.ranking).is_some())
        {
            egui::CollapsingHeader::new(semibold_text("Benchmark PassMark", 15.0))
                .show(ui, |ui| render_benchmark(ui, benchmark));
        }
        egui::CollapsingHeader::new(semibold_text("Driver e vídeo", 15.0))
            .show(ui, |ui| render_driver(ui, gpu));
    });
}

fn render_clocks(ui: &mut egui::Ui, palette: Palette, reading: Option<&GpuReading>) {
    glass_card(ui, palette, None, |ui| {
        section_title(ui, "Clocks em tempo real");
        let clocks = [
            ("Núcleo gráfico (GFX)", reading.and_then(|r| r.core_mhz)),
            ("Shader / SoC", reading.and_then(|r| r.shader_soc_mhz)),
            ("Memória", reading.and_then(|r| r.memory_mhz)),
        ];
        ui.columns(3, |columns| {
            for (column, (label, clock)) in columns.iter_mut().zip(clocks) {
                metric_tile(
                    column,
                    label,
                    &clock.map_or_else(|| UNAVAILABLE.to_owned(), |mhz| format!("{mhz:.0} MHz")),
                );
            }
        });
    });
}

fn render_identification(ui: &mut egui::Ui, palette: Palette, gpu: &GpuInfo) {
    glass_card(ui, palette, None, |ui| {
        section_title(ui, "Identificação");
        let spec = &gpu.specifications;
        let board_id = gpu
            .pci_id
            .and_then(|pci| pci.subsystem)
            .map(|id| format!("PCI {:04X}", id as u16));
        property(
            ui,
            "Fabricante da placa",
            spec.board_manufacturer.or(board_id.as_deref()),
        );
        property(ui, "Fabricante do chip", known(&gpu.manufacturer));
        property(ui, "Nome de código", spec.code_name);
        property(ui, "Tecnologia", spec.process);
        let revision = spec.revision.map(|revision| format!("{revision:02X}h"));
        property(ui, "Revisão PCI", revision.as_deref());
    });
}

fn render_memory(ui: &mut egui::Ui, palette: Palette, gpu: &GpuInfo, reading: Option<&GpuReading>) {
    glass_card(ui, palette, None, |ui| {
        section_title(ui, "Memória gráfica");
        let capacity = (gpu.adapter_ram_gb.is_finite() && gpu.adapter_ram_gb > 0.0)
            .then(|| format!("{:.2} GB", gpu.adapter_ram_gb));
        property(ui, "Capacidade dedicada", capacity.as_deref());
        property(
            ui,
            "Tipo",
            reading
                .and_then(|r| r.memory_type.as_deref())
                .or(gpu.specifications.memory_type),
        );
        property(
            ui,
            "Fabricante da memória",
            reading.and_then(|r| r.memory_vendor),
        );
        let bus = reading
            .and_then(|r| r.memory_bus_bits)
            .or(gpu.specifications.memory_bus_bits)
            .map(|bits| format!("{bits} bits"));
        property(ui, "Largura do barramento", bus.as_deref());
    });
}

fn render_benchmark(ui: &mut egui::Ui, benchmark: &GpuBenchmark) {
    property(ui, "Posição global", known(&benchmark.ranking));
    property(ui, "Pontuação 3D", known(&benchmark.g3d_score));
    property(ui, "Pontuação 2D", known(&benchmark.g2d_score));
    property(ui, "Lançamento", known(&benchmark.release_date));
    property(ui, "Preço de referência", known(&benchmark.price));
    if benchmark.exact_model {
        property(
            ui,
            "Clock de referência (GFX)",
            known(&benchmark.core_clock),
        );
        property(
            ui,
            "Clock de referência (memória)",
            known(&benchmark.memory_clock),
        );
        let tdp = known(&benchmark.tdp).map(|watts| format!("{watts} W"));
        property(ui, "TDP", tdp.as_deref());
    } else {
        ui.label(
            RichText::new("Resultado de um modelo aproximado do catálogo.")
                .color(theme::TEXT_MUTED),
        );
    }
}

fn render_driver(ui: &mut egui::Ui, gpu: &GpuInfo) {
    property(ui, "Versão do driver", known(&gpu.driver_version));
    property(ui, "Data do driver", known(&gpu.driver_date));
    property(
        ui,
        "Processador de vídeo (WMI)",
        known(&gpu.video_processor),
    );
    property(ui, "DAC", known(&gpu.adapter_dac_type));
    property(ui, "Resolução", known(&gpu.resolution));
    property(ui, "Modo de vídeo", known(&gpu.video_mode_description));
    let frequency = (gpu.refresh_rate > 0).then(|| format!("{} Hz", gpu.refresh_rate));
    property(ui, "Taxa de atualização", frequency.as_deref());
    let refresh_range = (gpu.min_refresh_rate > 0 && gpu.max_refresh_rate >= gpu.min_refresh_rate)
        .then(|| format!("{}–{} Hz", gpu.min_refresh_rate, gpu.max_refresh_rate));
    property(ui, "Faixa de atualização", refresh_range.as_deref());
    let depth = (gpu.bits_per_pixel > 0).then(|| format!("{} bpp", gpu.bits_per_pixel));
    property(ui, "Profundidade de cor", depth.as_deref());
}

fn section_title(ui: &mut egui::Ui, name: &str) {
    ui.label(semibold_text(name, 17.0).color(theme::TEXT_PRIMARY));
    ui.add_space(5.0);
}

fn property(ui: &mut egui::Ui, label: &str, value: Option<&str>) {
    ui.horizontal(|ui| {
        let label = RichText::new(format!("{label}:"))
            .size(13.5)
            .color(theme::TEXT_SECONDARY);
        ui.add(egui::Label::new(label).truncate());
        let value = semibold_text(value.unwrap_or(UNAVAILABLE), 13.5).color(theme::TEXT_PRIMARY);
        ui.add(egui::Label::new(value).truncate());
    });
}

fn known(value: &str) -> Option<&str> {
    let value = value.trim();
    (!value.is_empty()
        && !["Unknown", "NA", "N/A"]
            .iter()
            .any(|unknown| value.eq_ignore_ascii_case(unknown)))
    .then_some(value)
}
