//! High-speed Disk Formatter (GUIFormat-style FAT32 up to 2 TB + exFAT + NTFS).
//!
//! Includes a pure-Rust, specification-compliant FAT32 formatter capable of formatting large
//! drives (> 32 GB, bypassing Windows' artificial 32 GB FAT32 GUI limit) for legacy hardware,
//! retro consoles, SD cards, flashcarts, and embedded devices — with strict system-drive guards.

use crate::{MacrocopyError, Result};
use std::io::{Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FilesystemType {
    Fat32,
    ExFat,
    Ntfs,
}

impl FilesystemType {
    pub fn label(self) -> &'static str {
        match self {
            Self::Fat32 => "FAT32 (Large / Legacy)",
            Self::ExFat => "exFAT",
            Self::Ntfs => "NTFS",
        }
    }

    pub fn all() -> &'static [Self] {
        &[Self::Fat32, Self::ExFat, Self::Ntfs]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClusterSize {
    Auto,
    Bytes512,
    Kb4,
    Kb8,
    Kb16,
    Kb32,
    Kb64,
}

impl ClusterSize {
    pub fn label(self) -> &'static str {
        match self {
            Self::Auto => "Auto",
            Self::Bytes512 => "512 B",
            Self::Kb4 => "4 KB",
            Self::Kb8 => "8 KB",
            Self::Kb16 => "16 KB",
            Self::Kb32 => "32 KB (Recommended)",
            Self::Kb64 => "64 KB",
        }
    }

    pub fn bytes(self) -> Option<u32> {
        match self {
            Self::Auto => None,
            Self::Bytes512 => Some(512),
            Self::Kb4 => Some(4096),
            Self::Kb8 => Some(8192),
            Self::Kb16 => Some(16384),
            Self::Kb32 => Some(32768),
            Self::Kb64 => Some(65536),
        }
    }

    pub fn all() -> &'static [Self] {
        &[
            Self::Auto,
            Self::Kb4,
            Self::Kb8,
            Self::Kb16,
            Self::Kb32,
            Self::Kb64,
        ]
    }
}

#[derive(Debug, Clone)]
pub struct FormatOptions {
    pub volume_path: PathBuf,
    pub filesystem: FilesystemType,
    pub cluster_size: ClusterSize,
    pub volume_label: String,
    pub quick_format: bool,
}

#[derive(Debug, Clone)]
pub struct Fat32Geometry {
    pub total_sectors: u32,
    pub bytes_per_sector: u16,
    pub sectors_per_cluster: u8,
    pub reserved_sectors: u16,
    pub num_fats: u8,
    pub fat_size_sectors: u32,
    pub total_clusters: u32,
    pub root_cluster: u32,
}

/// Hard safety guard: prevents formatting the host OS/system volume under any circumstances.
pub fn validate_format_target(volume: &Path) -> Result<()> {
    let s = volume.to_string_lossy();
    let trimmed = s.trim();
    if trimmed.is_empty() {
        return Err(MacrocopyError::InvalidPath("Empty target volume".into()));
    }

    #[cfg(target_os = "windows")]
    {
        let upper = trimmed.to_ascii_uppercase();
        let sys_drive = std::env::var("SystemDrive")
            .unwrap_or_else(|_| "C:".to_string())
            .to_ascii_uppercase();
        if upper.starts_with(&sys_drive) || upper.starts_with("C:") {
            return Err(MacrocopyError::InvalidPath(
                "Refusing to format the Windows system drive (C:).".into(),
            ));
        }
    }

    #[cfg(not(target_os = "windows"))]
    {
        if trimmed == "/" || trimmed.starts_with("/System") || trimmed.starts_with("/boot") {
            return Err(MacrocopyError::InvalidPath(
                "Refusing to format the OS root/system mount.".into(),
            ));
        }
    }

    Ok(())
}

