//! Pure-Rust Drive Speed Benchmark Engine (CrystalDiskMark-inspired).
//!
//! Measures real physical storage throughput — not OS RAM page-cache speeds:
//! - Uses **Direct / Unbuffered I/O** (`FILE_FLAG_NO_BUFFERING | FILE_FLAG_WRITE_THROUGH` on Windows)
//!   with 4 KiB page-aligned buffers so reads and writes hit actual NAND / platters
//! - Supports realistic stress footprints (`256 MiB`, `1 GiB`, `4 GiB`) to expose SLC cache exhaustion
//! - Enforces a sustained stress duration (`~2.0s` minimum per stage on real runs) so even blazing
//!   Gen4/Gen5 NVMe drives are genuinely loaded and stream smooth live throughput telemetry
//! - Automatically resolves a writable directory on the target volume and cleans up on exit/cancel

use crate::job::resolve_writable_dir_on_volume;
use crate::{MacrocopyError, Result};
use std::alloc::{Layout, alloc_zeroed, dealloc};
use std::fs::{File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::ops::{Deref, DerefMut};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

const SECTOR_ALIGN: usize = 4096;
const REAL_MIN_STAGE_SECS: f64 = 2.0;
const REAL_MAX_RND_SECS: f64 = 5.0;

/// 4 KiB page-aligned heap buffer required for unbuffered / `FILE_FLAG_NO_BUFFERING` direct I/O.
struct AlignedBuf {
    ptr: *mut u8,
    len: usize,
    layout: Layout,
}

impl AlignedBuf {
    fn new(len: usize) -> Self {
        let aligned_len = len.div_ceil(SECTOR_ALIGN) * SECTOR_ALIGN;
        let layout = Layout::from_size_align(aligned_len, SECTOR_ALIGN)
            .expect("valid 4 KiB aligned buffer layout");
        // SAFETY: `aligned_len >= 4096` and `SECTOR_ALIGN` is a power of two.
        let ptr = unsafe { alloc_zeroed(layout) };
        if ptr.is_null() {
            std::alloc::handle_alloc_error(layout);
        }
        Self {
            ptr,
            len: aligned_len,
            layout,
        }
    }
}

impl Deref for AlignedBuf {
    type Target = [u8];
    fn deref(&self) -> &[u8] {
        // SAFETY: `ptr` is valid for `len` initialized bytes for the lifetime of `self`.
        unsafe { std::slice::from_raw_parts(self.ptr, self.len) }
    }
}

impl DerefMut for AlignedBuf {
    fn deref_mut(&mut self) -> &mut [u8] {
        // SAFETY: exclusive `&mut self` guarantees unique access to `ptr[..len]`.
        unsafe { std::slice::from_raw_parts_mut(self.ptr, self.len) }
    }
}

impl Drop for AlignedBuf {
    fn drop(&mut self) {
        // SAFETY: `ptr` was allocated with `self.layout` in `AlignedBuf::new`.
        unsafe { dealloc(self.ptr, self.layout) };
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BenchmarkSize {
    Quick256MiB,
    Standard1GiB,
    Heavy4GiB,
}

impl BenchmarkSize {
    pub fn label(self) -> &'static str {
        match self {
            Self::Quick256MiB => "256 MiB (Quick)",
            Self::Standard1GiB => "1 GiB (Standard)",
            Self::Heavy4GiB => "4 GiB (Stress)",
        }
    }

    pub fn bytes(self) -> u64 {
        match self {
            Self::Quick256MiB => 256 * 1024 * 1024,
            Self::Standard1GiB => 1024 * 1024 * 1024,
            Self::Heavy4GiB => 4 * 1024 * 1024 * 1024,
        }
    }

    pub fn all() -> &'static [Self] {
        &[Self::Quick256MiB, Self::Standard1GiB, Self::Heavy4GiB]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BenchmarkStage {
    Seq1MWrite,
    Seq1MRead,
    Seq128KWrite,
    Seq128KRead,
    Rnd4KWrite,
    Rnd4KRead,
}

impl BenchmarkStage {
    pub fn label(self) -> &'static str {
        match self {
            Self::Seq1MWrite => "SEQ1M Write",
            Self::Seq1MRead => "SEQ1M Read",
            Self::Seq128KWrite => "SEQ128K Write",
            Self::Seq128KRead => "SEQ128K Read",
            Self::Rnd4KWrite => "RND4K Write",
            Self::Rnd4KRead => "RND4K Read",
        }
    }
}

#[derive(Debug, Clone)]
pub struct BenchmarkProgress {
    pub stage: BenchmarkStage,
    pub stage_fraction: f32,
    pub overall_fraction: f32,
    pub live_bps: f64,
}

#[derive(Debug, Clone, Default)]
pub struct BenchmarkMetrics {
    pub seq1m_write_mbps: f64,
    pub seq1m_read_mbps: f64,
    pub seq128k_write_mbps: f64,
    pub seq128k_read_mbps: f64,
    pub rnd4k_write_mbps: f64,
    pub rnd4k_write_iops: f64,
    pub rnd4k_read_mbps: f64,
    pub rnd4k_read_iops: f64,
    pub direct_io: bool,
    pub elapsed_secs: f64,
}

/// Opens the benchmark file using unbuffered Direct I/O when supported by the OS/filesystem,
/// falling back cleanly to standard buffered I/O if rejected (e.g. some virtual/network mounts).
fn open_benchmark_file(path: &Path) -> Result<(File, bool)> {
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::fs::OpenOptionsExt;
        const FILE_FLAG_NO_BUFFERING: u32 = 0x2000_0000;
        const FILE_FLAG_WRITE_THROUGH: u32 = 0x8000_0000;
        if let Ok(f) = OpenOptions::new()
            .create(true)
            .read(true)
            .write(true)
            .truncate(true)
            .custom_flags(FILE_FLAG_NO_BUFFERING | FILE_FLAG_WRITE_THROUGH)
            .open(path)
        {
            return Ok((f, true));
        }
    }

    let f = OpenOptions::new()
        .create(true)
        .read(true)
        .write(true)
        .truncate(true)
        .open(path)?;
    Ok((f, false))
}

/// Runs a 6-stage CrystalDiskMark-style direct-I/O sustained benchmark inside `target_dir`
/// and automatically removes its temporary test file on completion or cancellation.
pub fn run_drive_benchmark<F>(
    target_dir: &Path,
    test_bytes: u64,
    cancel: &AtomicBool,
    mut on_progress: F,
) -> Result<BenchmarkMetrics>
where
    F: FnMut(BenchmarkProgress),
{
    let work_dir = resolve_writable_dir_on_volume(target_dir)?;

    let aligned_bytes = (test_bytes / (1024 * 1024)).max(2) * (1024 * 1024);
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0x9001);
    let bench_file = work_dir.join(format!(
        "macrocopy_bench_{}_{}.bin",
        std::process::id(),
        stamp & 0xFFFF
    ));

    let overall_start = Instant::now();
    let res = run_stages(&bench_file, aligned_bytes, cancel, &mut on_progress);
    let _ = std::fs::remove_file(&bench_file);

    res.map(|mut m| {
        m.elapsed_secs = overall_start.elapsed().as_secs_f64().max(0.001);
        m
    })
}

