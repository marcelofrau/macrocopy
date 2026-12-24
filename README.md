<p align="center">
  <img src="assets/branding/social-preview.png" alt="Macrocopy — Blazing-Fast Native File Copy & One-Way Sync" width="100%" />
</p>

<h1 align="center">Macrocopy</h1>

<p align="center">
  <strong>Precision file transfer, refined.</strong><br/>
  Portable, cross-platform file copy, move, and one-way sync manager built with Rust and GPUI.
</p>

<p align="center">
  <a href="https://github.com/marcelofrau/macrocopy/actions/workflows/ci.yml">
    <img alt="CI Status" src="https://img.shields.io/github/actions/workflow/status/marcelofrau/macrocopy/ci.yml?branch=main&style=for-the-badge&label=CI" />
  </a>
  <img alt="License: GPL-3.0" src="https://img.shields.io/badge/License-GPL--3.0--or--later-2dd4bf?style=for-the-badge" />
  <img alt="Built with Rust" src="https://img.shields.io/badge/Rust-2024%20Edition-f59e0b?style=for-the-badge&logo=rust&logoColor=white" />
  <img alt="Renderer: GPUI" src="https://img.shields.io/badge/UI-GPUI%200.3%20(120%20FPS)-38bdf8?style=for-the-badge" />
  <img alt="Portable" src="https://img.shields.io/badge/Distribution-Single%20Portable%20Binary-34d399?style=for-the-badge" />
</p>

---

## Why Macrocopy?

**Macrocopy** brings the speed, safety, and practicality of classic power-user copy managers like TeraCopy into a **100% free (GPL-3.0), self-contained, GPU-accelerated** desktop application — with **zero Windows shell extensions**, **zero installer**, and **zero native OS dialog lock-in**.

Its visual language blends nostalgic **Windows XP glossy tactility** with the clean retro-futurist terminal precision of **Severance (Lumon Macrodata Refinement)**, complete with three live-switchable themes (**Lumon Dark**, **XP Daylight**, and **MDR Terminal**).

---

## Key Features

- **Multi-Job Transfer Queues & Decoupled Cross-Platform Pickers**
  - Manage multiple transfer queues side-by-side from the collapsible left **Transfers** sidebar (`+ New` transfer, live status & progress per job).
  - **100% self-contained GPUI popups** (zero native OS dialogs — identical UX across **Windows, Linux, and macOS**):
    - **`Source` Popup**: Master-Detail TreeView + file list with checkboxes to cherry-pick exact files & folders.
    - **`Target` Popup**: Editable destination path (`Ctrl+V` / `Enter` / auto-create), folder TreeView, recent targets, and inline **`+ New Folder`** creation.
  - Full **external Drag & Drop** onto the main window at any time.
- **Editable Virtualized Transfer Queue (`100k+` files smooth)**
  - Inspect every planned action (*Copy*, *Move*, *Update*, *Skip Existing*, *Conflict*, *Auto-Rename*) before starting.
  - Check/uncheck individual files to include or exclude them on the fly, filter by status (*All*, *Queued*, *Conflicts*, *Errors*, *Skipped*, *Done*), and retry individual failed files with one click.
- **Four Transfer & Sync Modes (v1)**
  - **Copy** — Fast copy with full conflict policy control.
  - **Move** — Same-volume atomic rename fast path; cross-volume copy + verify + source cleanup only after verification succeeds.
  - **One-Way Sync (Missing Only / Additive)** — Copies only files that do not yet exist in the destination; **never overwrites** existing data.
  - **One-Way Sync (Update Newer / `rsync`-style)** — Copies missing files and updates only files that are newer or have a different size.
