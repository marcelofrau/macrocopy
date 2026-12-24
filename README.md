<p align="center">
  <img src="assets/branding/social-preview.png" alt="Macrocopy — Precision file transfer, refined." width="100%" />
</p>

<h1 align="center">Macrocopy</h1>

<p align="center">
  <strong>Precision file transfer, refined.</strong><br/>
  A fast, free, portable file copy, move, one-way sync, and disk tools manager for Windows, Linux, and macOS.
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

Moving gigabytes of photos, project archives, or retro console backups shouldn't mean staring at a stalled OS copy box — or installing shell extensions that clutter your context menus and write into your registry.

**Macrocopy** is a single-binary, GPU-accelerated desktop transfer manager inspired by the speed and practicality of **TeraCopy**, fused with early-2000s **WinRAR / Windows XP glossy tactility** and **Severance (Lumon MDR)** retro-futurist precision.

Drop it onto any folder or USB drive, run it, and stay in complete control of every byte.

<p align="center">
  <img src="assets/screenshots/transfer-lumon-dark.png" alt="Macrocopy File Transfer Workspace — Lumon Dark" width="100%" />
  <br/>
  <em>Active transfer with real-time GPU throughput graph, persistent multi-queue sidebar, BLAKE3 streaming verification, and big-icon toolbar.</em>
</p>

---

## Highlights & Capabilities

| Feature | What It Gives You |
| :--- | :--- |
| **High-Speed Copy & Safe Move** | Keeps NVMe, SSD, and HDD links saturated with double-buffered I/O and disk pre-allocation. In Move mode, source files are deleted **only** after transfer & hash verification succeed. |
| **One-Way Sync** | Copy only missing files (*Additive* — never overwrites) or update only newer/changed files (*Update* — `rsync`-style) with a clear pre-transfer preview. |
| **Persistent Multi-Queue History** | Every queue stays saved in a portable `macrocopy-history.json` right next to the app so you can inspect past transfers anytime. Includes **Master Queue controls** (*Run Queue*, *Pause All*, *Clean*) plus per-queue **Play/Pause/Remove**. |
| **Smart Sequential Scheduling** | Never thrashes your disk by running queues in parallel automatically. Queues targeting the same drive auto-enqueue sequentially; targeting a separate HDD/SSD prompts you (recommending sequential execution while letting power users override). |
| **Live Windows-Style Copy Graph** | Automatically expands during transfers to display a smooth GPU-rendered speed curve (MB/s), peak & average throughput, remaining ETA, media profile, and Lumon MDR status indicator. |
| **On-the-Fly Integrity Verification** | Stream-verify every file with **BLAKE3**, **xxHash3**, or **SHA-256** and retry failed items individually or in batch. |
| **Self-Contained File & Folder Explorer** | Zero OS-native file dialogs — browse drives with crisp **Papirus Yellow** SVG icons, expandable TreeView, sortable columns (**Name, Type, Size, Modified**), inline folder creation, drag & drop, and automatic hot-plug USB/HDD detection + manual **Reload**. |
| **Built-In Storage & Checksum Power Tools** | 7 native pure-Rust utilities built right in with zero external dependencies: **FastDelete** (multi-threaded shredder), **Checksum & Manifest Verifier** (single-pass BLAKE3/SHA-256/xxHash3/MD5/CRC32 + `.sha256`/`.blake3`/`.sfv` export), **GUIFormat FAT32 Formatter** (> 32 GB up to 2 TB + exFAT/NTFS), physical **FATSorter**, **Raw Image Flasher & Drive Backup** (`.img`/`.iso`/`.img.gz` + BLAKE3 read-back verify), **Fake Flash / SD Capacity Tester** (H2testw-style), and **Drive Speed Benchmark** (SEQ1M/SEQ128K/RND4K + IOPS). |
| **Built-In Diagnostics & Crash Reporting** | Rotating portable `macrocopy.log`, automatic Rust panic crash-hook recovery, privacy username redaction, and an internal Error Reporter dialog that opens a pre-filled **GitHub Issue** with environment info, backtrace, and diagnostic logs in one click. |
| **Multi-Language & One-Click Reset** | Live switching between **English**, **Português**, and **Español**, portable `macrocopy.toml` settings, and a safe two-step **Reset Application** inside Global Settings. |

---

## Three Built-In Themes

Switch themes live inside **Global Settings** — complete with custom XP/95-style gradient titlebars, early-2000s glossy button bevels, and high-contrast inverted drive selection:

| Theme | Aesthetic |
| :--- | :--- |
| **Lumon Dark** *(Default)* | Deep oceanic slate with luminous Lumon teal accents, sleek dark surfaces, and high-contrast readability for long sessions. |
| **XP Daylight** | Classic Windows XP Luna royal-blue gradient titlebar, crisp daylight surfaces, glossy emerald Start button, and bright royal-blue selection bars. |
| **MDR Terminal** | Vintage Severance CRT phosphor green-teal palette built for dark rooms and terminal enthusiasts. |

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

## Built-In Storage & Checksum Power Tools

Every power tool gets its own dedicated full-window workspace right from the top WinRAR-style toolbar — written natively in **100% pure Rust** with zero external third-party utilities bundled:

