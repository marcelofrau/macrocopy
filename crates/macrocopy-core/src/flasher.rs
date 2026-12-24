//! Pure-Rust Raw Image Flasher & Volume Backup Engine (balenaEtcher / Win32DiskImager / Rufus DD style).
//!
//! - Flashes `.img`, `.iso`, and streaming gzip-compressed `.img.gz` / `.iso.gz` directly onto removable drives
//! - Streaming BLAKE3 verification read-back after writing to prove every sector arrived intact
//! - Backup / Clone mode: reads a volume into a raw `.img` or gzip-compressed `.img.gz` image file
//! - Strict OS-drive protection (refuses `C:\` / `/` under all circumstances)

use crate::formatter::validate_format_target;
use crate::{MacrocopyError, Result};
use flate2::Compression;
use flate2::read::GzDecoder;
use flate2::write::GzEncoder;
use std::fs::File;
use std::io::{BufReader, Read, Seek, SeekFrom, Write};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FlashPhase {
    Writing,
    Verifying,
    Reading,
}

#[derive(Debug, Clone)]
pub struct FlashProgress {
    pub phase: FlashPhase,
    pub bytes_done: u64,
    pub bytes_total: Option<u64>,
    pub speed_bps: f64,
}

#[derive(Debug, Clone)]
pub struct FlashReport {
    pub bytes_processed: u64,
    pub blake3_hash: String,
    pub verified: bool,
    pub elapsed_secs: f64,
    pub avg_speed_bps: f64,
}

fn is_gzip_path(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("gz"))
}

/// Flashes a raw `.img`/`.iso` or gzip-compressed `.img.gz` image to any seekable target stream,
/// with optional full BLAKE3 read-back verification.
pub fn flash_image_to_stream<S, F>(
    image_path: &Path,
    target: &mut S,
    verify_after_write: bool,
    cancel: &AtomicBool,
    mut on_progress: F,
) -> Result<FlashReport>
where
    S: Read + Write + Seek,
    F: FnMut(FlashProgress),
{
    let src_file = File::open(image_path)?;
    let compressed = is_gzip_path(image_path);
    let expected_total = if compressed {
        None
    } else {
        Some(src_file.metadata()?.len())
    };

    let mut reader: Box<dyn Read> = if compressed {
        Box::new(GzDecoder::new(BufReader::with_capacity(
            1024 * 1024,
            src_file,
        )))
    } else {
        Box::new(BufReader::with_capacity(1024 * 1024, src_file))
    };

    target.seek(SeekFrom::Start(0))?;
    let start = Instant::now();
    let mut last_emit = Instant::now();
    let mut buf = vec![0u8; 1024 * 1024]; // 1 MiB aligned sectors
    let mut write_hasher = blake3::Hasher::new();
    let mut total_written = 0u64;

    loop {
        if cancel.load(Ordering::Relaxed) {
            return Err(MacrocopyError::Cancelled);
        }
        let n = read_full_chunk(&mut reader, &mut buf)?;
        if n == 0 {
            break;
        }
        // Pad final partial sector to 512-byte boundary for raw block devices
        let aligned = if n % 512 == 0 {
            n
        } else {
            let padded = n.div_ceil(512) * 512;
            buf[n..padded].fill(0);
            padded
        };
        target.write_all(&buf[..aligned])?;
        write_hasher.update(&buf[..n]);
        total_written += n as u64;

        if last_emit.elapsed().as_millis() >= 60 {
            let elapsed = start.elapsed().as_secs_f64().max(0.001);
            on_progress(FlashProgress {
                phase: FlashPhase::Writing,
                bytes_done: total_written,
                bytes_total: expected_total,
                speed_bps: total_written as f64 / elapsed,
            });
            last_emit = Instant::now();
        }
    }
    target.flush()?;

    let write_hash = write_hasher.finalize().to_hex().to_string();
    let elapsed_write = start.elapsed().as_secs_f64().max(0.001);
    on_progress(FlashProgress {
        phase: FlashPhase::Writing,
        bytes_done: total_written,
        bytes_total: Some(total_written),
        speed_bps: total_written as f64 / elapsed_write,
    });

    let mut verified = false;
    if verify_after_write {
        target.seek(SeekFrom::Start(0))?;
        let verify_start = Instant::now();
        let mut read_hasher = blake3::Hasher::new();
        let mut remaining = total_written;
        let mut verify_done = 0u64;

        while remaining > 0 {
            if cancel.load(Ordering::Relaxed) {
                return Err(MacrocopyError::Cancelled);
            }
            let to_read = remaining.min(buf.len() as u64) as usize;
            let aligned = to_read.div_ceil(512) * 512;
            let mut got = 0usize;
            while got < aligned {
                let n = target.read(&mut buf[got..aligned])?;
                if n == 0 {
                    break;
                }
                got += n;
            }
            let valid = got.min(to_read);
            if valid == 0 {
                return Err(MacrocopyError::Config(
                    "Unexpected EOF while reading back target drive during verification.".into(),
                ));
            }
            read_hasher.update(&buf[..valid]);
            remaining -= valid as u64;
            verify_done += valid as u64;

            if last_emit.elapsed().as_millis() >= 60 {
                let vel = verify_start.elapsed().as_secs_f64().max(0.001);
                on_progress(FlashProgress {
                    phase: FlashPhase::Verifying,
                    bytes_done: verify_done,
                    bytes_total: Some(total_written),
                    speed_bps: verify_done as f64 / vel,
                });
                last_emit = Instant::now();
            }
        }

        let read_hash = read_hasher.finalize().to_hex().to_string();
        if read_hash != write_hash {
            return Err(MacrocopyError::ChecksumMismatch {
                source_hash: write_hash,
                dest_hash: read_hash,
            });
        }
        verified = true;
    }

    let total_elapsed = start.elapsed().as_secs_f64().max(0.001);
    Ok(FlashReport {
        bytes_processed: total_written,
        blake3_hash: write_hash,
        verified,
        elapsed_secs: total_elapsed,
        avg_speed_bps: total_written as f64 / total_elapsed,
    })
}

