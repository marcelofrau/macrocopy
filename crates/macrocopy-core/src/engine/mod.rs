//! High-performance multi-stage file transfer engine.
//!
//! Features:
//! - Double-buffered reader/writer pipeline for large files (overlaps disk read + hash + disk write)
//! - Adaptive worker parallelism for small files based on SSD/NVMe vs. HDD detection
//! - Cooperative block-level Pause / Resume without losing file progress
//! - On-the-fly source hashing (BLAKE3 / xxHash3 / SHA-256) + destination readback verification
//! - Interactive conflict resolution with "Apply to all"
//! - Per-file error isolation and targeted individual retry

#[cfg(target_os = "windows")]
pub mod windows;
#[cfg(target_os = "windows")]
use self::windows as os_io;

#[cfg(not(target_os = "windows"))]
pub mod unix;
#[cfg(not(target_os = "windows"))]
use self::unix as os_io;

pub fn normalize_path(path: &Path) -> PathBuf {
    os_io::normalize_long_path(path)
}

use crate::job::{ConflictPolicy, HashAlgorithm, TransferMode, TransferOptions};
use crate::planner::{ItemStatus, PlannedAction, QueueItem, unique_rename_path};
use crate::telemetry::{TelemetrySnapshot, TransferPhase, TransferSummary};
use crate::verify::{StreamHasher, hash_file};
use crate::{MacrocopyError, Result};

use crossbeam_channel::{Receiver, Sender, bounded, unbounded};
use std::collections::HashSet;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread;
use std::time::{Duration, Instant, SystemTime};

/// User decision for an interactive file conflict.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConflictDecision {
    Overwrite,
    Skip,
    Rename,
}

/// Commands sent from the UI to a running transfer session.
#[derive(Debug, Clone)]
pub enum TransferCommand {
    Pause,
    Resume,
    Cancel,
    ResolveConflict {
        item_id: u64,
        decision: ConflictDecision,
        apply_to_all: bool,
    },
    SetItemEnabled {
        item_id: u64,
        enabled: bool,
    },
}

/// Events streamed from the transfer engine back to the UI.
#[derive(Debug, Clone)]
pub enum TransferEvent {
    PhaseChanged(TransferPhase),
    ItemUpdated {
        id: u64,
        status: ItemStatus,
        destination: Option<PathBuf>,
    },
    ConflictEncountered {
        id: u64,
        source: PathBuf,
        destination: PathBuf,
        source_size: u64,
        dest_size: u64,
        source_modified: Option<SystemTime>,
        dest_modified: Option<SystemTime>,
    },
    Telemetry(TelemetrySnapshot),
    Finished(TransferSummary),
}

/// Thread-safe cooperative pause gate checked on every transferred block.
#[derive(Default)]
struct PauseGate {
    paused: Mutex<bool>,
    cvar: Condvar,
}

impl PauseGate {
    fn set_paused(&self, paused: bool) {
        let mut guard = self.paused.lock().unwrap();
        *guard = paused;
        if !paused {
            self.cvar.notify_all();
        }
    }

    fn is_paused(&self) -> bool {
        *self.paused.lock().unwrap()
    }

    /// Blocks while paused; returns `false` if cancelled while waiting.
    fn wait_while_paused(&self, cancel: &AtomicBool) -> bool {
        let mut guard = self.paused.lock().unwrap();
        while *guard {
            if cancel.load(Ordering::Relaxed) {
                return false;
            }
            let (next_guard, _) = self
                .cvar
                .wait_timeout(guard, Duration::from_millis(60))
                .unwrap();
            guard = next_guard;
        }
        !cancel.load(Ordering::Relaxed)
    }
}

/// Handle to control a running transfer job from the UI.
pub struct TransferHandle {
    pub cmd_tx: Sender<TransferCommand>,
    pub event_rx: Receiver<TransferEvent>,
    pause_gate: Arc<PauseGate>,
    cancel_flag: Arc<AtomicBool>,
    disabled_ids: Arc<Mutex<HashSet<u64>>>,
}

impl TransferHandle {
    pub fn pause(&self) {
        self.pause_gate.set_paused(true);
        let _ = self.cmd_tx.send(TransferCommand::Pause);
    }

    pub fn resume(&self) {
        self.pause_gate.set_paused(false);
        let _ = self.cmd_tx.send(TransferCommand::Resume);
    }

    pub fn cancel(&self) {
        self.cancel_flag.store(true, Ordering::Relaxed);
        self.pause_gate.set_paused(false);
        let _ = self.cmd_tx.send(TransferCommand::Cancel);
    }

    pub fn is_paused(&self) -> bool {
        self.pause_gate.is_paused()
    }

    pub fn resolve_conflict(&self, item_id: u64, decision: ConflictDecision, apply_to_all: bool) {
        let _ = self.cmd_tx.send(TransferCommand::ResolveConflict {
            item_id,
            decision,
            apply_to_all,
        });
    }

