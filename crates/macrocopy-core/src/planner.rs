//! Parallel source scanner and sync/conflict transfer planner.

use crate::job::{ConflictPolicy, TransferMode};
use crate::{MacrocopyError, Result};
use jwalk::WalkDir;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, SystemTime};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum PlannedAction {
    Copy,
    Move,
    UpdateNewer,
    Overwrite,
    SkipExisting,
    Rename(PathBuf),
    Conflict,
}

impl PlannedAction {
    pub fn label(&self) -> &'static str {
        match self {
            Self::Copy => "Copy",
            Self::Move => "Move",
            Self::UpdateNewer => "Update",
            Self::Overwrite => "Overwrite",
            Self::SkipExisting => "Skip (Exists)",
            Self::Rename(_) => "Auto-Rename",
            Self::Conflict => "Conflict",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ItemStatus {
    Pending,
    Copying {
        bytes_done: u64,
    },
    Verifying {
        bytes_done: u64,
    },
    Done {
        hash: Option<String>,
        duration_ms: u64,
    },
    Skipped {
        reason: String,
    },
    Conflict {
        existing_size: u64,
        existing_modified: Option<SystemTime>,
    },
    Failed {
        error: String,
        retry_count: u32,
    },
    Excluded,
}

impl ItemStatus {
    pub fn label(&self) -> &'static str {
        match self {
            Self::Pending => "Queued",
            Self::Copying { .. } => "Copying",
            Self::Verifying { .. } => "Verifying",
            Self::Done { .. } => "Verified",
            Self::Skipped { .. } => "Skipped",
            Self::Conflict { .. } => "Conflict",
            Self::Failed { .. } => "Failed",
            Self::Excluded => "Excluded",
        }
    }

    pub fn is_terminal(&self) -> bool {
        matches!(
            self,
            Self::Done { .. } | Self::Skipped { .. } | Self::Failed { .. } | Self::Excluded
        )
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QueueItem {
    pub id: u64,
    pub source: PathBuf,
    pub relative_path: PathBuf,
    pub destination: PathBuf,
    pub size: u64,
    pub is_dir: bool,
    pub modified: Option<SystemTime>,
    /// User-editable toggle: unchecking excludes this file from the transfer.
    pub enabled: bool,
    pub planned_action: PlannedAction,
    pub status: ItemStatus,
}

#[derive(Debug, Clone, Default)]
pub struct PlanStats {
    pub total_files: usize,
    pub enabled_files: usize,
    pub total_bytes: u64,
    pub enabled_bytes: u64,
    pub copy_count: usize,
    pub update_count: usize,
    pub skip_count: usize,
    pub conflict_count: usize,
    pub rename_count: usize,
}

pub fn summarize_plan(items: &[QueueItem]) -> PlanStats {
    let mut stats = PlanStats::default();
    for item in items {
        if item.is_dir {
            continue;
        }
        stats.total_files += 1;
        stats.total_bytes += item.size;
        if !item.enabled {
            continue;
        }
        stats.enabled_files += 1;
        match item.planned_action {
            PlannedAction::Copy | PlannedAction::Move | PlannedAction::Overwrite => {
                stats.copy_count += 1;
                stats.enabled_bytes += item.size;
            }
            PlannedAction::UpdateNewer => {
                stats.update_count += 1;
                stats.enabled_bytes += item.size;
            }
            PlannedAction::SkipExisting => {
                stats.skip_count += 1;
            }
            PlannedAction::Conflict => {
                stats.conflict_count += 1;
                stats.enabled_bytes += item.size;
            }
            PlannedAction::Rename(_) => {
                stats.rename_count += 1;
                stats.enabled_bytes += item.size;
            }
        }
    }
    stats
}

/// Scans all source files/folders in parallel and plans actions against `destination`.
pub fn scan_and_plan(
    sources: &[PathBuf],
    destination: &Path,
    mode: TransferMode,
    conflict_policy: ConflictPolicy,
    cancel: &AtomicBool,
) -> Result<Vec<QueueItem>> {
    let mut items = Vec::new();
    let mut next_id = 1u64;

    for src in sources {
        if cancel.load(Ordering::Relaxed) {
            return Err(MacrocopyError::Cancelled);
        }
        let meta = match std::fs::metadata(src) {
            Ok(m) => m,
            Err(e) => {
                items.push(QueueItem {
                    id: next_id,
                    source: src.clone(),
                    relative_path: src
                        .file_name()
                        .map(PathBuf::from)
                        .unwrap_or_else(|| src.clone()),
                    destination: destination.join(
                        src.file_name()
                            .unwrap_or_else(|| std::ffi::OsStr::new("item")),
                    ),
                    size: 0,
                    is_dir: false,
                    modified: None,
                    enabled: true,
                    planned_action: PlannedAction::Copy,
                    status: ItemStatus::Failed {
                        error: format!("Cannot read source: {e}"),
                        retry_count: 0,
                    },
                });
                next_id += 1;
                continue;
            }
        };

        if meta.is_file() {
            let file_name = src
                .file_name()
                .ok_or_else(|| MacrocopyError::InvalidPath(src.display().to_string()))?;
            let rel = PathBuf::from(file_name);
            let dest = destination.join(&rel);
            let modified = meta.modified().ok();
            let planned = evaluate_action(&dest, meta.len(), modified, mode, conflict_policy);
            items.push(QueueItem {
                id: next_id,
                source: src.clone(),
                relative_path: rel,
                destination: dest,
                size: meta.len(),
                is_dir: false,
                modified,
                enabled: true,
                planned_action: planned,
                status: ItemStatus::Pending,
            });
            next_id += 1;
        } else if meta.is_dir() {
            let root_name = src
                .file_name()
                .map(PathBuf::from)
                .unwrap_or_else(|| PathBuf::from("folder"));

            for entry_res in WalkDir::new(src).skip_hidden(false).follow_links(false) {
                if cancel.load(Ordering::Relaxed) {
                    return Err(MacrocopyError::Cancelled);
                }
                let Ok(entry) = entry_res else { continue };
                let path = entry.path();
                let Ok(rel_inside) = path.strip_prefix(src) else {
                    continue;
                };
                let rel = if rel_inside.as_os_str().is_empty() {
                    root_name.clone()
                } else {
                    root_name.join(rel_inside)
                };
                let dest = destination.join(&rel);
                let Ok(emeta) = entry.metadata() else {
                    continue;
                };

                if emeta.is_dir() {
                    items.push(QueueItem {
                        id: next_id,
                        source: path,
                        relative_path: rel,
                        destination: dest,
                        size: 0,
                        is_dir: true,
                        modified: emeta.modified().ok(),
                        enabled: true,
                        planned_action: match mode {
                            TransferMode::Move => PlannedAction::Move,
                            _ => PlannedAction::Copy,
                        },
                        status: ItemStatus::Pending,
                    });
                    next_id += 1;
                } else if emeta.is_file() {
                    let size = emeta.len();
                    let modified = emeta.modified().ok();
                    let planned = evaluate_action(&dest, size, modified, mode, conflict_policy);
                    items.push(QueueItem {
                        id: next_id,
                        source: path,
                        relative_path: rel,
                        destination: dest,
                        size,
                        is_dir: false,
                        modified,
                        enabled: true,
                        planned_action: planned,
                        status: ItemStatus::Pending,
                    });
                    next_id += 1;
                }
            }
        }
    }

    Ok(items)
}

/// Re-evaluates planned actions for existing queue items when the user switches mode,
/// conflict policy, or destination without re-scanning all source folders.
pub fn replan_items(
    items: &mut [QueueItem],
    new_destination: &Path,
    mode: TransferMode,
    conflict_policy: ConflictPolicy,
) {
    for item in items.iter_mut() {
        item.destination = new_destination.join(&item.relative_path);
        if item.is_dir {
            item.planned_action = match mode {
                TransferMode::Move => PlannedAction::Move,
                _ => PlannedAction::Copy,
            };
        } else {
            item.planned_action = evaluate_action(
                &item.destination,
                item.size,
                item.modified,
                mode,
                conflict_policy,
            );
        }
        if item.enabled && !matches!(item.status, ItemStatus::Failed { .. }) {
            item.status = ItemStatus::Pending;
        }
    }
}

pub fn evaluate_action(
    dest: &Path,
    source_size: u64,
    source_modified: Option<SystemTime>,
    mode: TransferMode,
    conflict_policy: ConflictPolicy,
) -> PlannedAction {
    let default_action = match mode {
        TransferMode::Move => PlannedAction::Move,
        _ => PlannedAction::Copy,
    };

    let Ok(dest_meta) = std::fs::metadata(dest) else {
        return default_action;
    };

    if !dest_meta.is_file() {
        return default_action;
    }

    let dest_size = dest_meta.len();
    let dest_modified = dest_meta.modified().ok();

    match mode {
        TransferMode::OneWaySyncAdditive => PlannedAction::SkipExisting,
        TransferMode::OneWaySyncUpdate => {
            if is_source_newer_or_different(source_size, source_modified, dest_size, dest_modified)
            {
                PlannedAction::UpdateNewer
            } else {
                PlannedAction::SkipExisting
            }
        }
        TransferMode::Copy | TransferMode::Move => match conflict_policy {
            ConflictPolicy::Ask => PlannedAction::Conflict,
            ConflictPolicy::Overwrite => PlannedAction::Overwrite,
            ConflictPolicy::Skip => PlannedAction::SkipExisting,
            ConflictPolicy::Rename => PlannedAction::Rename(unique_rename_path(dest)),
            ConflictPolicy::OverwriteIfNewer => {
                if is_source_newer(source_modified, dest_modified) {
                    PlannedAction::UpdateNewer
                } else {
                    PlannedAction::SkipExisting
                }
            }
            ConflictPolicy::OverwriteIfDifferentSize => {
                if source_size != dest_size {
                    PlannedAction::Overwrite
                } else {
                    PlannedAction::SkipExisting
                }
            }
        },
    }
}

fn is_source_newer(src: Option<SystemTime>, dst: Option<SystemTime>) -> bool {
    match (src, dst) {
        (Some(s), Some(d)) => {
            // Allow 2-second FAT/exFAT timestamp granularity tolerance
            s.duration_since(d)
                .map(|delta| delta > Duration::from_secs(2))
                .unwrap_or(false)
        }
        (Some(_), None) => true,
        _ => false,
    }
}

fn is_source_newer_or_different(
    src_size: u64,
    src_mod: Option<SystemTime>,
    dst_size: u64,
    dst_mod: Option<SystemTime>,
) -> bool {
    if src_size != dst_size {
        return true;
    }
    is_source_newer(src_mod, dst_mod)
}

/// Generates a non-colliding sibling filename such as `report (1).pdf`, `report (2).pdf`.
pub fn unique_rename_path(dest: &Path) -> PathBuf {
    let parent = dest.parent().unwrap_or_else(|| Path::new(""));
    let stem = dest
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "file".to_string());
    let ext = dest
        .extension()
        .map(|e| format!(".{}", e.to_string_lossy()))
        .unwrap_or_default();

    for idx in 1u32..10_000 {
        let candidate = parent.join(format!("{stem} ({idx}){ext}"));
        if !candidate.exists() {
            return candidate;
        }
    }
    parent.join(format!("{stem} (copy){ext}"))
}