fn run_stages<F>(
    bench_file: &Path,
    total_bytes: u64,
    cancel: &AtomicBool,
    on_progress: &mut F,
) -> Result<BenchmarkMetrics>
where
    F: FnMut(BenchmarkProgress),
{
    let (mut file, direct_io) = open_benchmark_file(bench_file)?;
    let mut metrics = BenchmarkMetrics {
        direct_io,
        ..Default::default()
    };

    // Enforce sustained stress duration on real workloads (>= 32 MiB); keep small unit tests instant.
    let min_stage_secs = if total_bytes >= 32 * 1024 * 1024 {
        REAL_MIN_STAGE_SECS
    } else {
        0.0
    };

    // 4 KiB-aligned incompressible pseudorandom buffers (defeats SSD hardware zero-compression)
    let mut write_buf = AlignedBuf::new(1024 * 1024);
    let mut read_buf = AlignedBuf::new(1024 * 1024);
    let mut seed = 0x1234_5678_9ABC_DEF0u64;
    for chunk in write_buf.as_chunks_mut::<8>().0 {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        chunk.copy_from_slice(&seed.to_le_bytes());
    }

    // 1. SEQ1M Write (sustained full pass + looping if drive completes < min_stage_secs)
    metrics.seq1m_write_mbps = bench_seq_write(
        &mut file,
        total_bytes,
        &write_buf,
        min_stage_secs,
        direct_io,
        BenchmarkStage::Seq1MWrite,
        0,
        cancel,
        on_progress,
    )?;

    // 2. SEQ1M Read
    metrics.seq1m_read_mbps = bench_seq_read(
        &mut file,
        total_bytes,
        &mut read_buf,
        min_stage_secs,
        BenchmarkStage::Seq1MRead,
        1,
        cancel,
        on_progress,
    )?;

    // 3. SEQ128K Write
    metrics.seq128k_write_mbps = bench_seq_write(
        &mut file,
        total_bytes,
        &write_buf[..128 * 1024],
        min_stage_secs,
        direct_io,
        BenchmarkStage::Seq128KWrite,
        2,
        cancel,
        on_progress,
    )?;

    // 4. SEQ128K Read
    metrics.seq128k_read_mbps = bench_seq_read(
        &mut file,
        total_bytes,
        &mut read_buf[..128 * 1024],
        min_stage_secs,
        BenchmarkStage::Seq128KRead,
        3,
        cancel,
        on_progress,
    )?;

    // 5. RND4K Write (sustained random 4 KiB I/Os across the full test file span)
    let (w_mbps, w_iops) = bench_rnd4k(
        &mut file,
        total_bytes,
        true,
        &write_buf[..4096],
        &mut read_buf[..4096],
        min_stage_secs,
        direct_io,
        BenchmarkStage::Rnd4KWrite,
        4,
        cancel,
        on_progress,
    )?;
    metrics.rnd4k_write_mbps = w_mbps;
    metrics.rnd4k_write_iops = w_iops;

    // 6. RND4K Read
    let (r_mbps, r_iops) = bench_rnd4k(
        &mut file,
        total_bytes,
        false,
        &write_buf[..4096],
        &mut read_buf[..4096],
        min_stage_secs,
        direct_io,
        BenchmarkStage::Rnd4KRead,
        5,
        cancel,
        on_progress,
    )?;
    metrics.rnd4k_read_mbps = r_mbps;
    metrics.rnd4k_read_iops = r_iops;

    Ok(metrics)
}