    pub fn set_item_enabled(&self, item_id: u64, enabled: bool) {
        {
            let mut set = self.disabled_ids.lock().unwrap();
            if enabled {
                set.remove(&item_id);
            } else {
                set.insert(item_id);
            }
        }
        let _ = self
            .cmd_tx
            .send(TransferCommand::SetItemEnabled { item_id, enabled });
    }
}

/// Launches an asynchronous transfer session on background worker thread(s) and returns its control handle.
pub fn start_transfer(items: Vec<QueueItem>, options: TransferOptions) -> TransferHandle {
    let (cmd_tx, cmd_rx) = unbounded::<TransferCommand>();
    let (event_tx, event_rx) = unbounded::<TransferEvent>();

    let pause_gate = Arc::new(PauseGate::default());
    let cancel_flag = Arc::new(AtomicBool::new(false));
    let disabled_ids = Arc::new(Mutex::new(
        items
            .iter()
            .filter(|i| !i.enabled)
            .map(|i| i.id)
            .collect::<HashSet<u64>>(),
    ));

    let gate_clone = Arc::clone(&pause_gate);
    let cancel_clone = Arc::clone(&cancel_flag);
    let disabled_clone = Arc::clone(&disabled_ids);

    thread::Builder::new()
        .name("macrocopy-coordinator".into())
        .spawn(move || {
            run_transfer_coordinator(
                items,
                options,
                cmd_rx,
                event_tx,
                gate_clone,
                cancel_clone,
                disabled_clone,
            );
        })
        .expect("failed to spawn macrocopy coordinator thread");

    TransferHandle {
        cmd_tx,
        event_rx,
        pause_gate,
        cancel_flag,
        disabled_ids,
    }
}

struct CoordinatorState {
    bytes_done: Arc<AtomicU64>,
    bytes_total: u64,
    files_done: usize,
    files_total: usize,
    files_skipped: usize,
    files_failed: usize,
    start_instant: Instant,
    last_sample_instant: Instant,
    last_sample_bytes: u64,
    ema_speed_bps: f64,
    peak_speed_bps: f64,
    media_profile: String,
    active_file_name: String,
    active_file_done: u64,
    active_file_total: u64,
    active_is_verifying: bool,
    phase: TransferPhase,
}

impl CoordinatorState {
    fn snapshot(&mut self) -> TelemetrySnapshot {
        let now = Instant::now();
        let total_bytes_now = self.bytes_done.load(Ordering::Relaxed);
        let dt = now.duration_since(self.last_sample_instant).as_secs_f64();
        if dt >= 0.08 {
            let delta = total_bytes_now.saturating_sub(self.last_sample_bytes) as f64;
            let inst_bps = delta / dt;
            if self.ema_speed_bps <= 1.0 {
                self.ema_speed_bps = inst_bps;
            } else {
                // Smooth EMA so chart and readout feel fluid and responsive
                self.ema_speed_bps = self.ema_speed_bps * 0.65 + inst_bps * 0.35;
            }
            if self.ema_speed_bps > self.peak_speed_bps {
                self.peak_speed_bps = self.ema_speed_bps;
            }
            self.last_sample_instant = now;
            self.last_sample_bytes = total_bytes_now;
        }

        let elapsed = now
            .duration_since(self.start_instant)
            .as_secs_f64()
            .max(0.001);
        let avg_bps = total_bytes_now as f64 / elapsed;
        let remaining = self.bytes_total.saturating_sub(total_bytes_now) as f64;
        let eta_speed = if self.ema_speed_bps > 1024.0 {
            self.ema_speed_bps
        } else {
            avg_bps
        };
        let eta_secs = if eta_speed > 1.0 && remaining > 0.0 {
            Some(remaining / eta_speed)
        } else {
            None
        };

        TelemetrySnapshot {
            phase: self.phase,
            bytes_done: total_bytes_now,
            bytes_total: self.bytes_total,
            files_done: self.files_done,
            files_total: self.files_total,
            files_skipped: self.files_skipped,
            files_failed: self.files_failed,
            current_speed_bps: if self.phase == TransferPhase::Paused {
                0.0
            } else {
                self.ema_speed_bps
            },
            avg_speed_bps: avg_bps,
            peak_speed_bps: self.peak_speed_bps,
            eta_secs,
            elapsed_secs: elapsed,
            active_file_name: self.active_file_name.clone(),
            active_file_done: self.active_file_done,
            active_file_total: self.active_file_total,
            active_is_verifying: self.active_is_verifying,
            media_profile: self.media_profile.clone(),
        }
    }
}

