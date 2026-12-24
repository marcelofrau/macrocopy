//! Streaming file integrity verification supporting BLAKE3, xxHash3, and SHA-256.

use crate::job::HashAlgorithm;
use crate::{MacrocopyError, Result};
use sha2::{Digest, Sha256};
use std::fs::File;
use std::io::Read;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use xxhash_rust::xxh3::Xxh3;

pub enum StreamHasher {
    None,
    Blake3(Box<blake3::Hasher>),
    XxHash3(Box<Xxh3>),
    Sha256(Box<Sha256>),
}

impl StreamHasher {
    pub fn new(algo: HashAlgorithm) -> Self {
        match algo {
            HashAlgorithm::None => Self::None,
            HashAlgorithm::Blake3 => Self::Blake3(Box::new(blake3::Hasher::new())),
            HashAlgorithm::XxHash3 => Self::XxHash3(Box::new(Xxh3::new())),
            HashAlgorithm::Sha256 => Self::Sha256(Box::new(Sha256::new())),
        }
    }

    #[inline]
    pub fn update(&mut self, data: &[u8]) {
        match self {
            Self::None => {}
            Self::Blake3(h) => {
                h.update(data);
            }
            Self::XxHash3(h) => {
                h.update(data);
            }
            Self::Sha256(h) => {
                h.update(data);
            }
        }
    }

    pub fn finalize_hex(self) -> Option<String> {
        match self {
            Self::None => None,
            Self::Blake3(h) => Some(h.finalize().to_hex().to_string()),
            Self::XxHash3(h) => Some(format!("{:032x}", h.digest128())),
            Self::Sha256(h) => {
                let bytes = h.finalize();
                let mut hex = String::with_capacity(bytes.len() * 2);
                for b in bytes {
                    use std::fmt::Write;
                    let _ = write!(&mut hex, "{:02x}", b);
                }
                Some(hex)
            }
        }
    }
}

/// Computes the checksum of a file on disk with cooperative cancellation, pause check, and progress callback.
pub fn hash_file<F, P>(
    path: &Path,
    algo: HashAlgorithm,
    buffer_size: usize,
    cancel: &AtomicBool,
    mut wait_if_paused: P,
    mut on_bytes: F,
) -> Result<Option<String>>
where
    F: FnMut(u64),
    P: FnMut() -> bool,
{
    if algo == HashAlgorithm::None {
        return Ok(None);
    }

    let mut file = open_for_sequential_read(path)?;
    let mut hasher = StreamHasher::new(algo);
    let mut buf = vec![0u8; buffer_size.clamp(64 * 1024, 16 * 1024 * 1024)];
    let mut total = 0u64;

    loop {
        if cancel.load(Ordering::Relaxed) || !wait_if_paused() {
            return Err(MacrocopyError::Cancelled);
        }
        let n = file.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
        total += n as u64;
        on_bytes(total);
    }

    Ok(hasher.finalize_hex())
}

fn open_for_sequential_read(path: &Path) -> std::io::Result<File> {
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::fs::OpenOptionsExt;
        const FILE_FLAG_SEQUENTIAL_SCAN: u32 = 0x0800_0000;
        std::fs::OpenOptions::new()
            .read(true)
            .custom_flags(FILE_FLAG_SEQUENTIAL_SCAN)
            .open(path)
    }
    #[cfg(not(target_os = "windows"))]
    {
        File::open(path)
    }
}