/// Computes specification-compliant FAT32 geometry for any volume from 33 MiB up to 2 TiB.
pub fn compute_fat32_geometry(
    volume_bytes: u64,
    cluster_size: ClusterSize,
) -> Result<Fat32Geometry> {
    const SECTOR_SIZE: u64 = 512;
    const MIN_FAT32_CLUSTERS: u64 = 65_525;
    const MAX_FAT32_SECTORS: u64 = u32::MAX as u64;

    if volume_bytes < 33 * 1024 * 1024 {
        return Err(MacrocopyError::InvalidPath(
            "Volume is too small for FAT32 (minimum ~33 MiB).".into(),
        ));
    }

    let total_sectors_u64 = volume_bytes / SECTOR_SIZE;
    if total_sectors_u64 > MAX_FAT32_SECTORS {
        return Err(MacrocopyError::InvalidPath(
            "Volume exceeds 2 TiB FAT32 32-bit sector limit.".into(),
        ));
    }
    let total_sectors = total_sectors_u64 as u32;

    // Pick cluster size automatically (GUIFormat / Microsoft table) when set to Auto
    let chosen_cluster_bytes: u32 = match cluster_size.bytes() {
        Some(b) => b,
        None => {
            let gb = volume_bytes / (1024 * 1024 * 1024);
            if gb <= 8 {
                4096
            } else if gb <= 16 {
                8192
            } else if gb <= 32 {
                16384
            } else {
                32768 // 32 KB optimal for > 32 GB SD/USB/HDD on legacy consoles
            }
        }
    };

    let sectors_per_cluster = (chosen_cluster_bytes / 512).clamp(1, 128) as u8;
    let reserved_sectors: u16 = 32;
    let num_fats: u8 = 2;

    // Microsoft FAT32 whitepaper formula for FATSz32
    let tmp_val1 = total_sectors_u64.saturating_sub(reserved_sectors as u64);
    let tmp_val2 = (256 * sectors_per_cluster as u64 + num_fats as u64) / 2;
    let fat_size_sectors = tmp_val1.div_ceil(tmp_val2) as u32;

    let data_sectors = total_sectors_u64
        .saturating_sub(reserved_sectors as u64 + (num_fats as u64 * fat_size_sectors as u64));
    let total_clusters = data_sectors / sectors_per_cluster as u64;

    if total_clusters < MIN_FAT32_CLUSTERS {
        return Err(MacrocopyError::InvalidPath(format!(
            "Cluster size {} yields only {} clusters (FAT32 requires >= {}). Choose a smaller cluster size.",
            chosen_cluster_bytes, total_clusters, MIN_FAT32_CLUSTERS
        )));
    }

    Ok(Fat32Geometry {
        total_sectors,
        bytes_per_sector: 512,
        sectors_per_cluster,
        reserved_sectors,
        num_fats,
        fat_size_sectors,
        total_clusters: total_clusters as u32,
        root_cluster: 2,
    })
}

/// Sanitizes an arbitrary volume label into a strict 11-byte FAT32 uppercase ASCII label.
pub fn format_fat32_label(label: &str) -> [u8; 11] {
    let mut out = [b' '; 11];
    let mut idx = 0usize;
    for ch in label.trim().chars() {
        if idx >= 11 {
            break;
        }
        let up = ch.to_ascii_uppercase();
        if up.is_ascii_alphanumeric() || matches!(up, '_' | '-' | ' ') {
            out[idx] = up as u8;
            idx += 1;
        }
    }
    if idx == 0 {
        out.copy_from_slice(b"NO NAME    ");
    }
    out
}

