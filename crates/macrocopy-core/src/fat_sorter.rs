//! Pure-Rust Physical FAT32 Directory Table Sorter (`FATSorter`, DriveSort / FATSort-style).
//!
//! Legacy devices (retro consoles, flashcarts, EverDrives, PS2 OPL, car stereos, MP3 players)
//! display files in the raw physical order stored inside FAT32 directory clusters rather than
//! sorting them in memory. `FATSorter` physically reorders FAT32 directory entries while:
//! - Keeping Long File Name (LFN, attr `0x0F`) chains atomically bound to their 8.3 SFN entry
//! - Pinning Volume Label, `.`, and `..` entries untouched at the start of every directory
//! - Supporting Natural sort (`Game 2` before `Game 10`), folders-first, and recursive traversal

use crate::{MacrocopyError, Result};
use std::collections::HashSet;
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::Path;
use std::time::Instant;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FatSortOrder {
    NaturalAsc,
    AlphabeticalAsc,
    AlphabeticalDesc,
}

impl FatSortOrder {
    pub fn label(self) -> &'static str {
        match self {
            Self::NaturalAsc => "Natural (A–Z, 1–9)",
            Self::AlphabeticalAsc => "Alphabetical (A–Z)",
            Self::AlphabeticalDesc => "Reverse (Z–A)",
        }
    }

    pub fn all() -> &'static [Self] {
        &[
            Self::NaturalAsc,
            Self::AlphabeticalAsc,
            Self::AlphabeticalDesc,
        ]
    }
}

#[derive(Debug, Clone)]
pub struct FatSortOptions {
    pub order: FatSortOrder,
    pub folders_first: bool,
    pub recursive: bool,
    pub dry_run: bool,
}

impl Default for FatSortOptions {
    fn default() -> Self {
        Self {
            order: FatSortOrder::NaturalAsc,
            folders_first: true,
            recursive: true,
            dry_run: false,
        }
    }
}

#[derive(Debug, Clone)]
pub struct FatSortReport {
    pub directories_scanned: usize,
    pub directories_reordered: usize,
    pub entries_sorted: usize,
    pub elapsed_ms: u64,
    pub dry_run: bool,
}

struct Fat32Bpb {
    bytes_per_sector: u64,
    sectors_per_cluster: u64,
    reserved_sectors: u64,
    num_fats: u64,
    fat_size_sectors: u64,
    root_cluster: u32,
}

impl Fat32Bpb {
    fn parse(boot: &[u8; 512]) -> Result<Self> {
        if boot[510] != 0x55 || boot[511] != 0xAA {
            return Err(MacrocopyError::Config(
                "Invalid boot sector signature (not a FAT32 volume).".into(),
            ));
        }
        if &boot[82..90] != b"FAT32   " {
            return Err(MacrocopyError::Config(
                "Volume is not FAT32 (only FAT32 volumes are supported by FATSorter).".into(),
            ));
        }
        let bytes_per_sector = u16::from_le_bytes(boot[11..13].try_into().unwrap()) as u64;
        let sectors_per_cluster = boot[13] as u64;
        let reserved_sectors = u16::from_le_bytes(boot[14..16].try_into().unwrap()) as u64;
        let num_fats = boot[16] as u64;
        let fat_size_sectors = u32::from_le_bytes(boot[36..40].try_into().unwrap()) as u64;
        let root_cluster = u32::from_le_bytes(boot[44..48].try_into().unwrap());

        if bytes_per_sector == 0 || sectors_per_cluster == 0 || root_cluster < 2 {
            return Err(MacrocopyError::Config("Corrupt FAT32 BPB geometry.".into()));
        }

        Ok(Self {
            bytes_per_sector,
            sectors_per_cluster,
            reserved_sectors,
            num_fats,
            fat_size_sectors,
            root_cluster,
        })
    }

    fn cluster_size_bytes(&self) -> usize {
        (self.bytes_per_sector * self.sectors_per_cluster) as usize
    }

    fn fat_offset(&self) -> u64 {
        self.reserved_sectors * self.bytes_per_sector
    }

    fn data_region_offset(&self) -> u64 {
        (self.reserved_sectors + self.num_fats * self.fat_size_sectors) * self.bytes_per_sector
    }

    fn cluster_offset(&self, cluster: u32) -> u64 {
        self.data_region_offset()
            + (cluster.saturating_sub(2) as u64) * self.cluster_size_bytes() as u64
    }
}

#[derive(Debug, Clone)]
struct FatDirGroup {
    lfn_entries: Vec<[u8; 32]>,
    sfn_entry: [u8; 32],
    name: String,
    is_dir: bool,
    first_cluster: u32,
}

