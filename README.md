<p align="center">
  <img src="assets/branding/social-preview.png" alt="Macrocopy — Precision file transfer, refined." width="100%" />
</p>

<h1 align="center">Macrocopy</h1>

<p align="center">
  <strong>Precision file transfer, refined.</strong><br/>
  A fast, free, portable file copy, move, and one-way sync manager for Windows, Linux, and macOS.
</p>

<p align="center">
  <a href="https://github.com/marcelofrau/macrocopy/actions/workflows/ci.yml">
    <img alt="CI" src="https://img.shields.io/github/actions/workflow/status/marcelofrau/macrocopy/ci.yml?branch=main&style=for-the-badge&label=CI" />
  </a>
  <a href="LICENSE">
    <img alt="GPL-3.0 License" src="https://img.shields.io/badge/License-GPL--3.0-2dd4bf?style=for-the-badge" />
  </a>
  <img alt="Portable" src="https://img.shields.io/badge/Single%20Portable%20Binary-No%20Installer-34d399?style=for-the-badge" />
  <img alt="Platforms" src="https://img.shields.io/badge/Windows%20%E2%80%A2%20Linux%20%E2%80%A2%20macOS-38bdf8?style=for-the-badge" />
</p>

---

## Meet Macrocopy

Moving gigabytes of photos, backups, or project folders shouldn't mean staring at a stalled OS dialog — or installing bloated shell extensions that hijack your right-click menu.

**Macrocopy** is a dedicated, ultra-responsive desktop transfer manager inspired by the speed and clarity of **TeraCopy**, with a visual soul that blends nostalgic **Windows XP glossy tactility** and **Severance (Lumon MDR)** retro-futurist precision.

Drop it anywhere on a USB drive or desktop, run it, and transfer with complete control.

---

## What You Can Do With Macrocopy

| Capability | Why You'll Love It |
| :--- | :--- |
| **Fast Copy & Safe Move** | Keeps your SSD/NVMe saturated with overlapped I/O and disk pre-allocation. In Move mode, source files are removed **only** after transfer & verification succeed. |
| **One-Way Sync** | Copy only missing files (*Additive* — never overwrites anything) or update only newer/changed files (*Update* — `rsync`-style one-way sync) with a clear preview before starting. |
| **Editable Transfer Queues** | Manage multiple transfers from the left queue sidebar. Uncheck individual files before or during a job, filter by status, and retry failed items with a single click. |
| **Built-In File & Folder Pickers** | Browse drives with crisp **Papirus Yellow** folder & file-type icons, sort by **Name, Type, Size, or Modified**, type or paste destination paths, and create new target folders right inside the app — or drag & drop from anywhere. |
| **Automatic Integrity Verification** | Verify every copied byte with **BLAKE3**, **xxHash3**, or **SHA-256** so you know your backups arrived intact. |
| **Pause, Resume & Conflict Control** | Pause mid-transfer without losing progress. Resolve file collisions interactively (*Overwrite*, *Skip*, *Auto-Rename*, or *Apply to all*) and automate post-transfer actions (*Sound*, *Close*, *Sleep*, or *Shutdown*). |
| **Live Speed Graph & Activity Log** | Watch real-time throughput (MB/s), peak/average speed, ETA, taskbar progress, and a clean per-file log rendered smoothly on the GPU. |
| **Built-In Disk Power Tools** | **FastDelete** (multi-threaded parallel deletion for huge folders), **GUIFormat-style FAT32 Formatter** (formats > 32 GB drives up to 2 TB + exFAT/NTFS with OS drive protection), and **FATSorter** (physical FAT32 directory sorting for retro consoles & legacy audio). |
| **Themes & Languages** | Switch live between **Lumon Dark**, **XP Daylight**, and **MDR Terminal** — with a custom theme-matched titlebar and **English**, **Português**, and **Español** support saved right next to the executable in `macrocopy.toml`. |

---

## Truly Portable & Free Forever

- **Zero Installer & Zero Registry Edits:** One standalone executable with all assets embedded. Put it on a flash drive and carry your settings with you.
- **No Shell Hijacking:** Macrocopy never modifies your OS Explorer context menus or replaces system copy/paste unless you want to open it.
- **100% Open Source (GPL-3.0):** Free software with no telemetry, no subscriptions, and no paywalled Pro tier.

---

## Getting Macrocopy

### Download Portable Build
Grab the latest portable release for **Windows**, **Linux**, or **macOS** from the [**Releases**](https://github.com/marcelofrau/macrocopy/releases) page, extract (or run the standalone `.exe`), and start transferring.

### Build From Source
If you have [Rust](https://rustup.rs/) installed:

```bash
git clone https://github.com/marcelofrau/macrocopy.git
cd macrocopy
cargo build --release -p macrocopy
```

The standalone portable binary will be ready at `target/release/macrocopy` (`macrocopy.exe` on Windows).

---

## What's Coming Next

- **Scheduled Transfers:** Run recurring backups and one-way sync jobs automatically.
- **Mirror Sync Mode:** Full destination mirroring with an explicit deletion preview before anything is removed.
- **Checksum Manifests:** Export and verify `.blake3` / `.sha256` verification files.

---

## License & Credits

Copyright (C) 2026 Macrocopy Contributors.  
Licensed under the **GNU General Public License v3.0 or later** — see [LICENSE](LICENSE).

- File & folder explorer icons adapted from [Papirus Icon Theme (Yellow)](https://github.com/PapirusDevelopmentTeam/papirus-icon-theme) under **GPL-3.0**.
