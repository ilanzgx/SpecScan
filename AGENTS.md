# AGENTS.md

## Overview
SpecScan is a native desktop hardware inspection and live telemetry tool built with `eframe` (Egui + Glow).

## Language & Code Conventions
- **Code & comments**: Strictly in **English** (identifiers, logs, docstrings, comments, tests, commit messages).
- **UI copy**: User-facing interface labels and messages are in **Brazilian Portuguese (pt-BR)**.
- **Comments**: Avoid obvious or redundant comments. Only comment non-obvious invariants, protocol encodings (e.g., SMBIOS/WMI bitmasks), or platform workarounds.

## Architecture
- `src/main.rs`: Entry point, file logger (`%LOCALAPPDATA%\SpecScan\specscan.log`), panic hook, `eframe::run_native` setup, and optional `window-vibrancy` (`vibrancy` feature) with opaque fallback.
- `src/app.rs`: Root `SpecScanApp` (`eframe::App`), mpsc channels for hardware/updater/export events, background task wakeups, viewport commands, and pause-on-minimize handling.
- `src/core/`: Inventory models, hardware snapshots, section states, and the provider contract. `telemetry.rs` owns sensor history, status, extrema, and fan state. Core depends only on data types and has no platform or UI dependencies.
- `src/format.rs`: Shared presentation formatting, including the RAM summary used by the dashboard and PNG export.
- `src/hardware/`:
  - `mod.rs`: Real provider and per-section error isolation via `catch_unwind`.
  - `worker.rs`: Background thread that starts sensor sessions in parallel with the initial WMI/SMBIOS snapshot, then runs a 1s live polling loop (paused when minimized).
  - `wmi_win.rs` / `dxgi_win.rs`: Native Windows WMI (`wmi::WMIConnection::new()`) and 64-bit DXGI VRAM (`DedicatedVideoMemory`).
  - `cpu.rs`, `gpu.rs`, `memory.rs`, `disks.rs`, `motherboard.rs`, `network.rs`, `system.rs`: Individual collectors and streaming CSV benchmark lookups (`resources/cpus.csv`, `resources/gpus.csv`).
  - `sensors/`:
    - `collector.rs`: Persistent live sensor sessions, sampling order, and telemetry updates.
    - `pdh_win.rs`: Persistent Windows PDH query (`PdhAddEnglishCounterW`) for CPU `% Processor Time`, GPU max-engine utilization, and GPU dedicated/shared VRAM.
    - `amd_adl.rs` / `nvidia_nvml.rs`: Dynamic FFI (`libloading`) against `atiadlxx.dll` (ADL2 PMLog) and `nvml.dll` for user-mode GPU temperature, clocks, voltage, power, and fan RPM.
    - `power_win.rs`: `GetSystemPowerStatus` for battery status and WMI thermal zone fallback.
    - `lhm_helper.rs` / `lhm_wmi.rs`: Kernel-level sensor bridge for CPU temperature/power/Vcore/real boost clock, motherboard temperatures, and Super I/O fan RPM.