impl FatDirGroup {
    fn raw_entries_count(&self) -> usize {
        self.lfn_entries.len() + 1
    }
}

/// Physically sorts all directory tables in a FAT32 stream/image/locked volume.
pub fn sort_fat32_stream<S: Read + Write + Seek>(
    stream: &mut S,
    options: &FatSortOptions,
) -> Result<FatSortReport> {
    let start = Instant::now();
    let mut boot = [0u8; 512];
    stream.seek(SeekFrom::Start(0))?;
    stream.read_exact(&mut boot)?;
    let bpb = Fat32Bpb::parse(&boot)?;

    let mut visited_clusters = HashSet::new();
    let mut stack = vec![bpb.root_cluster];
    let mut directories_scanned = 0usize;
    let mut directories_reordered = 0usize;
    let mut entries_sorted = 0usize;

    while let Some(dir_cluster) = stack.pop() {
        if dir_cluster < 2 || !visited_clusters.insert(dir_cluster) {
            continue;
        }
        let chain = read_cluster_chain(stream, &bpb, dir_cluster)?;
        if chain.is_empty() {
            continue;
        }

        let cluster_bytes = bpb.cluster_size_bytes();
        let mut raw_buf = vec![0u8; chain.len() * cluster_bytes];
        for (i, &clus) in chain.iter().enumerate() {
            stream.seek(SeekFrom::Start(bpb.cluster_offset(clus)))?;
            stream.read_exact(&mut raw_buf[i * cluster_bytes..(i + 1) * cluster_bytes])?;
        }

        directories_scanned += 1;
        let (pinned, mut sortable) = parse_directory_entries(&raw_buf);

        if options.recursive {
            for item in &sortable {
                if item.is_dir && item.first_cluster >= 2 {
                    stack.push(item.first_cluster);
                }
            }
        }

        let original_order: Vec<String> = sortable.iter().map(|g| g.name.clone()).collect();
        sortable.sort_by(|a, b| compare_fat_items(a, b, options));
        let new_order: Vec<String> = sortable.iter().map(|g| g.name.clone()).collect();

        entries_sorted += sortable.len();

        if original_order != new_order {
            directories_reordered += 1;
            if !options.dry_run {
                let capacity_entries = raw_buf.len() / 32;
                let needed: usize = pinned.iter().map(|g| g.raw_entries_count()).sum::<usize>()
                    + sortable
                        .iter()
                        .map(|g| g.raw_entries_count())
                        .sum::<usize>();
                if needed <= capacity_entries {
                    let mut out_buf = vec![0u8; raw_buf.len()];
                    let mut pos = 0usize;
                    for grp in pinned.iter().chain(sortable.iter()) {
                        for lfn in &grp.lfn_entries {
                            out_buf[pos..pos + 32].copy_from_slice(lfn);
                            pos += 32;
                        }
                        out_buf[pos..pos + 32].copy_from_slice(&grp.sfn_entry);
                        pos += 32;
                    }
                    for (i, &clus) in chain.iter().enumerate() {
                        stream.seek(SeekFrom::Start(bpb.cluster_offset(clus)))?;
                        stream.write_all(&out_buf[i * cluster_bytes..(i + 1) * cluster_bytes])?;
                    }
                }
            }
        }
    }

    if !options.dry_run {
        stream.flush()?;
    }

    Ok(FatSortReport {
        directories_scanned,
        directories_reordered,
        entries_sorted,
        elapsed_ms: start.elapsed().as_millis() as u64,
        dry_run: options.dry_run,
    })
}

