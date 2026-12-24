# Macrocopy v1.0.0 — Precision file transfer, refined.

**Macrocopy 1.0.0** is the first stable release of our free, portable, single-binary GPU-accelerated file transfer manager and pure-Rust storage power-tools suite for **Windows**, **Linux**, and **macOS** (**GNU GPL-3.0**).

Zero installers, zero Windows Registry edits, zero shell extensions, and zero bundled third-party executables — just drop the standalone binary into any folder or USB drive and run it.

---

## What's Included in v1.0.0

### High-Speed File Transfer & Smart Queue Manager
- **4 Transfer Modes:** High-speed **Copy**, **Safe Move** (source removed only after write + integrity verification), **One-Way Sync (Missing Only)**, and **One-Way Sync (Update Newer)** (`rsync`-style with pre-transfer action preview).
- **Double-Buffered Engine:** Media-aware tuning (NVMe / SSD / HDD), disk pre-allocation, configurable I/O buffer size, atomic `.part` temporary writes, and timestamp preservation.
- **Interactive Conflict Resolution:** *Ask Each Time* (with sizes, paths & *Apply to all remaining*), *Overwrite All*, *Overwrite If Newer*, *Skip Existing*, and *Auto-Rename*.
- **On-the-Fly Integrity Verification:** Stream-hash every transferred file with **BLAKE3**, **xxHash3-64**, or **SHA-256**, filter queues (*All / Queued / Conflicts / Errors / Skipped / Done*), and retry failed items individually or in batch.
- **Persistent Multi-Queue History:** Automatically saves jobs to portable `macrocopy-history.json` beside the app, with **Master Queue controls** (*Run Queue*, *Pause All / Resume All*, *Clean*) and per-queue **Play / Pause / Remove**.
- **Smart Sequential Drive Scheduling:** Queues targeting the same drive auto-enqueue sequentially so disks are never thrashed; queues targeting a separate HDD/SSD prompt before allowing parallel execution.
- **Live Smooth Throughput Graph & Taskbar Progress:** Fixed-slot **Monotone Cubic Hermite spline** speed chart (MB/s), peak/average speed, remaining ETA, Lumon MDR status indicator, and OS taskbar progress bar.
- **Post-Transfer Actions:** *Play Sound*, *Close App*, *Sleep*, or *Shutdown* with a 10-second cancel countdown banner.

### Self-Contained Cross-Platform File & Folder Explorer
- **Zero OS-Native Dialogs:** Identical Master-Detail Source Picker (TreeView + sortable Name/Type/Size/Modified table) and Target Folder Picker (path typing/paste, TreeView, inline **New Folder** creation) across Windows, Linux, and macOS.
- **Papirus Yellow SVG Icons & GPU Vector Checkmarks:** Crisp scaling at every DPI, 60–144 FPS sub-pixel GPU sonar drop-zone animations, and universal external drag & drop.
- **Automatic USB / Drive Hot-Plug Detection:** Background volume watcher refreshes drives automatically on plug/unplug, plus a manual **Reload** button.

### 7 Built-In Pure-Rust Storage & Checksum Power Tools
1. **Image Flasher & Drive Backup (Rufus DD / Etcher-style):** Flash raw `.img`, `.iso`, or streaming `.img.gz` images to removable USB/SD drives with full **BLAKE3** read-back verification, or clone USB/SD drives to `.img` / `.img.gz` backups.
2. **Fake Flash & MicroSD Capacity Tester (H2testw-style):** Non-destructively writes unique offset-keyed **BLAKE3 XOF** blocks across free space (`64 MiB`, `512 MiB`, `2 GiB`, or `Full Free Space`) and verifies every byte to catch counterfeit flash drives, then auto-cleans temporary chunks.
3. **Drive Speed Benchmark (CrystalDiskMark-inspired):** Unbuffered **Direct I/O** (`FILE_FLAG_NO_BUFFERING | FILE_FLAG_WRITE_THROUGH` with 4 KiB-aligned buffers) bypassing OS RAM page cache, running sustained ~2s/stage stress passes (`256 MiB`, `1 GiB`, `4 GiB`) across `SEQ1M`, `SEQ128K`, and `RND4K` + IOPS.
4. **Checksum & Manifest Verifier:** Single-pass parallel **BLAKE3**, **SHA-256**, **xxHash3-64**, **MD5**, and **CRC32 (SFV)** with click-to-copy, pasted hash auto-matching, and `.blake3` / `.sha256` / `.md5` / `.sfv` manifest export & verification.
5. **Disk Formatter (GUIFormat-style):** Pure-Rust **FAT32** formatter supporting large drives `> 32 GB` up to `2 TB` (plus exFAT & NTFS), live cluster geometry preview, two-step arming guard, and hard OS-drive lock.
6. **FATSorter:** Physical FAT32 directory table sorter preserving LFN+SFN chains atomically with Dry Run preview for retro consoles, flashcarts, and legacy audio players.
7. **FastDelete:** Multi-threaded parallel shredder bypassing Recycle Bin, clearing read-only attributes, and handling extended Windows paths (`> 260` chars).

### Themes, Languages, Retro About & Diagnostics
- **3 Live Themes:** **Lumon Dark**, **XP Daylight**, and **MDR Terminal** with custom XP/95 gradient titlebars, WinRAR big-icon workspace toolbar, glossy early-2000s button bevels, and 40 bespoke icons.
- **3 Languages:** **English** (default), **Português**, and **Español**, plus a safe two-step **Reset Application** inside Global Settings.
- **Interactive Retro About Screen:** Real-time 2D ZSNES Water Ripple physics (mouse wake & click splash), ZSNES Snow, Lumon MDR phosphor cursor wave, neon copper-bar, and demoscene marquee ticker.
- **Portable Diagnostics & One-Click GitHub Crash Reporting:** Auto-rotating `macrocopy.log`, global Rust panic hook crash recovery (`macrocopy-last-crash.json`), automatic OS username privacy redaction, 3-tab Internal Error Reporter (`Diagnostic Log` / `Stack Backtrace` / `GitHub Issue Preview`), `.md` bundle export, and one-click **`Report on GitHub →`**.

---

## Portable Downloads & Verification

| Platform | Architecture | Artifact |
| :--- | :--- | :--- |
| **Windows** | `x86_64` | `macrocopy-windows-x86_64.exe` *(standalone)* or `macrocopy-windows-x86_64.zip` |
| **Linux** | `x86_64` | `macrocopy-linux-x86_64.tar.gz` |
| **macOS** | `Apple Silicon (aarch64)` | `macrocopy-macos-aarch64.tar.gz` |
| **Checksums** | All | `SHA256SUMS.txt` |

Verify your download against `SHA256SUMS.txt` (or drop it straight into Macrocopy's **Checksums** tab!):

```bash
# Linux / macOS
sha256sum -c SHA256SUMS.txt --ignore-missing

# Windows (PowerShell)
Get-FileHash .\macrocopy-windows-x86_64.exe -Algorithm SHA256
```

### Linux Runtime Note
On minimal Linux installs, ensure standard Wayland/X11 & Vulkan/fontconfig runtime libraries are present (`libxkbcommon`, `libxcb`, `libfontconfig`, `libvulkan`).

---

Licensed under **GNU GPL-3.0-or-later**.