#[allow(clippy::too_many_arguments)]
fn bench_seq_write<F>(
    f: &mut File,
    file_bytes: u64,
    block: &[u8],
    min_secs: f64,
    direct_io: bool,
    stage: BenchmarkStage,
    stage_idx: usize,
    cancel: &AtomicBool,
    on_progress: &mut F,
) -> Result<f64>
where
    F: FnMut(BenchmarkProgress),
{
    let start = Instant::now();
    let mut last_emit = Instant::now();
    let mut window_bytes = 0u64;
    let mut window_start = Instant::now();
    let mut total_done = 0u64;
    let mut passes = 0u32;

    loop {
        f.seek(SeekFrom::Start(0))?;
        let mut pass_done = 0u64;
        while pass_done < file_bytes {
            if cancel.load(Ordering::Relaxed) {
                return Err(MacrocopyError::Cancelled);
            }
            let n = (file_bytes - pass_done).min(block.len() as u64) as usize;
            f.write_all(&block[..n])?;
            pass_done += n as u64;
            total_done += n as u64;
            window_bytes += n as u64;

            if last_emit.elapsed().as_millis() >= 45 {
                let win_el = window_start.elapsed().as_secs_f64().max(0.0005);
                let live_bps = window_bytes as f64 / win_el;
                let total_el = start.elapsed().as_secs_f64();
                let frac = if min_secs > 0.0 && passes >= 1 {
                    (total_el / min_secs).min(0.99) as f32
                } else {
                    let bytes_frac = pass_done as f32 / file_bytes as f32;
                    let time_frac = if min_secs > 0.0 {
                        (total_el / min_secs).min(1.0) as f32
                    } else {
                        bytes_frac
                    };
                    bytes_frac.min(time_frac)
                };
                on_progress(BenchmarkProgress {
                    stage,
                    stage_fraction: frac,
                    overall_fraction: (stage_idx as f32 + frac) / 6.0,
                    live_bps,
                });
                last_emit = Instant::now();
                if win_el >= 0.25 {
                    window_bytes = 0;
                    window_start = Instant::now();
                }
            }
        }
        passes += 1;
        // Stop once at least 1 full pass AND `min_secs` have completed (or cap at 8 passes)
        if start.elapsed().as_secs_f64() >= min_secs || passes >= 8 {
            break;
        }
    }

    if !direct_io {
        f.sync_all()?;
    }
    let elapsed = start.elapsed().as_secs_f64().max(0.0005);
    let bps = total_done as f64 / elapsed;
    on_progress(BenchmarkProgress {
        stage,
        stage_fraction: 1.0,
        overall_fraction: (stage_idx as f32 + 1.0) / 6.0,
        live_bps: bps,
    });
    Ok(bps / (1024.0 * 1024.0))
}