/// Locks, dismounts, sorts, and unlocks a FAT32 volume on Windows.
pub fn sort_fat32_volume(volume_path: &Path, options: &FatSortOptions) -> Result<FatSortReport> {
    #[cfg(target_os = "windows")]
    {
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
            FSCTL_DISMOUNT_VOLUME, FSCTL_LOCK_VOLUME, FSCTL_UNLOCK_VOLUME,
        };
        use windows::core::PCWSTR;

        let s = volume_path.to_string_lossy();
        let drive_letter = s
            .chars()
            .next()
            .filter(|c| c.is_ascii_alphabetic())
            .map(|c| c.to_ascii_uppercase())
            .ok_or_else(|| MacrocopyError::InvalidPath("Expected a drive like E:\\".into()))?;

        let dev_path = format!(r"\\.\{drive_letter}:");
        let wide: Vec<u16> = OsStr::new(&dev_path)
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();

        unsafe {
            let access = if options.dry_run {
                FILE_GENERIC_READ.0
            } else {
                (FILE_GENERIC_READ | FILE_GENERIC_WRITE).0
            };
            let handle = CreateFileW(
                PCWSTR(wide.as_ptr()),
                access,
                FILE_SHARE_READ | FILE_SHARE_WRITE,
                None,
                OPEN_EXISTING,
                FILE_FLAGS_AND_ATTRIBUTES(0),
                None,
            )
            .map_err(|e| {
                MacrocopyError::Config(format!(
                    "Cannot open {drive_letter}: for FAT sorting — run as Administrator ({e})"
                ))
            })?;

            let mut bytes_ret = 0u32;
            if !options.dry_run {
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
                        "Cannot lock {drive_letter}: — close apps using this drive ({e})"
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
            }

            let mut file = File::from_raw_handle(handle.0);
            let res = sort_fat32_stream(&mut file, options);

            if !options.dry_run {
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
            }
            res
        }
    }

    #[cfg(not(target_os = "windows"))]
    {
        let mut file = std::fs::OpenOptions::new()
            .read(true)
            .write(!options.dry_run)
            .open(volume_path)?;
        sort_fat32_stream(&mut file, options)
    }
}

fn read_cluster_chain<S: Read + Seek>(
    stream: &mut S,
    bpb: &Fat32Bpb,
    start_cluster: u32,
) -> Result<Vec<u32>> {
    let mut chain = Vec::new();
    let mut seen = HashSet::new();
    let mut cur = start_cluster;

    while (2..0x0FFF_FFF8).contains(&cur) && seen.insert(cur) && chain.len() < 65_536 {
        chain.push(cur);
        let entry_off = bpb.fat_offset() + cur as u64 * 4;
        stream.seek(SeekFrom::Start(entry_off))?;
        let mut buf = [0u8; 4];
        stream.read_exact(&mut buf)?;
        cur = u32::from_le_bytes(buf) & 0x0FFF_FFFF;
    }
    Ok(chain)
}

fn parse_directory_entries(raw: &[u8]) -> (Vec<FatDirGroup>, Vec<FatDirGroup>) {
    let mut pinned = Vec::new();
    let mut sortable = Vec::new();
    let mut pending_lfn: Vec<[u8; 32]> = Vec::new();

    for &entry in raw.as_chunks::<32>().0 {
        let first_byte = entry[0];

        if first_byte == 0x00 {
            // End-of-directory marker
            break;
        }
        if first_byte == 0xE5 {
            // Deleted entry — drop stale LFN fragments
            pending_lfn.clear();
            continue;
        }

        let attr = entry[11];
        if attr == 0x0F {
            // Long File Name (LFN) entry
            pending_lfn.push(entry);
            continue;
        }

        let is_volume_label = (attr & 0x08) != 0;
        let is_dir = (attr & 0x10) != 0;
        let sfn_name = decode_sfn(&entry);
        let is_dot = sfn_name == "." || sfn_name == "..";

        let display_name = if !pending_lfn.is_empty() {
            decode_lfn(&pending_lfn).unwrap_or_else(|| sfn_name.clone())
        } else {
            sfn_name.clone()
        };

        let clus_hi = u16::from_le_bytes(entry[20..22].try_into().unwrap()) as u32;
        let clus_lo = u16::from_le_bytes(entry[26..28].try_into().unwrap()) as u32;
        let first_cluster = (clus_hi << 16) | clus_lo;

        let group = FatDirGroup {
            lfn_entries: std::mem::take(&mut pending_lfn),
            sfn_entry: entry,
            name: display_name,
            is_dir,
            first_cluster,
        };

        if is_volume_label || is_dot {
            pinned.push(group);
        } else {
            sortable.push(group);
        }
    }

    (pinned, sortable)
}

fn decode_sfn(entry: &[u8; 32]) -> String {
    let name_part = String::from_utf8_lossy(&entry[0..8]).trim_end().to_string();
    let ext_part = String::from_utf8_lossy(&entry[8..11])
        .trim_end()
        .to_string();
    if ext_part.is_empty() {
        name_part
    } else {
        format!("{name_part}.{ext_part}")
    }
}

fn decode_lfn(lfns: &[[u8; 32]]) -> Option<String> {
    // LFN entries appear in reverse sequence order immediately preceding their SFN entry
    let mut u16_chars: Vec<u16> = Vec::new();
    for entry in lfns.iter().rev() {
        let slices: [(usize, usize); 3] = [(1, 11), (14, 26), (28, 32)];
        for (start, end) in slices {
            for &pair in entry[start..end].as_chunks::<2>().0 {
                let code = u16::from_le_bytes(pair);
                if code == 0x0000 || code == 0xFFFF {
                    break;
                }
                u16_chars.push(code);
            }
        }
    }
    if u16_chars.is_empty() {
        None
    } else {
        Some(String::from_utf16_lossy(&u16_chars))
    }
}