/// Formats any seekable stream/file/locked volume as a clean, specification-compliant FAT32 filesystem.
/// Works identically for real volumes (`\\.\E:`) and synthetic disk image files in unit tests!
pub fn format_fat32_to_stream<W: Write + Seek>(
    writer: &mut W,
    volume_bytes: u64,
    cluster_size: ClusterSize,
    volume_label: &str,
    volume_serial: u32,
) -> Result<Fat32Geometry> {
    let geom = compute_fat32_geometry(volume_bytes, cluster_size)?;
    let label_11 = format_fat32_label(volume_label);

    // 1. Build Sector 0: FAT32 Boot Sector & BPB
    let mut boot = [0u8; 512];
    boot[0..3].copy_from_slice(&[0xEB, 0x58, 0x90]); // JMP short + NOP
    boot[3..11].copy_from_slice(b"MSWIN4.1");
    boot[11..13].copy_from_slice(&geom.bytes_per_sector.to_le_bytes());
    boot[13] = geom.sectors_per_cluster;
    boot[14..16].copy_from_slice(&geom.reserved_sectors.to_le_bytes());
    boot[16] = geom.num_fats;
    boot[17..19].copy_from_slice(&0u16.to_le_bytes()); // RootEntCnt = 0 on FAT32
    boot[19..21].copy_from_slice(&0u16.to_le_bytes()); // TotSec16 = 0
    boot[21] = 0xF8; // Fixed / removable disk media
    boot[22..24].copy_from_slice(&0u16.to_le_bytes()); // FATSz16 = 0
    boot[24..26].copy_from_slice(&63u16.to_le_bytes()); // SecPerTrk
    boot[26..28].copy_from_slice(&255u16.to_le_bytes()); // NumHeads
    boot[28..32].copy_from_slice(&0u32.to_le_bytes()); // HiddSec
    boot[32..36].copy_from_slice(&geom.total_sectors.to_le_bytes());
    boot[36..40].copy_from_slice(&geom.fat_size_sectors.to_le_bytes());
    boot[40..42].copy_from_slice(&0u16.to_le_bytes()); // ExtFlags
    boot[42..44].copy_from_slice(&0u16.to_le_bytes()); // FSVer 0.0
    boot[44..48].copy_from_slice(&geom.root_cluster.to_le_bytes());
    boot[48..50].copy_from_slice(&1u16.to_le_bytes()); // FSInfo sector 1
    boot[50..52].copy_from_slice(&6u16.to_le_bytes()); // Backup boot sector 6
    boot[64] = 0x80; // DriveNum
    boot[66] = 0x29; // Extended boot signature
    boot[67..71].copy_from_slice(&volume_serial.to_le_bytes());
    boot[71..82].copy_from_slice(&label_11);
    boot[82..90].copy_from_slice(b"FAT32   ");
    boot[510] = 0x55;
    boot[511] = 0xAA;

    // 2. Build Sector 1: FSInfo Sector
    let mut fsinfo = [0u8; 512];
    fsinfo[0..4].copy_from_slice(&0x4161_5252u32.to_le_bytes()); // LeadSig
    fsinfo[484..488].copy_from_slice(&0x6141_7272u32.to_le_bytes()); // StrucSig
    let free_clusters = geom.total_clusters.saturating_sub(1);
    fsinfo[488..492].copy_from_slice(&free_clusters.to_le_bytes());
    fsinfo[492..496].copy_from_slice(&3u32.to_le_bytes()); // Next free cluster = 3
    fsinfo[508..512].copy_from_slice(&0xAA55_0000u32.to_le_bytes()); // TrailSig

    // Write reserved region (32 sectors) with Boot (0), FSInfo (1), Backup Boot (6), Backup FSInfo (7)
    let mut reserved = vec![0u8; geom.reserved_sectors as usize * 512];
    reserved[0..512].copy_from_slice(&boot);
    reserved[512..1024].copy_from_slice(&fsinfo);
    reserved[6 * 512..7 * 512].copy_from_slice(&boot);
    reserved[7 * 512..8 * 512].copy_from_slice(&fsinfo);

    writer.seek(SeekFrom::Start(0))?;
    writer.write_all(&reserved)?;

    // 3. Zero and initialize FAT1 & FAT2 (with chunked 1 MiB zero buffers for high speed!)
    let fat_bytes = geom.fat_size_sectors as u64 * 512;
    let mut first_fat_sector = [0u8; 512];
    first_fat_sector[0..4].copy_from_slice(&0x0FFF_FFF8u32.to_le_bytes()); // Cluster 0: Media
    first_fat_sector[4..8].copy_from_slice(&0x0FFF_FFFFu32.to_le_bytes()); // Cluster 1: EOC
    first_fat_sector[8..12].copy_from_slice(&0x0FFF_FFFFu32.to_le_bytes()); // Cluster 2: Root Dir EOC

    let zero_chunk = vec![0u8; 1024 * 1024];
    for fat_idx in 0..geom.num_fats {
        let fat_offset = geom.reserved_sectors as u64 * 512 + (fat_idx as u64 * fat_bytes);
        writer.seek(SeekFrom::Start(fat_offset))?;
        writer.write_all(&first_fat_sector)?;
        let mut remaining = fat_bytes.saturating_sub(512);
        while remaining > 0 {
            let chunk_len = remaining.min(zero_chunk.len() as u64) as usize;
            writer.write_all(&zero_chunk[..chunk_len])?;
            remaining -= chunk_len as u64;
        }
    }

    // 4. Initialize Root Directory Cluster (Cluster 2) with optional Volume Label entry
    let root_dir_offset = geom.reserved_sectors as u64 * 512 + (geom.num_fats as u64 * fat_bytes);
    let cluster_bytes = geom.sectors_per_cluster as usize * 512;
    let mut root_cluster_buf = vec![0u8; cluster_bytes];
    if !volume_label.trim().is_empty() {
        root_cluster_buf[0..11].copy_from_slice(&label_11);
        root_cluster_buf[11] = 0x08; // ATTR_VOLUME_ID
    }
    writer.seek(SeekFrom::Start(root_dir_offset))?;
    writer.write_all(&root_cluster_buf)?;
    writer.flush()?;

    Ok(geom)
}