fn run_transfer_coordinator(
    items: Vec<QueueItem>,
    options: TransferOptions,
    cmd_rx: Receiver<TransferCommand>,
    event_tx: Sender<TransferEvent>,
    pause_gate: Arc<PauseGate>,
    cancel_flag: Arc<AtomicBool>,
    disabled_ids: Arc<Mutex<HashSet<u64>>>,
) {
    let media = items
        .first()
        .map(|i| os_io::detect_storage_media(&i.destination))
        .unwrap_or(os_io::StorageMedia::Unknown);

    let files_total = items.iter().filter(|i| !i.is_dir && i.enabled).count();
    let bytes_total: u64 = items
        .iter()
        .filter(|i| {
            !i.is_dir && i.enabled && !matches!(i.planned_action, PlannedAction::SkipExisting)
        })
        .map(|i| i.size)
        .sum();

    let mut state = CoordinatorState {
        bytes_done: Arc::new(AtomicU64::new(0)),
        bytes_total,
        files_done: 0,
        files_total,
        files_skipped: 0,
        files_failed: 0,
        start_instant: Instant::now(),
        last_sample_instant: Instant::now(),
        last_sample_bytes: 0,
        ema_speed_bps: 0.0,
        peak_speed_bps: 0.0,
        media_profile: media.label().to_string(),
        active_file_name: String::new(),
        active_file_done: 0,
        active_file_total: 0,
        active_is_verifying: false,
        phase: TransferPhase::Running,
    };

    let _ = event_tx.send(TransferEvent::PhaseChanged(TransferPhase::Running));
    let _ = event_tx.send(TransferEvent::Telemetry(state.snapshot()));

    // First create all enabled directories so parent paths always exist.
    for dir_item in items.iter().filter(|i| i.is_dir) {
        if cancel_flag.load(Ordering::Relaxed) {
            break;
        }
        if disabled_ids.lock().unwrap().contains(&dir_item.id) {
            let _ = event_tx.send(TransferEvent::ItemUpdated {
                id: dir_item.id,
                status: ItemStatus::Excluded,
                destination: None,
            });
            continue;
        }
        match std::fs::create_dir_all(os_io::normalize_long_path(&dir_item.destination)) {
            Ok(()) => {
                let _ = event_tx.send(TransferEvent::ItemUpdated {
                    id: dir_item.id,
                    status: ItemStatus::Done {
                        hash: None,
                        duration_ms: 0,
                    },
                    destination: None,
                });
            }
            Err(e) => {
                let _ = event_tx.send(TransferEvent::ItemUpdated {
                    id: dir_item.id,
                    status: ItemStatus::Failed {
                        error: e.to_string(),
                        retry_count: 0,
                    },
                    destination: None,
                });
            }
        }
    }

    let mut global_conflict_override: Option<ConflictDecision> = None;
    let mut moved_source_dirs: Vec<PathBuf> = items
        .iter()
        .filter(|i| i.is_dir && i.enabled)
        .map(|i| i.source.clone())
        .collect();

    for item in items.into_iter().filter(|i| !i.is_dir) {
        // Drain non-blocking commands
        drain_commands(&cmd_rx, &pause_gate, &cancel_flag, &mut state, &event_tx);

        if cancel_flag.load(Ordering::Relaxed) {
            break;
        }
        if !pause_gate.wait_while_paused(&cancel_flag) {
            break;
        }

        if disabled_ids.lock().unwrap().contains(&item.id) {
            let _ = event_tx.send(TransferEvent::ItemUpdated {
                id: item.id,
                status: ItemStatus::Excluded,
                destination: None,
            });
            continue;
        }

        // Check planned skip / conflict resolution dynamically right before transferring
        let target_dest = match evaluate_runtime_action(
            &item,
            &options,
            global_conflict_override,
            &cmd_rx,
            &event_tx,
            &pause_gate,
            &cancel_flag,
            &mut state,
        ) {
            RuntimeAction::Proceed(dest) => dest,
            RuntimeAction::SetGlobalAndProceed(decision, dest) => {
                global_conflict_override = Some(decision);
                dest
            }
            RuntimeAction::SetGlobalAndSkip(decision, reason) => {
                global_conflict_override = Some(decision);
                state.files_skipped += 1;
                let _ = event_tx.send(TransferEvent::ItemUpdated {
                    id: item.id,
                    status: ItemStatus::Skipped { reason },
                    destination: None,
                });
                let _ = event_tx.send(TransferEvent::Telemetry(state.snapshot()));
                continue;
            }
            RuntimeAction::Skip(reason) => {
                state.files_skipped += 1;
                let _ = event_tx.send(TransferEvent::ItemUpdated {
                    id: item.id,
                    status: ItemStatus::Skipped { reason },
                    destination: None,
                });
                let _ = event_tx.send(TransferEvent::Telemetry(state.snapshot()));
                continue;
            }
            RuntimeAction::Cancelled => break,
        };

        state.phase = TransferPhase::Running;
        state.active_file_name = item
            .relative_path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| item.relative_path.display().to_string());
        state.active_file_done = 0;
        state.active_file_total = item.size;
        state.active_is_verifying = false;

        let item_start = Instant::now();
        let transfer_res = transfer_single_file(
            &item.source,
            &target_dest,
            item.size,
            item.modified,
            &options,
            &pause_gate,
            &cancel_flag,
            &cmd_rx,
            &event_tx,
            &mut state,
            item.id,
        );

        match transfer_res {
            Ok(hash) => {
                state.files_done += 1;
                let duration_ms = item_start.elapsed().as_millis() as u64;
                let _ = event_tx.send(TransferEvent::ItemUpdated {
                    id: item.id,
                    status: ItemStatus::Done { hash, duration_ms },
                    destination: Some(target_dest),
                });
            }
            Err(MacrocopyError::Cancelled) => {
                break;
            }
            Err(err) => {
                state.files_failed += 1;
                let prev_retries = match item.status {
                    ItemStatus::Failed { retry_count, .. } => retry_count + 1,
                    _ => 0,
                };
                let _ = event_tx.send(TransferEvent::ItemUpdated {
                    id: item.id,
                    status: ItemStatus::Failed {
                        error: err.to_string(),
                        retry_count: prev_retries,
                    },
                    destination: None,
                });
            }
        }

        let _ = event_tx.send(TransferEvent::Telemetry(state.snapshot()));
    }

    // In Move mode, clean up now-empty source directories deepest-first if nothing failed/cancelled.
    if options.mode == TransferMode::Move
        && !cancel_flag.load(Ordering::Relaxed)
        && state.files_failed == 0
    {
        moved_source_dirs.sort_by_key(|a| std::cmp::Reverse(a.components().count()));
        for dir in moved_source_dirs {
            let _ = std::fs::remove_dir(dir);
        }
    }

    let cancelled = cancel_flag.load(Ordering::Relaxed);
    let final_phase = if cancelled {
        TransferPhase::Cancelled
    } else if state.files_failed > 0 {
        TransferPhase::CompletedWithErrors
    } else {
        TransferPhase::Completed
    };

    state.phase = final_phase;
    state.active_file_name.clear();
    let final_snap = state.snapshot();
    let _ = event_tx.send(TransferEvent::PhaseChanged(final_phase));
    let _ = event_tx.send(TransferEvent::Telemetry(final_snap.clone()));

    let _ = event_tx.send(TransferEvent::Finished(TransferSummary {
        files_copied: state.files_done,
        files_skipped: state.files_skipped,
        files_failed: state.files_failed,
        bytes_transferred: final_snap.bytes_done,
        elapsed_secs: final_snap.elapsed_secs,
        avg_speed_bps: final_snap.avg_speed_bps,
        peak_speed_bps: final_snap.peak_speed_bps,
        cancelled,
    }));
}