/// Backs up / clones a readable volume stream into a raw `.img` or gzip-compressed `.img.gz` file.
pub fn backup_stream_to_image<R, F>(
    source: &mut R,
    total_bytes: u64,
    dest_path: &Path,
    compress_gzip: bool,
    cancel: &AtomicBool,
    mut on_progress: F,
) -> Result<FlashReport>
where
    R: Read + Seek,
    F: FnMut(FlashProgress),
{
    source.seek(SeekFrom::Start(0))?;
    if let Some(parent) = dest_path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let out_file = File::create(dest_path)?;
    let mut writer: Box<dyn Write> = if compress_gzip || is_gzip_path(dest_path) {
        Box::new(GzEncoder::new(out_file, Compression::fast()))
    } else {
        Box::new(out_file)
    };

    let start = Instant::now();
    let mut last_emit = Instant::now();
    let mut buf = vec![0u8; 1024 * 1024];
    let mut hasher = blake3::Hasher::new();
    let mut remaining = total_bytes;
    let mut done = 0u64;

    while remaining > 0 {
        if cancel.load(Ordering::Relaxed) {
            return Err(MacrocopyError::Cancelled);
        }
        let want = remaining.min(buf.len() as u64) as usize;
        let n = source.read(&mut buf[..want])?;
        if n == 0 {
            break;
        }
        writer.write_all(&buf[..n])?;
        hasher.update(&buf[..n]);
        remaining -= n as u64;
        done += n as u64;

        if last_emit.elapsed().as_millis() >= 60 {
            let el = start.elapsed().as_secs_f64().max(0.001);
            on_progress(FlashProgress {
                phase: FlashPhase::Reading,
                bytes_done: done,
                bytes_total: Some(total_bytes),
                speed_bps: done as f64 / el,
            });
            last_emit = Instant::now();
        }
    }

    writer.flush()?;
    let elapsed = start.elapsed().as_secs_f64().max(0.001);
    let hash = hasher.finalize().to_hex().to_string();
    on_progress(FlashProgress {
        phase: FlashPhase::Reading,
        bytes_done: done,
        bytes_total: Some(total_bytes),
        speed_bps: done as f64 / elapsed,
    });

    Ok(FlashReport {
        bytes_processed: done,
        blake3_hash: hash,
        verified: false,
        elapsed_secs: elapsed,
        avg_speed_bps: done as f64 / elapsed,
    })
}

