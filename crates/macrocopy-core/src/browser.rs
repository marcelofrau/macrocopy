//! Built-in cross-platform filesystem browser backend.
//!
//! Powers Macrocopy's self-contained file & folder picker so the app never relies on
//! OS-native file dialogs and behaves identically across Windows, Linux, and macOS.

use std::path::{Path, PathBuf};
use std::time::SystemTime;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VolumeKind {
    Fixed,
    Removable,
    Network,
    Optical,
    Unknown,
}

#[derive(Debug, Clone)]
pub struct VolumeInfo {
    pub label: String,
    pub path: PathBuf,
    pub kind: VolumeKind,
    pub total_bytes: Option<u64>,
    pub free_bytes: Option<u64>,
}

#[derive(Debug, Clone)]
pub struct Bookmark {
    pub label: String,
    pub path: PathBuf,
    pub icon_key: &'static str,
}

#[derive(Debug, Clone)]
pub struct BrowserEntry {
    pub name: String,
    pub path: PathBuf,
    pub is_dir: bool,
    pub size: u64,
    pub modified: Option<SystemTime>,
    pub hidden: bool,
    pub extension: Option<String>,
}

/// Returns standard cross-platform quick-access bookmarks (Home, Desktop, Documents, Downloads, etc.).
pub fn list_bookmarks() -> Vec<Bookmark> {
    let mut out = Vec::new();
    let candidates: [(&str, Option<PathBuf>, &'static str); 6] = [
        ("Home", dirs::home_dir(), "papirus:folder-home"),
        ("Desktop", dirs::desktop_dir(), "papirus:folder-desktop"),
        (
            "Documents",
            dirs::document_dir(),
            "papirus:folder-documents",
        ),
        ("Downloads", dirs::download_dir(), "papirus:folder-download"),
        ("Pictures", dirs::picture_dir(), "papirus:folder-pictures"),
        ("Videos", dirs::video_dir(), "papirus:folder-videos"),
    ];
    for (label, maybe_path, icon_key) in candidates {
        if let Some(path) = maybe_path
            && path.exists()
        {
            out.push(Bookmark {
                label: label.to_string(),
                path,
                icon_key,
            });
        }
    }
    out
}

/// Enumerates mounted drives / volumes across Windows, macOS, and Linux.
pub fn list_volumes() -> Vec<VolumeInfo> {
    #[cfg(target_os = "windows")]
    {
        list_volumes_windows()
    }
    #[cfg(not(target_os = "windows"))]
    {
        list_volumes_unix()
    }
}

#[cfg(target_os = "windows")]
fn list_volumes_windows() -> Vec<VolumeInfo> {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use windows::Win32::Storage::FileSystem::{
        GetDiskFreeSpaceExW, GetDriveTypeW, GetLogicalDrives, GetVolumeInformationW,
    };
    use windows::core::PCWSTR;

    const DRIVE_REMOVABLE: u32 = 2;
    const DRIVE_FIXED: u32 = 3;
    const DRIVE_REMOTE: u32 = 4;
    const DRIVE_CDROM: u32 = 5;

    let mut volumes = Vec::new();
    let mask = unsafe { GetLogicalDrives() };
    for idx in 0..26u8 {
        if (mask & (1 << idx)) == 0 {
            continue;
        }
        let letter = (b'A' + idx) as char;
        let root_str = format!("{letter}:\\");
        let wide: Vec<u16> = OsStr::new(&root_str)
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();

        let drive_type = unsafe { GetDriveTypeW(PCWSTR(wide.as_ptr())) };
        let kind = match drive_type {
            DRIVE_FIXED => VolumeKind::Fixed,
            DRIVE_REMOVABLE => VolumeKind::Removable,
            DRIVE_REMOTE => VolumeKind::Network,
            DRIVE_CDROM => VolumeKind::Optical,
            _ => VolumeKind::Unknown,
        };

        let mut vol_name_buf = [0u16; 261];
        let mut vol_label = String::new();
        let ok = unsafe {
            GetVolumeInformationW(
                PCWSTR(wide.as_ptr()),
                Some(&mut vol_name_buf),
                None,
                None,
                None,
                None,
            )
            .is_ok()
        };
        if ok {
            let len = vol_name_buf
                .iter()
                .position(|&c| c == 0)
                .unwrap_or(vol_name_buf.len());
            vol_label = String::from_utf16_lossy(&vol_name_buf[..len])
                .trim()
                .to_string();
        }

        let mut free_avail = 0u64;
        let mut total = 0u64;
        let space_ok = unsafe {
            GetDiskFreeSpaceExW(
                PCWSTR(wide.as_ptr()),
                Some(&mut free_avail),
                Some(&mut total),
                None,
            )
            .is_ok()
        };

        let label = if vol_label.is_empty() {
            format!("Local Disk ({letter}:)")
        } else {
            format!("{vol_label} ({letter}:)")
        };

        volumes.push(VolumeInfo {
            label,
            path: PathBuf::from(root_str),
            kind,
            total_bytes: space_ok.then_some(total),
            free_bytes: space_ok.then_some(free_avail),
        });
    }
    volumes
}

#[cfg(not(target_os = "windows"))]
fn list_volumes_unix() -> Vec<VolumeInfo> {
    let mut volumes = vec![VolumeInfo {
        label: "Root (/)".to_string(),
        path: PathBuf::from("/"),
        kind: VolumeKind::Fixed,
        total_bytes: None,
        free_bytes: None,
    }];

    for mount_root in ["/Volumes", "/mnt", "/media", "/run/media"] {
        let p = Path::new(mount_root);
        if let Ok(read_dir) = std::fs::read_dir(p) {
            for entry in read_dir.flatten() {
                let path = entry.path();
                if path.is_dir() {
                    let name = entry.file_name().to_string_lossy().into_owned();
                    volumes.push(VolumeInfo {
                        label: name,
                        path,
                        kind: VolumeKind::Removable,
                        total_bytes: None,
                        free_bytes: None,
                    });
                }
            }
        }
    }
    volumes
}

/// Lists entries inside `dir`, sorting directories first then files alphabetically,
/// applying optional hidden-file and case-insensitive substring filters.
pub fn list_directory(
    dir: &Path,
    show_hidden: bool,
    filter_query: &str,
) -> crate::Result<Vec<BrowserEntry>> {
    let query = filter_query.trim().to_lowercase();
    let mut entries = Vec::new();

    for entry in std::fs::read_dir(dir)? {
        let Ok(entry) = entry else { continue };
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        let hidden = is_hidden(&path, &name);
        if !show_hidden && hidden {
            continue;
        }
        if !query.is_empty() && !name.to_lowercase().contains(&query) {
            continue;
        }
        let meta = entry.metadata().ok();
        let is_dir = meta.as_ref().map(|m| m.is_dir()).unwrap_or(false);
        let size = if is_dir {
            0
        } else {
            meta.as_ref().map(|m| m.len()).unwrap_or(0)
        };
        let modified = meta.and_then(|m| m.modified().ok());
        let extension = if is_dir {
            None
        } else {
            path.extension()
                .map(|e| e.to_string_lossy().to_ascii_lowercase())
        };

        entries.push(BrowserEntry {
            name,
            path,
            is_dir,
            size,
            modified,
            hidden,
            extension,
        });
    }

    entries.sort_by(|a, b| {
        b.is_dir
            .cmp(&a.is_dir)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });

    Ok(entries)
}

/// Lists only immediate subdirectories of `dir`, sorted alphabetically, for lazy TreeView expansion.
pub fn list_subdirectories(dir: &Path, show_hidden: bool) -> crate::Result<Vec<BrowserEntry>> {
    let mut dirs_out = Vec::new();
    for entry in std::fs::read_dir(dir)? {
        let Ok(entry) = entry else { continue };
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        let hidden = is_hidden(&path, &name);
        if !show_hidden && hidden {
            continue;
        }
        let Ok(meta) = entry.metadata() else { continue };
        if !meta.is_dir() {
            continue;
        }
        dirs_out.push(BrowserEntry {
            name,
            path,
            is_dir: true,
            size: 0,
            modified: meta.modified().ok(),
            hidden,
            extension: None,
        });
    }
    dirs_out.sort_by_key(|a| a.name.to_lowercase());
    Ok(dirs_out)
}

/// Builds clickable breadcrumb segments for a path (e.g. `["H:\\", "Workspace", "macrocopy"]`).
pub fn path_breadcrumbs(path: &Path) -> Vec<(String, PathBuf)> {
    let mut crumbs = Vec::new();
    let mut accum = PathBuf::new();

    for comp in path.components() {
        accum.push(comp.as_os_str());
        let label = match comp {
            std::path::Component::Prefix(p) => {
                format!("{}\\", p.as_os_str().to_string_lossy())
            }
            std::path::Component::RootDir => {
                if cfg!(target_os = "windows") {
                    continue;
                }
                "/".to_string()
            }
            other => other.as_os_str().to_string_lossy().into_owned(),
        };
        crumbs.push((label, accum.clone()));
    }

    if cfg!(target_os = "windows")
        && let Some((first_label, first_path)) = crumbs.first_mut()
        && first_path.to_string_lossy().ends_with(':')
    {
        *first_path = PathBuf::from(format!("{}\\", first_path.display()));
        if !first_label.ends_with('\\') {
            first_label.push('\\');
        }
    }

    crumbs
}

fn is_hidden(path: &Path, name: &str) -> bool {
    if name.starts_with('.') {
        return true;
    }
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::fs::MetadataExt;
        const FILE_ATTRIBUTE_HIDDEN: u32 = 0x2;
        const FILE_ATTRIBUTE_SYSTEM: u32 = 0x4;
        if let Ok(meta) = std::fs::metadata(path) {
            let attrs = meta.file_attributes();
            return (attrs & (FILE_ATTRIBUTE_HIDDEN | FILE_ATTRIBUTE_SYSTEM)) != 0;
        }
    }
    let _ = path;
    false
}
