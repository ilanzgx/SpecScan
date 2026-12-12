use eframe::egui;
use egui_kittest::kittest::{NodeT, Queryable};
use egui_kittest::Harness;
use specscan::app::SpecScanApp;
use specscan::core::cpu::CpuBenchmark;
use specscan::core::gpu::{GpuPciId, GpuReading, GpuSpecifications};
use specscan::core::memory::MemoryTimings;
use specscan::core::telemetry::CpuCoreReading;
use specscan::hardware::cpu::CpuInfo;
use specscan::hardware::disks::{DiskInfo, PhysicalDiskInfo};
use specscan::hardware::gpu::GpuInfo;
use specscan::hardware::memory::{MemoryInfo, PhysicalMemorySlot};
use specscan::hardware::motherboard::{BiosInfo, MemorySlot, MotherboardInfo};
use specscan::hardware::network::{NetworkAdapterInfo, NetworkInfo};
use specscan::hardware::system::SystemInfo;
use specscan::hardware::{HardwareSnapshot, Section};
use specscan::ui::Tab;

fn sample_snapshot() -> HardwareSnapshot {
    let gpu_pci = GpuPciId {
        vendor: 0x10DE,
        device: 0x2704,
        subsystem: Some(0x12341043),
    };
    HardwareSnapshot {
        system: Section::Loaded(SystemInfo {
            os_name: "Windows".into(),
            os_version: "11".into(),
            kernel_version: "10.0.26100".into(),
            host_name: "TEST-PC".into(),
            cpu_arch: "x86_64".into(),
            uptime_seconds: 3661,
            boot_time_seconds: 1700000000,
        }),
        cpu: Section::Loaded(CpuInfo {
            name: "AMD Ryzen 7 5800X".into(),
            vendor: "AuthenticAMD".into(),
            brand: "AMD Ryzen 7 5800X".into(),
            physical_cores: 8,
            logical_cores: 16,
            base_frequency_mhz: 3800,
            max_frequency_mhz: 4700,
            cache_l1_kb: 512,
            cache_l2_kb: 4096,
            cache_l3_kb: 32768,
            family: "Family 25 - Model 33 - Stepping 0".into(),
            signature: None,
            revision: None,
            caches: Vec::new(),
            specifications: Default::default(),
            features: vec!["AVX".into(), "AVX2".into(), "AES".into()],
            socket_designation: "AM4".into(),
            voltage_v: Some(1.25),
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
        cpu_benchmark: None,
        gpus: Section::Loaded(vec![GpuInfo {
            name: "NVIDIA GeForce RTX 4080".into(),
            pci_id: Some(gpu_pci),
            specifications: GpuSpecifications {
                board_manufacturer: Some("ASUS"),
                code_name: Some("AD103"),
                process: Some("TSMC 4N"),
                revision: Some(0xA1),
                memory_type: Some("GDDR6X"),
                memory_bus_bits: Some(256),
            },
            manufacturer: "NVIDIA".into(),
            video_processor: "AD103".into(),
            driver_version: "32.0.15.6603".into(),
            driver_date: "2025-01-15".into(),
            adapter_ram_gb: 16.0,
            adapter_dac_type: "Integrated RAMDAC".into(),
            resolution: "2560x1440".into(),
            bits_per_pixel: 32,
            refresh_rate: 165,
            max_refresh_rate: 165,
            min_refresh_rate: 60,
            video_mode_description: "2560 x 1440 x 4294967296 colors".into(),
            benchmark: None,
        }]),
        memory: Section::Loaded(MemoryInfo {
            total_memory: 32 * 1024_u64.pow(3),
            used_memory: 12 * 1024_u64.pow(3),
            free_memory: 20 * 1024_u64.pow(3),
        }),
        physical_memory: Section::Loaded(vec![PhysicalMemorySlot {
            manufacturer: "Corsair".into(),
            part_number: "CMK32GX4M2E3200C16".into(),
            capacity_gb: 16.0,
            speed_mhz: 2133,
            configured_clock_speed_mhz: 3200,
            configured_voltage: 1.35,
            memory_type: "DDR4".into(),
            form_factor: "DIMM".into(),
        }]),
        disks: Section::Loaded(vec![DiskInfo {
            name: "OS".into(),
            mount_point: "C:\\".into(),
            kind: "SSD".into(),
            file_system: "NTFS".into(),
            total_bytes: 1000 * 1024_u64.pow(3),
            available_bytes: 550 * 1024_u64.pow(3),
            total_gb: 1000.0,
            used_gb: 450.0,
            available_gb: 550.0,
            usage_percent: 45.0,
            is_removable: false,
        }]),
        physical_disks: Section::Loaded(vec![PhysicalDiskInfo {
            device_id: r"\\.\PHYSICALDRIVE0".into(),
            model: "Samsung SSD 980 PRO 1TB".into(),
            serial_number: "S5GXNX0R000001".into(),
            size_gb: 931.5,
        }]),
        partition_links: Vec::new(),
        motherboard: Section::Loaded(MotherboardInfo {
            manufacturer: "ASUS".into(),
            product: "ROG STRIX B550-F".into(),
            version: "Rev 1.xx".into(),
            serial_number: "123456".into(),
            asset_tag: "Default".into(),
            bios: BiosInfo {
                vendor: "American Megatrends".into(),
                version: "3405".into(),
                release_date: "12/13/2023".into(),
            },
            populated_memory_channels: Some(1),
            memory_slots: vec![MemorySlot {
                slot_label: "DIMM_A2".into(),
                bank_label: "BANK 0".into(),
                manufacturer: "Corsair".into(),
                serial_number: "00000001".into(),
                part_number: "CMK32GX4M2E3200C16".into(),
                size_mb: 16384,
                speed_mhz: 3200,
                configured_speed_mts: Some(3200),
                memory_type: "MemoryTypeData { raw: 26, value: Ddr4 }".into(),
                form_factor: "FormFactorData { raw: 9, value: Dimm }".into(),
                configured_voltage: "1.35V".into(),
            }],
        }),
        network: Section::Loaded(vec![NetworkInfo {
            interface_name: "Ethernet".into(),
            received_bytes: 1024 * 1024 * 500,
            transmitted_bytes: 1024 * 1024 * 120,
            mac_address: "AA:BB:CC:DD:EE:FF".into(),
        }]),
        network_adapters: Section::Loaded(vec![NetworkAdapterInfo {
            name: "Intel(R) Ethernet Controller I225-V".into(),
            manufacturer: "Intel".into(),
            mac_address: "AA:BB:CC:DD:EE:FF".into(),
            speed_mbps: 2500.0,
            connection_id: "Ethernet".into(),
            adapter_type: "Ethernet 802.3".into(),
        }]),
        telemetry: specscan::core::telemetry::TelemetrySnapshot {
            gpu_adapters: vec![GpuReading {
                pci_id: gpu_pci,
                core_mhz: Some(2250.0),
                shader_soc_mhz: Some(2200.0),
                memory_mhz: Some(1400.0),
                memory_type: None,
                memory_vendor: None,
                memory_bus_bits: Some(256),
            }],
            ..Default::default()
        },
    }
}

#[test]
fn test_render_all_tabs_headless() {
    for tab in Tab::ALL {
        let mut app = SpecScanApp::from_snapshot_for_test(sample_snapshot());
        app.active_tab = tab;
        let mut configured = false;
        let mut harness = Harness::new_ui_state(
            move |ui, state: &mut SpecScanApp| {
                if !configured {
                    egui_extras::install_image_loaders(ui.ctx());
                    specscan::ui::theme::configure_theme(ui.ctx(), false);
                    configured = true;
                }
                state.render_ui(ui);
            },
            app,
        );
        harness.run();
        if tab == Tab::Gpu {
            for label in [
                "ASUS", "AD103", "2250 MHz", "2200 MHz", "1400 MHz", "GDDR6X", "256 bits",
            ] {
                harness.get_by_label(label);
            }
        }
        if tab == Tab::Memory {
            for label in [
                "Geral",
                "Temporizações",
                "DDR4",
                "1 canal populado",
                "~1600 MHz",
                "Latência CAS · CL",
                "Taxa de comando · CR",
            ] {
                harness.get_by_label(label);
            }
        }
        let inventory_labels: &[&str] = match tab {
            Tab::Disks => &[
                "Volumes",
                "OS",
                "45,0%",
                "Unidades físicas",
                "Samsung SSD 980 PRO 1TB",
            ],
            Tab::Motherboard => &[
                "ROG STRIX B550-F",
                "BIOS / UEFI",
                "3405",
                "Slots de memória",
            ],
            Tab::Network => &[
                "Tráfego por interface",
                "Total recebido",
                "Total enviado",
                "Adaptadores físicos",
                "2500 Mbps",
            ],
            _ => &[],
        };
        for &label in inventory_labels {
            harness.get_by_label(label);
        }
    }
}

#[test]
fn test_memory_controller_timings_fit_at_minimum_window_size() {
    let mut snapshot = sample_snapshot();
    snapshot.telemetry.memory_timings = Some(MemoryTimings {
        dram_mhz: 1333.3,
        dram_mhz_estimated: false,
        clock_ratio: (3, 40),
        cas: 16,
        trcd_read: 18,
        trcd_write: 16,
        trp: 18,
        tras: 36,
        trc: 54,
        command_rate: 1,
        gear_down: true,
    });
    let mut app = SpecScanApp::from_snapshot_for_test(snapshot);
    app.active_tab = Tab::Memory;
    let mut configured = false;
    let mut harness = Harness::builder().with_size([780.0, 540.0]).build_ui_state(
        move |ui, state: &mut SpecScanApp| {
            if !configured {
                egui_extras::install_image_loaders(ui.ctx());
                specscan::ui::theme::configure_theme(ui.ctx(), false);
                configured = true;
            }
            state.render_ui(ui);
        },
        app,
    );
    harness.run();

    for label in ["1333,3 MHz", "18 / 16", "3:40", "54 ciclos", "1T · GDM"] {
        let bounds = harness
            .get_by_label(label)
            .accesskit_node()
            .bounding_box()
            .expect("visible memory timing bounds");
        assert!(
            bounds.y1 <= 540.0,
            "{label} is below the window: {bounds:?}"
        );
    }
}

#[test]
fn test_gpu_clocks_are_only_used_for_an_unambiguous_adapter() {
    let mut snapshot = sample_snapshot();
    let Section::Loaded(gpus) = &mut snapshot.gpus else {
        panic!("test snapshot should contain a GPU");
    };
    let readings = &snapshot.telemetry.gpu_adapters;
    let mut another = gpus[0].clone();
    another.pci_id.as_mut().expect("PCI identity").subsystem = Some(0x12341462);
    gpus.push(another);
    assert_eq!(
        GpuReading::for_adapter(readings, &gpus[0], gpus).and_then(|reading| reading.core_mhz),
        Some(2250.0),
    );
    assert!(GpuReading::for_adapter(readings, &gpus[1], gpus).is_none());

    gpus[1].pci_id = gpus[0].pci_id;
    assert!(GpuReading::for_adapter(readings, &gpus[0], gpus).is_none());
}

#[test]
fn test_render_cpu_many_cores_at_minimum_and_default_sizes() {
    let mut snapshot = sample_snapshot();
    if let Section::Loaded(cpu) = &mut snapshot.cpu {
        cpu.physical_cores = 64;
        cpu.logical_cores = 128;
        cpu.brand = "AMD Ryzen 7 5800X 8-Core Processor".into();
    }
    snapshot.cpu_benchmark = Some(CpuBenchmark {
        exact_model: true,
        ranking: "42".into(),
        multi_score: "28,450".into(),
        single_score: "3,490".into(),
        release_date: "Nov 2020".into(),
        price: "$249.00".into(),
        socket: "SocketWithAnUnusuallyLongBoardSpecificDesignation".repeat(2),
        ..CpuBenchmark::default()
    });
    snapshot.telemetry.cpu_cores = (1..=64)
        .filter(|core| *core != 2)
        .map(|core| CpuCoreReading {
            package: "/cpu/0".into(),
            core,
            clock_mhz: Some(3500.0),
            bus_mhz: Some(100.0),
            multiplier: Some(35.0),
            multiplier_calculated: true,
        })
        .collect();
    for (width, height, cache_label, benchmark_label) in [
        (780.0, 540.0, "L3:", "Benchmark PassMark"),
        (1120.0, 860.0, "L3", "Preço de referência $249.00"),
    ] {
        let mut app = SpecScanApp::from_snapshot_for_test(snapshot.clone());
        app.active_tab = Tab::Cpu;
        let mut configured = false;
        let mut harness = Harness::builder()
            .with_size([width, height])
            .build_ui_state(
                move |ui, state: &mut SpecScanApp| {
                    if !configured {
                        egui_extras::install_image_loaders(ui.ctx());
                        specscan::ui::theme::configure_theme(ui.ctx(), false);
                        configured = true;
                    }
                    state.render_ui(ui);
                },
                app,
            );
        harness.run();
        for label in [cache_label, benchmark_label, "Recursos avançados"] {
            let node = harness.get_by_label(label);
            let bounds = node
                .accesskit_node()
                .bounding_box()
                .expect("visible label bounds");
            assert!(
                bounds.y1 <= f64::from(height),
                "{label} is below the window: {bounds:?}"
            );
        }
        let card_rect = |title| {
            let heading = harness
                .get_by_label(title)
                .accesskit_node()
                .bounding_box()
                .expect("visible card heading bounds");
            let point = egui::pos2(heading.x0 as f32 + 1.0, heading.y0 as f32 + 1.0);
            let card_bg = specscan::ui::theme::Palette::for_mode(false).card_bg;
            harness
                .output()
                .shapes
                .iter()
                .find_map(|shape| match &shape.shape {
                    egui::Shape::Rect(rect)
                        if rect.fill == card_bg && rect.rect.contains(point) =>
                    {
                        Some(rect.rect)
                    }
                    _ => None,
                })
                .expect("card background around heading")
        };
        let identification = card_rect("Identificação");
        let frequencies = card_rect("Frequências");
        assert!(
            identification.right() + 5.0 <= frequencies.left(),
            "CPU cards overlap at {width}×{height}: {identification:?} {frequencies:?}"
        );
        assert!(
            frequencies.right() <= width,
            "frequency card leaves the viewport"
        );

        let title = harness
            .get_by_label("AMD Ryzen 7 5800X")
            .accesskit_node()
            .bounding_box()
            .expect("visible processor title bounds");
        let title_center_y = title.y0.midpoint(title.y1) as f32;
        let icon = harness
            .output()
            .shapes
            .iter()
            .find_map(|shape| {
                let egui::Shape::Rect(rect) = &shape.shape else {
                    return None;
                };
                rect.brush.as_ref()?;
                let bounds = rect.rect;
                let gap = title.x0 as f32 - bounds.right();
                (bounds.width() >= 31.0
                    && (0.0..=32.0).contains(&gap)
                    && (bounds.center().y - title_center_y).abs() < 32.0)
                    .then_some(bounds)
            })
            .expect("processor icon to the left of the title");
        assert!(
            (icon.center().y - title_center_y).abs() <= 2.0,
            "processor icon and title have different vertical centers: {icon:?} {title:?}"
        );
    }
}

#[test]
fn test_render_loading_and_unavailable_states() {
    let loading_app = SpecScanApp::from_snapshot_for_test(HardwareSnapshot::default());
    let mut c1 = false;
    let mut h1 = Harness::new_ui_state(
        move |ui, state: &mut SpecScanApp| {
            if !c1 {
                egui_extras::install_image_loaders(ui.ctx());
                specscan::ui::theme::configure_theme(ui.ctx(), false);
                c1 = true;
            }
            state.render_ui(ui);
        },
        loading_app,
    );
    h1.run_steps(2);

    let mut unavailable = sample_snapshot();
    unavailable.cpu = Section::Unavailable("Falha simulada WMI".into());
    unavailable.gpus = Section::Unavailable("Falha simulada DXGI".into());
    let mut app = SpecScanApp::from_snapshot_for_test(unavailable);
    app.active_tab = Tab::Cpu;
    let mut c2 = false;
    let mut h2 = Harness::new_ui_state(
        move |ui, state: &mut SpecScanApp| {
            if !c2 {
                egui_extras::install_image_loaders(ui.ctx());
                specscan::ui::theme::configure_theme(ui.ctx(), false);
                c2 = true;
            }
            state.render_ui(ui);
        },
        app,
    );
    h2.run();
}
