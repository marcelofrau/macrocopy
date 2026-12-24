//! Pure-Rust Drive Speed Benchmark Engine (CrystalDiskMark-inspired).
//!
//! Measures Sequential (`SEQ1M`, `SEQ128K`) and Random (`RND4K`) Read & Write throughput (MB/s)
//! and IOPS on any mounted drive or directory, streaming live speed telemetry and automatically
//! removing its temporary test file on completion or cancellation.

use crate::job::resolve_writable_dir_on_volume;
use crate::{MacrocopyError, Result};
use std::fs::{File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BenchmarkSize {
    Quick64MiB,
    Standard256MiB,
    Thorough512MiB,
}

impl BenchmarkSize {
    pub fn label(self) -> &'static str {
        match self {
            Self::Quick64MiB => "64 MiB (Quick)",
            Self::Standard256MiB => "256 MiB (Standard)",
            Self::Thorough512MiB => "512 MiB (Thorough)",
        }
    }

    pub fn bytes(self) -> u64 {
        match self {
            Self::Quick64MiB => 64 * 1024 * 1024,
            Self::Standard256MiB => 256 * 1024 * 1024,
            Self::Thorough512MiB => 512 * 1024 * 1024,
        }
    }

    pub fn all() -> &'static [Self] {
        &[Self::Quick64MiB, Self::Standard256MiB, Self::Thorough512MiB]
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
    pub elapsed_secs: f64,
}

/// Runs a 6-stage CrystalDiskMark-style benchmark inside `target_dir` and cleans up automatically.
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
    let mut metrics = BenchmarkMetrics::default();

    // Keep a single read+write handle open across all 6 stages so AV scanners cannot
    // transiently lock the temp file between close/reopen on Windows.
    let mut file = OpenOptions::new()
        .create(true)
        .read(true)
        .write(true)
        .truncate(true)
        .open(bench_file)?;

    // Pre-fill pseudorandom buffer so storage controllers cannot compress zeros
    let mut buf_1m = vec![0u8; 1024 * 1024];
    let mut seed = 0x1234_5678_9ABC_DEF0u64;
    for chunk in buf_1m.as_chunks_mut::<8>().0 {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        chunk.copy_from_slice(&seed.to_le_bytes());
    }

    // 1. SEQ1M Write
    metrics.seq1m_write_mbps = bench_seq_write(
        &mut file,
        total_bytes,
        &buf_1m,
        BenchmarkStage::Seq1MWrite,
        0,
        cancel,
        on_progress,
    )?;

    // 2. SEQ1M Read
    metrics.seq1m_read_mbps = bench_seq_read(
        &mut file,
        total_bytes,
        1024 * 1024,
        BenchmarkStage::Seq1MRead,
        1,
        cancel,
        on_progress,
    )?;

    // 3. SEQ128K Write
    metrics.seq128k_write_mbps = bench_seq_write(
        &mut file,
        total_bytes,
        &buf_1m[..128 * 1024],
        BenchmarkStage::Seq128KWrite,
        2,
        cancel,
        on_progress,
    )?;

    // 4. SEQ128K Read
    metrics.seq128k_read_mbps = bench_seq_read(
        &mut file,
        total_bytes,
        128 * 1024,
        BenchmarkStage::Seq128KRead,
        3,
        cancel,
        on_progress,
    )?;

    // 5. RND4K Write (capped at 4096 random I/Os so even HDDs finish swiftly)
    let rnd_ops = ((total_bytes / 4096) as usize).clamp(512, 4096);
    let (w_mbps, w_iops) = bench_rnd4k(
        &mut file,
        total_bytes,
        rnd_ops,
        true,
        &buf_1m[..4096],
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
        rnd_ops,
        false,
        &buf_1m[..4096],
        BenchmarkStage::Rnd4KRead,
        5,
        cancel,
        on_progress,
    )?;
    metrics.rnd4k_read_mbps = r_mbps;
    metrics.rnd4k_read_iops = r_iops;

    Ok(metrics)
}