<table>
  <tr>
    <td align="center" width="50%">
      <img src="assets/screenshots/tool-image-flasher.png" alt="Macrocopy Image Flasher & Drive Backup" width="100%" />
      <br/><strong>Image Flasher &amp; Drive Backup (Rufus DD / Etcher-style)</strong><br/>
      <sub>Write raw <code>.img</code>, <code>.iso</code>, or streaming <code>.img.gz</code> images with BLAKE3 read-back verification, or clone USB/SD drives to <code>.img</code> / <code>.img.gz</code>.</sub>
    </td>
    <td align="center" width="50%">
      <img src="assets/screenshots/tool-flash-tester.png" alt="Macrocopy Fake Flash & MicroSD Capacity Tester" width="100%" />
      <br/><strong>Fake Flash &amp; MicroSD Capacity Tester (H2testw-style)</strong><br/>
      <sub>Non-destructively writes offset-keyed BLAKE3 XOF blocks into free space &amp; reads them back to expose counterfeit flash drives, then auto-cleans.</sub>
    </td>
  </tr>
  <tr>
    <td align="center" width="50%">
      <img src="assets/screenshots/tool-benchmark.png" alt="Macrocopy Drive Speed Benchmark" width="100%" />
      <br/><strong>Drive Speed Benchmark (CrystalDiskMark-inspired)</strong><br/>
      <sub>Unbuffered <strong>Direct I/O</strong> (bypasses OS RAM cache) with sustained stress passes (<code>256 MiB</code> / <code>1 GiB</code> / <code>4 GiB</code>) measuring <code>SEQ1M</code>, <code>SEQ128K</code>, and <code>RND4K</code> + IOPS.</sub>
    </td>
    <td align="center" width="50%">
      <img src="assets/screenshots/tool-checksums.png" alt="Macrocopy Checksum & Manifest Verifier" width="100%" />
      <br/><strong>Checksum &amp; Manifest Verifier</strong><br/>
      <sub>Single-pass parallel <strong>BLAKE3</strong>, <strong>SHA-256</strong>, <strong>xxHash3-64</strong>, <strong>MD5</strong> &amp; <strong>CRC32 (SFV)</strong> with clipboard compare and <code>.blake3</code>/<code>.sha256</code>/<code>.md5</code>/<code>.sfv</code> export.</sub>
    </td>
  </tr>
  <tr>
    <td align="center" width="50%">
      <img src="assets/screenshots/tool-disk-formatter.png" alt="Macrocopy Disk Formatter — FAT32 up to 2 TB" width="100%" />
      <br/><strong>Disk Formatter (GUIFormat FAT32 &gt; 32 GB, exFAT, NTFS)</strong><br/>
      <sub>Live FAT32 cluster geometry preview, hot-plug volume list, and hard OS-drive lock.</sub>
    </td>
    <td align="center" width="50%">
      <img src="assets/screenshots/tool-fatsorter.png" alt="Macrocopy FATSorter — Physical FAT32 Directory Sorter" width="100%" />
      <br/><strong>FATSorter (Physical FAT32 Directory Sorter)</strong><br/>
      <sub>Atomically preserves LFN chains, pins Volume Label / <code>.</code> / <code>..</code>, and supports Dry Run preview.</sub>
    </td>
  </tr>
  <tr>
    <td align="center" colspan="2">
      <img src="assets/screenshots/tool-fastdelete.png" alt="Macrocopy FastDelete — Multi-Threaded Parallel Deletion" width="76%" />
      <br/><strong>FastDelete (Multi-Threaded Parallel Deletion)</strong><br/>
      <sub>Shreds massive trees like <code>node_modules</code> or build folders in parallel, bypassing Recycle Bin, clearing read-only flags, and handling long paths (&gt; 260 chars).</sub>
    </td>
  </tr>
</table>

---

## Self-Contained Explorer, Diagnostics & Retro About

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
      <sub>Real-time 2D ZSNES water ripple physics (move or click to splash!), ZSNES Snow, Lumon MDR phosphor mode, and classic demoscene marquee scroller.</sub>
    </td>
  </tr>
</table>

---

## Truly Portable & Free Forever

- **Zero Installer & Zero Registry Edits:** One standalone binary with all icons, fonts-independent vector checkmarks, and branding embedded inside.
- **Zero Shell Hijacking:** Never modifies Explorer context menus or intercepts OS copy/paste behind your back.
- **Portable Storage:** Saves preferences to `macrocopy.toml` and queue history to `macrocopy-history.json` right beside the executable — delete them anytime or click **Reset Application** inside Global Settings.
- **100% Free & Open Source (GPL-3.0):** No telemetry, no accounts, no subscriptions, and no paywalled Pro tier.

---

## Getting Macrocopy

### Download Portable Release
Download the latest portable build for **Windows**, **Linux**, or **macOS** from [**Releases**](https://github.com/marcelofrau/macrocopy/releases) and run it directly — no installation required.

### Build From Source
With [Rust](https://rustup.rs/) installed:

```bash
git clone https://github.com/marcelofrau/macrocopy.git
cd macrocopy
cargo build --release -p macrocopy
```

The standalone portable binary will be ready at `target/release/macrocopy` (`macrocopy.exe` on Windows).

### Optional Launch Flags
You can jump directly into a specific theme or workspace from shortcuts or the command line:

```bash
macrocopy --theme xp              # lumon | xp | mdr
macrocopy --section flasher       # transfer | fastdelete | checksums | formatter | fatsorter | flasher | flashtest | benchmark
```

---

## What's Coming Next

- **Scheduled Transfers:** Run recurring backups and one-way sync jobs automatically.
- **Mirror Sync Mode:** Full destination mirroring with an explicit deletion preview before anything is removed.
- **SMART & Drive Health Summary:** Quick read-only health and temperature check alongside the Benchmark & Flash Tester workspaces.

---

## License & Credits

Copyright (C) 2026 Macrocopy Contributors.  
Licensed under the **GNU General Public License v3.0 or later** — see [LICENSE](LICENSE).

- File & folder explorer icons adapted from [Papirus Icon Theme (Yellow)](https://github.com/PapirusDevelopmentTeam/papirus-icon-theme) under **GPL-3.0**.
