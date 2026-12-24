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
}

fn is_dir_writable(dir: &Path) -> bool {
    let probe = dir.join(".macrocopy_write_probe");
    if std::fs::File::create(&probe).is_ok() {
        let _ = std::fs::remove_file(&probe);
        true
    } else {
        false
    }
}
