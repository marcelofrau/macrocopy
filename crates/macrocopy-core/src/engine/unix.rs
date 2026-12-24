//! Unix (Linux / macOS) I/O helpers and media profile defaults.

use std::fs::{File, OpenOptions};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StorageMedia {
    SsdOrNvme,
    Hdd,
    Unknown,
}

impl StorageMedia {
    pub fn label(self) -> &'static str {
        match self {
            Self::SsdOrNvme => "SSD / NVMe",
            Self::Hdd => "HDD",
            Self::Unknown => "Auto (POSIX)",
        }
    }

    pub fn recommended_small_file_workers(self) -> usize {
        std::thread::available_parallelism()
            .map(|n| n.get().clamp(2, 8))
            .unwrap_or(4)
    }
}

pub fn normalize_long_path(path: &Path) -> PathBuf {
    path.to_path_buf()
}

pub fn open_source_sequential(path: &Path) -> std::io::Result<File> {
    File::open(path)
}

pub fn create_dest_preallocated(path: &Path, expected_size: u64) -> std::io::Result<File> {
    let file = OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .open(path)?;
    if expected_size > 0 {
        let _ = file.set_len(expected_size);
    }
    Ok(file)
}

pub fn detect_storage_media(_path: &Path) -> StorageMedia {
    StorageMedia::Unknown
}
