//! Pure-Rust Fake Flash / MicroSD Capacity Tester (H2testw / ValiDrive style).
//!
//! Detects counterfeit USB drives and microSD cards whose firmware advertises fake capacity
//! (e.g. "1 TB" card that actually wraps around or returns zeros after 32 GB):
//! - Writes non-destructive chunk files (`macrocopy_h2w_XXXX.bin`) containing unique
//!   offset-keyed BLAKE3 XOF pseudorandom data across the target volume's free space
//! - Reads back every block and verifies exact cryptographic equality
//! - Automatically cleans up all temporary test files on completion or cancellation

use crate::{MacrocopyError, Result};
use std::fs::File;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

const BLOCK_SIZE: usize = 1024 * 1024; // 1 MiB verification blocks
const MAX_FILE_BYTES: u64 = 1024 * 1024 * 1024; // 1 GiB per chunk file (FAT32-safe!)

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FlashTestPhase {
    Writing,
    Verifying,
    Cleaning,
}

#[derive(Debug, Clone)]
pub struct FlashTestProgress {
    pub phase: FlashTestPhase,
    pub bytes_done: u64,
    pub bytes_target: u64,
    pub speed_bps: f64,
    pub corrupted_bytes: u64,
}

#[derive(Debug, Clone)]
pub struct FlashTestReport {
    pub bytes_tested: u64,
    pub bytes_valid: u64,
    pub bytes_corrupted: u64,
    pub first_corruption_offset: Option<u64>,
    pub write_avg_bps: f64,
    pub verify_avg_bps: f64,
    pub is_genuine: bool,
    pub elapsed_secs: f64,
}

/// Generates a deterministic, unique cryptographic pattern for a given session nonce & block index.
/// Impossible for counterfeit flash controllers to spoof by deduplicating or wrapping sectors.
pub fn fill_keyed_block(nonce: u64, block_index: u64, out: &mut [u8]) {
    let mut hasher = blake3::Hasher::new();
    hasher.update(b"MACROCOPY-FLASH-TEST-V1");
    hasher.update(&nonce.to_le_bytes());
    hasher.update(&block_index.to_le_bytes());
    let mut xof = hasher.finalize_xof();
    xof.fill(out);
}

/// Runs a non-destructive write + read-back cryptographic capacity test inside `target_dir`.
/// `test_bytes` controls how many bytes of free space to test (rounded down to 1 MiB blocks, min 1 MiB).
pub fn run_flash_capacity_test<F>(
    target_dir: &Path,
    test_bytes: u64,
    cancel: &AtomicBool,
    mut on_progress: F,
) -> Result<FlashTestReport>
where
    F: FnMut(FlashTestProgress),
{
    if !target_dir.exists() {
        return Err(MacrocopyError::InvalidPath(format!(
            "Target path does not exist: {}",
            target_dir.display()
        )));
    }

    let total_blocks = (test_bytes / BLOCK_SIZE as u64).max(1);
    let aligned_target = total_blocks * BLOCK_SIZE as u64;
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0x4271_8819_2026);

    let test_folder = target_dir.join(format!(".macrocopy_flashtest_{}", nonce & 0xFFFF));
    std::fs::create_dir_all(&test_folder)?;

    let overall_start = Instant::now();
    let result = run_test_inner(
        &test_folder,
        nonce,
        total_blocks,
        aligned_target,
        cancel,
        &mut on_progress,
    );

    // Always clean up temporary test files even on error or cancel
    on_progress(FlashTestProgress {
        phase: FlashTestPhase::Cleaning,
        bytes_done: aligned_target,
        bytes_target: aligned_target,
        speed_bps: 0.0,
        corrupted_bytes: 0,
    });
    let _ = std::fs::remove_dir_all(&test_folder);

    result.map(|mut rep| {
        rep.elapsed_secs = overall_start.elapsed().as_secs_f64().max(0.001);
        rep
    })
}