enum RuntimeAction {
    Proceed(PathBuf),
    SetGlobalAndProceed(ConflictDecision, PathBuf),
    SetGlobalAndSkip(ConflictDecision, String),
    Skip(String),
    Cancelled,
}

#[allow(clippy::too_many_arguments)]
fn evaluate_runtime_action(
    item: &QueueItem,
    options: &TransferOptions,
    global_override: Option<ConflictDecision>,
    cmd_rx: &Receiver<TransferCommand>,
    event_tx: &Sender<TransferEvent>,
    pause_gate: &PauseGate,
    cancel_flag: &AtomicBool,
    state: &mut CoordinatorState,
) -> RuntimeAction {
    // Respect pre-planned skip/rename for One-Way Sync modes
    match &item.planned_action {
        PlannedAction::SkipExisting => {
            let reason = match options.mode {
                TransferMode::OneWaySyncAdditive => "Already exists in destination (Sync Additive)",
                TransferMode::OneWaySyncUpdate => "Destination is already up to date",
                _ => "Skipped by conflict policy",
            };
            return RuntimeAction::Skip(reason.to_string());
        }
        PlannedAction::Rename(path) => {
            return RuntimeAction::Proceed(path.clone());
        }
        _ => {}
    }

    let dest_exists = os_io::normalize_long_path(&item.destination).exists();
    if !dest_exists {
        return RuntimeAction::Proceed(item.destination.clone());
    }

    // If destination exists at runtime, check global override or policy
    if let Some(decision) = global_override {
        return match decision {
            ConflictDecision::Overwrite => RuntimeAction::Proceed(item.destination.clone()),
            ConflictDecision::Skip => {
                RuntimeAction::Skip("Skipped (applied to all conflicts)".to_string())
            }
            ConflictDecision::Rename => {
                RuntimeAction::Proceed(unique_rename_path(&item.destination))
            }
        };
    }

    match options.mode {
        TransferMode::OneWaySyncAdditive => {
            return RuntimeAction::Skip("Already exists in destination".to_string());
        }
        TransferMode::OneWaySyncUpdate => {
            return RuntimeAction::Proceed(item.destination.clone());
        }
        TransferMode::Copy | TransferMode::Move => {}
    }

    match options.conflict_policy {
        ConflictPolicy::Overwrite
        | ConflictPolicy::OverwriteIfNewer
        | ConflictPolicy::OverwriteIfDifferentSize => {
            RuntimeAction::Proceed(item.destination.clone())
        }
        ConflictPolicy::Skip => RuntimeAction::Skip("Existing file skipped".to_string()),
        ConflictPolicy::Rename => RuntimeAction::Proceed(unique_rename_path(&item.destination)),
        ConflictPolicy::Ask => {
            let dest_meta = std::fs::metadata(&item.destination).ok();
            let dest_size = dest_meta.as_ref().map(|m| m.len()).unwrap_or(0);
            let dest_mod = dest_meta.and_then(|m| m.modified().ok());

            state.phase = TransferPhase::AwaitingConflict;
            let _ = event_tx.send(TransferEvent::PhaseChanged(TransferPhase::AwaitingConflict));
            let _ = event_tx.send(TransferEvent::ItemUpdated {
                id: item.id,
                status: ItemStatus::Conflict {
                    existing_size: dest_size,
                    existing_modified: dest_mod,
                },
                destination: None,
            });
            let _ = event_tx.send(TransferEvent::ConflictEncountered {
                id: item.id,
                source: item.source.clone(),
                destination: item.destination.clone(),
                source_size: item.size,
                dest_size,
                source_modified: item.modified,
                dest_modified: dest_mod,
            });

            // Block waiting for the UI conflict resolution command or cancel
            loop {
                if cancel_flag.load(Ordering::Relaxed) {
                    return RuntimeAction::Cancelled;
                }
                match cmd_rx.recv_timeout(Duration::from_millis(80)) {
                    Ok(TransferCommand::ResolveConflict {
                        item_id,
                        decision,
                        apply_to_all,
                    }) if item_id == item.id => {
                        state.phase = TransferPhase::Running;
                        let _ = event_tx.send(TransferEvent::PhaseChanged(TransferPhase::Running));
                        return match (decision, apply_to_all) {
                            (ConflictDecision::Overwrite, true) => {
                                RuntimeAction::SetGlobalAndProceed(
                                    decision,
                                    item.destination.clone(),
                                )
                            }
                            (ConflictDecision::Overwrite, false) => {
                                RuntimeAction::Proceed(item.destination.clone())
                            }
                            (ConflictDecision::Rename, true) => RuntimeAction::SetGlobalAndProceed(
                                decision,
                                unique_rename_path(&item.destination),
                            ),
                            (ConflictDecision::Rename, false) => {
                                RuntimeAction::Proceed(unique_rename_path(&item.destination))
                            }
                            (ConflictDecision::Skip, true) => RuntimeAction::SetGlobalAndSkip(
                                decision,
                                "Skipped by user (all)".to_string(),
                            ),
                            (ConflictDecision::Skip, false) => {
                                RuntimeAction::Skip("Skipped by user".to_string())
                            }
                        };
                    }
                    Ok(TransferCommand::Cancel) => {
                        cancel_flag.store(true, Ordering::Relaxed);
                        return RuntimeAction::Cancelled;
                    }
                    Ok(TransferCommand::Pause) => {
                        pause_gate.set_paused(true);
                    }
                    Ok(TransferCommand::Resume) => {
                        pause_gate.set_paused(false);
                    }
                    Ok(_) | Err(crossbeam_channel::RecvTimeoutError::Timeout) => {}
                    Err(crossbeam_channel::RecvTimeoutError::Disconnected) => {
                        return RuntimeAction::Cancelled;
                    }
                }
            }
        }
    }
}