#[allow(clippy::too_many_arguments)]
fn bench_seq_read<F>(
    f: &mut File,
    file_bytes: u64,
    buf: &mut [u8],
    min_secs: f64,
    stage: BenchmarkStage,
    stage_idx: usize,
    cancel: &AtomicBool,
    on_progress: &mut F,
) -> Result<f64>
where
    F: FnMut(BenchmarkProgress),
{
    let start = Instant::now();
    let mut last_emit = Instant::now();
    let mut window_bytes = 0u64;
    let mut window_start = Instant::now();
    let mut total_done = 0u64;
    let mut passes = 0u32;

    loop {
        f.seek(SeekFrom::Start(0))?;
        let mut pass_done = 0u64;
        while pass_done < file_bytes {
            if cancel.load(Ordering::Relaxed) {
                return Err(MacrocopyError::Cancelled);
            }
            let want = (file_bytes - pass_done).min(buf.len() as u64) as usize;
            let n = f.read(&mut buf[..want])?;
            if n == 0 {
                break;
            }
            pass_done += n as u64;
            total_done += n as u64;
            window_bytes += n as u64;

            if last_emit.elapsed().as_millis() >= 45 {
                let win_el = window_start.elapsed().as_secs_f64().max(0.0005);
                let live_bps = window_bytes as f64 / win_el;
                let total_el = start.elapsed().as_secs_f64();
                let frac = if min_secs > 0.0 && passes >= 1 {
                    (total_el / min_secs).min(0.99) as f32
                } else {
                    let bytes_frac = (pass_done as f32 / file_bytes as f32).min(1.0);
                    let time_frac = if min_secs > 0.0 {
                        (total_el / min_secs).min(1.0) as f32
                    } else {
                        bytes_frac
                    };
                    bytes_frac.min(time_frac)
                };
                on_progress(BenchmarkProgress {
                    stage,
                    stage_fraction: frac,
                    overall_fraction: (stage_idx as f32 + frac) / 6.0,
                    live_bps,
                });
                last_emit = Instant::now();
                if win_el >= 0.25 {
                    window_bytes = 0;
                    window_start = Instant::now();
                }
            }
        }
        passes += 1;
        if start.elapsed().as_secs_f64() >= min_secs || passes >= 8 {
            break;
        }
    }

    let elapsed = start.elapsed().as_secs_f64().max(0.0005);
    let bps = total_done as f64 / elapsed;
    on_progress(BenchmarkProgress {
        stage,
        stage_fraction: 1.0,
        overall_fraction: (stage_idx as f32 + 1.0) / 6.0,
        live_bps: bps,
    });
    Ok(bps / (1024.0 * 1024.0))
}

