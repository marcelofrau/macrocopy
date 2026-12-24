//! Windows-specific high-performance file I/O optimizations:
//! - Long path prefix (`\\?\`) support (> 260 chars)
//! - `FILE_FLAG_SEQUENTIAL_SCAN` streaming hints
//! - Pre-allocation via `SetFileInformationByHandle` (`FileEndOfFileInfo`) to prevent NTFS fragmentation
//! - Automatic SSD/NVMe vs. HDD detection via `IOCTL_STORAGE_QUERY_PROPERTY` (`StorageDeviceSeekPenaltyProperty`)

use std::ffi::OsStr;
use std::fs::{File, OpenOptions};
use std::os::windows::ffi::OsStrExt;
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::io::AsRawHandle;
use std::path::{Path, PathBuf};

use windows::Win32::Foundation::{CloseHandle, HANDLE};
use windows::Win32::Storage::FileSystem::{
    CreateFileW, FILE_END_OF_FILE_INFO, FILE_FLAGS_AND_ATTRIBUTES, FILE_SHARE_READ,
    FILE_SHARE_WRITE, FileEndOfFileInfo, OPEN_EXISTING, SetFileInformationByHandle,
};
use windows::Win32::System::IO::DeviceIoControl;
use windows::Win32::System::Ioctl::{
    DEVICE_SEEK_PENALTY_DESCRIPTOR, IOCTL_STORAGE_QUERY_PROPERTY, PropertyStandardQuery,
    STORAGE_PROPERTY_QUERY, StorageDeviceSeekPenaltyProperty,
};
use windows::core::PCWSTR;

const FILE_FLAG_SEQUENTIAL_SCAN: u32 = 0x0800_0000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StorageMedia {
    SsdOrNvme,
    Hdd,
    Unknown,
}

impl StorageMedia {
    pub fn label(self) -> &'static str {
        match self {
            Self::SsdOrNvme => "SSD / NVMe (Parallel Boost)",
            Self::Hdd => "HDD (Sequential Safe)",
            Self::Unknown => "Auto",
        }
    }

    pub fn recommended_small_file_workers(self) -> usize {
        match self {
            Self::SsdOrNvme => std::thread::available_parallelism()
                .map(|n| n.get().clamp(4, 12))
                .unwrap_or(6),
            Self::Hdd => 1,
            Self::Unknown => 4,
        }
    }
}

/// Converts a standard Windows path to an extended-length `\\?\` path when needed.
pub fn normalize_long_path(path: &Path) -> PathBuf {
    let s = path.to_string_lossy();
    if s.starts_with(r"\\?\") || s.starts_with(r"\\.\") {
        return path.to_path_buf();
    }
    if s.len() < 240 {
        return path.to_path_buf();
    }
    if let Some(unc) = s.strip_prefix(r"\\") {
        PathBuf::from(format!(r"\\?\UNC\{unc}"))
    } else if s.len() >= 2 && s.as_bytes()[1] == b':' {
        PathBuf::from(format!(r"\\?\{s}"))
    } else {
        path.to_path_buf()
    }
}

pub fn open_source_sequential(path: &Path) -> std::io::Result<File> {
    let path = normalize_long_path(path);
    OpenOptions::new()
        .read(true)
        .custom_flags(FILE_FLAG_SEQUENTIAL_SCAN)
        .open(path)
}

pub fn create_dest_preallocated(path: &Path, expected_size: u64) -> std::io::Result<File> {
    let path = normalize_long_path(path);
    let file = OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .custom_flags(FILE_FLAG_SEQUENTIAL_SCAN)
        .open(path)?;

    if expected_size > 0 {
        let handle = HANDLE(file.as_raw_handle());
        let info = FILE_END_OF_FILE_INFO {
            EndOfFile: expected_size as i64,
        };
        unsafe {
            let _ = SetFileInformationByHandle(
                handle,
                FileEndOfFileInfo,
                &info as *const FILE_END_OF_FILE_INFO as *const std::ffi::c_void,
                std::mem::size_of::<FILE_END_OF_FILE_INFO>() as u32,
            );
        }
    }

    Ok(file)
}

/// Detects whether the volume backing `path` incurs a rotational seek penalty (HDD) or not (SSD/NVMe).
pub fn detect_storage_media(path: &Path) -> StorageMedia {
    let Some(drive_letter) = extract_drive_letter(path) else {
        return StorageMedia::Unknown;
    };
    let volume_device = format!(r"\\.\{drive_letter}:");
    let wide: Vec<u16> = OsStr::new(&volume_device)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();

    unsafe {
        let Ok(handle) = CreateFileW(
            PCWSTR(wide.as_ptr()),
            0, // No admin privileges required for metadata-only IOCTL query
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            None,
            OPEN_EXISTING,
            FILE_FLAGS_AND_ATTRIBUTES(0),
            None,
        ) else {
            return StorageMedia::Unknown;
        };

        let query = STORAGE_PROPERTY_QUERY {
            PropertyId: StorageDeviceSeekPenaltyProperty,
            QueryType: PropertyStandardQuery,
            AdditionalParameters: [0],
        };
        let mut desc = DEVICE_SEEK_PENALTY_DESCRIPTOR::default();
        let mut bytes_returned = 0u32;

        let ok = DeviceIoControl(
            handle,
            IOCTL_STORAGE_QUERY_PROPERTY,
            Some(&query as *const _ as *const std::ffi::c_void),
            std::mem::size_of::<STORAGE_PROPERTY_QUERY>() as u32,
            Some(&mut desc as *mut _ as *mut std::ffi::c_void),
            std::mem::size_of::<DEVICE_SEEK_PENALTY_DESCRIPTOR>() as u32,
            Some(&mut bytes_returned),
            None,
        )
        .is_ok();

        let _ = CloseHandle(handle);

        if ok {
            if desc.IncursSeekPenalty {
                StorageMedia::Hdd
            } else {
                StorageMedia::SsdOrNvme
            }
        } else {
            StorageMedia::Unknown
        }
    }
}

fn extract_drive_letter(path: &Path) -> Option<char> {
    let s = path.to_string_lossy();
    let stripped = s.strip_prefix(r"\\?\").unwrap_or(&s);
    let mut chars = stripped.chars();
    let first = chars.next()?;
    let second = chars.next()?;
    if first.is_ascii_alphabetic() && second == ':' {
        Some(first.to_ascii_uppercase())
    } else {
        None
    }
}