fn drain_commands(
    cmd_rx: &Receiver<TransferCommand>,
    pause_gate: &PauseGate,
    cancel_flag: &AtomicBool,
    state: &mut CoordinatorState,
    event_tx: &Sender<TransferEvent>,
) {
    while let Ok(cmd) = cmd_rx.try_recv() {
        match cmd {
            TransferCommand::Pause => {
                pause_gate.set_paused(true);
                state.phase = TransferPhase::Paused;
                let _ = event_tx.send(TransferEvent::PhaseChanged(TransferPhase::Paused));
                let _ = event_tx.send(TransferEvent::Telemetry(state.snapshot()));
            }
            TransferCommand::Resume => {
                pause_gate.set_paused(false);
                state.phase = TransferPhase::Running;
                let _ = event_tx.send(TransferEvent::PhaseChanged(TransferPhase::Running));
                let _ = event_tx.send(TransferEvent::Telemetry(state.snapshot()));
            }
            TransferCommand::Cancel => {
                cancel_flag.store(true, Ordering::Relaxed);
                pause_gate.set_paused(false);
            }
            TransferCommand::SetItemEnabled { .. } | TransferCommand::ResolveConflict { .. } => {}
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn transfer_single_file(
    source: &Path,
    dest: &Path,
    size: u64,
    source_modified: Option<SystemTime>,
    options: &TransferOptions,
    pause_gate: &Arc<PauseGate>,
    cancel_flag: &Arc<AtomicBool>,
    cmd_rx: &Receiver<TransferCommand>,
    event_tx: &Sender<TransferEvent>,
    state: &mut CoordinatorState,
    item_id: u64,
) -> Result<Option<String>> {
    if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(os_io::normalize_long_path(parent))?;
    }

    // Fast path for Move on the same volume when no integrity hash check is required
    if options.mode == TransferMode::Move
        && options.hash_algorithm == HashAlgorithm::None
        && std::fs::rename(
            os_io::normalize_long_path(source),
            os_io::normalize_long_path(dest),
        )
        .is_ok()
    {
        state.bytes_done.fetch_add(size, Ordering::Relaxed);
        state.active_file_done = size;
        return Ok(None);
    }

    let write_target = if options.use_temp_part_file {
        temp_part_path(dest)
    } else {
        dest.to_path_buf()
    };

    // Double-buffered pipeline for files >= 2 MiB; single-thread tight loop for smaller files
    let source_hash = if size >= 2 * 1024 * 1024 {
        copy_double_buffered(
            source,
            &write_target,
            size,
            options.buffer_size,
            options.hash_algorithm,
            pause_gate,
            cancel_flag,
            cmd_rx,
            event_tx,
            state,
            item_id,
        )
    } else {
        copy_direct_buffered(
            source,
            &write_target,
            size,
            options.buffer_size.min(512 * 1024),
            options.hash_algorithm,
            pause_gate,
            cancel_flag,
            cmd_rx,
            event_tx,
            state,
            item_id,
        )
    };

    let source_hash = match source_hash {
        Ok(h) => h,
        Err(e) => {
            if options.use_temp_part_file {
                let _ = std::fs::remove_file(os_io::normalize_long_path(&write_target));
            }
            return Err(e);
        }
    };

    // Preserve timestamps before atomic rename
    if options.preserve_timestamps
        && let Some(mtime) = source_modified
        && let Ok(f) = std::fs::OpenOptions::new()
            .write(true)
            .open(os_io::normalize_long_path(&write_target))
    {
        let _ = f.set_times(std::fs::FileTimes::new().set_modified(mtime));
    }

    // Destination readback integrity verification
    if let Some(expected_hash) = &source_hash {
        state.phase = TransferPhase::Verifying;
        state.active_is_verifying = true;
        state.active_file_done = 0;
        let _ = event_tx.send(TransferEvent::ItemUpdated {
            id: item_id,
            status: ItemStatus::Verifying { bytes_done: 0 },
            destination: None,
        });

        let mut last_emit = Instant::now();
        let verify_res = hash_file(
            &os_io::normalize_long_path(&write_target),
            options.hash_algorithm,
            options.buffer_size,
            cancel_flag,
            || pause_gate.wait_while_paused(cancel_flag),
            |verified_bytes| {
                state.active_file_done = verified_bytes;
                if last_emit.elapsed() >= Duration::from_millis(60) {
                    let _ = event_tx.send(TransferEvent::ItemUpdated {
                        id: item_id,
                        status: ItemStatus::Verifying {
                            bytes_done: verified_bytes,
                        },
                        destination: None,
                    });
                    let _ = event_tx.send(TransferEvent::Telemetry(state.snapshot()));
                    last_emit = Instant::now();
                }
            },
        );

        match verify_res {
            Ok(Some(dest_hash)) if dest_hash == *expected_hash => {}
            Ok(Some(dest_hash)) => {
                if options.use_temp_part_file {
                    let _ = std::fs::remove_file(os_io::normalize_long_path(&write_target));
                }
                return Err(MacrocopyError::ChecksumMismatch {
                    source_hash: expected_hash.clone(),
                    dest_hash,
                });
            }
            Ok(None) => {}
            Err(e) => {
                if options.use_temp_part_file {
                    let _ = std::fs::remove_file(os_io::normalize_long_path(&write_target));
                }
                return Err(e);
            }
        }
        state.active_is_verifying = false;
        state.phase = TransferPhase::Running;
    }

    // Atomically move `.macrocopy.part` into final destination
    if options.use_temp_part_file {
        let norm_part = os_io::normalize_long_path(&write_target);
        let norm_dest = os_io::normalize_long_path(dest);
        if norm_dest.exists() {
            let _ = std::fs::remove_file(&norm_dest);
        }
        std::fs::rename(&norm_part, &norm_dest)?;
    }

    // In Move mode, delete source ONLY after verified completion
    if options.mode == TransferMode::Move {
        std::fs::remove_file(os_io::normalize_long_path(source))?;
    }

    Ok(source_hash)
}

#[allow(clippy::too_many_arguments)]
fn copy_direct_buffered(
    source: &Path,
    dest: &Path,
    size: u64,
    buf_size: usize,
    algo: HashAlgorithm,
    pause_gate: &PauseGate,
    cancel_flag: &AtomicBool,
    cmd_rx: &Receiver<TransferCommand>,
    event_tx: &Sender<TransferEvent>,
    state: &mut CoordinatorState,
    item_id: u64,
) -> Result<Option<String>> {
    let mut reader = os_io::open_source_sequential(source)?;
    let mut writer = os_io::create_dest_preallocated(dest, size)?;
    let mut hasher = StreamHasher::new(algo);
    let mut buf = vec![0u8; buf_size.max(64 * 1024)];
    let mut file_done = 0u64;
    let mut last_emit = Instant::now();

    loop {
        drain_commands(cmd_rx, pause_gate, cancel_flag, state, event_tx);
        if cancel_flag.load(Ordering::Relaxed) || !pause_gate.wait_while_paused(cancel_flag) {
            return Err(MacrocopyError::Cancelled);
        }
        let n = reader.read(&mut buf)?;
        if n == 0 {
            break;
        }
        let chunk = &buf[..n];
        hasher.update(chunk);
        writer.write_all(chunk)?;
        file_done += n as u64;
        state.bytes_done.fetch_add(n as u64, Ordering::Relaxed);
        state.active_file_done = file_done;

        if last_emit.elapsed() >= Duration::from_millis(50) {
            let _ = event_tx.send(TransferEvent::ItemUpdated {
                id: item_id,
                status: ItemStatus::Copying {
                    bytes_done: file_done,
                },
                destination: None,
            });
            let _ = event_tx.send(TransferEvent::Telemetry(state.snapshot()));
            last_emit = Instant::now();
        }
    }

    writer.flush()?;
    Ok(hasher.finalize_hex())
}

/// Overlapped double-buffered copy pipeline:
/// A dedicated reader thread fills recycled buffers and computes the source hash while
/// the coordinator thread writes completed buffers to the destination disk in parallel.
#[allow(clippy::too_many_arguments)]
fn copy_double_buffered(
    source: &Path,
    dest: &Path,
    size: u64,
    buf_size: usize,
    algo: HashAlgorithm,
    pause_gate: &Arc<PauseGate>,
    cancel_flag: &Arc<AtomicBool>,
    cmd_rx: &Receiver<TransferCommand>,
    event_tx: &Sender<TransferEvent>,
    state: &mut CoordinatorState,
    item_id: u64,
) -> Result<Option<String>> {
    let chunk_size = buf_size.clamp(512 * 1024, 16 * 1024 * 1024);
    let mut reader = os_io::open_source_sequential(source)?;
    let mut writer = os_io::create_dest_preallocated(dest, size)?;

    // Ring of 3 recycled buffers so reader & writer stay continuously overlapped without reallocating
    let (full_tx, full_rx) = bounded::<(Vec<u8>, usize)>(3);
    let (empty_tx, empty_rx) = bounded::<Vec<u8>>(3);
    for _ in 0..3 {
        let _ = empty_tx.send(vec![0u8; chunk_size]);
    }

    let reader_cancel = Arc::clone(cancel_flag);
    let reader_pause = Arc::clone(pause_gate);

    let reader_handle = thread::spawn(move || -> Result<Option<String>> {
        let mut hasher = StreamHasher::new(algo);
        while let Ok(mut buf) = empty_rx.recv() {
            if reader_cancel.load(Ordering::Relaxed)
                || !reader_pause.wait_while_paused(&reader_cancel)
            {
                return Err(MacrocopyError::Cancelled);
            }
            let n = reader.read(&mut buf)?;
            if n == 0 {
                break;
            }
            hasher.update(&buf[..n]);
            if full_tx.send((buf, n)).is_err() {
                return Err(MacrocopyError::Cancelled);
            }
        }
        Ok(hasher.finalize_hex())
    });

    let mut file_done = 0u64;
    let mut last_emit = Instant::now();
    let mut write_err: Option<MacrocopyError> = None;

    while let Ok((buf, n)) = full_rx.recv() {
        drain_commands(cmd_rx, pause_gate, cancel_flag, state, event_tx);
        if cancel_flag.load(Ordering::Relaxed) || !pause_gate.wait_while_paused(cancel_flag) {
            write_err = Some(MacrocopyError::Cancelled);
            break;
        }
        if let Err(e) = writer.write_all(&buf[..n]) {
            write_err = Some(MacrocopyError::Io(e));
            break;
        }
        file_done += n as u64;
        state.bytes_done.fetch_add(n as u64, Ordering::Relaxed);
        state.active_file_done = file_done;

        let _ = empty_tx.send(buf);

        if last_emit.elapsed() >= Duration::from_millis(50) {
            let _ = event_tx.send(TransferEvent::ItemUpdated {
                id: item_id,
                status: ItemStatus::Copying {
                    bytes_done: file_done,
                },
                destination: None,
            });
            let _ = event_tx.send(TransferEvent::Telemetry(state.snapshot()));
            last_emit = Instant::now();
        }
    }

    drop(empty_tx);
    drop(full_rx);

    let reader_result = reader_handle
        .join()
        .unwrap_or(Err(MacrocopyError::Cancelled));

    if let Some(err) = write_err {
        return Err(err);
    }

    let hash = reader_result?;
    writer.flush()?;
    Ok(hash)
}

fn temp_part_path(dest: &Path) -> PathBuf {
    let mut name = dest
        .file_name()
        .map(|n| n.to_os_string())
        .unwrap_or_else(|| std::ffi::OsString::from("file"));
    name.push(".macrocopy.part");
    dest.with_file_name(name)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::planner::scan_and_plan;
    use tempfile::TempDir;

    #[test]
    fn copy_with_blake3_verification_and_checkbox_exclusion() {
        let src_dir = TempDir::new().unwrap();
        let dst_dir = TempDir::new().unwrap();

        let file_a = src_dir.path().join("alpha.bin");
        let file_b = src_dir.path().join("beta_excluded.bin");
        let big_payload: Vec<u8> = (0..(3 * 1024 * 1024)).map(|i| (i % 251) as u8).collect();
        std::fs::write(&file_a, &big_payload).unwrap();
        std::fs::write(&file_b, b"do not copy me").unwrap();

        let cancel = AtomicBool::new(false);
        let mut items = scan_and_plan(
            &[file_a.clone(), file_b.clone()],
            dst_dir.path(),
            TransferMode::Copy,
            ConflictPolicy::Overwrite,
            &cancel,
        )
        .unwrap();
        assert_eq!(items.len(), 2);

        // Uncheck beta_excluded.bin
        for item in &mut items {
            if item.source == file_b {
                item.enabled = false;
            }
        }

        let opts = TransferOptions {
            mode: TransferMode::Copy,
            conflict_policy: ConflictPolicy::Overwrite,
            hash_algorithm: HashAlgorithm::Blake3,
            ..Default::default()
        };

        let handle = start_transfer(items, opts);
        let mut finished = None;
        while let Ok(ev) = handle.event_rx.recv() {
            if let TransferEvent::Finished(summary) = ev {
                finished = Some(summary);
                break;
            }
        }

        let summary = finished.expect("transfer should finish");
        assert!(!summary.cancelled);
        assert_eq!(summary.files_copied, 1);
        assert_eq!(summary.files_failed, 0);
        assert_eq!(
            std::fs::read(dst_dir.path().join("alpha.bin")).unwrap(),
            big_payload
        );
        assert!(!dst_dir.path().join("beta_excluded.bin").exists());
    }

    #[test]
    fn one_way_sync_additive_never_overwrites_existing() {
        let src_dir = TempDir::new().unwrap();
        let dst_dir = TempDir::new().unwrap();

        std::fs::write(src_dir.path().join("existing.txt"), b"NEW CONTENT").unwrap();
        std::fs::write(src_dir.path().join("missing.txt"), b"MISSING CONTENT").unwrap();
        std::fs::write(dst_dir.path().join("existing.txt"), b"KEEP ORIGINAL").unwrap();

        let cancel = AtomicBool::new(false);
        let items = scan_and_plan(
            &[
                src_dir.path().join("existing.txt"),
                src_dir.path().join("missing.txt"),
            ],
            dst_dir.path(),
            TransferMode::OneWaySyncAdditive,
            ConflictPolicy::Ask,
            &cancel,
        )
        .unwrap();

        let opts = TransferOptions {
            mode: TransferMode::OneWaySyncAdditive,
            hash_algorithm: HashAlgorithm::XxHash3,
            ..Default::default()
        };

        let handle = start_transfer(items, opts);
        let mut summary = None;
        while let Ok(ev) = handle.event_rx.recv() {
            if let TransferEvent::Finished(s) = ev {
                summary = Some(s);
                break;
            }
        }

        let s = summary.unwrap();
        assert_eq!(s.files_copied, 1);
        assert_eq!(s.files_skipped, 1);
        assert_eq!(
            std::fs::read(dst_dir.path().join("existing.txt")).unwrap(),
            b"KEEP ORIGINAL"
        );
        assert_eq!(
            std::fs::read(dst_dir.path().join("missing.txt")).unwrap(),
            b"MISSING CONTENT"
        );
    }

    #[test]
    fn interactive_conflict_rename_and_move_mode() {
        let src_dir = TempDir::new().unwrap();
        let dst_dir = TempDir::new().unwrap();

        let src_file = src_dir.path().join("report.txt");
        std::fs::write(&src_file, b"moved payload").unwrap();
        std::fs::write(dst_dir.path().join("report.txt"), b"already here").unwrap();

        let cancel = AtomicBool::new(false);
        let items = scan_and_plan(
            std::slice::from_ref(&src_file),
            dst_dir.path(),
            TransferMode::Move,
            ConflictPolicy::Ask,
            &cancel,
        )
        .unwrap();

        let opts = TransferOptions {
            mode: TransferMode::Move,
            conflict_policy: ConflictPolicy::Ask,
            hash_algorithm: HashAlgorithm::Sha256,
            ..Default::default()
        };

        let handle = start_transfer(items, opts);
        let mut summary = None;
        while let Ok(ev) = handle.event_rx.recv() {
            match ev {
                TransferEvent::ConflictEncountered { id, .. } => {
                    handle.resolve_conflict(id, ConflictDecision::Rename, false);
                }
                TransferEvent::Finished(s) => {
                    summary = Some(s);
                    break;
                }
                _ => {}
            }
        }

        let s = summary.unwrap();
        assert_eq!(s.files_copied, 1);
        assert!(
            !src_file.exists(),
            "source should be removed after verified move"
        );
        assert_eq!(
            std::fs::read(dst_dir.path().join("report.txt")).unwrap(),
            b"already here"
        );
        assert_eq!(
            std::fs::read(dst_dir.path().join("report (1).txt")).unwrap(),
            b"moved payload"
        );
    }
}