#[allow(clippy::too_many_arguments)]
fn bench_rnd4k<F>(
    f: &mut File,
    total_bytes: u64,
    is_write: bool,
    write_buf: &[u8],
    read_buf: &mut [u8],
    min_secs: f64,
    direct_io: bool,
    stage: BenchmarkStage,
    stage_idx: usize,
    cancel: &AtomicBool,
    on_progress: &mut F,
) -> Result<(f64, f64)>
where
    F: FnMut(BenchmarkProgress),
{
    let total_pages = (total_bytes / 4096).max(1);
    let min_ops: usize = if min_secs > 0.0 { 1024 } else { 512 };
    let max_ops: usize = if min_secs > 0.0 { 120_000 } else { 512 };
    let mut rng = 0xBEEF_CAFE_7711_4209u64;
    let start = Instant::now();
    let mut last_emit = Instant::now();
    let mut window_ops = 0usize;
    let mut window_start = Instant::now();
    let mut ops_done = 0usize;

    while ops_done < max_ops {
        if cancel.load(Ordering::Relaxed) {
            return Err(MacrocopyError::Cancelled);
        }
        rng ^= rng << 13;
        rng ^= rng >> 7;
        rng ^= rng << 17;
        let offset = (rng % total_pages) * 4096;
        f.seek(SeekFrom::Start(offset))?;
        if is_write {
            f.write_all(write_buf)?;
        } else {
            f.read_exact(read_buf)?;
        }
        ops_done += 1;
        window_ops += 1;

        let total_el = start.elapsed().as_secs_f64();
        if last_emit.elapsed().as_millis() >= 45 {
            let win_el = window_start.elapsed().as_secs_f64().max(0.0005);
            let live_bps = (window_ops * 4096) as f64 / win_el;
            let frac = if min_secs > 0.0 {
                (total_el / min_secs).min(0.99) as f32
            } else {
                ops_done as f32 / min_ops as f32
            };
            on_progress(BenchmarkProgress {
                stage,
                stage_fraction: frac,
                overall_fraction: (stage_idx as f32 + frac) / 6.0,
                live_bps,
            });
            last_emit = Instant::now();
            if win_el >= 0.25 {
                window_ops = 0;
                window_start = Instant::now();
            }
        }

        // Stop cleanly once we hit both minimum ops and sustained duration, OR max time cap for slow HDDs
        if (ops_done >= min_ops && total_el >= min_secs) || total_el >= REAL_MAX_RND_SECS {
            break;
        }
    }

    if is_write && !direct_io {
        f.sync_all()?;
    }
    let elapsed = start.elapsed().as_secs_f64().max(0.0005);
    let total_io_bytes = (ops_done * 4096) as f64;
    let bps = total_io_bytes / elapsed;
    let iops = ops_done as f64 / elapsed;
    on_progress(BenchmarkProgress {
        stage,
        stage_fraction: 1.0,
        overall_fraction: (stage_idx as f32 + 1.0) / 6.0,
        live_bps: bps,
    });
    Ok((bps / (1024.0 * 1024.0), iops))
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[test]
    fn quick_drive_benchmark_measures_all_stages_and_cleans_up() {
        let dir = TempDir::new().unwrap();
        let cancel = AtomicBool::new(false);
        let metrics = run_drive_benchmark(dir.path(), 4 * 1024 * 1024, &cancel, |_| {}).unwrap();
        assert!(metrics.seq1m_write_mbps > 0.0);
        assert!(metrics.seq1m_read_mbps > 0.0);
        assert!(metrics.seq128k_write_mbps > 0.0);
        assert!(metrics.seq128k_read_mbps > 0.0);
        assert!(metrics.rnd4k_write_iops > 0.0);
        assert!(metrics.rnd4k_read_iops > 0.0);
        #[cfg(target_os = "windows")]
        assert!(metrics.direct_io);
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 0);
    }

    #[test]
    fn benchmark_handles_os_root_without_admin() {
        let root = if cfg!(windows) {
            Path::new(r"C:\")
        } else {
            Path::new("/")
        };
        let cancel = AtomicBool::new(false);
        let metrics = run_drive_benchmark(root, 4 * 1024 * 1024, &cancel, |_| {}).unwrap();
        assert!(metrics.seq1m_write_mbps > 0.0);
        assert!(metrics.seq1m_read_mbps > 0.0);
    }
}