fn run_test_inner<F>(
    test_folder: &Path,
    nonce: u64,
    total_blocks: u64,
    aligned_target: u64,
    cancel: &AtomicBool,
    on_progress: &mut F,
) -> Result<FlashTestReport>
where
    F: FnMut(FlashTestProgress),
{
    let blocks_per_file = (MAX_FILE_BYTES / BLOCK_SIZE as u64).max(1);
    let mut created_files: Vec<(PathBuf, u64, u64)> = Vec::new(); // (path, start_block, count)

    // Phase 1: Write unique keyed blocks
    let write_start = Instant::now();
    let mut last_emit = Instant::now();
    let mut buf = vec![0u8; BLOCK_SIZE];
    let mut written_blocks = 0u64;
    let mut file_idx = 0usize;

    while written_blocks < total_blocks {
        if cancel.load(Ordering::Relaxed) {
            return Err(MacrocopyError::Cancelled);
        }
        let start_blk = written_blocks;
        let chunk_blocks = (total_blocks - written_blocks).min(blocks_per_file);
        let fpath = test_folder.join(format!("chunk_{file_idx:04}.h2w"));
        let mut f = File::create(&fpath)?;

        let mut actually_written = 0u64;
        for b in 0..chunk_blocks {
            if cancel.load(Ordering::Relaxed) {
                return Err(MacrocopyError::Cancelled);
            }
            fill_keyed_block(nonce, start_blk + b, &mut buf);
            if let Err(e) = f.write_all(&buf) {
                // Disk ran out of space early — stop writing & verify what was written
                if actually_written > 0 {
                    let _ = f.sync_all();
                    created_files.push((fpath.clone(), start_blk, actually_written));
                    break;
                }
                return Err(MacrocopyError::Io(e));
            }
            actually_written += 1;
            written_blocks += 1;

            if last_emit.elapsed().as_millis() >= 60 {
                let done_bytes = written_blocks * BLOCK_SIZE as u64;
                let el = write_start.elapsed().as_secs_f64().max(0.001);
                on_progress(FlashTestProgress {
                    phase: FlashTestPhase::Writing,
                    bytes_done: done_bytes,
                    bytes_target: aligned_target,
                    speed_bps: done_bytes as f64 / el,
                    corrupted_bytes: 0,
                });
                last_emit = Instant::now();
            }
        }
        f.sync_all()?;
        if actually_written == chunk_blocks {
            created_files.push((fpath, start_blk, actually_written));
        } else {
            break;
        }
        file_idx += 1;
    }

    let bytes_written = written_blocks * BLOCK_SIZE as u64;
    let write_avg_bps = bytes_written as f64 / write_start.elapsed().as_secs_f64().max(0.001);

    // Phase 2: Read back & cryptographically verify every written block
    let verify_start = Instant::now();
    let mut expected_buf = vec![0u8; BLOCK_SIZE];
    let mut read_buf = vec![0u8; BLOCK_SIZE];
    let mut bytes_valid = 0u64;
    let mut bytes_corrupted = 0u64;
    let mut first_corruption_offset: Option<u64> = None;
    let mut verified_blocks = 0u64;

    for (fpath, start_blk, count) in &created_files {
        let mut f = File::open(fpath)?;
        for b in 0..*count {
            if cancel.load(Ordering::Relaxed) {
                return Err(MacrocopyError::Cancelled);
            }
            let blk_id = start_blk + b;
            fill_keyed_block(nonce, blk_id, &mut expected_buf);
            let offset = blk_id * BLOCK_SIZE as u64;
            match f.read_exact(&mut read_buf) {
                Ok(()) if read_buf == expected_buf => {
                    bytes_valid += BLOCK_SIZE as u64;
                }
                _ => {
                    bytes_corrupted += BLOCK_SIZE as u64;
                    if first_corruption_offset.is_none() {
                        first_corruption_offset = Some(offset);
                    }
                }
            }
            verified_blocks += 1;

            if last_emit.elapsed().as_millis() >= 60 {
                let done_bytes = verified_blocks * BLOCK_SIZE as u64;
                let el = verify_start.elapsed().as_secs_f64().max(0.001);
                on_progress(FlashTestProgress {
                    phase: FlashTestPhase::Verifying,
                    bytes_done: done_bytes,
                    bytes_target: bytes_written,
                    speed_bps: done_bytes as f64 / el,
                    corrupted_bytes: bytes_corrupted,
                });
                last_emit = Instant::now();
            }
        }
    }

    let verify_avg_bps = bytes_written as f64 / verify_start.elapsed().as_secs_f64().max(0.001);
    Ok(FlashTestReport {
        bytes_tested: bytes_written,
        bytes_valid,
        bytes_corrupted,
        first_corruption_offset,
        write_avg_bps,
        verify_avg_bps,
        is_genuine: bytes_corrupted == 0 && bytes_valid == bytes_written && bytes_written > 0,
        elapsed_secs: 0.0,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[test]
    fn genuine_storage_passes_and_cleans_up() {
        let dir = TempDir::new().unwrap();
        let cancel = AtomicBool::new(false);
        let rep = run_flash_capacity_test(dir.path(), 4 * 1024 * 1024, &cancel, |_| {}).unwrap();
        assert!(rep.is_genuine);
        assert_eq!(rep.bytes_tested, 4 * 1024 * 1024);
        assert_eq!(rep.bytes_valid, 4 * 1024 * 1024);
        assert_eq!(rep.bytes_corrupted, 0);
        assert!(rep.first_corruption_offset.is_none());
        // Verify temp directory was completely cleaned up
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 0);
    }

    #[test]
    fn keyed_blocks_are_unique_per_offset() {
        let mut a = vec![0u8; 4096];
        let mut b = vec![0u8; 4096];
        fill_keyed_block(12345, 0, &mut a);
        fill_keyed_block(12345, 1, &mut b);
        assert_ne!(a, b);
    }
}