- **High-Performance Native Engine (`macrocopy-core`)**
  - **Double-buffered overlapped pipeline** for large files (dedicated reader + on-the-fly hasher overlapped with destination writer).
  - **Windows optimizations:** extended long path (`\\?\`) support, NTFS pre-allocation via `SetFileInformationByHandle` (`FileEndOfFileInfo`) to prevent fragmentation, `FILE_FLAG_SEQUENTIAL_SCAN`, and automatic **SSD/NVMe vs. HDD** media detection (`IOCTL_STORAGE_QUERY_PROPERTY`).
  - **Cooperative block-level Pause & Resume** without corrupting in-flight files, plus optional atomic `.macrocopy.part` temporary files.
- **On-the-Fly Cryptographic Verification**
  - **BLAKE3** (default, multi-core multi-GB/s), **xxHash3** (ultra-light), **SHA-256** (standard), or **Off**.
  - Source hash is computed during the transfer read pass (zero double-read on source), followed by destination readback verification.
- **Animated Live Transfer Stage & Throughput Chart**
  - Smooth GPU-rendered animations, dual progress bars (overall + active file), real-time **MB/s area chart** drawn via GPUI `canvas`, peak/average/ETA telemetry, Windows Taskbar progress (`ITaskbarList3`), and cancelable post-copy power actions (*Play Sound*, *Close App*, *Sleep PC*, *Shutdown PC*).
- **True Single-Binary Portability**
  - All GUI icons and branding are embedded inside the executable. Configuration (`macrocopy.toml`) is saved right beside the binary with zero Registry writes.

---

## Icon Set & Visual Direction

Macrocopy ships with 16 custom-sliced glossy GUI icons (`assets/icons/`), a multi-resolution Windows `.ico` (`assets/branding/macrocopy.ico`), and a scriptable asset pipeline (`scripts/generate_assets.py`).

<p align="center">
  <img src="assets/icons/icons-preview-sheet.png" alt="Macrocopy Sliced GUI Icons" width="420" />
</p>

---

## Architecture

Macrocopy is organized as a clean two-crate Cargo workspace so the I/O engine stays independently testable and benchmarkable:

```text
macrocopy/
├── crates/
│   ├── macrocopy-core/     # Pure transfer, sync, verification, browser & OS integration engine
│   └── macrocopy-ui/       # GPU-accelerated GPUI desktop interface (binary: macrocopy)
├── assets/
│   ├── branding/           # app-icon.png, macrocopy.ico, social-preview.png
│   └── icons/              # 16 sliced transparent 128×128 GUI icons
├── scripts/
│   └── generate_assets.py  # Reproducible supersampled asset & ICO generator
└── LICENSE                 # GNU General Public License v3.0
```

---

## Building from Source

### Prerequisites
- **Rust** (stable toolchain, edition 2024 — MSVC toolchain on Windows)
- Platform GPU libraries (DirectX on Windows, Metal on macOS, Vulkan/X11/Wayland on Linux)

### Run & Test

```powershell
# Run core engine unit & integration tests
cargo test -p macrocopy-core

# Run Macrocopy in debug mode
cargo run -p macrocopy

# Build optimized single-binary portable executable
cargo build --release -p macrocopy
# Output: target/release/macrocopy.exe (Windows) or target/release/macrocopy (Linux/macOS)
```

---

## Roadmap

- [x] **v0.1 (Current):** Core double-buffered engine, Windows NTFS pre-allocation + SSD/HDD detection, Copy/Move/One-Way Sync (Additive & Update), BLAKE3/xxHash3/SHA-256 verification, built-in cross-platform browser, external drag & drop, animated GPUI transfer stage & chart, conflict modal, per-file retry, portable `.exe`, About dialog.
- [ ] **v0.2:** Scheduled & recurring jobs (built on `JobSpec`), Mirror mode with explicit deletion diff preview, `.blake3` / `.sha256` manifest export & standalone verify mode, glob exclude presets (`.gitignore`-style).

---

## License

Copyright (C) 2026 Macrocopy Contributors.

Macrocopy is free software licensed under the **GNU General Public License v3.0 or later** — see [LICENSE](LICENSE) for full details.
