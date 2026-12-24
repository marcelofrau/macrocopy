# Changelog

## v1.0.0 — Initial Stable Release

**Macrocopy 1.0.0** — *Precision file transfer, refined.*

A free, portable, single-binary GPU-accelerated file transfer & storage power-tools suite for **Windows**, **Linux**, and **macOS**, built with **Rust + GPUI 0.3** under **GNU GPL-3.0**.

### Highlights

#### High-Speed File Transfer Engine
- **Copy, Safe Move & One-Way Sync** (*Additive* missing-only and *Update* `rsync`-style) with double-buffered I/O, disk pre-allocation, and atomic `.part` writes.
- **On-the-Fly Verification:** Stream-hash every transferred file using **BLAKE3**, **xxHash3-64**, or **SHA-256** with per-item & batch retry.
- **Persistent Multi-Queue History:** Saves queues to portable `macrocopy-history.json` beside the executable, with master queue controls (*Run Queue*, *Pause All*, *Clean*), per-queue Play/Pause/Remove, and smart sequential drive scheduling (prompts before parallelizing across separate drives).
- **Live Smooth Throughput Chart:** Fixed-slot Monotone Cubic Hermite spline graph with live MB/s, peak/average telemetry, ETA, and Lumon MDR live chip.
- **Self-Contained Built-In Explorer:** Identical cross-platform Master-Detail source & target pickers with **Papirus Yellow** SVG icons, sortable columns, inline folder creation, drag & drop, and automatic USB/HDD hot-plug detection + manual **Reload**.

#### 7 Built-In Pure-Rust Storage & Checksum Power Tools
- **FastDelete:** Multi-threaded parallel folder/file shredder bypassing Recycle Bin, clearing read-only attributes, and handling long paths (`> 260` chars).
- **Checksum & Manifest Verifier:** Single-pass parallel **BLAKE3**, **SHA-256**, **xxHash3-64**, **MD5**, and **CRC32 (SFV)** with clipboard compare and `.blake3` / `.sha256` / `.md5` / `.sfv` export & verification.
- **Disk Formatter (GUIFormat-style):** Pure-Rust **FAT32** formatter supporting drives `> 32 GB` up to `2 TB` (plus exFAT/NTFS) with live cluster geometry preview and hard OS-drive protection.
- **FATSorter:** Physical FAT32 directory table sorter preserving LFN+SFN chains atomically, with Dry Run preview for retro consoles & legacy audio hardware.
- **Image Flasher & Drive Backup:** Write raw `.img`, `.iso`, or streaming `.img.gz` images to removable drives with full BLAKE3 read-back verification, or clone USB/SD drives to `.img` / `.img.gz`.
- **Fake Flash & MicroSD Capacity Tester:** H2testw-style non-destructive counterfeit capacity detector using unique offset-keyed BLAKE3 XOF blocks with automatic cleanup.
- **Drive Speed Benchmark:** CrystalDiskMark-inspired **Direct / Unbuffered I/O** (`FILE_FLAG_NO_BUFFERING | FILE_FLAG_WRITE_THROUGH`) sustained stress benchmark (`256 MiB` / `1 GiB` / `4 GiB`) measuring `SEQ1M`, `SEQ128K`, and `RND4K` + IOPS.

#### Aesthetics, Customization & Diagnostics
- **WinRAR Big-Icon Toolbar + XP/95 Gradient Titlebar** with 40 unified custom glossy icons and 3 live themes (**Lumon Dark**, **XP Daylight**, **MDR Terminal**).
- **Multi-Language Global Settings:** English, Português, and Español, plus safe two-step **Reset Application**.
- **Interactive Retro About Screen:** Real-time ZSNES 2D water ripple physics, ZSNES Snow, Lumon MDR phosphor mode, and demoscene marquee scroller.
- **Portable Diagnostics & GitHub Crash Reporter:** Auto-rotating `macrocopy.log`, panic hook crash recovery (`macrocopy-last-crash.json`), automatic OS username privacy redaction, and one-click pre-filled GitHub Issue reporting.

### Portable Downloads
- **Windows (`x86_64`):** `macrocopy-windows-x86_64.exe` (standalone) or `macrocopy-windows-x86_64.zip`
- **Linux (`x86_64`):** `macrocopy-linux-x86_64.tar.gz`
- **macOS (`Apple Silicon / aarch64`):** `macrocopy-macos-aarch64.tar.gz`
- **Checksums:** `SHA256SUMS.txt`
