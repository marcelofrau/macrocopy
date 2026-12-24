<p align="center">
  <img src="assets/branding/social-preview.png" alt="Macrocopy — Precision file transfer, refined." width="100%" />
</p>

<h1 align="center">Macrocopy</h1>

<p align="center">
  <strong>Precision file transfer, refined.</strong><br/>
  A fast, free, single-binary GPU-accelerated file transfer manager and pure-Rust storage power-tools suite for Windows, Linux, and macOS.
</p>

<p align="center">
  <a href="https://github.com/marcelofrau/macrocopy/releases/latest"><img alt="Latest Release" src="https://img.shields.io/github/v/release/marcelofrau/macrocopy?style=flat-square&label=Release&labelColor=0e1d2a&color=0d9488" /></a>
  <a href="https://github.com/marcelofrau/macrocopy/actions/workflows/ci.yml"><img alt="CI Status" src="https://img.shields.io/github/actions/workflow/status/marcelofrau/macrocopy/ci.yml?branch=main&style=flat-square&label=CI&labelColor=0e1d2a&logo=githubactions&logoColor=2dd4bf" /></a>
  <a href="LICENSE"><img alt="GPL-3.0 License" src="https://img.shields.io/badge/License-GPL--3.0-0d9488?style=flat-square&labelColor=0e1d2a&logo=gnu&logoColor=2dd4bf" /></a>
  <img alt="Built with Rust & GPUI" src="https://img.shields.io/badge/Rust%20%2B%20GPUI-Portable%20Binary-1e6091?style=flat-square&labelColor=0e1d2a&logo=rust&logoColor=f59e0b" />
  <img alt="Platforms" src="https://img.shields.io/badge/OS-Windows%20%7C%20Linux%20%7C%20macOS-155e75?style=flat-square&labelColor=0e1d2a" />
</p>

---

## Meet Macrocopy

Moving gigabytes of footage, project archives, or retro console backups shouldn't mean staring at a stalled OS copy dialog — or installing shell extensions that clutter your context menus and write into your registry.

**Macrocopy** is a standalone, GPU-accelerated desktop transfer manager and disk utility suite inspired by the speed and practicality of **TeraCopy**, fused with early-2000s **WinRAR / Windows XP glossy tactility** and **Severance (Lumon MDR)** retro-futurist precision.

Drop the single executable onto any folder or USB drive, run it, and stay in complete control of every byte — **zero installers, zero shell hijacking, zero external dependencies, 100% GPL-3.0 open source**.

<p align="center">
  <img src="assets/screenshots/transfer-lumon-dark.png" alt="Macrocopy File Transfer Workspace — Lumon Dark" width="100%" />
  <br/>
  <em>Active transfer with smooth GPU spline throughput graph, persistent multi-queue sidebar, BLAKE3 streaming verification, and big-icon WinRAR-style toolbar.</em>
</p>

---

## Everything Inside Macrocopy

### 1. High-Speed File Transfer & Persistent Multi-Queue Manager

- **Four Transfer Modes:**
  - **Copy:** Double-buffered I/O with disk pre-allocation and media-aware tuning (NVMe / SSD / HDD) for maximum sustained speed.
  - **Safe Move:** Deletes each source file **only after** the destination write and integrity verification succeed — never loses data on mid-transfer interruptions.
  - **One-Way Sync (Missing Only):** Copies only files missing at the target without overwriting existing data.
  - **One-Way Sync (Update Newer):** `rsync`-style one-way update that copies missing files and updates changed/newer ones, with a full pre-transfer action preview.