fn compare_fat_items(
    a: &FatDirGroup,
    b: &FatDirGroup,
    opts: &FatSortOptions,
) -> std::cmp::Ordering {
    if opts.folders_first {
        let dir_ord = b.is_dir.cmp(&a.is_dir);
        if dir_ord != std::cmp::Ordering::Equal {
            return dir_ord;
        }
    }
    match opts.order {
        FatSortOrder::NaturalAsc => natural_cmp(&a.name, &b.name),
        FatSortOrder::AlphabeticalAsc => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
        FatSortOrder::AlphabeticalDesc => b.name.to_lowercase().cmp(&a.name.to_lowercase()),
    }
}

/// Natural case-insensitive comparison (`Game 2.iso` < `Game 10.iso`).
pub fn natural_cmp(a: &str, b: &str) -> std::cmp::Ordering {
    let mut ia = a.chars().peekable();
    let mut ib = b.chars().peekable();

    loop {
        match (ia.peek(), ib.peek()) {
            (None, None) => return std::cmp::Ordering::Equal,
            (None, Some(_)) => return std::cmp::Ordering::Less,
            (Some(_), None) => return std::cmp::Ordering::Greater,
            (Some(&ca), Some(&cb)) if ca.is_ascii_digit() && cb.is_ascii_digit() => {
                let mut na = String::new();
                while let Some(&c) = ia.peek() {
                    if c.is_ascii_digit() {
                        na.push(c);
                        ia.next();
                    } else {
                        break;
                    }
                }
                let mut nb = String::new();
                while let Some(&c) = ib.peek() {
                    if c.is_ascii_digit() {
                        nb.push(c);
                        ib.next();
                    } else {
                        break;
                    }
                }
                let va = na.trim_start_matches('0');
                let vb = nb.trim_start_matches('0');
                let ord = va.len().cmp(&vb.len()).then_with(|| va.cmp(vb));
                if ord != std::cmp::Ordering::Equal {
                    return ord;
                }
            }
            (Some(_), Some(_)) => {
                let ca = ia.next().unwrap().to_ascii_lowercase();
                let cb = ib.next().unwrap().to_ascii_lowercase();
                let ord = ca.cmp(&cb);
                if ord != std::cmp::Ordering::Equal {
                    return ord;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::formatter::{ClusterSize, format_fat32_to_stream};
    use tempfile::NamedTempFile;

    fn make_sfn_entry(sfn_11: &[u8; 11], attr: u8, cluster: u32) -> [u8; 32] {
        let mut e = [0u8; 32];
        e[0..11].copy_from_slice(sfn_11);
        e[11] = attr;
        e[20..22].copy_from_slice(&((cluster >> 16) as u16).to_le_bytes());
        e[26..28].copy_from_slice(&(cluster as u16).to_le_bytes());
        e
    }

    fn lfn_checksum(sfn_11: &[u8; 11]) -> u8 {
        let mut sum = 0u8;
        for &b in sfn_11 {
            sum = sum.rotate_right(1).wrapping_add(b);
        }
        sum
    }

    fn make_lfn_entry(seq: u8, name_chunk: &str, checksum: u8) -> [u8; 32] {
        let mut e = [0xFFu8; 32];
        e[0] = seq;
        e[11] = 0x0F;
        e[12] = 0;
        e[13] = checksum;
        e[26] = 0;
        e[27] = 0;

        let mut units: Vec<u16> = name_chunk.encode_utf16().collect();
        if units.len() < 13 {
            units.push(0x0000);
        }
        let offsets = [1, 3, 5, 7, 9, 14, 16, 18, 20, 22, 24, 28, 30];
        for (i, &off) in offsets.iter().enumerate() {
            if let Some(&u) = units.get(i) {
                e[off..off + 2].copy_from_slice(&u.to_le_bytes());
            }
        }
        e
    }

    #[test]
    fn fat32_sorter_reorders_lfn_and_sfn_naturally_and_pins_volume_and_dots() {
        let mut img = NamedTempFile::new().unwrap();
        let size_bytes = 64 * 1024 * 1024u64;
        img.as_file().set_len(size_bytes).unwrap();

        let geom = format_fat32_to_stream(
            img.as_file_mut(),
            size_bytes,
            ClusterSize::Bytes512,
            "GAMES_SD",
            0x1234_5678,
        )
        .unwrap();

        let fat1_off = geom.reserved_sectors as u64 * 512;
        let root_off = fat1_off + (geom.num_fats as u64 * geom.fat_size_sectors as u64 * 512);
        let sub_cluster = 3u32;
        let sub_off = root_off + (sub_cluster as u64 - 2) * (geom.sectors_per_cluster as u64 * 512);

        // Mark cluster 3 as allocated EOC in FAT1
        img.as_file_mut()
            .seek(SeekFrom::Start(fat1_off + 3 * 4))
            .unwrap();
        img.as_file_mut()
            .write_all(&0x0FFF_FFFFu32.to_le_bytes())
            .unwrap();

        // Populate Root Dir (keeping Volume Label at entry 0):
        // Unsorted order: "Game 10.iso" (LFN), "Zelda.iso", "Alpha" (dir -> cluster 3), "Game 2.iso" (LFN)
        let mut entries: Vec<[u8; 32]> = Vec::new();
        entries.push(make_sfn_entry(b"GAMES_SD   ", 0x08, 0)); // Volume label

        let g10_sfn = *b"GAME10~1ISO";
        entries.push(make_lfn_entry(0x41, "Game 10.iso", lfn_checksum(&g10_sfn)));
        entries.push(make_sfn_entry(&g10_sfn, 0x20, 4));

        entries.push(make_sfn_entry(b"ZELDA   ISO", 0x20, 5));
        entries.push(make_sfn_entry(b"ALPHA      ", 0x10, sub_cluster));

        let g2_sfn = *b"GAME2~1 ISO";
        entries.push(make_lfn_entry(0x41, "Game 2.iso", lfn_checksum(&g2_sfn)));
        entries.push(make_sfn_entry(&g2_sfn, 0x20, 6));

        img.as_file_mut().seek(SeekFrom::Start(root_off)).unwrap();
        for e in &entries {
            img.as_file_mut().write_all(e).unwrap();
        }

        // Populate Subdirectory (Cluster 3) with ".", "..", "Beta.rom", "Aardvark.rom"
        let sub_entries = [
            make_sfn_entry(b".          ", 0x10, sub_cluster),
            make_sfn_entry(b"..         ", 0x10, 0),
            make_sfn_entry(b"BETA    ROM", 0x20, 7),
            make_sfn_entry(b"AARDVARKROM", 0x20, 8),
        ];
        img.as_file_mut().seek(SeekFrom::Start(sub_off)).unwrap();
        for e in &sub_entries {
            img.as_file_mut().write_all(e).unwrap();
        }
        img.as_file_mut().flush().unwrap();

        // Execute recursive natural FATSorter
        let report = sort_fat32_stream(img.as_file_mut(), &FatSortOptions::default()).unwrap();
        assert_eq!(report.directories_scanned, 2);
        assert_eq!(report.directories_reordered, 2);

        // Read back root directory & assert exact sorted order + pinned Volume Label + intact LFNs
        let mut root_buf = vec![0u8; geom.sectors_per_cluster as usize * 512];
        img.as_file_mut().seek(SeekFrom::Start(root_off)).unwrap();
        img.as_file_mut().read_exact(&mut root_buf).unwrap();
        let (pinned, sorted_root) = parse_directory_entries(&root_buf);
        assert_eq!(pinned.len(), 1);
        assert_eq!(pinned[0].name, "GAMES_SD");
        let root_names: Vec<&str> = sorted_root.iter().map(|g| g.name.as_str()).collect();
        assert_eq!(
            root_names,
            vec!["ALPHA", "Game 2.iso", "Game 10.iso", "ZELDA.ISO"]
        );

        // Read back subdir & assert "." and ".." pinned first, then AARDVARK.ROM before BETA.ROM
        let mut sub_buf = vec![0u8; geom.sectors_per_cluster as usize * 512];
        img.as_file_mut().seek(SeekFrom::Start(sub_off)).unwrap();
        img.as_file_mut().read_exact(&mut sub_buf).unwrap();
        let (sub_pinned, sorted_sub) = parse_directory_entries(&sub_buf);
        assert_eq!(sub_pinned.len(), 2);
        assert_eq!(sub_pinned[0].name, ".");
        assert_eq!(sub_pinned[1].name, "..");
        let sub_names: Vec<&str> = sorted_sub.iter().map(|g| g.name.as_str()).collect();
        assert_eq!(sub_names, vec!["AARDVARK.ROM", "BETA.ROM"]);
    }
}