fn bench_seq_write<F>(
    f: &mut File,
    total_bytes: u64,
    block: &[u8],
    stage: BenchmarkStage,
    stage_idx: usize,
    cancel: &AtomicBool,
    on_progress: &mut F,
) -> Result<f64>
where
    F: FnMut(BenchmarkProgress),
{
    f.seek(SeekFrom::Start(0))?;
    let start = Instant::now();
    let mut last_emit = Instant::now();
    let mut done = 0u64;

    while done < total_bytes {
        if cancel.load(Ordering::Relaxed) {
            return Err(MacrocopyError::Cancelled);
        }
        let n = (total_bytes - done).min(block.len() as u64) as usize;
        f.write_all(&block[..n])?;
        done += n as u64;
        if last_emit.elapsed().as_millis() >= 55 {
            let el = start.elapsed().as_secs_f64().max(0.0005);
            let frac = done as f32 / total_bytes as f32;
            on_progress(BenchmarkProgress {
                stage,
                stage_fraction: frac,
                overall_fraction: (stage_idx as f32 + frac) / 6.0,
                live_bps: done as f64 / el,
            });
            last_emit = Instant::now();
        }
    }
    f.sync_all()?;
    let elapsed = start.elapsed().as_secs_f64().max(0.0005);
    let bps = done as f64 / elapsed;
    on_progress(BenchmarkProgress {
        stage,
        stage_fraction: 1.0,
        overall_fraction: (stage_idx as f32 + 1.0) / 6.0,
        live_bps: bps,
    });
    Ok(bps / (1024.0 * 1024.0))
}

fn bench_seq_read<F>(
    f: &mut File,
    total_bytes: u64,
    block_size: usize,
    stage: BenchmarkStage,
    stage_idx: usize,
    cancel: &AtomicBool,
    on_progress: &mut F,
) -> Result<f64>
where
    F: FnMut(BenchmarkProgress),
{
    f.seek(SeekFrom::Start(0))?;
    let mut buf = vec![0u8; block_size];
    let start = Instant::now();
    let mut last_emit = Instant::now();
    let mut done = 0u64;

    while done < total_bytes {
        if cancel.load(Ordering::Relaxed) {
            return Err(MacrocopyError::Cancelled);
        }
        let n = f.read(&mut buf)?;
        if n == 0 {
            break;
        }
        done += n as u64;
        if last_emit.elapsed().as_millis() >= 55 {
            let el = start.elapsed().as_secs_f64().max(0.0005);
            let frac = (done as f32 / total_bytes as f32).min(1.0);
            on_progress(BenchmarkProgress {
                stage,
                stage_fraction: frac,
                overall_fraction: (stage_idx as f32 + frac) / 6.0,
                live_bps: done as f64 / el,
            });
            last_emit = Instant::now();
        }
    }
    let elapsed = start.elapsed().as_secs_f64().max(0.0005);
    let bps = done as f64 / elapsed;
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
    ops: usize,
    is_write: bool,
    write_buf: &[u8],
    stage: BenchmarkStage,
    stage_idx: usize,
    cancel: &AtomicBool,
    on_progress: &mut F,
) -> Result<(f64, f64)>
where
    F: FnMut(BenchmarkProgress),
{
    let total_pages = (total_bytes / 4096).max(1);
    let mut read_buf = [0u8; 4096];
    let mut rng = 0xBEEF_CAFE_7711_4209u64;
    let start = Instant::now();
    let mut last_emit = Instant::now();

    for i in 0..ops {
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
            f.read_exact(&mut read_buf)?;
        }
        if last_emit.elapsed().as_millis() >= 55 {
            let el = start.elapsed().as_secs_f64().max(0.0005);
            let bytes = ((i + 1) * 4096) as f64;
            let frac = (i + 1) as f32 / ops as f32;
            on_progress(BenchmarkProgress {
                stage,
                stage_fraction: frac,
                overall_fraction: (stage_idx as f32 + frac) / 6.0,
                live_bps: bytes / el,
            });
            last_emit = Instant::now();
        }
    }
    if is_write {
        f.sync_all()?;
    }
    let elapsed = start.elapsed().as_secs_f64().max(0.0005);
    let total_io_bytes = (ops * 4096) as f64;
    let bps = total_io_bytes / elapsed;
    let iops = ops as f64 / elapsed;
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