- **Atomic Writes & Timestamps:** Optional `.part` temporary files promoted atomically on completion, plus full modified-timestamp preservation and configurable I/O buffer sizes.
- **Full Conflict Control:** Choose **Ask Each Time** (interactive conflict dialog with sizes, paths, and *Apply to all remaining*), **Overwrite All**, **Overwrite If Newer**, **Skip Existing**, or **Auto-Rename**.
- **On-the-Fly Integrity Verification:** Stream-hash files during transfer with **BLAKE3** (default), **xxHash3-64**, or **SHA-256**, filter the queue by *All / Queued / Conflicts / Errors / Skipped / Done*, and retry failed items individually or in batch.
- **Persistent Multi-Queue History:** Every job stays recorded in a portable `macrocopy-history.json` beside the app so you can review past transfers anytime. Includes **Master Queue controls** (*Run Queue*, *Pause All / Resume All*, *Clean*) alongside per-job **Play / Pause / Remove** buttons.
- **Smart Sequential Drive Scheduling:** Protects drives from I/O thrashing — jobs targeting the **same drive** automatically enqueue sequentially; starting a job targeting a **separate HDD/SSD** prompts you (recommending sequential execution while letting power users run in parallel if desired).
- **Live Smooth Throughput Graph & Taskbar Progress:** Automatically expands during transfers to plot a smooth fixed-slot **Monotone Cubic Hermite spline** (MB/s), peak & average speed, remaining ETA, media profile, Lumon MDR live badge, and native OS taskbar progress bar.
- **Post-Transfer Actions:** Automatically *Play Sound*, *Close App*, *Sleep*, or *Shutdown* once the queue completes (with a 10-second cancel countdown banner).

---

### 2. Built-In Cross-Platform File & Folder Explorer

Zero OS-native file dialogs — Macrocopy delivers the exact same fast, self-contained explorer on **Windows**, **Linux**, and **macOS**:

- **Master-Detail Source Picker:** Lazy-expandable folder **TreeView** (Quick Access + all storage volumes) paired with a virtualized multi-column detail table sortable by **Name**, **Type**, **Size**, and **Modified**.
- **Target Folder Picker:** Type or paste any destination path directly, browse drives in a TreeView, or create new subfolders inline without leaving the dialog.
- **Crisp Visual Craft:** Full-color **Papirus Yellow** SVG file & folder icons, GPU vector checkmarks, smooth 60–144 FPS sub-pixel GPU sonar drop-zone animations, and universal **drag & drop** across Transfer, FastDelete, Checksums, and Image Flasher.
- **Automatic USB / Drive Hot-Plug Detection:** Background volume watcher detects newly inserted or removed USB drives, SD cards, and external HDDs automatically — plus a manual **Reload** button in every disk tool.

---

### 3. Seven Built-In Pure-Rust Storage & Checksum Power Tools

Every power tool gets its own dedicated full-window workspace right from the top WinRAR-style toolbar — engineered natively in **100% pure Rust** with zero third-party executables bundled:

<table>
  <tr>
    <td align="center" width="50%">
      <img src="assets/screenshots/tool-image-flasher.png" alt="Macrocopy Image Flasher & Drive Backup" width="100%" />
      <br/><strong>Image Flasher &amp; Drive Backup (Rufus DD / Etcher-style)</strong><br/>
      <sub>Write raw <code>.img</code>, <code>.iso</code>, or streaming <code>.img.gz</code> images to removable drives with full <strong>BLAKE3</strong> read-back verification, or clone USB/SD drives directly to <code>.img</code> / <code>.img.gz</code> backups.</sub>
    </td>
    <td align="center" width="50%">
      <img src="assets/screenshots/tool-flash-tester.png" alt="Macrocopy Fake Flash & MicroSD Capacity Tester" width="100%" />
      <br/><strong>Fake Flash &amp; MicroSD Capacity Tester (H2testw-style)</strong><br/>
      <sub>Non-destructively writes unique offset-keyed <strong>BLAKE3 XOF</strong> blocks across free space (64 MiB, 512 MiB, 2 GiB, or Full Free Space) and reads them back to expose counterfeit flash drives, then automatically removes all temporary chunks.</sub>
    </td>
  </tr>
  <tr>
    <td align="center" width="50%">
      <img src="assets/screenshots/tool-benchmark.png" alt="Macrocopy Drive Speed Benchmark" width="100%" />
      <br/><strong>Drive Speed Benchmark (CrystalDiskMark-inspired)</strong><br/>
      <sub>Uses unbuffered <strong>Direct I/O</strong> (<code>FILE_FLAG_NO_BUFFERING | FILE_FLAG_WRITE_THROUGH</code> with 4 KiB-aligned buffers) to bypass OS RAM page cache, running sustained stress passes (<code>256 MiB</code>, <code>1 GiB</code>, <code>4 GiB</code>) across <code>SEQ1M</code>, <code>SEQ128K</code>, and <code>RND4K</code> + IOPS.</sub>
    </td>
    <td align="center" width="50%">
      <img src="assets/screenshots/tool-checksums.png" alt="Macrocopy Checksum & Manifest Verifier" width="100%" />
      <br/><strong>Checksum &amp; Manifest Verifier</strong><br/>
      <sub>Computes <strong>BLAKE3</strong>, <strong>SHA-256</strong>, <strong>xxHash3-64</strong>, <strong>MD5</strong> &amp; <strong>CRC32 (SFV)</strong> simultaneously in a single parallel pass — click any digest to copy, paste an expected hash to auto-match across algorithms, or export/verify <code>.blake3</code>, <code>.sha256</code>, <code>.md5</code>, and <code>.sfv</code> manifests.</sub>
    </td>
  </tr>
  <tr>
    <td align="center" width="50%">
      <img src="assets/screenshots/tool-disk-formatter.png" alt="Macrocopy Disk Formatter — FAT32 up to 2 TB" width="100%" />
      <br/><strong>Disk Formatter (GUIFormat FAT32 &gt; 32 GB, exFAT, NTFS)</strong><br/>
      <sub>Pure-Rust FAT32 formatter supporting large drives from 32 GB up to 2 TB (plus exFAT &amp; NTFS), with live BPB cluster geometry preview, two-step arming guard, and a hard OS-drive lock so you can never format your system disk.</sub>
    </td>
    <td align="center" width="50%">
      <img src="assets/screenshots/tool-fatsorter.png" alt="Macrocopy FATSorter — Physical FAT32 Directory Sorter" width="100%" />
      <br/><strong>FATSorter (Physical FAT32 Directory Sorter)</strong><br/>
      <sub>Physically reorders FAT32 directory tables for retro consoles, flashcarts, car stereos, and legacy MP3 players — atomically preserving LFN+SFN chains, pinning Volume Label / <code>.</code> / <code>..</code>, and offering a safe Dry Run preview.</sub>
    </td>
  </tr>
  <tr>
    <td align="center" colspan="2">
      <img src="assets/screenshots/tool-fastdelete.png" alt="Macrocopy FastDelete — Multi-Threaded Parallel Deletion" width="76%" />
      <br/><strong>FastDelete (Multi-Threaded Parallel Deletion)</strong><br/>
      <sub>Shreds massive directory trees like <code>node_modules</code> or build artifacts in parallel with configurable thread count, bypassing Recycle Bin, clearing read-only attributes, and handling extended Windows paths (&gt; 260 chars).</sub>
    </td>
  </tr>
</table>

---

### 4. Three Built-In Themes & Multi-Language Settings

Switch themes and languages live inside **Global Settings** — complete with custom XP/95-style gradient titlebars, early-2000s glossy button bevels, 40 unified custom glossy icons, and high-contrast inverted drive selection:

| Theme | Aesthetic |
| :--- | :--- |
| **Lumon Dark** *(Default)* | Deep oceanic slate with luminous Lumon teal accents, sleek dark surfaces, and high-contrast readability for long sessions. |
| **XP Daylight** | Classic Windows XP Luna royal-blue gradient titlebar, crisp daylight surfaces, glossy emerald Start button, and bright royal-blue selection bars. |
| **MDR Terminal** | Vintage Severance CRT phosphor green-teal palette built for dark rooms and terminal enthusiasts. |

- **Languages:** Live switching between **English** (default), **Português**, and **Español** with zero restart required.

<table>
  <tr>
    <td align="center" width="50%">
      <img src="assets/screenshots/theme-xp-daylight.png" alt="Macrocopy — XP Daylight Theme" width="100%" />
      <br/><strong>XP Daylight</strong>
    </td>
    <td align="center" width="50%">
      <img src="assets/screenshots/theme-mdr-terminal.png" alt="Macrocopy — MDR Terminal Theme" width="100%" />
      <br/><strong>MDR Terminal</strong>
    </td>
  </tr>
</table>

---

### 5. Explorer, Portable Diagnostics, Crash Recovery & Retro About

