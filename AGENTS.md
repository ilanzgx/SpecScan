# AGENTS.md

## Overview
SpecScan is a native desktop hardware inspection tool built with `eframe` (Egui + Glow).

## Language & Code Conventions
- **Code & comments**: Strictly in **English** (identifiers, logs, docstrings, comments, tests, commit messages).
- **UI copy**: User-facing interface labels and messages are in **Brazilian Portuguese (pt-BR)**.
- **Comments**: Avoid obvious or redundant comments. Only comment non-obvious invariants, protocol encodings (e.g., SMBIOS/WMI bitmasks), or platform workarounds.

## Architecture
- `src/main.rs`: Entry point, file logger (`%LOCALAPPDATA%\SpecScan\specscan.log`), panic hook, `eframe::run_native` setup, and optional `window-vibrancy` (`vibrancy` feature) with opaque fallback.
- `src/app.rs`: Root `SpecScanApp` (`eframe::App`), mpsc channels for hardware/updater/export events, and pause-on-minimize handling.
- `src/hardware/`:
  - `mod.rs`: `Section<T>` (`Loading | Loaded | Unavailable`) error isolation via `catch_unwind` and `HardwareProvider` trait for mocking.
  - `worker.rs`: Background thread for initial snapshot + 2s live polling (`sysinfo`).
  - `wmi_win.rs` / `dxgi_win.rs`: Native Windows WMI (`wmi::WMIConnection::new()`) and 64-bit DXGI VRAM (`DedicatedVideoMemory`).
  - `cpu.rs`, `gpu.rs`, `memory.rs`, `disks.rs`, `motherboard.rs`, `network.rs`, `system.rs`: Individual collectors and streaming CSV benchmark lookups (`resources/cpus.csv`, `resources/gpus.csv`).
- `src/ui/`: Theme (`Outfit` static fonts), reusable widgets, sidebar, and 7 views (`src/ui/views/`).
- `src/export/summary_card.rs`: Opens native `rfd` save dialog first, then builds an SVG summary card and rasterizes it at 2x scale via `resvg` (sharing the exact `resvg` version used by `egui_extras`).
- `src/updater.rs`: GitHub Releases auto-updater with 24h check throttle, opt-out, SHA-256 verification (`SHA256SUMS.txt`), optional `minisign-verify`, and `self-replace`.

## Dependency Hygiene
- Keep `resvg` aligned with `egui_extras` and `windows` aligned with `wmi` to avoid duplicate crate versions (`cargo tree -d`).
- Do not add `egui` directly; use `eframe::egui`.
- Keep `eframe` with `default-features = false` and `glow` (avoid pulling `wgpu` by default).

## Verification Commands
```bash
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
cargo build --release
```