- `helper/specscan-sensors/`: C#/.NET helper wrapping `LibreHardwareMonitorLib`.
  - Runs in `--stream` mode, emitting one NDJSON line per second over `stdout` (zero disk writes during polling).
  - Spawned automatically in parallel by `worker.rs` when `SpecScan` runs elevated, bound to a Windows Job Object (`JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE`) so it terminates immediately if `SpecScan` exits or crashes.
  - Why it exists: Windows does not expose AMD/Intel CPU die temperatures or motherboard Super I/O fan tachometers in user-mode; reading them requires a signed kernel driver (LibreHardwareMonitor uses PawnIO/WinRing0).
  - Packaging trade-off: `build.rs` embeds a `requireAdministrator` manifest in `release` builds and optionally gzip-compresses `helper/specscan-sensors/publish/specscan-sensors.exe` into the main binary (`cfg(specscan_embedded_helper)`), extracting it to `%LOCALAPPDATA%\SpecScan\bin\` on first run. A `.NET 9` self-contained single-file publish adds ~33 MiB (binary grows from ~10 MiB to ~43 MiB); targeting `.NET Framework 4.7.2/4.8` (pre-installed on Windows 10/11) or IL trimming can drastically reduce this overhead.
- `src/ui/`: Theme (`Outfit` static fonts), reusable widgets (`glass_card`, `sparkline`, `donut_chart`, `usage_bar`, `badge`), sidebar, and views (`src/ui/views/`, starting with the unified live overview dashboard in `system.rs` and its fan and sensor controls in `system/sensors.rs`).
- `src/export/summary_card.rs`: Opens native `rfd` save dialog first, then builds an SVG summary card and rasterizes it at 2x scale via `resvg` (sharing the exact `resvg` version used by `egui_extras`).
- `src/updater.rs`: GitHub Releases auto-updater with 24h check throttle, opt-out, SHA-256 verification (`SHA256SUMS.txt`), optional `minisign-verify`, and `self-replace`.

## Dependency Hygiene
- Keep `resvg` aligned with `egui_extras` and `windows` aligned with `wmi` to avoid duplicate crate versions (`cargo tree -d`).
- Do not add `egui` directly; use `eframe::egui`.
- Keep `eframe` with `default-features = false` and `glow` (avoid pulling `wgpu` by default).

## Gotchas

### Why there is C#/.NET code (`helper/specscan-sensors/`) in a Rust app
- **The Windows kernel boundary**: Windows provides no public user-mode API for AMD/Intel CPU die temperatures (`Tctl`/`Tdie`/DTS), real per-core boost clocks/Vcore, or motherboard Super I/O fan tachometers and VRM/chipset temperatures. Reading them requires Ring-0 access through a Microsoft-signed kernel driver (Windows 10/11 Driver Signature Enforcement blocks unsigned `.sys` drivers).
- **Why `LibreHardwareMonitorLib` instead of pure Rust**: Writing a custom signed kernel driver (like HWMonitor's `cpuz.sys`) requires an EV Code Signing certificate plus WHQL attestation. Calling an existing signed driver like `PawnIO` directly from Rust is feasible, but would require reimplementing ~50k lines of hardware-specific register/SMU/Super I/O tables (Nuvoton, ITE, Fintek, ASUS EC, Intel/AMD quirks) that `LibreHardwareMonitorLib` already maintains.
- **Advantages**:
  - Broad, battle-tested motherboard/CPU sensor coverage out of the box.
  - Process isolation: a sensor/driver hiccup in the helper cannot crash the Rust UI.
  - Zero disk I/O during polling (`--stream` emits NDJSON over `stdout`) and zero zombie processes (bound to a Windows Job Object with `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE`).
- **Trade-offs**:
  - **Binary size**: Publishing the helper as `.NET 9` self-contained single-file adds ~33 MiB (growing `specscan.exe` from ~10 MiB to ~43 MiB). Targeting `.NET Framework 4.7.2/4.8` (pre-installed on Windows 10/11) or enabling IL trimming can reduce this overhead to ~1.5 MiB while keeping zero user-side runtime installs.
  - **UAC prompt**: Release builds embed a `requireAdministrator` manifest so the elevated helper starts automatically in parallel on launch (same UX as HWMonitor/CPU-Z) without extra clicks.
  - **Build toolchain**: Release builds require both Rust and the `.NET SDK` (`release.yml`).

### Build, Platform, and UI Gotchas
- **Dev vs. Release elevation (`build.rs`)**: `requireAdministrator` is only embedded when `PROFILE == "release"` so `cargo run` and `cargo test` work in non-elevated terminals. In dev, either run from an elevated terminal or click *"Reiniciar como Admin"* in the UI.
- **Windows file locks on rebuild**: If `specscan.exe` is still open, `cargo build` / `cargo test` will fail with `Access is denied (os error 5)`. Close the app before rebuilding.
- **32-bit VRAM cap in WMI**: `Win32_VideoController.AdapterRAM` is `uint32` and truncates at ~4 GiB. Always prefer 64-bit DXGI `DedicatedVideoMemory` (`dxgi_win.rs`).
- **`eframe 0.37` / `egui 0.37` specifics**:
  - `eframe::App` implements `ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame)` (not `update`), and `Panel::left` / `CentralPanel` take `ui` via `.show(ui, ...)`.
  - `egui::Visuals::dark()` defaults `widgets.hovered.expansion = 1.0`, causing visible button jitter on hover; keep `expansion = 0.0` in `theme.rs`.
  - Prefer `ui.columns(n, ...)` over unconstrained `egui::Grid` for equal-width cards, and use `TextWrapMode::Extend` on badges inside `horizontal_wrapped` to prevent vertical letter wrapping.
  - Use static `Outfit` TTFs (`Regular`, `SemiBold`, `Bold`); `egui` and `ab_glyph` do not interpolate variable-font `wght` axes.
- **External benchmark CSVs**: `resources/cpus.csv` and `resources/gpus.csv` are read in streaming mode from `<exe_dir>/resources/` or `./resources/`; if absent, benchmark cards are simply omitted.
- **Font glyph coverage (`Outfit`)**: `Outfit` lacks Unicode box-drawing characters (e.g., `━`, `╌`), which panic in `epaint` (`No glyph`). Draw legend swatches, edit pencils, and fan icons with `egui::Painter` instead of special Unicode symbols.
- **Fan animation & repaint discipline (`src/ui/fan_icon.rs`)**: At 30 fps, a 5-blade symmetric fan aliases at `3.0 rev/s`; keep `MAX_VISUAL_REV_PER_SEC <= 2.7`. Only call `ctx.request_repaint_after(33ms)` when `animations_enabled`, window is not minimized, `Tab::System` is active, and a fan is moving (or during initial loading).
- **Theme variant (`src/ui/theme.rs`)**: `ACTIVE_VARIANT` toggles between `ThemeVariant::Sober` (default single-accent blue + neutral titles) and `ThemeVariant::MultiAccent`. Keep `TEXT_MUTED`/`TEXT_SECONDARY` at WCAG AA contrast (`>= 4.5:1`) against `card_bg`.
- **No PSU brand/model via WMI**: `Win32_PowerSupply` is an invalid WMI class and `CIM_PowerSupply` returns 0 instances on consumer desktops; standard ATX PSUs have no data bus to the OS.

## Verification Commands
```bash
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
cargo build --release
dotnet build helper/specscan-sensors/SpecScan.Sensors.csproj -c Release
```
