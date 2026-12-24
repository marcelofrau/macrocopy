use crate::planner::{ItemStatus, QueueItem};
use crate::telemetry::{TransferPhase, TransferSummary};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// Supported transfer modes in Macrocopy v1.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TransferMode {
    /// Standard copy with configurable conflict handling.
    Copy,
    /// Move files (instant rename on same volume; copy + verify + delete across volumes).
    Move,
    /// One-way sync (additive): copy only files that do not yet exist in destination, never overwrite.
    OneWaySyncAdditive,
    /// One-way sync (update): copy missing files and overwrite only when source is newer or size differs.
    OneWaySyncUpdate,
}

impl TransferMode {
    pub fn label(self) -> &'static str {
        match self {
            Self::Copy => "Copy",
            Self::Move => "Move",
            Self::OneWaySyncAdditive => "Sync (Missing Only)",
            Self::OneWaySyncUpdate => "Sync (Update Newer)",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Self::Copy => "Copy selected files and folders to destination.",
            Self::Move => "Transfer items and remove source after verified completion.",
            Self::OneWaySyncAdditive => {
                "One-way sync: copies only missing files without overwriting anything."
            }
            Self::OneWaySyncUpdate => {
                "One-way sync (rsync-style): copies missing files and updates newer/changed ones."
            }
        }
    }

    pub fn all() -> &'static [TransferMode] {
        &[
            Self::Copy,
            Self::Move,
            Self::OneWaySyncAdditive,
            Self::OneWaySyncUpdate,
        ]
    }
}

/// How to handle an existing file at the destination during Copy/Move.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ConflictPolicy {
    Ask,
    Overwrite,
    OverwriteIfNewer,
    OverwriteIfDifferentSize,
    Skip,
    Rename,
}

impl ConflictPolicy {
    pub fn label(self) -> &'static str {
        match self {
            Self::Ask => "Ask Each Time",
            Self::Overwrite => "Overwrite",
            Self::OverwriteIfNewer => "Overwrite If Newer",
            Self::OverwriteIfDifferentSize => "Overwrite If Diff Size",
            Self::Skip => "Skip Existing",
            Self::Rename => "Auto Rename",
        }
    }

    pub fn all() -> &'static [ConflictPolicy] {
        &[
            Self::Ask,
            Self::Overwrite,
            Self::OverwriteIfNewer,
            Self::OverwriteIfDifferentSize,
            Self::Skip,
            Self::Rename,
        ]
    }
}

/// Checksum algorithm used for on-the-fly source hashing and destination verification.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum HashAlgorithm {
    None,
    Blake3,
    XxHash3,
    Sha256,
}

impl HashAlgorithm {
    pub fn label(self) -> &'static str {
        match self {
            Self::None => "No Verify",
            Self::Blake3 => "BLAKE3 (Fastest)",
            Self::XxHash3 => "xxHash3 (Ultra-Light)",
            Self::Sha256 => "SHA-256 (Standard)",
        }
    }

    pub fn short_label(self) -> &'static str {
        match self {
            Self::None => "Off",
            Self::Blake3 => "BLAKE3",
            Self::XxHash3 => "xxHash3",
            Self::Sha256 => "SHA-256",
        }
    }

    pub fn all() -> &'static [HashAlgorithm] {
        &[Self::Blake3, Self::XxHash3, Self::Sha256, Self::None]
    }
}

/// Action executed after a transfer finishes cleanly.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PostCopyAction {
    None,
    PlaySound,
    CloseApp,
    Sleep,
    Shutdown,
}

impl PostCopyAction {
    pub fn label(self) -> &'static str {
        match self {
            Self::None => "Do Nothing",
            Self::PlaySound => "Play Sound",
            Self::CloseApp => "Close Macrocopy",
            Self::Sleep => "Sleep PC",
            Self::Shutdown => "Shutdown PC",
        }
    }

    pub fn all() -> &'static [PostCopyAction] {
        &[
            Self::None,
            Self::PlaySound,
            Self::CloseApp,
            Self::Sleep,
            Self::Shutdown,
        ]
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TransferOptions {
    pub mode: TransferMode,
    pub conflict_policy: ConflictPolicy,
    pub hash_algorithm: HashAlgorithm,
    pub post_copy_action: PostCopyAction,
    /// Large-file buffer size in bytes (default: 4 MiB).
    pub buffer_size: usize,
    /// Small-file worker parallelism (None = auto-tuned based on SSD/HDD detection).
    pub small_file_threads: Option<usize>,
    /// Write to `.macrocopy.part` and atomically rename on completion.
    pub use_temp_part_file: bool,
    /// Preserve original file modification timestamps.
    pub preserve_timestamps: bool,
}