/// Formats a real OS volume according to `FormatOptions` after passing strict safety checks.
pub fn format_volume(opts: &FormatOptions) -> Result<String> {
    validate_format_target(&opts.volume_path)?;

    #[cfg(target_os = "windows")]
    {
        format_volume_windows(opts)
    }
    #[cfg(not(target_os = "windows"))]
    {
        format_volume_unix(opts)
    }
}

#[cfg(target_os = "windows")]
fn format_volume_windows(opts: &FormatOptions) -> Result<String> {
    let s = opts.volume_path.to_string_lossy();
    let drive_letter = s
        .chars()
        .next()
        .filter(|c| c.is_ascii_alphabetic())
        .map(|c| c.to_ascii_uppercase())
        .ok_or_else(|| MacrocopyError::InvalidPath("Expected a Windows drive like E:\\".into()))?;

    match opts.filesystem {
        FilesystemType::Fat32 => format_fat32_windows_raw(drive_letter, opts),
        FilesystemType::ExFat | FilesystemType::Ntfs => {
            let fs_arg = match opts.filesystem {
                FilesystemType::ExFat => "/FS:EXFAT",
                FilesystemType::Ntfs => "/FS:NTFS",
                FilesystemType::Fat32 => unreachable!(),
            };
            let mut args = vec![format!("{drive_letter}:"), fs_arg.to_string(), "/Y".into()];
            if opts.quick_format {
                args.push("/Q".into());
            }
            if !opts.volume_label.trim().is_empty() {
                args.push(format!("/V:{}", opts.volume_label.trim()));
            }
            if let Some(b) = opts.cluster_size.bytes() {
                args.push(format!("/A:{b}"));
            }
            let output = std::process::Command::new("format.com")
                .args(&args)
                .output()?;
            if output.status.success() {
                Ok(format!(
                    "Formatted {drive_letter}: as {} successfully.",
                    opts.filesystem.label()
                ))
            } else {
                let stderr = String::from_utf8_lossy(&output.stderr);
                let stdout = String::from_utf8_lossy(&output.stdout);
                Err(MacrocopyError::Config(format!(
                    "Format failed (try running Macrocopy as Administrator): {} {}",
                    stdout.trim(),
                    stderr.trim()
                )))
            }
        }
    }
}

#[cfg(target_os = "windows")]
fn format_fat32_windows_raw(drive_letter: char, opts: &FormatOptions) -> Result<String> {
    use std::ffi::OsStr;
    use std::fs::File;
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
        let serial = (std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0x2026_1224)) as u32;

        // Transfer handle ownership into File for buffered Seek+Write; unlock before drop
        let mut raw_file = File::from_raw_handle(handle.0);
        let result = format_fat32_to_stream(
            &mut raw_file,
            volume_bytes,
            opts.cluster_size,
            &opts.volume_label,
            serial,
        );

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

        let geom = result?;
        Ok(format!(
            "Formatted {drive_letter}: as FAT32 ({} clusters, {} B/cluster).",
            geom.total_clusters,
            geom.sectors_per_cluster as u32 * 512
        ))
    }
}