fn read_full_chunk<R: Read>(reader: &mut R, buf: &mut [u8]) -> std::io::Result<usize> {
    let mut filled = 0;
    while filled < buf.len() {
        let n = reader.read(&mut buf[filled..])?;
        if n == 0 {
            break;
        }
        filled += n;
    }
    Ok(filled)
}

/// Flashes an image onto a real OS volume after passing strict OS-drive safety checks.
pub fn flash_image_to_volume<F>(
    image_path: &Path,
    volume_path: &Path,
    verify_after_write: bool,
    cancel: &AtomicBool,
    on_progress: F,
) -> Result<FlashReport>
where
    F: FnMut(FlashProgress),
{
    validate_format_target(volume_path)?;
    if !image_path.is_file() {
        return Err(MacrocopyError::InvalidPath(format!(
            "Image file not found: {}",
            image_path.display()
        )));
    }

    #[cfg(target_os = "windows")]
    {
        with_locked_windows_volume(volume_path, |file, _vol_bytes| {
            flash_image_to_stream(image_path, file, verify_after_write, cancel, on_progress)
        })
    }

    #[cfg(not(target_os = "windows"))]
    {
        let mut dev = std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .open(volume_path)?;
        flash_image_to_stream(
            image_path,
            &mut dev,
            verify_after_write,
            cancel,
            on_progress,
        )
    }
}

/// Backs up a real OS volume into a `.img` or `.img.gz` file.
pub fn backup_volume_to_image<F>(
    volume_path: &Path,
    dest_path: &Path,
    compress_gzip: bool,
    cancel: &AtomicBool,
    on_progress: F,
) -> Result<FlashReport>
where
    F: FnMut(FlashProgress),
{
    validate_format_target(volume_path)?;

    #[cfg(target_os = "windows")]
    {
        with_locked_windows_volume(volume_path, |file, vol_bytes| {
            backup_stream_to_image(
                file,
                vol_bytes,
                dest_path,
                compress_gzip,
                cancel,
                on_progress,
            )
        })
    }

    #[cfg(not(target_os = "windows"))]
    {
        let mut dev = File::open(volume_path)?;
        let total = dev.seek(SeekFrom::End(0))?;
        backup_stream_to_image(
            &mut dev,
            total,
            dest_path,
            compress_gzip,
            cancel,
            on_progress,
        )
    }
}