impl Default for TransferOptions {
    fn default() -> Self {
        Self {
            mode: TransferMode::Copy,
            conflict_policy: ConflictPolicy::Ask,
            hash_algorithm: HashAlgorithm::Blake3,
            post_copy_action: PostCopyAction::None,
            buffer_size: 4 * 1024 * 1024, // 4 MiB
            small_file_threads: None,
            use_temp_part_file: true,
            preserve_timestamps: true,
        }
    }
}

/// Serializable job manifest — powers session persistence, presets, and future v2 scheduling.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JobSpec {
    pub id: String,
    pub name: String,
    pub sources: Vec<PathBuf>,
    pub destination: PathBuf,
    pub excluded_paths: Vec<PathBuf>,
    pub options: TransferOptions,
    pub created_at: DateTime<Utc>,
}

impl JobSpec {
    pub fn new(
        name: impl Into<String>,
        sources: Vec<PathBuf>,
        destination: PathBuf,
        options: TransferOptions,
    ) -> Self {
        let now = Utc::now();
        Self {
            id: format!("job-{}", now.timestamp_millis()),
            name: name.into(),
            sources,
            destination,
            excluded_paths: Vec::new(),
            options,
            created_at: now,
        }
    }
}

/// UI display language persisted in portable config (English default).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Language {
    #[default]
    English,
    Portuguese,
    Spanish,
}

impl Language {
    pub fn label(self) -> &'static str {
        match self {
            Self::English => "English",
            Self::Portuguese => "Português",
            Self::Spanish => "Español",
        }
    }

    pub fn code(self) -> &'static str {
        match self {
            Self::English => "EN",
            Self::Portuguese => "PT",
            Self::Spanish => "ES",
        }
    }

    pub fn all() -> &'static [Self] {
        &[Self::English, Self::Portuguese, Self::Spanish]
    }
}

/// Theme preference persisted in portable config.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ThemeMode {
    LumonDark,
    XpDaylight,
    MdrTerminal,
}

impl ThemeMode {
    pub fn label(self) -> &'static str {
        match self {
            Self::LumonDark => "Lumon Dark",
            Self::XpDaylight => "XP Daylight",
            Self::MdrTerminal => "MDR Terminal",
        }
    }

    pub fn next(self) -> Self {
        match self {
            Self::LumonDark => Self::XpDaylight,
            Self::XpDaylight => Self::MdrTerminal,
            Self::MdrTerminal => Self::LumonDark,
        }
    }
}

/// Portable application configuration saved beside the binary (or in user config dir if non-portable).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    #[serde(default)]
    pub language: Language,
    pub theme: ThemeMode,
    pub show_hidden_files: bool,
    pub recent_destinations: Vec<PathBuf>,
    pub default_options: TransferOptions,
    pub last_browser_dir: Option<PathBuf>,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            language: Language::English,
            theme: ThemeMode::LumonDark,
            show_hidden_files: false,
            recent_destinations: Vec::new(),
            default_options: TransferOptions::default(),
            last_browser_dir: dirs::home_dir(),
        }
    }
}

impl AppConfig {
    /// Resolves portable config path: prefers `macrocopy.toml` next to the executable so the
    /// `.exe` stays 100% portable without touching system registries.
    pub fn resolve_config_path() -> PathBuf {
        if let Ok(exe) = std::env::current_exe()
            && let Some(dir) = exe.parent()
        {
            let portable_toml = dir.join("macrocopy.toml");
            // Default to portable mode if writable directory or file already exists
            if portable_toml.exists() || is_dir_writable(dir) {
                return portable_toml;
            }
        }
        dirs::config_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("macrocopy")
            .join("macrocopy.toml")
    }

    pub fn load_or_default() -> (Self, PathBuf) {
        let path = Self::resolve_config_path();
        if let Ok(text) = std::fs::read_to_string(&path)
            && let Ok(cfg) = toml::from_str::<Self>(&text)
        {
            return (cfg, path);
        }
        (Self::default(), path)
    }