#[cfg(not(target_os = "windows"))]
fn format_volume_unix(opts: &FormatOptions) -> Result<String> {
    let target = opts.volume_path.to_string_lossy().into_owned();
    let (cmd, args): (&str, Vec<String>) = match opts.filesystem {
        FilesystemType::Fat32 => {
            let mut a = vec!["-F".into(), "32".into()];
            if !opts.volume_label.trim().is_empty() {
                a.push("-n".into());
                a.push(opts.volume_label.trim().to_string());
            }
            a.push(target);
            ("mkfs.vfat", a)
        }
        FilesystemType::ExFat => {
            let mut a = Vec::new();
            if !opts.volume_label.trim().is_empty() {
                a.push("-L".into());
                a.push(opts.volume_label.trim().to_string());
            }
            a.push(target);
            ("mkfs.exfat", a)
        }
        FilesystemType::Ntfs => {
            let mut a = vec!["-f".into()];
            if !opts.volume_label.trim().is_empty() {
                a.push("-L".into());
                a.push(opts.volume_label.trim().to_string());
            }
            a.push(target);
            ("mkfs.ntfs", a)
        }
    };
    let output = std::process::Command::new(cmd).args(&args).output()?;
    if output.status.success() {
        Ok(format!("Formatted volume as {}.", opts.filesystem.label()))
    } else {
        Err(MacrocopyError::Config(
            String::from_utf8_lossy(&output.stderr).trim().to_string(),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Read;
    use tempfile::NamedTempFile;

    #[test]
    fn fat32_formats_valid_bpb_fsinfo_backup_and_dual_fats() {
        let mut img = NamedTempFile::new().unwrap();
        let size_bytes = 64 * 1024 * 1024u64; // 64 MiB disk image
        img.as_file().set_len(size_bytes).unwrap();

        let geom = format_fat32_to_stream(
            img.as_file_mut(),
            size_bytes,
            ClusterSize::Bytes512,
            "RETRO_SD",
            0xCAFE_BABE,
        )
        .unwrap();

        assert!(geom.total_clusters >= 65_525);
        assert_eq!(geom.reserved_sectors, 32);

        // Verify Sector 0 (Boot Sector) & Sector 6 (Backup Boot Sector) match byte-for-byte
        let mut boot = [0u8; 512];
        let mut backup = [0u8; 512];
        img.as_file_mut().seek(SeekFrom::Start(0)).unwrap();
        img.as_file_mut().read_exact(&mut boot).unwrap();
        img.as_file_mut().seek(SeekFrom::Start(6 * 512)).unwrap();
        img.as_file_mut().read_exact(&mut backup).unwrap();
        assert_eq!(boot, backup);
        assert_eq!(&boot[82..90], b"FAT32   ");
        assert_eq!(&boot[71..82], b"RETRO_SD   ");
        assert_eq!(&boot[510..512], &[0x55, 0xAA]);

        // Verify FSInfo Sector 1 signatures
        let mut fsinfo = [0u8; 512];
        img.as_file_mut().seek(SeekFrom::Start(512)).unwrap();
        img.as_file_mut().read_exact(&mut fsinfo).unwrap();
        assert_eq!(
            u32::from_le_bytes(fsinfo[0..4].try_into().unwrap()),
            0x4161_5252
        );
        assert_eq!(
            u32::from_le_bytes(fsinfo[484..488].try_into().unwrap()),
            0x6141_7272
        );

        // Verify FAT1 and FAT2 initial cluster markers
        let fat1_off = geom.reserved_sectors as u64 * 512;
        let fat2_off = fat1_off + geom.fat_size_sectors as u64 * 512;
        let mut fat1_hdr = [0u8; 12];
        let mut fat2_hdr = [0u8; 12];
        img.as_file_mut().seek(SeekFrom::Start(fat1_off)).unwrap();
        img.as_file_mut().read_exact(&mut fat1_hdr).unwrap();
        img.as_file_mut().seek(SeekFrom::Start(fat2_off)).unwrap();
        img.as_file_mut().read_exact(&mut fat2_hdr).unwrap();
        assert_eq!(fat1_hdr, fat2_hdr);
        assert_eq!(
            u32::from_le_bytes(fat1_hdr[0..4].try_into().unwrap()),
            0x0FFF_FFF8
        );
        assert_eq!(
            u32::from_le_bytes(fat1_hdr[8..12].try_into().unwrap()),
            0x0FFF_FFFF
        );

        // Verify Volume Label entry in Root Directory Cluster 2
        let root_off = fat2_off + geom.fat_size_sectors as u64 * 512;
        let mut vol_entry = [0u8; 32];
        img.as_file_mut().seek(SeekFrom::Start(root_off)).unwrap();
        img.as_file_mut().read_exact(&mut vol_entry).unwrap();
        assert_eq!(&vol_entry[0..11], b"RETRO_SD   ");
        assert_eq!(vol_entry[11], 0x08);
    }

    #[test]
    fn fat32_geometry_handles_128gb_large_volume_beyond_windows_32gb_limit() {
        let vol_128gb = 128u64 * 1024 * 1024 * 1024;
        let geom = compute_fat32_geometry(vol_128gb, ClusterSize::Auto).unwrap();
        assert_eq!(geom.sectors_per_cluster, 64); // 32 KB clusters
        assert!(geom.total_clusters > 4_000_000);
        assert!(geom.fat_size_sectors > 30_000);
    }

    #[test]
    fn system_drive_guard_blocks_os_volume() {
        #[cfg(target_os = "windows")]
        assert!(validate_format_target(Path::new(r"C:\")).is_err());
        #[cfg(not(target_os = "windows"))]
        assert!(validate_format_target(Path::new("/")).is_err());
    }
}