#[cfg(target_os = "windows")]
fn with_locked_windows_volume<T, F>(volume_path: &Path, op: F) -> Result<T>
where
    F: FnOnce(&mut File, u64) -> Result<T>,
{
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use std::os::windows::io::FromRawHandle;
    use windows::Win32::Storage::FileSystem::{
        CreateFileW, FILE_FLAGS_AND_ATTRIBUTES, FILE_GENERIC_READ, FILE_GENERIC_WRITE,
        FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
    };
    use windows::Win32::System::IO::DeviceIoControl;
    use windows::Win32::System::Ioctl::{
        FSCTL_DISMOUNT_VOLUME, FSCTL_LOCK_VOLUME, FSCTL_UNLOCK_VOLUME, GET_LENGTH_INFORMATION,
        IOCTL_DISK_GET_LENGTH_INFO,
    };
    use windows::core::PCWSTR;

    let s = volume_path.to_string_lossy();
    let drive_letter = s
        .chars()
        .next()
        .filter(|c| c.is_ascii_alphabetic())
        .map(|c| c.to_ascii_uppercase())
        .ok_or_else(|| MacrocopyError::InvalidPath("Expected a Windows drive like E:\\".into()))?;

    let dev_path = format!(r"\\.\{drive_letter}:");
    let wide: Vec<u16> = OsStr::new(&dev_path)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();

    unsafe {
        let handle = CreateFileW(
            PCWSTR(wide.as_ptr()),
            (FILE_GENERIC_READ | FILE_GENERIC_WRITE).0,
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            None,
            OPEN_EXISTING,
            FILE_FLAGS_AND_ATTRIBUTES(0),
            None,
        )
        .map_err(|e| {
            MacrocopyError::Config(format!(
                "Cannot open raw volume {drive_letter}: — run Macrocopy as Administrator ({e})"
            ))
        })?;

        let mut bytes_ret = 0u32;
        DeviceIoControl(
            handle,
            FSCTL_LOCK_VOLUME,
            None,
            0,
            None,
            0,
            Some(&mut bytes_ret),
            None,
        )
        .map_err(|e| {
            MacrocopyError::Config(format!(
                "Cannot lock {drive_letter}: — close open files/Explorer windows on this drive ({e})"
            ))
        })?;

        let _ = DeviceIoControl(
            handle,
            FSCTL_DISMOUNT_VOLUME,
            None,
            0,
            None,
            0,
            Some(&mut bytes_ret),
            None,
        );

        let mut len_info = GET_LENGTH_INFORMATION::default();
        DeviceIoControl(
            handle,
            IOCTL_DISK_GET_LENGTH_INFO,
            None,
            0,
            Some(&mut len_info as *mut _ as *mut std::ffi::c_void),
            std::mem::size_of::<GET_LENGTH_INFORMATION>() as u32,
            Some(&mut bytes_ret),
            None,
        )
        .map_err(|e| MacrocopyError::Config(format!("Cannot query volume size: {e}")))?;

        let volume_bytes = len_info.Length.max(0) as u64;
        let mut raw_file = File::from_raw_handle(handle.0);
        let result = op(&mut raw_file, volume_bytes);

        let _ = DeviceIoControl(
            handle,
            FSCTL_UNLOCK_VOLUME,
            None,
            0,
            None,
            0,
            Some(&mut bytes_ret),
            None,
        );
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;
    use tempfile::TempDir;

    #[test]
    fn flash_raw_img_verify_and_backup_roundtrip() {
        let dir = TempDir::new().unwrap();
        let src_img = dir.path().join("retro_os.img");
        let payload: Vec<u8> = (0..(128 * 1024)).map(|i| (i * 37 % 251) as u8).collect();
        std::fs::write(&src_img, &payload).unwrap();

        let mut fake_disk = Cursor::new(vec![0u8; 256 * 1024]);
        let cancel = AtomicBool::new(false);
        let rep = flash_image_to_stream(&src_img, &mut fake_disk, true, &cancel, |_| {}).unwrap();
        assert!(rep.verified);
        assert_eq!(rep.bytes_processed, payload.len() as u64);
        assert_eq!(&fake_disk.get_ref()[..payload.len()], &payload[..]);

        // Backup back out to a gzip-compressed image and re-flash to verify streaming .gz!
        let backup_gz = dir.path().join("backup.img.gz");
        let back_rep = backup_stream_to_image(
            &mut fake_disk,
            payload.len() as u64,
            &backup_gz,
            true,
            &cancel,
            |_| {},
        )
        .unwrap();
        assert_eq!(back_rep.blake3_hash, rep.blake3_hash);

        let mut second_disk = Cursor::new(vec![0u8; 256 * 1024]);
        let gz_rep =
            flash_image_to_stream(&backup_gz, &mut second_disk, true, &cancel, |_| {}).unwrap();
        assert!(gz_rep.verified);
        assert_eq!(gz_rep.blake3_hash, rep.blake3_hash);
        assert_eq!(&second_disk.get_ref()[..payload.len()], &payload[..]);
    }
}