    pub fn save(&self, path: &Path) -> crate::Result<()> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let body = toml::to_string_pretty(self)
            .map_err(|e| crate::MacrocopyError::Config(e.to_string()))?;
        std::fs::write(path, body)?;
        Ok(())
    }

    pub fn record_destination(&mut self, dest: &Path) {
        self.recent_destinations.retain(|p| p != dest);
        self.recent_destinations.insert(0, dest.to_path_buf());
        self.recent_destinations.truncate(8);
    }

    /// Removes both the portable configuration file (`macrocopy.toml`) and the queue history file
    /// (`macrocopy-history.json`) to perform a clean factory reset.
    pub fn reset_all_files(config_path: &Path) -> crate::Result<()> {
        if config_path.exists() {
            std::fs::remove_file(config_path)?;
        }
        let hist = JobHistoryStore::resolve_history_path(config_path);
        if hist.exists() {
            std::fs::remove_file(hist)?;
        }
        crate::diagnostics::remove_diagnostic_files(config_path);
        Ok(())
    }
}

/// Serializable transfer queue job stored in `macrocopy-history.json` so users can inspect
/// historical transfers across restarts and resume pending queues.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PersistedJob {
    pub id: u64,
    pub created_label: String,
    pub destination: PathBuf,
    pub options: TransferOptions,
    pub queue: Vec<QueueItem>,
    pub phase: TransferPhase,
    pub last_summary: Option<TransferSummary>,
    #[serde(default)]
    pub queued_to_run: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JobHistoryStore {
    pub version: u32,
    pub jobs: Vec<PersistedJob>,
}

impl Default for JobHistoryStore {
    fn default() -> Self {
        Self {
            version: 1,
            jobs: Vec::new(),
        }
    }
}

impl JobHistoryStore {
    /// Stores queue history right next to `macrocopy.toml` to stay 100% portable.
    pub fn resolve_history_path(config_path: &Path) -> PathBuf {
        config_path
            .parent()
            .unwrap_or_else(|| Path::new("."))
            .join("macrocopy-history.json")
    }

    pub fn load_or_empty(path: &Path) -> Self {
        let Ok(text) = std::fs::read_to_string(path) else {
            return Self::default();
        };
        let Ok(mut store) = serde_json::from_str::<Self>(&text) else {
            return Self::default();
        };
        // If Macrocopy exited while a transfer was mid-flight, sanitize active states safely
        for job in &mut store.jobs {
            if job.phase.is_active() {
                job.phase = TransferPhase::Paused;
            }
            for item in &mut job.queue {
                if matches!(
                    item.status,
                    ItemStatus::Copying { .. } | ItemStatus::Verifying { .. }
                ) {
                    item.status = ItemStatus::Pending;
                }
            }
        }
        store
    }

    pub fn save(&self, path: &Path) -> crate::Result<()> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let body = serde_json::to_string_pretty(self)
            .map_err(|e| crate::MacrocopyError::Config(e.to_string()))?;
        let tmp = path.with_extension("json.tmp");
        std::fs::write(&tmp, body)?;
        let _ = std::fs::rename(&tmp, path).or_else(|_| {
            std::fs::copy(&tmp, path)?;
            std::fs::remove_file(&tmp)
        });
        Ok(())
    }
}

/// Returns a normalized identifier for the physical/logical drive root of a destination path
/// (e.g. `"C:"`, `"D:"`, `"\\SERVER\SHARE"` on Windows, or mount prefix on Unix).
/// Used to decide whether two queues target the same HDD/SSD or separate drives.
pub fn target_volume_key(path: &Path) -> String {
    let raw = path.to_string_lossy();
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return "UNKNOWN".to_string();
    }
    let clean = trimmed.strip_prefix(r"\\?\").unwrap_or(trimmed);
    let bytes = clean.as_bytes();
    if bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
        return format!("{}:", (bytes[0] as char).to_ascii_uppercase());
    }
    if let Some(unc) = clean.strip_prefix(r"\\") {
        let mut parts = unc.split('\\').filter(|s| !s.is_empty());
        if let (Some(host), Some(share)) = (parts.next(), parts.next()) {
            return format!(
                r"\\{}\{}",
                host.to_ascii_uppercase(),
                share.to_ascii_uppercase()
            );
        }
    }
    // Unix mount prefix heuristic (/Volumes/X, /mnt/X, /media/user/X, or /)
    let mut comps = path.components();
    if let Some(std::path::Component::RootDir) = comps.next() {
        let segs: Vec<String> = comps
            .take(3)
            .map(|c| c.as_os_str().to_string_lossy().into_owned())
            .collect();
        if let Some(first) = segs.first() {
            if matches!(first.as_str(), "Volumes" | "mnt" | "run") && segs.len() >= 2 {
                return format!("/{}/{}", first, segs[1]);
            }
            if first == "media" && segs.len() >= 3 {
                return format!("/{}/{}/{}", first, segs[1], segs[2]);
            }
        }
        return "/".to_string();
    }
    clean.to_ascii_uppercase()
}