- **Structured Rotating Logs (`macrocopy.log`):** Automatically records timestamped, component-tagged diagnostics beside the executable (auto-rotates at 2 MiB so it never bloats a USB stick).
- **Automatic Crash Recovery & GitHub Issue Reporter:** A global Rust panic hook persists unexpected crashes (`macrocopy-last-crash.json`) and surfaces them on next launch — and internal tool errors open the sleek **Error Reporter** dialog directly. Includes **automatic OS username privacy redaction** (`C:\Users\<USER>`, `/home/<USER>`, `/Users/<USER>`), tabbed *Diagnostic Log / Stack Backtrace / GitHub Issue Preview*, *Open Log*, *Copy Report*, *Save `.md` Bundle*, and one-click **`Report on GitHub →`** with everything pre-filled.
- **Interactive Retro About Screen:** Real-time 2D **ZSNES Water Ripple** wave physics (move or click over the artwork to create splashes!), **ZSNES Snow**, **Lumon MDR** phosphor cursor wave, animated neon copper-bar, and classic demoscene marquee ticker.

<table>
  <tr>
    <td align="center" width="50%">
      <img src="assets/screenshots/modal-source-picker.png" alt="Macrocopy Built-In Source File Explorer" width="100%" />
      <br/><strong>Built-In Master-Detail Explorer</strong><br/>
      <sub>Identical experience across Windows, Linux, and macOS with Papirus Yellow icons, sortable columns, and crisp GPU vector checkmarks.</sub>
    </td>
    <td align="center" width="50%">
      <img src="assets/screenshots/modal-error-report.png" alt="Macrocopy Internal Error & GitHub Issue Reporter" width="100%" />
      <br/><strong>Internal Error, Crash Recovery &amp; GitHub Reporter</strong><br/>
      <sub>Captures errors &amp; panics to portable <code>macrocopy.log</code>, automatically redacts OS usernames, and opens a pre-filled GitHub Issue with one click.</sub>
    </td>
  </tr>
  <tr>
    <td align="center" colspan="2">
      <img src="assets/screenshots/modal-about-zsnes.png" alt="Macrocopy About — Interactive ZSNES Water Ripple & Marquee" width="76%" />
      <br/><strong>Interactive Retro About Screen</strong><br/>
      <sub>Real-time 2D ZSNES water ripple physics, ZSNES Snow, Lumon MDR phosphor mode, and classic demoscene marquee scroller.</sub>
    </td>
  </tr>
</table>

---

## Truly Portable & Free Forever

Macrocopy never installs system services, never touches the Windows Registry, and never hijacks your file manager's context menus. Everything it stores lives right beside the executable:

| File | Purpose |
| :--- | :--- |
| `macrocopy.toml` | Preferences (theme, language, transfer defaults, buffer size, recent targets). |
| `macrocopy-history.json` | Persistent multi-queue transfer history across restarts. |
| `macrocopy.log` | Auto-rotating diagnostic log (max 2 MiB + `.log.1` rotation). |

Delete those files anytime — or click **Reset Application** inside **Global Settings** to wipe config, history, and logs cleanly in one step.

---

## Getting Macrocopy

### Download Portable Release
Download the latest portable build for **Windows (`x86_64`)**, **Linux (`x86_64`)**, or **macOS (`Apple Silicon / aarch64`)** from [**Releases**](https://github.com/marcelofrau/macrocopy/releases/latest) along with `SHA256SUMS.txt` and run it directly — no installation required.

### Build From Source
With [Rust](https://rustup.rs/) installed:

```bash
git clone https://github.com/marcelofrau/macrocopy.git
cd macrocopy
cargo build --release -p macrocopy
```

The standalone portable binary will be ready at `target/release/macrocopy` (`macrocopy.exe` on Windows).

### Optional Launch Flags
Jump directly into any theme, workspace, or dialog from desktop shortcuts or the command line:

```bash
macrocopy --theme xp              # lumon | xp | mdr
macrocopy --section flasher       # transfer | fastdelete | checksums | formatter | fatsorter | flasher | flashtest | benchmark
macrocopy --modal settings        # settings | about | source | error
```

---

## License & Credits

Copyright (C) 2026 Macrocopy Contributors.  
Licensed under the **GNU General Public License v3.0 or later** — see [LICENSE](LICENSE).

- File & folder explorer icons adapted from [Papirus Icon Theme (Yellow)](https://github.com/PapirusDevelopmentTeam/papirus-icon-theme) under **GPL-3.0**.
