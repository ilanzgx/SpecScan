# SpecScan

A native Rust and egui desktop application for inspecting and sharing hardware information, with a .NET helper for Windows sensors.

## Features

- **Deep CPU & Motherboard Inspection**: Architecture, cache hierarchy, instruction flags (`CPUID`), SMBIOS/UEFI details, and DIMM slot layout.
- **GPU & Storage**: Accurate 64-bit VRAM reporting (DXGI), driver metadata, physical drives, and logical partitions.
- **Live Telemetry**: Real-time memory usage, network traffic, uptime, and clock updates (paused automatically when minimized).
- **Shareable Summary Card**: Export a crisp 2x PNG snapshot of your system specs.
- **Built-in Auto-Updater**: Checks GitHub Releases with SHA-256 verification and in-place binary replacement.

## Getting Started

```bash
cargo run --release
```

## Development

```bash
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
cargo build --release
```