/// Finds a writable directory guaranteed to reside on the same physical/logical volume as `target_dir`.
///
/// OS root directories (`C:\` on Windows, `/` on Linux/macOS) reject direct file creation for
/// non-elevated users, whereas user temp/home folders on that same volume are writable.
pub fn resolve_writable_dir_on_volume(target_dir: &Path) -> crate::Result<PathBuf> {
    if !target_dir.exists() {
        return Err(crate::MacrocopyError::InvalidPath(format!(
            "Target directory does not exist: {}",
            target_dir.display()
        )));
    }
    if is_dir_writable(target_dir) {
        return Ok(target_dir.to_path_buf());
    }

    let wanted_vol = target_volume_key(target_dir);
    let mut candidates: Vec<PathBuf> = vec![std::env::temp_dir()];
    if let Some(cache) = dirs::cache_dir() {
        candidates.push(cache);
    }
    if let Some(home) = dirs::home_dir() {
        candidates.push(home);
    }
    #[cfg(windows)]
    {
        candidates.push(target_dir.join("Temp"));
        candidates.push(target_dir.join("Users").join("Public"));
    }

    for cand in candidates {
        if cand.exists() && target_volume_key(&cand) == wanted_vol && is_dir_writable(&cand) {
            return Ok(cand);
        }
    }

    Err(crate::MacrocopyError::Io(std::io::Error::new(
        std::io::ErrorKind::PermissionDenied,
        format!(
            "Access denied writing to '{}' (no writable user folder found on volume {wanted_vol}). Run as Administrator or select another drive.",
            target_dir.display()
        ),
    )))
}

fn is_dir_writable(dir: &Path) -> bool {
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0);
    let probe = dir.join(format!(
        "macrocopy_probe_{}_{}.tmp",
        std::process::id(),
        stamp & 0xFFFF
    ));
    if std::fs::File::create(&probe).is_ok() {
        let _ = std::fs::remove_file(&probe);
        true
    } else {
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::planner::PlannedAction;
    use tempfile::TempDir;

    #[test]
    fn volume_key_distinguishes_drives() {
        assert_eq!(target_volume_key(Path::new(r"C:\Users\Test")), "C:");
        assert_eq!(target_volume_key(Path::new(r"d:\Backups\2026")), "D:");
        assert_eq!(target_volume_key(Path::new(r"\\?\e:\Photos")), "E:");
        assert_ne!(
            target_volume_key(Path::new(r"D:\A")),
            target_volume_key(Path::new(r"E:\B"))
        );
    }

    #[test]
    fn history_store_persists_sanitizes_and_resets() {
        let dir = TempDir::new().unwrap();
        let cfg_path = dir.path().join("macrocopy.toml");
        let hist_path = JobHistoryStore::resolve_history_path(&cfg_path);

        AppConfig::default().save(&cfg_path).unwrap();
        let store = JobHistoryStore {
            version: 1,
            jobs: vec![PersistedJob {
                id: 1,
                created_label: "Test Queue".into(),
                destination: PathBuf::from(r"D:\Target"),
                options: TransferOptions::default(),
                queue: vec![QueueItem {
                    id: 10,
                    source: PathBuf::from(r"C:\src\a.bin"),
                    relative_path: PathBuf::from("a.bin"),
                    destination: PathBuf::from(r"D:\Target\a.bin"),
                    size: 1024,
                    is_dir: false,
                    modified: None,
                    enabled: true,
                    planned_action: PlannedAction::Copy,
                    status: ItemStatus::Copying { bytes_done: 512 },
                }],
                phase: TransferPhase::Running,
                last_summary: None,
                queued_to_run: false,
            }],
        };
        store.save(&hist_path).unwrap();

        let loaded = JobHistoryStore::load_or_empty(&hist_path);
        assert_eq!(loaded.jobs.len(), 1);
        assert_eq!(loaded.jobs[0].phase, TransferPhase::Paused);
        assert_eq!(loaded.jobs[0].queue[0].status, ItemStatus::Pending);

        AppConfig::reset_all_files(&cfg_path).unwrap();
        assert!(!cfg_path.exists());
        assert!(!hist_path.exists());
    }
}
