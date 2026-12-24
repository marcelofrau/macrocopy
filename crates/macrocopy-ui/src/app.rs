//! Root state & controller for Macrocopy's multi-job TeraCopy-inspired GPUI application.

use crate::assets::{branding_img, icon_img};
use crate::i18n::Tr;
use crate::theme::Theme;
use crate::views::{
    error_modal, jobs_sidebar, modals, power_tools, queue_panel, source_picker_modal, tabs,
    tools_tab, transfer_stage,
};
use crate::widgets::about_demo::AboutDemoState;
use crate::widgets::anim::{animate_pulse_glow, animate_view_enter};

use gpui::{
    Context, ExternalPaths, FocusHandle, FontWeight, KeyDownEvent, SharedString, Window,
    WindowControlArea, div, linear_color_stop, linear_gradient, prelude::*, px, rgba,
};
use macrocopy_core::benchmark::{BenchmarkMetrics, BenchmarkSize, run_drive_benchmark};
use macrocopy_core::browser::{
    Bookmark, BrowserEntry, VolumeInfo, VolumeKind, list_bookmarks, list_directory,
    list_subdirectories, list_volumes,
};
use macrocopy_core::checksum::{
    ChecksumKind, FileChecksumResult, export_manifest, hash_paths_parallel, verify_manifest_file,
};
use macrocopy_core::diagnostics::{
    DiagnosticReport, DiagnosticReportKind, DiagnosticSeverity, SystemInfo,
    export_diagnostic_bundle, log_event, open_path_in_os, open_url_in_browser, recent_log_lines,
    resolve_log_path, take_pending_crash_report,
};
use macrocopy_core::engine::{ConflictDecision, TransferEvent, TransferHandle, start_transfer};
use macrocopy_core::fast_delete::fast_delete_paths;
use macrocopy_core::fat_sorter::{FatSortOptions, sort_fat32_volume};
use macrocopy_core::flash_test::{FlashTestReport, run_flash_capacity_test};
use macrocopy_core::flasher::{FlashPhase, backup_volume_to_image, flash_image_to_volume};
use macrocopy_core::formatter::{
    ClusterSize, FilesystemType, FormatOptions, format_volume, validate_format_target,
};
use macrocopy_core::job::{
    AppConfig, ConflictPolicy, HashAlgorithm, JobHistoryStore, Language, PersistedJob,
    PostCopyAction, ThemeMode, TransferMode, TransferOptions, target_volume_key,
};
use macrocopy_core::planner::{
    ItemStatus, PlannedAction, QueueItem, replan_items, scan_and_plan, summarize_plan,
};
use macrocopy_core::platform::{TaskbarState, execute_post_copy_action, update_taskbar_progress};
use macrocopy_core::telemetry::{
    SpeedHistory, TelemetrySnapshot, TransferPhase, TransferSummary, format_bytes, format_speed,
};

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// Top-level workspace selector (each power tool gets its own full-window workspace).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppSection {
    Transfer,
    FastDelete,
    Checksums,
    Formatter,
    FatSorter,
    ImageFlasher,
    FlashTest,
    Benchmark,
}

impl AppSection {
    pub fn label(self, tr: Tr) -> &'static str {
        match self {
            Self::Transfer => tr.section_transfer(),
            Self::FastDelete => tr.section_fast_delete(),
            Self::Checksums => tr.section_checksums(),
            Self::Formatter => tr.section_formatter(),
            Self::FatSorter => tr.section_fatsorter(),
            Self::ImageFlasher => tr.section_flasher(),
            Self::FlashTest => tr.section_flash_test(),
            Self::Benchmark => tr.section_benchmark(),
        }
    }

    pub fn icon(self) -> &'static str {
        match self {
            Self::Transfer => "copy",
            Self::FastDelete => "fast-delete",
            Self::Checksums => "checksums",
            Self::Formatter => "disk-format",
            Self::FatSorter => "fat-sorter",
            Self::ImageFlasher => "image-flasher",
            Self::FlashTest => "flash-test",
            Self::Benchmark => "benchmark",
        }
    }

    pub fn all() -> &'static [Self] {
        &[
            Self::Transfer,
            Self::FastDelete,
            Self::Checksums,
            Self::Formatter,
            Self::FatSorter,
            Self::ImageFlasher,
            Self::FlashTest,
            Self::Benchmark,
        ]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SourcePickerPurpose {
    TransferQueue,
    FastDelete,
    Checksums,
    FlasherImage,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FlasherMode {
    WriteImage,
    BackupDrive,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ErrorModalTab {
    Logs,
    Backtrace,
    Markdown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MainTab {
    FileList,
    Activity,
    Target,
    Options,
}

impl MainTab {
    pub fn label(self, tr: Tr) -> &'static str {
        match self {
            Self::FileList => tr.tab_file_list(),
            Self::Activity => tr.tab_activity(),
            Self::Target => tr.tab_target(),
            Self::Options => tr.tab_options(),
        }
    }

    pub fn all() -> &'static [Self] {
        &[Self::FileList, Self::Activity, Self::Target, Self::Options]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QueueFilter {
    All,
    Queued,
    Conflicts,
    Errors,
    Skipped,
    Done,
}

impl QueueFilter {
    pub fn label(self, tr: Tr) -> &'static str {
        match self {
            Self::All => tr.filter_all(),
            Self::Queued => tr.filter_queued(),
            Self::Conflicts => tr.filter_conflicts(),
            Self::Errors => tr.filter_errors(),
            Self::Skipped => tr.filter_skipped(),
            Self::Done => tr.filter_done(),
        }
    }

    pub fn all() -> &'static [Self] {
        &[
            Self::All,
            Self::Queued,
            Self::Conflicts,
            Self::Errors,
            Self::Skipped,
            Self::Done,
        ]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BrowserSortColumn {
    Name,
    Kind,
    Size,
    Modified,
}

#[derive(Debug, Clone)]
pub enum TreeRowKind {
    SectionHeader(String),
    Folder {
        path: PathBuf,
        label: String,
        depth: usize,
        expanded: bool,
        icon_key: &'static str,
        meta_hint: Option<String>,
    },
}

#[derive(Debug, Clone)]
pub struct TreeRow {
    pub kind: TreeRowKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogLevel {
    Info,
    Success,
    Warn,
    Error,
}

#[derive(Debug, Clone)]
pub struct ActivityLogEntry {
    pub timestamp: String,
    pub message: String,
    pub level: LogLevel,
}

#[derive(Debug, Clone)]
pub struct PendingConflict {
    pub job_id: u64,
    pub item_id: u64,
    pub source: PathBuf,
    pub destination: PathBuf,
    pub source_size: u64,
    pub dest_size: u64,
    pub apply_to_all: bool,
}

#[derive(Debug, Clone)]
pub struct PendingParallelPrompt {
    pub job_id: u64,
    pub job_label: String,
    pub active_drive: String,
    pub target_drive: String,
}

/// Independent transfer queue entry displayed in the left Transfers sidebar & persisted to history.
#[derive(Debug, Clone)]
pub struct TransferJob {
    pub id: u64,
    pub created_label: String,
    pub destination: PathBuf,
    pub options: TransferOptions,
    pub queue: Vec<QueueItem>,
    pub phase: TransferPhase,
    pub last_summary: Option<TransferSummary>,
    pub queued_to_run: bool,
}

pub struct MacrocopyApp {
    // Persistent portable config & queue history
    pub config: AppConfig,
    pub config_path: PathBuf,
    pub history_path: PathBuf,
    pub demo_mode: bool,
    pub language: Language,
    pub theme_mode: ThemeMode,

    // Left Transfers Queue Sidebar (persistent multi-job history + sequential scheduler)
    pub jobs: Vec<TransferJob>,
    pub active_job_idx: usize,
    pub next_job_id: u64,
    pub master_queue_paused: bool,

    // Decoupled browser state (shared by Source Picker popup & Target Picker popup)
    pub browser_dir: PathBuf,
    pub browser_entries: Vec<BrowserEntry>,
    pub browser_selected: HashSet<PathBuf>,
    pub browser_error: Option<String>,
    pub volumes: Vec<VolumeInfo>,
    pub bookmarks: Vec<Bookmark>,
    pub expanded_dirs: HashSet<PathBuf>,
    pub tree_children_cache: HashMap<PathBuf, Vec<BrowserEntry>>,
    pub tree_rows: Vec<TreeRow>,
    pub show_hidden: bool,
    pub browser_sort_col: BrowserSortColumn,
    pub browser_sort_asc: bool,

    // Top-level section & active job workspace projection
    pub active_section: AppSection,
    pub active_tab: MainTab,
    pub destination: PathBuf,
    pub options: TransferOptions,
    pub queue: Vec<QueueItem>,
    pub queue_filter: QueueFilter,
    pub next_item_id: u64,

    // Live transfer engine sessions (supports sequential queue + user-approved separate-drive parallel)
    pub active_handles: HashMap<u64, TransferHandle>,
    pub job_telemetries: HashMap<u64, TelemetrySnapshot>,
    pub job_speed_histories: HashMap<u64, SpeedHistory>,
    engine_poller_running: bool,
    pub telemetry: TelemetrySnapshot,
    pub speed_history: SpeedHistory,
    pub show_inline_graph: bool,
    pub last_summary: Option<TransferSummary>,
    pub pending_conflict: Option<PendingConflict>,
    pub pending_parallel_prompt: Option<PendingParallelPrompt>,
    pub reset_armed: bool,
    pub status_banner: Option<String>,
    pub activity_log: Vec<ActivityLogEntry>,

    // Popups & Modals
    pub show_about: bool,
    pub closing_about: bool,
    pub about_demo: AboutDemoState,
    about_anim_running: bool,
    pub show_global_settings: bool,
    pub closing_global_settings: bool,
    pub show_source_picker: bool,
    pub closing_source_picker: bool,
    pub show_target_picker: bool,
    pub closing_target_picker: bool,
    pub modal_seq: u64,
    pub section_seq: u64,
    pub tab_seq: u64,
    pub target_picker_input: String,
    pub target_picker_focus: FocusHandle,
    pub target_picker_error: Option<String>,
    pub creating_new_folder: bool,
    pub new_folder_name: String,
    pub post_action_countdown: Option<(PostCopyAction, u8)>,

    // Disk & Storage Power Tools state
    pub fast_delete_targets: Vec<PathBuf>,
    pub fast_delete_threads: Option<usize>,
    pub source_picker_purpose: SourcePickerPurpose,
    pub tool_volume: Option<PathBuf>,
    pub format_fs: FilesystemType,
    pub format_cluster: ClusterSize,
    pub format_label: String,
    pub format_label_focus: FocusHandle,
    pub format_armed: bool,
    pub fast_delete_armed: bool,
    pub fatsort_opts: FatSortOptions,
    // Image Flasher & Backup state
    pub flasher_mode: FlasherMode,
    pub flasher_image_path: Option<PathBuf>,
    pub flasher_verify: bool,
    pub flasher_compress_gzip: bool,
    pub flasher_armed: bool,
    // Fake Flash Capacity Tester state
    pub flash_test_bytes: u64,
    pub last_flash_test: Option<FlashTestReport>,
    // Drive Benchmark state
    pub benchmark_size: BenchmarkSize,
    pub last_benchmark: Option<BenchmarkMetrics>,
    // Checksum & Manifest Verifier state
    pub checksum_kind: ChecksumKind,
    pub checksum_results: Vec<FileChecksumResult>,
    pub checksum_expected: String,
    // Shared async tool progress, speed graph & cooperative cancel token
    pub tool_busy: bool,
    pub tool_progress: f32,
    pub tool_speed_history: SpeedHistory,
    pub tool_cancel: Option<Arc<AtomicBool>>,
    pub tool_status: Option<String>,

    // Internal Error, Crash Recovery & GitHub Issue Reporter state
    pub active_error_report: Option<DiagnosticReport>,
    pub last_error_report: Option<DiagnosticReport>,
    pub closing_error_report: bool,
    pub error_modal_tab: ErrorModalTab,
    pub error_redact_paths: bool,
    pub error_modal_feedback: Option<String>,
    pub session_error_count: usize,
}

fn current_time_hhmm() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() % 86400)
        .unwrap_or(0);
    let h = secs / 3600;
    let m = (secs % 3600) / 60;
    format!("{h:02}:{m:02}")
}

impl MacrocopyApp {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let (config, config_path) = AppConfig::load_or_default();
        let language = config.language;
        let theme_mode = config.theme;
        let show_hidden = config.show_hidden_files;
        let options = config.default_options.clone();

        let volumes = list_volumes();
        let bookmarks = list_bookmarks();

        let initial_dir = config
            .last_browser_dir
            .clone()
            .filter(|p| p.exists())
            .or_else(|| bookmarks.first().map(|b| b.path.clone()))
            .or_else(|| volumes.first().map(|v| v.path.clone()))
            .unwrap_or_else(|| PathBuf::from("."));

        let initial_dest = config
            .recent_destinations
            .first()
            .cloned()
            .filter(|p| p.exists())
            .or_else(|| {
                bookmarks
                    .iter()
                    .find(|b| b.label == "Downloads" || b.label == "Desktop")
                    .map(|b| b.path.clone())
            })
            .unwrap_or_else(|| initial_dir.clone());

        let history_path = JobHistoryStore::resolve_history_path(&config_path);
        let stored_history = JobHistoryStore::load_or_empty(&history_path);

        let mut jobs: Vec<TransferJob> = stored_history
            .jobs
            .into_iter()
            .map(|p| TransferJob {
                id: p.id,
                created_label: p.created_label,
                destination: p.destination,
                options: p.options,
                queue: p.queue,
                phase: p.phase,
                last_summary: p.last_summary,
                queued_to_run: p.queued_to_run,
            })
            .collect();

        if jobs.is_empty() {
            jobs.push(TransferJob {
                id: 1,
                created_label: format!("Transfer #1 • {}", current_time_hhmm()),
                destination: initial_dest.clone(),
                options: options.clone(),
                queue: Vec::new(),
                phase: TransferPhase::Idle,
                last_summary: None,
                queued_to_run: false,
            });
        }

        let next_job_id = jobs.iter().map(|j| j.id).max().unwrap_or(0) + 1;
        let next_item_id = jobs
            .iter()
            .flat_map(|j| j.queue.iter().map(|i| i.id))
            .max()
            .unwrap_or(0)
            + 1;
        let active_job_idx = jobs.len().saturating_sub(1);
        let active_job_snapshot = jobs[active_job_idx].clone();

        let default_tool_vol = volumes
            .iter()
            .find(|v| validate_format_target(&v.path).is_ok())
            .map(|v| v.path.clone());

        let mut app = Self {
            config,
            config_path,
            history_path,
            demo_mode: false,
            language,
            theme_mode,
            jobs,
            active_job_idx,
            next_job_id,
            master_queue_paused: false,
            browser_dir: initial_dir,
            browser_entries: Vec::new(),
            browser_selected: HashSet::new(),
            browser_error: None,
            volumes,
            bookmarks,
            expanded_dirs: HashSet::new(),
            tree_children_cache: HashMap::new(),
            tree_rows: Vec::new(),
            show_hidden,
            browser_sort_col: BrowserSortColumn::Name,
            browser_sort_asc: true,
            active_section: AppSection::Transfer,
            active_tab: MainTab::FileList,
            destination: active_job_snapshot.destination,
            options: active_job_snapshot.options,
            queue: active_job_snapshot.queue,
            queue_filter: QueueFilter::All,
            next_item_id,
            active_handles: HashMap::new(),
            job_telemetries: HashMap::new(),
            job_speed_histories: HashMap::new(),
            engine_poller_running: false,
            telemetry: TelemetrySnapshot {
                phase: active_job_snapshot.phase,
                ..TelemetrySnapshot::default()
            },
            speed_history: SpeedHistory::new(80),
            show_inline_graph: false,
            last_summary: active_job_snapshot.last_summary,
            pending_conflict: None,
            pending_parallel_prompt: None,
            reset_armed: false,
            status_banner: Some(Tr(language).slogan().to_string()),
            activity_log: Vec::new(),
            show_about: false,
            closing_about: false,
            about_demo: AboutDemoState::new(),
            about_anim_running: false,
            show_global_settings: false,
            closing_global_settings: false,
            show_source_picker: false,
            closing_source_picker: false,
            show_target_picker: false,
            closing_target_picker: false,
            modal_seq: 1,
            section_seq: 1,
            tab_seq: 1,
            target_picker_input: String::new(),
            target_picker_focus: cx.focus_handle(),
            target_picker_error: None,
            creating_new_folder: false,
            new_folder_name: String::new(),
            post_action_countdown: None,
            fast_delete_targets: Vec::new(),
            fast_delete_threads: None,
            source_picker_purpose: SourcePickerPurpose::TransferQueue,
            tool_volume: default_tool_vol,
            format_fs: FilesystemType::Fat32,
            format_cluster: ClusterSize::Auto,
            format_label: "MACROCOPY".to_string(),
            format_label_focus: cx.focus_handle(),
            format_armed: false,
            fast_delete_armed: false,
            fatsort_opts: FatSortOptions::default(),
            flasher_mode: FlasherMode::WriteImage,
            flasher_image_path: None,
            flasher_verify: true,
            flasher_compress_gzip: true,
            flasher_armed: false,
            flash_test_bytes: 64 * 1024 * 1024,
            last_flash_test: None,
            benchmark_size: BenchmarkSize::Standard1GiB,
            last_benchmark: None,
            checksum_kind: ChecksumKind::Blake3,
            checksum_results: Vec::new(),
            checksum_expected: String::new(),
            tool_busy: false,
            tool_progress: 0.0,
            tool_speed_history: SpeedHistory::new(80),
            tool_cancel: None,
            tool_status: None,
            active_error_report: None,
            last_error_report: None,
            closing_error_report: false,
            error_modal_tab: ErrorModalTab::Logs,
            error_redact_paths: true,
            error_modal_feedback: None,
            session_error_count: 0,
        };
        app.push_log("Macrocopy ready.", LogLevel::Info);
        app.refresh_browser();
        app.apply_cli_overrides(cx);

        // If the previous session panicked, surface the persisted crash report immediately!
        if !app.demo_mode
            && let Some(crash) = take_pending_crash_report(&app.config_path)
        {
            app.session_error_count += 1;
            app.error_modal_tab = if crash.backtrace.is_some() {
                ErrorModalTab::Backtrace
            } else {
                ErrorModalTab::Logs
            };
            app.last_error_report = Some(crash.clone());
            app.active_error_report = Some(crash);
            app.modal_seq = app.modal_seq.wrapping_add(1);
        }

        // Background hot-plug volume watcher: auto-detects newly inserted or removed USB/external drives
        cx.spawn(async move |this, cx| {
            loop {
                smol::Timer::after(Duration::from_secs(2)).await;
                let fresh = cx
                    .background_executor()
                    .spawn(async { list_volumes() })
                    .await;
                let alive = this
                    .update(cx, |app, cx| {
                        app.apply_volumes_update(fresh, false, cx);
                    })
                    .is_ok();
                if !alive {
                    break;
                }
            }
        })
        .detach();

        app
    }

    /// Manually reloads all storage volumes & refreshes the active file browser without blocking UI.
    pub fn reload_volumes(&mut self, cx: &mut Context<Self>) {
        self.status_banner = Some("Scanning storage volumes...".to_string());
        cx.notify();
        cx.spawn(async move |this, cx| {
            let fresh = cx
                .background_executor()
                .spawn(async { list_volumes() })
                .await;
            let _ = this.update(cx, |app, cx| {
                app.apply_volumes_update(fresh, true, cx);
            });
        })
        .detach();
    }

    fn apply_volumes_update(
        &mut self,
        fresh: Vec<VolumeInfo>,
        manual: bool,
        cx: &mut Context<Self>,
    ) {
        if self.demo_mode {
            return;
        }
        let old_sig: Vec<(&PathBuf, &str, Option<u64>)> = self
            .volumes
            .iter()
            .map(|v| (&v.path, v.label.as_str(), v.total_bytes))
            .collect();
        let new_sig: Vec<(&PathBuf, &str, Option<u64>)> = fresh
            .iter()
            .map(|v| (&v.path, v.label.as_str(), v.total_bytes))
            .collect();

        let changed = old_sig != new_sig;
        if !changed && !manual {
            return;
        }

        let added: Vec<String> = fresh
            .iter()
            .filter(|v| !self.volumes.iter().any(|o| o.path == v.path))
            .map(|v| v.label.clone())
            .collect();
        let removed: Vec<String> = self
            .volumes
            .iter()
            .filter(|o| !fresh.iter().any(|v| v.path == o.path))
            .map(|o| o.label.clone())
            .collect();

        self.volumes = fresh;

        // Keep Disk Tools selected drive valid; auto-pick a newly plugged removable drive if none active
        if let Some(sel) = &self.tool_volume
            && !self.volumes.iter().any(|v| &v.path == sel)
        {
            self.tool_volume = None;
            self.format_armed = false;
        }
        if self.tool_volume.is_none() {
            self.tool_volume = self
                .volumes
                .iter()
                .find(|v| validate_format_target(&v.path).is_ok())
                .map(|v| v.path.clone());
        }

        // Refresh TreeView & current browser directory so popups immediately show new drives
        self.rebuild_tree_rows();
        if manual || self.show_source_picker || self.show_target_picker {
            self.load_detail_entries();
        }

        if !added.is_empty() {
            let msg = format!("Drive connected: {}", added.join(", "));
            self.status_banner = Some(msg.clone());
            self.push_log(msg, LogLevel::Success);
        } else if !removed.is_empty() {
            let msg = format!("Drive removed: {}", removed.join(", "));
            self.status_banner = Some(msg.clone());
            self.push_log(msg, LogLevel::Warn);
        } else if manual {
            self.status_banner = Some(format!(
                "Reloaded {} storage volume(s).",
                self.volumes.len()
            ));
        }

        cx.notify();
    }

    pub fn theme(&self) -> Theme {
        Theme::from_mode(self.theme_mode)
    }

    pub fn tr(&self) -> Tr {
        Tr(self.language)
    }

    pub fn has_open_modal(&self) -> bool {
        self.show_about
            || self.show_global_settings
            || self.show_source_picker
            || self.show_target_picker
            || self.pending_conflict.is_some()
            || self.pending_parallel_prompt.is_some()
            || self.active_error_report.is_some()
    }

    pub fn toggle_about(&mut self, cx: &mut Context<Self>) {
        if self.show_about && !self.closing_about {
            self.close_about(cx);
            return;
        }
        self.modal_seq = self.modal_seq.wrapping_add(1);
        self.show_about = true;
        self.closing_about = false;
        self.show_global_settings = false;
        self.closing_global_settings = false;
        self.show_source_picker = false;
        self.closing_source_picker = false;
        self.show_target_picker = false;
        self.closing_target_picker = false;
        self.about_demo.splash_uv(0.50, 0.50, 5.0, 3);
        self.about_demo.splash_uv(0.72, 0.42, 3.6, 2);
        if !self.about_anim_running {
            self.about_anim_running = true;
            cx.spawn(async move |this, cx| {
                loop {
                    smol::Timer::after(Duration::from_millis(24)).await;
                    let keep_going = this
                        .update(cx, |app, cx| {
                            if !app.show_about {
                                app.about_anim_running = false;
                                return false;
                            }
                            app.about_demo.tick();
                            cx.notify();
                            true
                        })
                        .unwrap_or(false);
                    if !keep_going {
                        break;
                    }
                }
            })
            .detach();
        }
        cx.notify();
    }

    pub fn close_about(&mut self, cx: &mut Context<Self>) {
        if !self.show_about || self.closing_about {
            return;
        }
        self.closing_about = true;
        let seq = self.modal_seq;
        cx.notify();
        cx.spawn(async move |this, cx| {
            smol::Timer::after(Duration::from_millis(145)).await;
            let _ = this.update(cx, |app, cx| {
                if app.closing_about && app.modal_seq == seq {
                    app.show_about = false;
                    app.closing_about = false;
                    cx.notify();
                }
            });
        })
        .detach();
    }

    pub fn toggle_global_settings(&mut self, cx: &mut Context<Self>) {
        if self.show_global_settings && !self.closing_global_settings {
            self.close_global_settings(cx);
            return;
        }
        self.modal_seq = self.modal_seq.wrapping_add(1);
        self.show_global_settings = true;
        self.closing_global_settings = false;
        self.show_about = false;
        self.closing_about = false;
        self.show_source_picker = false;
        self.closing_source_picker = false;
        self.show_target_picker = false;
        self.closing_target_picker = false;
        cx.notify();
    }

    pub fn close_global_settings(&mut self, cx: &mut Context<Self>) {
        if !self.show_global_settings || self.closing_global_settings {
            return;
        }
        self.closing_global_settings = true;
        let seq = self.modal_seq;
        cx.notify();
        cx.spawn(async move |this, cx| {
            smol::Timer::after(Duration::from_millis(145)).await;
            let _ = this.update(cx, |app, cx| {
                if app.closing_global_settings && app.modal_seq == seq {
                    app.show_global_settings = false;
                    app.closing_global_settings = false;
                    cx.notify();
                }
            });
        })
        .detach();
    }

    pub fn set_language(&mut self, lang: Language, cx: &mut Context<Self>) {
        self.language = lang;
        self.rebuild_tree_rows();
        self.persist_config();
        cx.notify();
    }

    pub fn active_job_id(&self) -> u64 {
        self.jobs
            .get(self.active_job_idx)
            .map(|j| j.id)
            .unwrap_or(0)
    }

    pub fn has_any_running_job(&self) -> bool {
        !self.active_handles.is_empty()
    }

    pub fn is_job_running(&self, job_id: u64) -> bool {
        self.active_handles.contains_key(&job_id)
    }

    pub fn is_job_paused(&self, job_id: u64) -> bool {
        self.active_handles
            .get(&job_id)
            .map(|h| h.is_paused())
            .unwrap_or(false)
    }

    pub fn is_active_job_running(&self) -> bool {
        self.is_job_running(self.active_job_id())
    }

    pub fn is_active_job_paused(&self) -> bool {
        self.is_job_paused(self.active_job_id())
    }

    pub fn active_job_telemetry(&self) -> &TelemetrySnapshot {
        let aid = self.active_job_id();
        self.job_telemetries.get(&aid).unwrap_or(&self.telemetry)
    }

    pub fn active_job_speed_history(&self) -> &SpeedHistory {
        let aid = self.active_job_id();
        self.job_speed_histories
            .get(&aid)
            .unwrap_or(&self.speed_history)
    }

    pub fn processed_jobs_count(&self) -> usize {
        self.jobs
            .iter()
            .filter(|j| j.phase.is_processed() && !self.is_job_running(j.id))
            .count()
    }

    pub fn queued_jobs_count(&self) -> usize {
        self.jobs
            .iter()
            .filter(|j| j.queued_to_run && !self.is_job_running(j.id))
            .count()
    }

    fn save_active_job_state(&mut self) {
        let active_id = self.active_job_id();
        let is_running = self.is_job_running(active_id);
        if let Some(job) = self.jobs.get_mut(self.active_job_idx) {
            job.destination = self.destination.clone();
            job.options = self.options.clone();
            job.queue = self.queue.clone();
            job.last_summary = self.last_summary.clone();
            if is_running && let Some(tel) = self.job_telemetries.get(&active_id) {
                job.phase = tel.phase;
            }
        }
        self.persist_history();
    }

    fn load_active_job_state(&mut self) {
        if let Some(job) = self.jobs.get(self.active_job_idx).cloned() {
            self.destination = job.destination;
            self.options = job.options;
            self.queue = job.queue;
            self.last_summary = job.last_summary;
            if let Some(tel) = self.job_telemetries.get(&job.id) {
                self.telemetry = tel.clone();
            } else {
                self.telemetry = TelemetrySnapshot {
                    phase: job.phase,
                    ..TelemetrySnapshot::default()
                };
            }
            if let Some(hist) = self.job_speed_histories.get(&job.id) {
                self.speed_history = hist.clone();
            } else {
                self.speed_history.clear();
            }
        }
    }

    pub fn persist_history(&self) {
        if self.demo_mode {
            return;
        }
        let store = JobHistoryStore {
            version: 1,
            jobs: self
                .jobs
                .iter()
                .map(|j| PersistedJob {
                    id: j.id,
                    created_label: j.created_label.clone(),
                    destination: j.destination.clone(),
                    options: j.options.clone(),
                    queue: j.queue.clone(),
                    phase: j.phase,
                    last_summary: j.last_summary.clone(),
                    queued_to_run: j.queued_to_run,
                })
                .collect(),
        };
        let _ = store.save(&self.history_path);
    }

    pub fn create_new_job(&mut self, cx: &mut Context<Self>) {
        self.save_active_job_state();
        let id = self.next_job_id;
        self.next_job_id += 1;
        let job = TransferJob {
            id,
            created_label: format!("Transfer #{id} • {}", current_time_hhmm()),
            destination: self.destination.clone(),
            options: self.config.default_options.clone(),
            queue: Vec::new(),
            phase: TransferPhase::Idle,
            last_summary: None,
            queued_to_run: false,
        };
        self.jobs.push(job);
        self.active_job_idx = self.jobs.len() - 1;
        self.load_active_job_state();
        self.active_tab = MainTab::FileList;
        self.persist_history();
        self.status_banner = Some(format!("Created Transfer #{id}."));
        cx.notify();
    }

    pub fn select_job(&mut self, idx: usize, cx: &mut Context<Self>) {
        if idx >= self.jobs.len() || idx == self.active_job_idx {
            return;
        }
        self.save_active_job_state();
        self.active_job_idx = idx;
        self.load_active_job_state();
        cx.notify();
    }

    pub fn remove_job(&mut self, job_id: u64, cx: &mut Context<Self>) {
        if self.is_job_running(job_id) {
            return;
        }
        self.save_active_job_state();
        let active_id = self.active_job_id();
        self.jobs.retain(|j| j.id != job_id);
        self.job_telemetries.remove(&job_id);
        self.job_speed_histories.remove(&job_id);
        if self.jobs.is_empty() {
            let id = self.next_job_id;
            self.next_job_id += 1;
            self.jobs.push(TransferJob {
                id,
                created_label: format!("Transfer #{id} • {}", current_time_hhmm()),
                destination: self.destination.clone(),
                options: self.config.default_options.clone(),
                queue: Vec::new(),
                phase: TransferPhase::Idle,
                last_summary: None,
                queued_to_run: false,
            });
        }
        self.active_job_idx = self
            .jobs
            .iter()
            .position(|j| j.id == active_id)
            .unwrap_or_else(|| self.jobs.len().saturating_sub(1));
        self.load_active_job_state();
        self.persist_history();
        cx.notify();
    }

    /// Removes all completed, completed-with-errors, or cancelled queues from history & sidebar.
    pub fn clear_processed_jobs(&mut self, cx: &mut Context<Self>) {
        self.save_active_job_state();
        let active_id = self.active_job_id();
        let before = self.jobs.len();
        let running_ids: HashSet<u64> = self.active_handles.keys().copied().collect();
        self.jobs
            .retain(|j| running_ids.contains(&j.id) || !j.phase.is_processed());
        let removed = before.saturating_sub(self.jobs.len());

        if self.jobs.is_empty() {
            let id = self.next_job_id;
            self.next_job_id += 1;
            self.jobs.push(TransferJob {
                id,
                created_label: format!("Transfer #{id} • {}", current_time_hhmm()),
                destination: self.destination.clone(),
                options: self.config.default_options.clone(),
                queue: Vec::new(),
                phase: TransferPhase::Idle,
                last_summary: None,
                queued_to_run: false,
            });
        }
        self.active_job_idx = self
            .jobs
            .iter()
            .position(|j| j.id == active_id)
            .unwrap_or_else(|| self.jobs.len().saturating_sub(1));
        self.load_active_job_state();
        self.persist_history();
        self.status_banner = Some(if removed > 0 {
            format!("Cleaned {removed} processed queue(s) from history.")
        } else {
            "No processed queues to clean.".to_string()
        });
        cx.notify();
    }

    /// Factory-resets Macrocopy: deletes `macrocopy.toml` and `macrocopy-history.json` and resets UI state.
    pub fn reset_application(&mut self, cx: &mut Context<Self>) {
        for handle in self.active_handles.values() {
            handle.cancel();
        }
        self.active_handles.clear();
        self.job_telemetries.clear();
        self.job_speed_histories.clear();
        self.pending_conflict = None;
        self.pending_parallel_prompt = None;
        self.post_action_countdown = None;
        self.master_queue_paused = false;
        self.reset_armed = false;

        let _ = AppConfig::reset_all_files(&self.config_path);
        self.config = AppConfig::default();
        self.language = self.config.language;
        self.theme_mode = self.config.theme;
        self.show_hidden = self.config.show_hidden_files;
        self.options = self.config.default_options.clone();

        let fallback_dest = self
            .bookmarks
            .first()
            .map(|b| b.path.clone())
            .or_else(|| self.volumes.first().map(|v| v.path.clone()))
            .unwrap_or_else(|| PathBuf::from("."));

        self.jobs = vec![TransferJob {
            id: 1,
            created_label: format!("Transfer #1 • {}", current_time_hhmm()),
            destination: fallback_dest.clone(),
            options: self.options.clone(),
            queue: Vec::new(),
            phase: TransferPhase::Idle,
            last_summary: None,
            queued_to_run: false,
        }];
        self.active_job_idx = 0;
        self.next_job_id = 2;
        self.next_item_id = 1;
        self.destination = fallback_dest;
        self.queue.clear();
        self.last_summary = None;
        self.telemetry = TelemetrySnapshot::default();
        self.speed_history.clear();
        self.activity_log.clear();
        self.show_inline_graph = false;
        update_taskbar_progress(TaskbarState::None, 0, 0);
        self.refresh_browser();
        self.close_global_settings(cx);
        self.status_banner =
            Some("Application reset — config & history files deleted.".to_string());
        self.push_log("Application reset to factory defaults.", LogLevel::Warn);
        cx.notify();
    }

    pub fn push_log(&mut self, msg: impl Into<String>, level: LogLevel) {
        self.push_component_log("App", msg, level);
    }

    pub fn push_component_log(
        &mut self,
        component: &'static str,
        msg: impl Into<String>,
        level: LogLevel,
    ) {
        let message = msg.into();
        let diag_sev = match level {
            LogLevel::Info => DiagnosticSeverity::Info,
            LogLevel::Success => DiagnosticSeverity::Success,
            LogLevel::Warn => DiagnosticSeverity::Warn,
            LogLevel::Error => DiagnosticSeverity::Error,
        };
        let entry = if !self.demo_mode {
            log_event(diag_sev, component, &message)
        } else {
            let secs = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_secs() % 86400)
                .unwrap_or(0);
            macrocopy_core::diagnostics::DiagnosticLogEntry {
                timestamp: format!(
                    "{:02}:{:02}:{:02}",
                    secs / 3600,
                    (secs % 3600) / 60,
                    secs % 60
                ),
                level: diag_sev,
                component: component.to_string(),
                message: message.clone(),
            }
        };
        self.activity_log.push(ActivityLogEntry {
            timestamp: entry.timestamp,
            message: if component == "App" {
                message
            } else {
                format!("[{component}] {message}")
            },
            level,
        });
        if self.activity_log.len() > 2000 {
            self.activity_log.drain(0..500);
        }
    }

    /// Captures an internal/tool error into a structured `DiagnosticReport`, persists it to
    /// `macrocopy.log`, and opens the Internal Error & GitHub Issue Reporter modal.
    pub fn report_internal_error(
        &mut self,
        kind: DiagnosticReportKind,
        component: &'static str,
        title: impl Into<String>,
        error_message: impl Into<String>,
        auto_open: bool,
        cx: &mut Context<Self>,
    ) {
        let err_str = error_message.into();
        self.push_component_log(component, err_str.clone(), LogLevel::Error);
        self.session_error_count += 1;
        let report = DiagnosticReport::new(
            kind,
            component,
            title,
            err_str,
            None,
            self.theme_mode.label(),
            self.language.label(),
        );
        self.last_error_report = Some(report.clone());
        if auto_open {
            self.modal_seq = self.modal_seq.wrapping_add(1);
            self.active_error_report = Some(report);
            self.closing_error_report = false;
            self.error_modal_tab = ErrorModalTab::Logs;
            self.error_modal_feedback = None;
            self.show_global_settings = false;
            self.show_about = false;
            self.show_source_picker = false;
            self.show_target_picker = false;
        }
        cx.notify();
    }

    pub fn open_manual_diagnostic_report(&mut self, cx: &mut Context<Self>) {
        let report = DiagnosticReport::new(
            DiagnosticReportKind::ManualReport,
            "Diagnostics",
            "User diagnostic report",
            "No fatal error occurred — manual bug report or feedback with recent logs attached.",
            None,
            self.theme_mode.label(),
            self.language.label(),
        );
        self.modal_seq = self.modal_seq.wrapping_add(1);
        self.active_error_report = Some(report);
        self.closing_error_report = false;
        self.error_modal_tab = ErrorModalTab::Logs;
        self.error_modal_feedback = None;
        self.show_global_settings = false;
        self.closing_global_settings = false;
        self.show_about = false;
        self.closing_about = false;
        cx.notify();
    }

    pub fn reopen_last_error_or_diagnostics(&mut self, cx: &mut Context<Self>) {
        if let Some(last) = self.last_error_report.clone() {
            self.modal_seq = self.modal_seq.wrapping_add(1);
            self.active_error_report = Some(last);
            self.closing_error_report = false;
            self.error_modal_tab = ErrorModalTab::Logs;
            self.error_modal_feedback = None;
            self.show_global_settings = false;
            self.show_about = false;
            cx.notify();
        } else {
            self.open_manual_diagnostic_report(cx);
        }
    }

    pub fn open_sample_error_preview(&mut self, cx: &mut Context<Self>) {
        let logs = if self.demo_mode {
            vec![
                "[18:04:12] [INFO] [App] Macrocopy v0.1.0 started (windows / x86_64) — log: macrocopy.log".into(),
                "[18:04:18] [INFO] [Transfer] Queued 7 file(s) -> D:\\Archives\\Lumon_Backup_2026".into(),
                "[18:04:22] [OK] [Transfer] Verified ColdHarbor_4K_Master.mov [a83f9c02...] (4920ms)".into(),
                "[18:04:25] [WARN] [ImageFlasher] Volume lock retry #1 on \\\\.\\E: (Retro SD 128GB)".into(),
                "[18:04:26] [ERROR] [ImageFlasher] Raw device lock failed: Access is denied (os error 5)".into(),
            ]
        } else {
            let live = recent_log_lines(30);
            if live.is_empty() {
                vec![
                    "[18:04:12] [INFO] [App] Macrocopy diagnostics active — macrocopy.log".into(),
                    "[18:04:26] [ERROR] [ImageFlasher] Simulated internal failure preview".into(),
                ]
            } else {
                live
            }
        };

        let mut report = DiagnosticReport::new(
            DiagnosticReportKind::ToolError,
            "ImageFlasher",
            "Raw volume lock failed on E:\\ (simulated preview)",
            "Simulated I/O failure on removable volume E:\\ — Access is denied (os error 5). Run as Administrator or close Explorer windows holding handles on the target drive.",
            Some(
                "   0: macrocopy_core::flasher::open_raw_volume\n   1: macrocopy_core::flasher::flash_image_to_volume\n   2: macrocopy::app::MacrocopyApp::run_image_flasher"
                    .into(),
            ),
            self.theme_mode.label(),
            self.language.label(),
        );
        report.recent_logs = logs;
        if self.demo_mode {
            report.id = "MC-20261224-180426".into();
            report.system_info = SystemInfo {
                app_version: macrocopy_core::diagnostics::APP_VERSION.into(),
                os: "windows".into(),
                arch: "x86_64".into(),
                cpu_cores: 16,
                theme: self.theme_mode.label().into(),
                language: self.language.label().into(),
                log_path: "macrocopy.log".into(),
            };
        }
        self.modal_seq = self.modal_seq.wrapping_add(1);
        self.active_error_report = Some(report);
        self.closing_error_report = false;
        self.error_modal_tab = ErrorModalTab::Logs;
        self.error_modal_feedback = None;
        self.show_global_settings = false;
        self.closing_global_settings = false;
        cx.notify();
    }

    pub fn close_error_report(&mut self, cx: &mut Context<Self>) {
        if self.active_error_report.is_none() || self.closing_error_report {
            return;
        }
        self.closing_error_report = true;
        let seq = self.modal_seq;
        cx.notify();
        cx.spawn(async move |this, cx| {
            smol::Timer::after(Duration::from_millis(145)).await;
            let _ = this.update(cx, |app, cx| {
                if app.closing_error_report && app.modal_seq == seq {
                    app.active_error_report = None;
                    app.closing_error_report = false;
                    app.error_modal_feedback = None;
                    cx.notify();
                }
            });
        })
        .detach();
    }

    pub fn submit_error_to_github(&mut self, cx: &mut Context<Self>) {
        let Some(report) = &self.active_error_report else {
            return;
        };
        let url = report.github_issue_url(self.error_redact_paths);
        match open_url_in_browser(&url) {
            Ok(()) => {
                self.error_modal_feedback = Some(
                    "Opened pre-filled GitHub Issue in your default browser — thank you for reporting!"
                        .to_string(),
                );
                self.status_banner = Some("Opened GitHub Issue reporter in browser.".to_string());
            }
            Err(e) => {
                let md = report.to_markdown(self.error_redact_paths);
                cx.write_to_clipboard(gpui::ClipboardItem::new_string(md));
                self.error_modal_feedback = Some(format!(
                    "Could not launch browser ({e}) — full Markdown report copied to clipboard."
                ));
            }
        }
        cx.notify();
    }

    pub fn copy_active_error_report(&mut self, cx: &mut Context<Self>) {
        let Some(report) = &self.active_error_report else {
            return;
        };
        let md = report.to_markdown(self.error_redact_paths);
        cx.write_to_clipboard(gpui::ClipboardItem::new_string(md));
        self.error_modal_feedback =
            Some("Full Markdown diagnostic report copied to clipboard.".to_string());
        cx.notify();
    }

    pub fn export_active_error_bundle(&mut self, cx: &mut Context<Self>) {
        let Some(report) = &self.active_error_report else {
            return;
        };
        match export_diagnostic_bundle(report, &self.config_path, self.error_redact_paths) {
            Ok(path) => {
                self.error_modal_feedback =
                    Some(format!("Saved diagnostic bundle to {}", path.display()));
            }
            Err(e) => {
                self.error_modal_feedback = Some(format!("Failed saving bundle: {e}"));
            }
        }
        cx.notify();
    }

    pub fn open_portable_log_file(&mut self, cx: &mut Context<Self>) {
        let log_path = resolve_log_path(&self.config_path);
        if let Err(e) = open_path_in_os(&log_path) {
            self.status_banner = Some(format!("Could not open log file: {e}"));
        } else {
            self.status_banner = Some(format!("Opened {}", log_path.display()));
        }
        cx.notify();
    }

    pub fn copy_session_log(&mut self, cx: &mut Context<Self>) {
        let text: String = self
            .activity_log
            .iter()
            .map(|e| format!("[{}] {}", e.timestamp, e.message))
            .collect::<Vec<_>>()
            .join("\n");
        cx.write_to_clipboard(gpui::ClipboardItem::new_string(text));
        self.status_banner = Some("Session log copied to clipboard.".to_string());
        cx.notify();
    }

    pub fn persist_config(&mut self) {
        if self.demo_mode {
            return;
        }
        self.config.language = self.language;
        self.config.theme = self.theme_mode;
        self.config.show_hidden_files = self.show_hidden;
        self.config.last_browser_dir = Some(self.browser_dir.clone());
        let _ = self.config.save(&self.config_path);
    }

    fn apply_cli_overrides(&mut self, cx: &mut Context<Self>) {
        let args: Vec<String> = std::env::args().skip(1).collect();
        let mut i = 0;
        let mut want_modal: Option<String> = None;

        while i < args.len() {
            match args[i].as_str() {
                "--demo" => {
                    self.demo_mode = true;
                    self.populate_demo_showcase();
                }
                "--theme" if i + 1 < args.len() => {
                    i += 1;
                    self.theme_mode = match args[i].to_ascii_lowercase().as_str() {
                        "xp" | "daylight" => ThemeMode::XpDaylight,
                        "mdr" | "terminal" => ThemeMode::MdrTerminal,
                        _ => ThemeMode::LumonDark,
                    };
                }
                "--section" if i + 1 < args.len() => {
                    i += 1;
                    self.active_section = match args[i].to_ascii_lowercase().as_str() {
                        "fastdelete" | "delete" => AppSection::FastDelete,
                        "checksums" | "hash" => AppSection::Checksums,
                        "formatter" | "format" => AppSection::Formatter,
                        "fatsorter" | "sort" => AppSection::FatSorter,
                        "flasher" | "flash" => AppSection::ImageFlasher,
                        "flashtest" | "sdtest" => AppSection::FlashTest,
                        "benchmark" | "bench" => AppSection::Benchmark,
                        _ => AppSection::Transfer,
                    };
                }
                "--modal" if i + 1 < args.len() => {
                    i += 1;
                    want_modal = Some(args[i].to_ascii_lowercase());
                }
                _ => {}
            }
            i += 1;
        }

        if let Some(m) = want_modal {
            match m.as_str() {
                "about" => self.toggle_about(cx),
                "settings" => self.toggle_global_settings(cx),
                "source" => self.open_source_picker(cx),
                "error" | "crash" | "diagnostics" => self.open_sample_error_preview(cx),
                _ => {}
            }
        }
    }

    /// Populates an in-memory showcase queue & telemetry curve for `--demo` screenshots (never saved to disk).
    fn populate_demo_showcase(&mut self) {
        let sample_dest = PathBuf::from(r"D:\Archives\Lumon_Backup_2026");
        let make_item = |id: u64, rel: &str, size: u64, status: ItemStatus| QueueItem {
            id,
            source: PathBuf::from(format!(r"C:\Studio\{rel}")),
            relative_path: PathBuf::from(rel),
            destination: sample_dest.join(rel),
            size,
            is_dir: false,
            modified: Some(SystemTime::now()),
            enabled: true,
            planned_action: PlannedAction::Copy,
            status,
        };

        let active_queue = vec![
            make_item(
                1,
                r"Footage\ColdHarbor_4K_Master.mov",
                4_820_000_000,
                ItemStatus::Done {
                    hash: Some("a83f9c02e4b17d9a".into()),
                    duration_ms: 4920,
                },
            ),
            make_item(
                2,
                r"Footage\MDR_Terminal_Raw.mp4",
                2_640_000_000,
                ItemStatus::Done {
                    hash: Some("7b2109fd88c4a120".into()),
                    duration_ms: 2710,
                },
            ),
            make_item(
                3,
                r"Datasets\Refinement_Batch_04.tar.zst",
                3_180_000_000,
                ItemStatus::Copying {
                    bytes_done: 2_190_000_000,
                },
            ),
            make_item(
                4,
                r"Audio\Severance_Score_Master.flac",
                412_000_000,
                ItemStatus::Pending,
            ),
            make_item(
                5,
                r"Docs\Compliance_Report_2026.pdf",
                28_400_000,
                ItemStatus::Pending,
            ),
            make_item(
                6,
                r"Stills\CRT_Workstation_01.png",
                18_900_000,
                ItemStatus::Pending,
            ),
            make_item(
                7,
                r"Scripts\macrodata_pipeline.rs",
                64_000,
                ItemStatus::Pending,
            ),
        ];

        let done_queue = vec![
            make_item(
                20,
                r"ROMs\SNES_Collection_Verified.7z",
                1_480_000_000,
                ItemStatus::Done {
                    hash: Some("91e204cc30a97f11".into()),
                    duration_ms: 1980,
                },
            ),
            make_item(
                21,
                r"Photos\Tokyo_Trip_RAW.zip",
                3_910_000_000,
                ItemStatus::Done {
                    hash: Some("5c44aa01e2b88902".into()),
                    duration_ms: 4410,
                },
            ),
        ];

        let queued_next = vec![make_item(
            30,
            r"Backups\Projects_Mirror_Q4.zip",
            6_400_000_000,
            ItemStatus::Pending,
        )];

        let opts_sync = TransferOptions {
            mode: TransferMode::OneWaySyncUpdate,
            ..Default::default()
        };

        self.jobs = vec![
            TransferJob {
                id: 1,
                created_label: "Transfer #1 • 14:10".into(),
                destination: PathBuf::from(r"E:\Portable_SSD\Media"),
                options: TransferOptions::default(),
                queue: done_queue,
                phase: TransferPhase::Completed,
                last_summary: Some(TransferSummary {
                    files_copied: 2,
                    files_skipped: 0,
                    files_failed: 0,
                    bytes_transferred: 5_390_000_000,
                    elapsed_secs: 6.4,
                    avg_speed_bps: 842_000_000.0,
                    peak_speed_bps: 964_000_000.0,
                    cancelled: false,
                }),
                queued_to_run: false,
            },
            TransferJob {
                id: 2,
                created_label: "Transfer #2 • 14:28".into(),
                destination: sample_dest.clone(),
                options: TransferOptions::default(),
                queue: active_queue.clone(),
                phase: TransferPhase::Running,
                last_summary: None,
                queued_to_run: false,
            },
            TransferJob {
                id: 3,
                created_label: "Transfer #3 • 14:30".into(),
                destination: PathBuf::from(r"D:\Archives\Projects_Sync"),
                options: opts_sync,
                queue: queued_next,
                phase: TransferPhase::Queued,
                last_summary: None,
                queued_to_run: true,
            },
        ];

        self.active_job_idx = 1;
        self.destination = sample_dest;
        self.queue = active_queue;
        self.show_inline_graph = true;
        self.telemetry = TelemetrySnapshot {
            phase: TransferPhase::Running,
            bytes_done: 9_650_000_000,
            bytes_total: 11_099_364_000,
            files_done: 2,
            files_total: 7,
            files_skipped: 0,
            files_failed: 0,
            current_speed_bps: 912_400_000.0,
            avg_speed_bps: 864_200_000.0,
            peak_speed_bps: 988_500_000.0,
            eta_secs: Some(2.0),
            elapsed_secs: 11.2,
            active_file_name: "Refinement_Batch_04.tar.zst".into(),
            active_file_done: 2_190_000_000,
            active_file_total: 3_180_000_000,
            active_is_verifying: false,
            media_profile: "NVMe / SSD".into(),
        };

        self.speed_history.clear();
        let curve_mbps = [
            240.0, 360.0, 495.0, 620.0, 735.0, 815.0, 868.0, 902.0, 924.0, 912.0, 888.0, 874.0,
            892.0, 918.0, 942.0, 956.0, 938.0, 908.0, 886.0, 872.0, 890.0, 916.0, 944.0, 962.0,
            954.0, 932.0, 906.0, 884.0, 868.0, 882.0, 904.0, 928.0, 950.0, 972.0, 986.0, 974.0,
            952.0, 930.0, 908.0, 892.0, 884.0, 896.0, 912.0, 926.0, 940.0, 948.0, 936.0, 922.0,
            908.0, 900.0, 906.0, 914.0, 920.0, 916.0, 912.0,
        ];
        for m in curve_mbps {
            self.speed_history.push_bps(m * 1024.0 * 1024.0);
        }
        self.job_telemetries.insert(2, self.telemetry.clone());
        self.job_speed_histories
            .insert(2, self.speed_history.clone());
        self.status_banner = Some(
            "Copying Datasets\\Refinement_Batch_04.tar.zst — BLAKE3 streaming verify active".into(),
        );

        // Synthetic clean storage volumes for public README screenshots (zero personal drives)
        self.volumes = vec![
            VolumeInfo {
                label: "System NVMe (C:)".into(),
                path: PathBuf::from(r"C:\"),
                kind: VolumeKind::Fixed,
                total_bytes: Some(1_000_000_000_000),
                free_bytes: Some(412_000_000_000),
            },
            VolumeInfo {
                label: "Retro SD 128GB (E:)".into(),
                path: PathBuf::from(r"E:\"),
                kind: VolumeKind::Removable,
                total_bytes: Some(128_000_000_000),
                free_bytes: Some(94_500_000_000),
            },
            VolumeInfo {
                label: "Work SSD (D:)".into(),
                path: PathBuf::from(r"D:\"),
                kind: VolumeKind::Fixed,
                total_bytes: Some(2_000_000_000_000),
                free_bytes: Some(1_180_000_000_000),
            },
            VolumeInfo {
                label: "Backup HDD (F:)".into(),
                path: PathBuf::from(r"F:\"),
                kind: VolumeKind::Fixed,
                total_bytes: Some(4_000_000_000_000),
                free_bytes: Some(2_640_000_000_000),
            },
            VolumeInfo {
                label: "USB Flash 64GB (G:)".into(),
                path: PathBuf::from(r"G:\"),
                kind: VolumeKind::Removable,
                total_bytes: Some(64_000_000_000),
                free_bytes: Some(58_200_000_000),
            },
        ];
        self.tool_volume = Some(PathBuf::from(r"E:\"));
        self.format_label = "RETRO_SD128".into();
        self.config_path = PathBuf::from("macrocopy.toml");

        self.fast_delete_targets = vec![
            PathBuf::from(r"D:\Projects\web-dashboard\node_modules"),
            PathBuf::from(r"D:\Builds\rust-workspace\target"),
            PathBuf::from(r"D:\Scratch\render-cache-2025"),
        ];

        // Synthetic showcase data for the 4 Disk & Checksum Power Tools
        self.flasher_image_path = Some(PathBuf::from(
            r"D:\Images\Batocera_v41_x86_64_Portable.img.gz",
        ));
        self.flasher_verify = true;
        self.tool_progress = 0.78;
        self.tool_speed_history.clear();
        for m in [
            48.0, 60.0, 70.0, 78.0, 83.0, 86.0, 88.0, 89.0, 88.5, 87.5, 89.0, 91.0, 92.5, 93.0,
            92.0, 90.5, 89.0, 88.5, 90.0, 91.5, 93.0, 94.0, 93.5, 92.0, 90.5, 89.5, 90.5, 92.0,
            93.5, 94.5, 95.0, 94.2, 93.0, 91.8, 91.2, 92.0, 93.2, 94.0, 93.6, 92.8, 92.0, 91.5,
            92.2, 93.0, 93.8, 94.2, 93.5, 92.8, 92.2, 91.8, 92.4, 93.2, 93.8, 93.2, 92.6, 92.0,
        ] {
            self.tool_speed_history.push_bps(m * 1024.0 * 1024.0);
        }
        self.last_flash_test = Some(FlashTestReport {
            bytes_tested: 2 * 1024 * 1024 * 1024,
            bytes_valid: 2 * 1024 * 1024 * 1024,
            bytes_corrupted: 0,
            first_corruption_offset: None,
            write_avg_bps: 88_400_000.0,
            verify_avg_bps: 96_200_000.0,
            is_genuine: true,
            elapsed_secs: 45.2,
        });
        self.last_benchmark = Some(BenchmarkMetrics {
            seq1m_read_mbps: 3482.6,
            seq1m_write_mbps: 2914.2,
            seq128k_read_mbps: 2740.8,
            seq128k_write_mbps: 2295.4,
            rnd4k_read_mbps: 74.8,
            rnd4k_read_iops: 19_148.0,
            rnd4k_write_mbps: 186.2,
            rnd4k_write_iops: 47_667.0,
            direct_io: true,
            elapsed_secs: 14.6,
        });
        self.checksum_results = vec![
            FileChecksumResult {
                path: PathBuf::from(r"D:\Images\Batocera_v41_x86_64_Portable.img.gz"),
                size: 3_482_109_440,
                blake3: "8f4e2a19c7b03d551e9a4c28f07b6d11a3e8c45290d1b76f3a8c5e19d2407b3a".into(),
                sha256: "3d9a81f2c0b74e615a29d804c3f17e6b92a0d4518c7b3e6094f1a2d85c7e3b10".into(),
                xxh3: "e49a7c103b8f2d51".into(),
                md5: "6b4e90a1c7d3f285e10b4a9c3d8f2017".into(),
                crc32: "a7c49e12".into(),
                error: None,
            },
            FileChecksumResult {
                path: PathBuf::from(r"D:\Archives\Macrocopy_v0.1.0_Portable_x64.zip"),
                size: 14_820_352,
                blake3: "1c7d94a8b2e50f36a91d4c82e7b305f1c8a2d94e6b107f3a5c8d2e91b407f6a2".into(),
                sha256: "9b2f4c81e0a37d65c14b8e29f3a07d56e2c19b48a7f03d65e1c8b4a29f07d35e".into(),
                xxh3: "9f31d0c84a2b7e65".into(),
                md5: "d2a7c841f9b03e65a1c48b29e7f03d51".into(),
                crc32: "3f81b04c".into(),
                error: None,
            },
            FileChecksumResult {
                path: PathBuf::from(r"D:\Media\ColdHarbor_4K_Master.mov"),
                size: 4_820_000_000,
                blake3: "a83f9c02e4b17d9a5c30e8b41d7a2f69c0e5b83a1d4f7c29e6a0b3d85c1f4e72".into(),
                sha256: "7a1c4e89b2d03f65e8a1c4d9b207f3e6a5c8d1b4e902f7a3c6d8e1b409f2a5c7".into(),
                xxh3: "c81e4b902f7a3d56".into(),
                md5: "4e8a1c7b90d23f65c1a48e2b7d03f9a6".into(),
                crc32: "81d4c9e0".into(),
                error: None,
            },
            FileChecksumResult {
                path: PathBuf::from(r"D:\Audio\Severance_Score_Master.flac"),
                size: 412_000_000,
                blake3: "5e9a2c71d4b08f36a1c5e8b2d704f9a3c6e1b8d407f2a5c9e3b1d6a804f7c2e5".into(),
                sha256: "2f8c4a19e7b03d56a4c8e1b9d207f3a5c6e8b1d4a902f7c3e5b8d1a409f6c2e7".into(),
                xxh3: "4b7d9e201a8c5f36".into(),
                md5: "9c3a7e14b8d02f65e4a1c9b7d208f3a5".into(),
                crc32: "5c20e7b8".into(),
                error: None,
            },
        ];
        self.checksum_expected =
            "8f4e2a19c7b03d551e9a4c28f07b6d11a3e8c45290d1b76f3a8c5e19d2407b3a".into();
        self.tool_status =
            Some("Ready — pure-Rust storage engine armed with live GPU telemetry.".into());

        // Browse this public repository folder when opening Source Picker in --demo mode
        if let Ok(cwd) = std::env::current_dir() {
            self.browser_dir = cwd;
        }
        self.rebuild_tree_rows();
        self.load_detail_entries();
    }

    pub fn refresh_browser(&mut self) {
        if !self.demo_mode {
            self.volumes = list_volumes();
        }
        self.tree_children_cache.clear();
        self.rebuild_tree_rows();
        self.load_detail_entries();
    }

    fn load_detail_entries(&mut self) {
        match list_directory(&self.browser_dir, self.show_hidden, "") {
            Ok(entries) => {
                self.browser_entries = entries;
                self.sort_browser_entries();
                self.browser_error = None;
            }
            Err(e) => {
                self.browser_entries.clear();
                self.browser_error = Some(e.to_string());
            }
        }
    }

    pub fn set_browser_sort(&mut self, col: BrowserSortColumn, cx: &mut Context<Self>) {
        if self.browser_sort_col == col {
            self.browser_sort_asc = !self.browser_sort_asc;
        } else {
            self.browser_sort_col = col;
            self.browser_sort_asc = true;
        }
        self.sort_browser_entries();
        cx.notify();
    }

    fn sort_browser_entries(&mut self) {
        let col = self.browser_sort_col;
        let asc = self.browser_sort_asc;
        self.browser_entries.sort_by(|a, b| {
            // Keep folders grouped at the top for intuitive file browsing
            let dir_ord = b.is_dir.cmp(&a.is_dir);
            if dir_ord != std::cmp::Ordering::Equal {
                return dir_ord;
            }
            let ord = match col {
                BrowserSortColumn::Name => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
                BrowserSortColumn::Kind => {
                    let ka = a.extension.as_deref().unwrap_or("");
                    let kb = b.extension.as_deref().unwrap_or("");
                    ka.cmp(kb)
                        .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
                }
                BrowserSortColumn::Size => a
                    .size
                    .cmp(&b.size)
                    .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase())),
                BrowserSortColumn::Modified => a
                    .modified
                    .cmp(&b.modified)
                    .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase())),
            };
            if asc { ord } else { ord.reverse() }
        });
    }

    fn rebuild_tree_rows(&mut self) {
        let tr = self.tr();
        let mut rows = Vec::new();

        if !self.bookmarks.is_empty() {
            rows.push(TreeRow {
                kind: TreeRowKind::SectionHeader(tr.quick_access().to_string()),
            });
            let bms = self.bookmarks.clone();
            for bm in bms {
                let expanded = self.expanded_dirs.contains(&bm.path);
                rows.push(TreeRow {
                    kind: TreeRowKind::Folder {
                        path: bm.path.clone(),
                        label: bm.label,
                        depth: 0,
                        expanded,
                        icon_key: bm.icon_key,
                        meta_hint: None,
                    },
                });
                if expanded {
                    self.append_tree_children(&bm.path, 1, &mut rows);
                }
            }
        }

        rows.push(TreeRow {
            kind: TreeRowKind::SectionHeader(tr.drives_section().to_string()),
        });

        let vols = self.volumes.clone();
        for vol in vols {
            let expanded = self.expanded_dirs.contains(&vol.path);
            let hint = vol.free_bytes.map(|b| format!("{} free", format_bytes(b)));
            rows.push(TreeRow {
                kind: TreeRowKind::Folder {
                    path: vol.path.clone(),
                    label: vol.label,
                    depth: 0,
                    expanded,
                    icon_key: "papirus:drive",
                    meta_hint: hint,
                },
            });
            if expanded {
                self.append_tree_children(&vol.path, 1, &mut rows);
            }
        }

        self.tree_rows = rows;
    }

    fn append_tree_children(&mut self, parent: &Path, depth: usize, rows: &mut Vec<TreeRow>) {
        if depth > 12 {
            return;
        }
        let children = if let Some(cached) = self.tree_children_cache.get(parent) {
            cached.clone()
        } else {
            let loaded = list_subdirectories(parent, self.show_hidden).unwrap_or_default();
            self.tree_children_cache
                .insert(parent.to_path_buf(), loaded.clone());
            loaded
        };

        for child in children {
            let expanded = self.expanded_dirs.contains(&child.path);
            rows.push(TreeRow {
                kind: TreeRowKind::Folder {
                    path: child.path.clone(),
                    label: child.name,
                    depth,
                    expanded,
                    icon_key: "papirus:folder",
                    meta_hint: None,
                },
            });
            if expanded {
                self.append_tree_children(&child.path, depth + 1, rows);
            }
        }
    }

    pub fn toggle_tree_expand(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        if !self.expanded_dirs.remove(&path) {
            self.expanded_dirs.insert(path);
        }
        self.rebuild_tree_rows();
        cx.notify();
    }

    pub fn select_browser_dir(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        if path.is_dir() {
            self.browser_dir = path;
            self.browser_selected.clear();
            self.load_detail_entries();
            self.persist_config();
            cx.notify();
        }
    }

    pub fn select_and_reveal_dir(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        if !path.is_dir() {
            return;
        }
        let mut cursor = path.parent();
        while let Some(anc) = cursor {
            self.expanded_dirs.insert(anc.to_path_buf());
            cursor = anc.parent();
        }
        self.browser_dir = path;
        self.browser_selected.clear();
        self.rebuild_tree_rows();
        self.load_detail_entries();
        self.persist_config();
        cx.notify();
    }

    pub fn toggle_browser_select(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        if !self.browser_selected.remove(&path) {
            self.browser_selected.insert(path);
        }
        cx.notify();
    }

    pub fn select_all_browser(&mut self, cx: &mut Context<Self>) {
        if self.browser_selected.len() == self.browser_entries.len()
            && !self.browser_entries.is_empty()
        {
            self.browser_selected.clear();
        } else {
            self.browser_selected = self
                .browser_entries
                .iter()
                .map(|e| e.path.clone())
                .collect();
        }
        cx.notify();
    }

    // --- Source Picker Popup ---

    pub fn open_source_picker(&mut self, cx: &mut Context<Self>) {
        self.open_source_picker_with(SourcePickerPurpose::TransferQueue, cx);
    }

    pub fn open_source_picker_for_delete(&mut self, cx: &mut Context<Self>) {
        self.open_source_picker_with(SourcePickerPurpose::FastDelete, cx);
    }

    pub fn open_source_picker_for_checksums(&mut self, cx: &mut Context<Self>) {
        self.open_source_picker_with(SourcePickerPurpose::Checksums, cx);
    }

    pub fn open_source_picker_for_image(&mut self, cx: &mut Context<Self>) {
        self.open_source_picker_with(SourcePickerPurpose::FlasherImage, cx);
    }

    fn open_source_picker_with(&mut self, purpose: SourcePickerPurpose, cx: &mut Context<Self>) {
        self.refresh_browser();
        self.modal_seq = self.modal_seq.wrapping_add(1);
        self.source_picker_purpose = purpose;
        self.show_source_picker = true;
        self.closing_source_picker = false;
        self.show_target_picker = false;
        self.closing_target_picker = false;
        self.show_global_settings = false;
        self.closing_global_settings = false;
        self.show_about = false;
        self.closing_about = false;
        cx.notify();
    }

    pub fn add_selected_for_checksums(&mut self, cx: &mut Context<Self>) {
        let picks: Vec<PathBuf> = if self.browser_selected.is_empty() {
            vec![self.browser_dir.clone()]
        } else {
            self.browser_selected.iter().cloned().collect()
        };
        self.browser_selected.clear();
        self.run_checksums_on_paths(picks, cx);
    }

    pub fn pick_selected_image_for_flasher(&mut self, cx: &mut Context<Self>) {
        if let Some(p) = self.browser_selected.iter().find(|p| p.is_file()).cloned() {
            self.flasher_image_path = Some(p);
            self.flasher_armed = false;
        }
        self.browser_selected.clear();
        cx.notify();
    }

    pub fn cancel_active_tool(&mut self, cx: &mut Context<Self>) {
        if let Some(cancel) = &self.tool_cancel {
            cancel.store(true, Ordering::Relaxed);
            self.tool_status = Some("Cancelling operation...".into());
            cx.notify();
        }
    }

    pub fn run_checksums_on_paths(&mut self, paths: Vec<PathBuf>, cx: &mut Context<Self>) {
        if self.tool_busy || paths.is_empty() {
            return;
        }
        // If a single checksum manifest file (.sha256 / .blake3 / .md5 / .sfv) is dropped, verify it!
        if paths.len() == 1
            && paths[0].is_file()
            && let Some(ext) = paths[0].extension().and_then(|e| e.to_str())
            && matches!(
                ext.to_ascii_lowercase().as_str(),
                "sha256" | "blake3" | "md5" | "sfv"
            )
        {
            let manifest = paths[0].clone();
            self.tool_busy = true;
            self.tool_status = Some(format!("Verifying manifest {}...", manifest.display()));
            cx.notify();
            let (tx, rx) = std::sync::mpsc::channel();
            std::thread::spawn(move || {
                let _ = tx.send(verify_manifest_file(&manifest));
            });
            cx.spawn(async move |this, cx| {
                loop {
                    smol::Timer::after(Duration::from_millis(50)).await;
                    if let Ok(res) = rx.try_recv() {
                        let _ = this.update(cx, |app, cx| {
                            app.tool_busy = false;
                            match res {
                                Ok(sum) => {
                                    let msg = format!(
                                        "Manifest verified: {} matched, {} mismatched, {} missing.",
                                        sum.matched, sum.mismatched, sum.missing
                                    );
                                    app.tool_status = Some(msg.clone());
                                    app.status_banner = Some(msg.clone());
                                    app.push_log(
                                        msg,
                                        if sum.mismatched > 0 || sum.missing > 0 {
                                            LogLevel::Error
                                        } else {
                                            LogLevel::Success
                                        },
                                    );
                                }
                                Err(e) => {
                                    app.tool_status = Some(format!("Manifest error: {e}"));
                                }
                            }
                            cx.notify();
                        });
                        break;
                    }
                }
            })
            .detach();
            return;
        }

        let cancel = Arc::new(AtomicBool::new(false));
        self.tool_cancel = Some(cancel.clone());
        self.tool_busy = true;
        self.tool_status = Some(format!(
            "Computing 5 hashes across {} target(s)...",
            paths.len()
        ));
        cx.notify();

        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let res = hash_paths_parallel(&paths, &cancel);
            let _ = tx.send(res);
        });

        cx.spawn(async move |this, cx| {
            loop {
                smol::Timer::after(Duration::from_millis(50)).await;
                if let Ok(res) = rx.try_recv() {
                    let _ = this.update(cx, |app, cx| {
                        app.tool_busy = false;
                        app.tool_cancel = None;
                        let n = res.len();
                        app.checksum_results.extend(res);
                        let msg =
                            format!("Hashed {n} file(s) (BLAKE3, SHA-256, xxHash3, MD5, CRC32).");
                        app.tool_status = Some(msg.clone());
                        app.status_banner = Some(msg);
                        cx.notify();
                    });
                    break;
                }
            }
        })
        .detach();
    }

    pub fn export_checksum_manifest(&mut self, cx: &mut Context<Self>) {
        if self.checksum_results.is_empty() {
            return;
        }
        let kind = self.checksum_kind;
        let base_dir = self
            .checksum_results
            .first()
            .and_then(|r| r.path.parent())
            .map(|p| p.to_path_buf())
            .unwrap_or_else(|| self.destination.clone());
        let out_path = base_dir.join(format!("CHECKSUMS.{}", kind.extension()));
        match export_manifest(&self.checksum_results, kind, &out_path) {
            Ok(n) => {
                let msg = format!(
                    "Exported {n} {} hash(es) to {}",
                    kind.label(),
                    out_path.display()
                );
                self.tool_status = Some(msg.clone());
                self.status_banner = Some(msg.clone());
                self.push_log(msg, LogLevel::Success);
            }
            Err(e) => {
                self.tool_status = Some(format!("Export failed: {e}"));
            }
        }
        cx.notify();
    }

    pub fn run_image_flasher(&mut self, cx: &mut Context<Self>) {
        if self.tool_busy {
            return;
        }
        let Some(vol) = self.tool_volume.clone() else {
            self.tool_status = Some("Select a non-system removable drive first.".into());
            cx.notify();
            return;
        };

        let mode = self.flasher_mode;
        let verify = self.flasher_verify;
        let compress_gz = self.flasher_compress_gzip;
        let img_path = if mode == FlasherMode::WriteImage {
            let Some(p) = self.flasher_image_path.clone() else {
                self.tool_status = Some("Select an .img / .iso / .img.gz image file first.".into());
                cx.notify();
                return;
            };
            p
        } else {
            self.destination.join(if compress_gz {
                "drive_backup.img.gz"
            } else {
                "drive_backup.img"
            })
        };

        let cancel = Arc::new(AtomicBool::new(false));
        self.tool_cancel = Some(cancel.clone());
        self.tool_busy = true;
        self.flasher_armed = false;
        self.tool_progress = 0.0;
        self.tool_speed_history.clear();
        self.tool_status = Some(if mode == FlasherMode::WriteImage {
            format!("Flashing {} → {}...", img_path.display(), vol.display())
        } else {
            format!("Backing up {} → {}...", vol.display(), img_path.display())
        });
        cx.notify();

        let (prog_tx, prog_rx) = std::sync::mpsc::channel();
        let (done_tx, done_rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let res = if mode == FlasherMode::WriteImage {
                flash_image_to_volume(&img_path, &vol, verify, &cancel, |p| {
                    let _ = prog_tx.send(p);
                })
            } else {
                backup_volume_to_image(&vol, &img_path, compress_gz, &cancel, |p| {
                    let _ = prog_tx.send(p);
                })
            };
            let _ = done_tx.send(res);
        });

        cx.spawn(async move |this, cx| {
            loop {
                smol::Timer::after(Duration::from_millis(60)).await;
                let mut latest_prog = None;
                while let Ok(p) = prog_rx.try_recv() {
                    latest_prog = Some(p);
                }
                let finished = done_rx.try_recv().ok();
                let keep_going = this
                    .update(cx, |app, cx| {
                        if let Some(p) = latest_prog {
                            app.tool_speed_history.push_bps(p.speed_bps);
                            if let Some(tot) = p.bytes_total
                                && tot > 0
                            {
                                app.tool_progress = (p.bytes_done as f64 / tot as f64) as f32;
                            }
                            let phase_str = match p.phase {
                                FlashPhase::Writing => "Flashing",
                                FlashPhase::Verifying => "Verifying BLAKE3",
                                FlashPhase::Reading => "Backing up",
                            };
                            app.tool_status = Some(format!(
                                "{phase_str}: {} ({})",
                                format_bytes(p.bytes_done),
                                format_speed(p.speed_bps)
                            ));
                        }
                        if let Some(res) = finished {
                            app.tool_busy = false;
                            app.tool_cancel = None;
                            match res {
                                Ok(rep) => {
                                    app.tool_progress = 1.0;
                                    let msg = format!(
                                        "Complete: {} @ {} [BLAKE3 {}…{}]",
                                        format_bytes(rep.bytes_processed),
                                        format_speed(rep.avg_speed_bps),
                                        &rep.blake3_hash[..rep.blake3_hash.len().min(12)],
                                        if rep.verified { " • VERIFIED" } else { "" }
                                    );
                                    app.tool_status = Some(msg.clone());
                                    app.status_banner = Some(msg.clone());
                                    app.push_log(msg, LogLevel::Success);
                                }
                                Err(e) => {
                                    let msg = format!("Image Flasher error: {e}");
                                    app.tool_status = Some(msg.clone());
                                    if !matches!(e, macrocopy_core::MacrocopyError::Cancelled) {
                                        app.report_internal_error(
                                            DiagnosticReportKind::ToolError,
                                            "ImageFlasher",
                                            "Image flashing / backup failed",
                                            msg,
                                            true,
                                            cx,
                                        );
                                    } else {
                                        app.push_component_log("ImageFlasher", msg, LogLevel::Warn);
                                    }
                                }
                            }
                            cx.notify();
                            return false;
                        }
                        cx.notify();
                        true
                    })
                    .unwrap_or(false);
                if !keep_going {
                    break;
                }
            }
        })
        .detach();
    }

    pub fn run_flash_test(&mut self, cx: &mut Context<Self>) {
        if self.tool_busy {
            return;
        }
        let Some(vol) = self.tool_volume.clone() else {
            self.tool_status = Some("Select a drive on the left first.".into());
            cx.notify();
            return;
        };
        let test_bytes = if self.flash_test_bytes == 0 {
            self.volumes
                .iter()
                .find(|v| v.path == vol)
                .and_then(|v| v.free_bytes)
                .map(|f| f.saturating_sub(32 * 1024 * 1024).max(64 * 1024 * 1024))
                .unwrap_or(512 * 1024 * 1024)
        } else {
            self.flash_test_bytes
        };

        let cancel = Arc::new(AtomicBool::new(false));
        self.tool_cancel = Some(cancel.clone());
        self.tool_busy = true;
        self.tool_progress = 0.0;
        self.last_flash_test = None;
        self.tool_speed_history.clear();
        self.tool_status = Some(format!(
            "Testing {} on {}...",
            format_bytes(test_bytes),
            vol.display()
        ));
        cx.notify();

        let (prog_tx, prog_rx) = std::sync::mpsc::channel();
        let (done_tx, done_rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let res = run_flash_capacity_test(&vol, test_bytes, &cancel, |p| {
                let _ = prog_tx.send(p);
            });
            let _ = done_tx.send(res);
        });

        cx.spawn(async move |this, cx| {
            loop {
                smol::Timer::after(Duration::from_millis(60)).await;
                let mut latest = None;
                while let Ok(p) = prog_rx.try_recv() {
                    latest = Some(p);
                }
                let finished = done_rx.try_recv().ok();
                let keep = this
                    .update(cx, |app, cx| {
                        if let Some(p) = latest {
                            if p.speed_bps > 0.0 {
                                app.tool_speed_history.push_bps(p.speed_bps);
                            }
                            let frac = if p.bytes_target > 0 {
                                (p.bytes_done as f64 / p.bytes_target as f64) as f32
                            } else {
                                0.0
                            };
                            app.tool_progress = match p.phase {
                                macrocopy_core::flash_test::FlashTestPhase::Writing => frac * 0.5,
                                macrocopy_core::flash_test::FlashTestPhase::Verifying => {
                                    0.5 + frac * 0.5
                                }
                                macrocopy_core::flash_test::FlashTestPhase::Cleaning => 0.99,
                            };
                            app.tool_status = Some(format!(
                                "{:?}: {} / {} ({})",
                                p.phase,
                                format_bytes(p.bytes_done),
                                format_bytes(p.bytes_target),
                                format_speed(p.speed_bps)
                            ));
                        }
                        if let Some(res) = finished {
                            app.tool_busy = false;
                            app.tool_cancel = None;
                            match res {
                                Ok(rep) => {
                                    app.tool_progress = 1.0;
                                    let msg = if rep.is_genuine {
                                        format!(
                                            "GENUINE: {} verified with 0 errors (Write {} / Verify {})",
                                            format_bytes(rep.bytes_valid),
                                            format_speed(rep.write_avg_bps),
                                            format_speed(rep.verify_avg_bps),
                                        )
                                    } else {
                                        format!(
                                            "FAKE CAPACITY DETECTED: {} corrupted (first error at {})",
                                            format_bytes(rep.bytes_corrupted),
                                            format_bytes(rep.first_corruption_offset.unwrap_or(0)),
                                        )
                                    };
                                    app.last_flash_test = Some(rep);
                                    app.tool_status = Some(msg.clone());
                                    app.status_banner = Some(msg.clone());
                                    app.push_log(msg, LogLevel::Info);
                                }
                                Err(e) => {
                                    let msg = format!("Flash Test error: {e}");
                                    app.tool_status = Some(msg.clone());
                                    if !matches!(e, macrocopy_core::MacrocopyError::Cancelled) {
                                        app.report_internal_error(
                                            DiagnosticReportKind::ToolError,
                                            "FlashTest",
                                            "Flash capacity test failed",
                                            msg,
                                            true,
                                            cx,
                                        );
                                    } else {
                                        app.push_component_log("FlashTest", msg, LogLevel::Warn);
                                    }
                                }
                            }
                            cx.notify();
                            return false;
                        }
                        cx.notify();
                        true
                    })
                    .unwrap_or(false);
                if !keep {
                    break;
                }
            }
        })
        .detach();
    }

    pub fn run_benchmark(&mut self, cx: &mut Context<Self>) {
        if self.tool_busy {
            return;
        }
        let Some(vol) = self.tool_volume.clone() else {
            self.tool_status = Some("Select a drive on the left to benchmark.".into());
            cx.notify();
            return;
        };
        let bytes = self.benchmark_size.bytes();
        if let Some(free) = self
            .volumes
            .iter()
            .find(|v| v.path == vol)
            .and_then(|v| v.free_bytes)
            && free < bytes.saturating_add(64 * 1024 * 1024)
        {
            self.tool_status = Some(format!(
                "Not enough free space on {} (need {}, available {}). Pick a smaller test size.",
                vol.display(),
                format_bytes(bytes),
                format_bytes(free)
            ));
            cx.notify();
            return;
        }
        let cancel = Arc::new(AtomicBool::new(false));
        self.tool_cancel = Some(cancel.clone());
        self.tool_busy = true;
        self.tool_progress = 0.0;
        self.tool_speed_history.clear();
        self.tool_status = Some(format!("Benchmarking {}...", vol.display()));
        cx.notify();

        let (prog_tx, prog_rx) = std::sync::mpsc::channel();
        let (done_tx, done_rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let res = run_drive_benchmark(&vol, bytes, &cancel, |p| {
                let _ = prog_tx.send(p);
            });
            let _ = done_tx.send(res);
        });

        cx.spawn(async move |this, cx| {
            loop {
                smol::Timer::after(Duration::from_millis(60)).await;
                let mut latest = None;
                while let Ok(p) = prog_rx.try_recv() {
                    latest = Some(p);
                }
                let finished = done_rx.try_recv().ok();
                let keep = this
                    .update(cx, |app, cx| {
                        if let Some(p) = latest {
                            app.tool_speed_history.push_bps(p.live_bps);
                            app.tool_progress = p.overall_fraction;
                            app.tool_status = Some(format!(
                                "{}: {} ({:.0}%)",
                                p.stage.label(),
                                format_speed(p.live_bps),
                                p.overall_fraction * 100.0
                            ));
                        }
                        if let Some(res) = finished {
                            app.tool_busy = false;
                            app.tool_cancel = None;
                            match res {
                                Ok(m) => {
                                    app.tool_progress = 1.0;
                                    let mode_tag = if m.direct_io {
                                        "Direct I/O"
                                    } else {
                                        "Buffered"
                                    };
                                    let msg = format!(
                                        "Benchmark done in {:.1}s ({mode_tag}) — SEQ1M Read {:.1} / Write {:.1} MB/s • RND4K {:.0}/{:.0} IOPS",
                                        m.elapsed_secs,
                                        m.seq1m_read_mbps,
                                        m.seq1m_write_mbps,
                                        m.rnd4k_read_iops,
                                        m.rnd4k_write_iops,
                                    );
                                    app.last_benchmark = Some(m);
                                    app.tool_status = Some(msg.clone());
                                    app.status_banner = Some(msg.clone());
                                    app.push_log(msg, LogLevel::Success);
                                }
                                Err(e) => {
                                    let msg = format!("Benchmark error: {e}");
                                    app.tool_status = Some(msg.clone());
                                    if !matches!(e, macrocopy_core::MacrocopyError::Cancelled) {
                                        app.report_internal_error(
                                            DiagnosticReportKind::ToolError,
                                            "Benchmark",
                                            "Drive benchmark failed",
                                            msg,
                                            true,
                                            cx,
                                        );
                                    } else {
                                        app.push_component_log("Benchmark", msg, LogLevel::Warn);
                                    }
                                }
                            }
                            cx.notify();
                            return false;
                        }
                        cx.notify();
                        true
                    })
                    .unwrap_or(false);
                if !keep {
                    break;
                }
            }
        })
        .detach();
    }

    pub fn add_selected_for_delete(&mut self, cx: &mut Context<Self>) {
        let picks: Vec<PathBuf> = if self.browser_selected.is_empty() {
            vec![self.browser_dir.clone()]
        } else {
            self.browser_selected.iter().cloned().collect()
        };
        for p in picks {
            if !self.fast_delete_targets.contains(&p) {
                self.fast_delete_targets.push(p);
            }
        }
        self.browser_selected.clear();
        self.fast_delete_armed = false;
        cx.notify();
    }

    pub fn handle_format_label_key(
        &mut self,
        event: &KeyDownEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let ks = &event.keystroke;
        let ctrl_or_cmd = ks.modifiers.control || ks.modifiers.platform;
        match ks.key.as_str() {
            "backspace" => {
                if ctrl_or_cmd {
                    self.format_label.clear();
                } else {
                    self.format_label.pop();
                }
                cx.notify();
                return;
            }
            "a" if ctrl_or_cmd => {
                self.format_label.clear();
                cx.notify();
                return;
            }
            _ => {}
        }
        let max_len = if self.format_fs == FilesystemType::Fat32 {
            11
        } else {
            32
        };
        if !ctrl_or_cmd
            && !ks.modifiers.alt
            && self.format_label.len() < max_len
            && let Some(ch) = &ks.key_char
        {
            for c in ch.chars() {
                if self.format_label.len() >= max_len {
                    break;
                }
                if c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | ' ') {
                    self.format_label
                        .push(if self.format_fs == FilesystemType::Fat32 {
                            c.to_ascii_uppercase()
                        } else {
                            c
                        });
                }
            }
            cx.notify();
        }
    }

    pub fn close_source_picker(&mut self, cx: &mut Context<Self>) {
        if !self.show_source_picker || self.closing_source_picker {
            return;
        }
        self.closing_source_picker = true;
        let seq = self.modal_seq;
        cx.notify();
        cx.spawn(async move |this, cx| {
            smol::Timer::after(Duration::from_millis(145)).await;
            let _ = this.update(cx, |app, cx| {
                if app.closing_source_picker && app.modal_seq == seq {
                    app.show_source_picker = false;
                    app.closing_source_picker = false;
                    app.browser_selected.clear();
                    cx.notify();
                }
            });
        })
        .detach();
    }

    // --- Target Folder Picker Popup (with inline New Folder creation) ---

    pub fn open_target_picker(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.refresh_browser();
        self.modal_seq = self.modal_seq.wrapping_add(1);
        self.target_picker_input = self.destination.display().to_string();
        self.target_picker_error = None;
        self.creating_new_folder = false;
        self.new_folder_name.clear();
        self.show_target_picker = true;
        self.closing_target_picker = false;
        self.show_source_picker = false;
        self.closing_source_picker = false;
        self.show_global_settings = false;
        self.closing_global_settings = false;
        self.show_about = false;
        self.closing_about = false;
        window.focus(&self.target_picker_focus, cx);
        cx.notify();
    }

    pub fn close_target_picker(&mut self, cx: &mut Context<Self>) {
        if !self.show_target_picker || self.closing_target_picker {
            return;
        }
        self.closing_target_picker = true;
        let seq = self.modal_seq;
        cx.notify();
        cx.spawn(async move |this, cx| {
            smol::Timer::after(Duration::from_millis(145)).await;
            let _ = this.update(cx, |app, cx| {
                if app.closing_target_picker && app.modal_seq == seq {
                    app.show_target_picker = false;
                    app.closing_target_picker = false;
                    app.creating_new_folder = false;
                    app.new_folder_name.clear();
                    app.target_picker_error = None;
                    cx.notify();
                }
            });
        })
        .detach();
    }

    pub fn start_new_folder_prompt(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.creating_new_folder = true;
        self.new_folder_name.clear();
        self.target_picker_error = None;
        window.focus(&self.target_picker_focus, cx);
        cx.notify();
    }

    pub fn confirm_new_folder(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let name = self.new_folder_name.trim();
        if name.is_empty() {
            self.creating_new_folder = false;
            cx.notify();
            return;
        }
        let parent_str = self.target_picker_input.trim().trim_matches('"');
        let parent = if parent_str.is_empty() {
            self.destination.clone()
        } else {
            PathBuf::from(parent_str)
        };
        let new_dir = parent.join(name);
        match std::fs::create_dir_all(&new_dir) {
            Ok(()) => {
                self.creating_new_folder = false;
                self.new_folder_name.clear();
                self.target_picker_input = new_dir.display().to_string();
                self.target_picker_error = None;
                self.expanded_dirs.insert(parent);
                self.refresh_browser();
                window.focus(&self.target_picker_focus, cx);
            }
            Err(e) => {
                self.target_picker_error = Some(format!("Cannot create folder: {e}"));
            }
        }
        cx.notify();
    }

    pub fn confirm_target_picker(&mut self, cx: &mut Context<Self>) {
        let trimmed = self.target_picker_input.trim().trim_matches('"');
        if trimmed.is_empty() {
            self.target_picker_error = Some("Please enter or choose a target folder.".to_string());
            cx.notify();
            return;
        }
        let path = PathBuf::from(trimmed);
        if path.is_file() {
            self.target_picker_error =
                Some("Path points to an existing file, not a folder.".to_string());
            cx.notify();
            return;
        }
        if !path.exists()
            && let Err(e) = std::fs::create_dir_all(&path)
        {
            self.target_picker_error = Some(format!("Cannot create folder: {e}"));
            cx.notify();
            return;
        }
        self.show_target_picker = false;
        self.creating_new_folder = false;
        self.target_picker_error = None;
        self.set_destination(path, cx);
    }

    pub fn handle_target_picker_key(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let ks = &event.keystroke;
        let ctrl_or_cmd = ks.modifiers.control || ks.modifiers.platform;

        if self.creating_new_folder {
            match ks.key.as_str() {
                "escape" => {
                    self.creating_new_folder = false;
                    self.new_folder_name.clear();
                    cx.notify();
                    return;
                }
                "enter" => {
                    self.confirm_new_folder(window, cx);
                    return;
                }
                "backspace" => {
                    self.new_folder_name.pop();
                    cx.notify();
                    return;
                }
                _ => {}
            }
            if !ctrl_or_cmd
                && !ks.modifiers.alt
                && let Some(ch) = &ks.key_char
            {
                let clean: String = ch
                    .chars()
                    .filter(|c| {
                        !c.is_control()
                            && !matches!(c, '\\' | '/' | ':' | '*' | '?' | '"' | '<' | '>' | '|')
                    })
                    .collect();
                if !clean.is_empty() {
                    self.new_folder_name.push_str(&clean);
                    cx.notify();
                }
            }
            return;
        }

        match ks.key.as_str() {
            "escape" => {
                self.close_target_picker(cx);
                return;
            }
            "enter" => {
                self.confirm_target_picker(cx);
                return;
            }
            "backspace" => {
                if ctrl_or_cmd {
                    self.target_picker_input.clear();
                } else {
                    self.target_picker_input.pop();
                }
                self.target_picker_error = None;
                cx.notify();
                return;
            }
            "v" if ctrl_or_cmd => {
                if let Some(clip) = cx.read_from_clipboard().and_then(|item| item.text()) {
                    let clean = clip.trim().replace(['\r', '\n'], "");
                    self.target_picker_input.push_str(&clean);
                    self.target_picker_error = None;
                    cx.notify();
                }
                return;
            }
            "a" | "l" if ctrl_or_cmd => {
                self.target_picker_input.clear();
                self.target_picker_error = None;
                cx.notify();
                return;
            }
            _ => {}
        }

        if !ctrl_or_cmd
            && !ks.modifiers.alt
            && let Some(ch) = &ks.key_char
        {
            let printable: String = ch.chars().filter(|c| !c.is_control()).collect();
            if !printable.is_empty() {
                self.target_picker_input.push_str(&printable);
                self.target_picker_error = None;
                cx.notify();
            }
        }
    }

    pub fn replan_current_queue(&mut self) {
        if !self.is_active_job_running() {
            replan_items(
                &mut self.queue,
                &self.destination,
                self.options.mode,
                self.options.conflict_policy,
            );
            self.save_active_job_state();
        }
    }

    pub fn set_destination(&mut self, dest: PathBuf, cx: &mut Context<Self>) {
        if !dest.is_dir() {
            return;
        }
        self.destination = dest.clone();
        self.config.record_destination(&dest);
        self.replan_current_queue();
        let msg = format!("Target set to {}", dest.display());
        self.status_banner = Some(msg.clone());
        self.push_log(msg, LogLevel::Info);
        self.persist_config();
        cx.notify();
    }

    pub fn add_selected_from_browser(&mut self, cx: &mut Context<Self>) {
        let sources: Vec<PathBuf> = if self.browser_selected.is_empty() {
            vec![self.browser_dir.clone()]
        } else {
            self.browser_selected.iter().cloned().collect()
        };
        self.add_paths_to_queue(sources, cx);
        self.browser_selected.clear();
    }

    pub fn add_paths_to_queue(&mut self, sources: Vec<PathBuf>, cx: &mut Context<Self>) {
        if sources.is_empty() {
            return;
        }
        let cancel = AtomicBool::new(false);
        match scan_and_plan(
            &sources,
            &self.destination,
            self.options.mode,
            self.options.conflict_policy,
            &cancel,
        ) {
            Ok(mut new_items) => {
                let existing_sources: HashSet<PathBuf> =
                    self.queue.iter().map(|i| i.source.clone()).collect();
                let mut added = 0usize;
                for item in &mut new_items {
                    if existing_sources.contains(&item.source) {
                        continue;
                    }
                    item.id = self.next_item_id;
                    self.next_item_id += 1;
                    self.queue.push(item.clone());
                    if !item.is_dir {
                        added += 1;
                    }
                }
                self.save_active_job_state();
                let plan = summarize_plan(&self.queue);
                let msg = format!(
                    "Queued +{added} file(s) • {} enabled ({})",
                    plan.enabled_files,
                    format_bytes(plan.enabled_bytes)
                );
                self.status_banner = Some(msg.clone());
                self.push_log(msg, LogLevel::Info);
                self.active_tab = MainTab::FileList;
            }
            Err(e) => {
                let msg = format!("Scan failed: {e}");
                self.status_banner = Some(msg.clone());
                self.push_log(msg, LogLevel::Error);
            }
        }
        cx.notify();
    }

    pub fn set_mode(&mut self, mode: TransferMode, cx: &mut Context<Self>) {
        if self.is_active_job_running() {
            return;
        }
        self.options.mode = mode;
        self.replan_current_queue();
        self.persist_config();
        cx.notify();
    }

    pub fn cycle_conflict_policy(&mut self, cx: &mut Context<Self>) {
        if self.is_active_job_running() {
            return;
        }
        let all = ConflictPolicy::all();
        let idx = all
            .iter()
            .position(|&p| p == self.options.conflict_policy)
            .unwrap_or(0);
        self.options.conflict_policy = all[(idx + 1) % all.len()];
        self.replan_current_queue();
        self.persist_config();
        cx.notify();
    }

    pub fn cycle_hash_algo(&mut self, cx: &mut Context<Self>) {
        if self.is_active_job_running() {
            return;
        }
        let all = HashAlgorithm::all();
        let idx = all
            .iter()
            .position(|&a| a == self.options.hash_algorithm)
            .unwrap_or(0);
        self.options.hash_algorithm = all[(idx + 1) % all.len()];
        self.save_active_job_state();
        self.persist_config();
        cx.notify();
    }

    pub fn toggle_queue_item(&mut self, id: u64, cx: &mut Context<Self>) {
        let active_id = self.active_job_id();
        let mut updated_enabled = None;
        if let Some(item) = self.queue.iter_mut().find(|i| i.id == id) {
            if matches!(
                item.status,
                ItemStatus::Copying { .. } | ItemStatus::Verifying { .. }
            ) {
                return;
            }
            item.enabled = !item.enabled;
            updated_enabled = Some(item.enabled);
        }
        if let (Some(enabled), Some(handle)) =
            (updated_enabled, self.active_handles.get(&active_id))
        {
            handle.set_item_enabled(id, enabled);
        }
        self.save_active_job_state();
        cx.notify();
    }

    pub fn set_all_queue_enabled(&mut self, enabled: bool, cx: &mut Context<Self>) {
        let active_id = self.active_job_id();
        for item in &mut self.queue {
            if !item.status.is_terminal() && !matches!(item.status, ItemStatus::Copying { .. }) {
                item.enabled = enabled;
                if let Some(handle) = self.active_handles.get(&active_id) {
                    handle.set_item_enabled(item.id, enabled);
                }
            }
        }
        self.save_active_job_state();
        cx.notify();
    }

    pub fn remove_queue_item(&mut self, id: u64, cx: &mut Context<Self>) {
        if self.is_active_job_running() {
            return;
        }
        self.queue.retain(|i| i.id != id);
        self.save_active_job_state();
        cx.notify();
    }

    pub fn clear_queue(&mut self, cx: &mut Context<Self>) {
        if self.is_active_job_running() {
            return;
        }
        self.queue.clear();
        self.last_summary = None;
        let aid = self.active_job_id();
        if let Some(j) = self.jobs.iter_mut().find(|j| j.id == aid) {
            j.phase = TransferPhase::Idle;
            j.queued_to_run = false;
        }
        if self.active_handles.is_empty() {
            self.telemetry = TelemetrySnapshot::default();
            self.speed_history.clear();
            update_taskbar_progress(TaskbarState::None, 0, 0);
        }
        self.save_active_job_state();
        self.status_banner = Some("Queue cleared.".to_string());
        cx.notify();
    }

    fn ensure_engine_poller(&mut self, cx: &mut Context<Self>) {
        if self.engine_poller_running {
            return;
        }
        self.engine_poller_running = true;
        cx.spawn(async move |this, cx| {
            loop {
                smol::Timer::after(Duration::from_millis(33)).await;
                let keep_going = this
                    .update(cx, |app, cx| app.poll_engine_events(cx))
                    .unwrap_or(false);
                if !keep_going {
                    break;
                }
            }
        })
        .detach();
    }

    /// Launches a specific job ID immediately (used by sequential scheduler or user-approved separate-drive parallel).
    pub fn launch_job_by_id(
        &mut self,
        job_id: u64,
        subset_items: Option<Vec<QueueItem>>,
        cx: &mut Context<Self>,
    ) {
        self.save_active_job_state();
        if self.active_handles.contains_key(&job_id) {
            return;
        }
        let active_id = self.active_job_id();

        let Some(job) = self.jobs.iter_mut().find(|j| j.id == job_id) else {
            return;
        };

        let items_to_run = if let Some(subset) = subset_items {
            subset
        } else {
            for item in &mut job.queue {
                if item.enabled {
                    item.status = ItemStatus::Pending;
                } else {
                    item.status = ItemStatus::Excluded;
                }
            }
            job.queue.clone()
        };

        if !items_to_run.iter().any(|i| !i.is_dir && i.enabled) {
            return;
        }

        job.phase = TransferPhase::Running;
        job.queued_to_run = false;
        job.last_summary = None;
        let opts = job.options.clone();
        let dest_display = job.destination.display().to_string();
        let job_queue_snapshot = job.queue.clone();
        let file_count = items_to_run
            .iter()
            .filter(|i| !i.is_dir && i.enabled)
            .count();

        if job_id == active_id {
            self.queue = job_queue_snapshot;
            self.last_summary = None;
            self.speed_history.clear();
            self.telemetry = TelemetrySnapshot {
                phase: TransferPhase::Running,
                ..TelemetrySnapshot::default()
            };
        }

        self.post_action_countdown = None;
        self.show_inline_graph = true;

        let start_msg = format!(
            "Started {} ({file_count} item(s)) → {} [{}]",
            opts.mode.label(),
            dest_display,
            opts.hash_algorithm.short_label(),
        );
        self.status_banner = Some(start_msg.clone());
        self.push_log(start_msg, LogLevel::Info);

        let handle = start_transfer(items_to_run, opts);
        self.active_handles.insert(job_id, handle);
        self.job_telemetries.insert(
            job_id,
            TelemetrySnapshot {
                phase: TransferPhase::Running,
                ..TelemetrySnapshot::default()
            },
        );
        self.job_speed_histories
            .insert(job_id, SpeedHistory::new(80));
        self.persist_history();
        update_taskbar_progress(TaskbarState::Normal, 0, 100);
        self.ensure_engine_poller(cx);
        cx.notify();
    }

    /// Marks a job as queued to run sequentially as soon as the current active transfer completes.
    pub fn enqueue_job_by_id(&mut self, job_id: u64, cx: &mut Context<Self>) {
        self.save_active_job_state();
        if let Some(job) = self.jobs.iter_mut().find(|j| j.id == job_id) {
            if !job.queue.iter().any(|i| !i.is_dir && i.enabled) {
                self.status_banner =
                    Some("No files queued — click Source or drag & drop files first.".to_string());
                cx.notify();
                return;
            }
            job.queued_to_run = true;
            job.phase = TransferPhase::Queued;
            let lbl = job.created_label.clone();
            if job_id == self.active_job_id() {
                self.telemetry.phase = TransferPhase::Queued;
            }
            let msg = format!(
                "Queued \"{lbl}\" — will start automatically when current transfer finishes."
            );
            self.status_banner = Some(msg.clone());
            self.push_log(msg, LogLevel::Info);
        }
        self.persist_history();
        cx.notify();
    }

    /// Smart start entry-point:
    /// - If idle: launches immediately.
    /// - If another job is running on the SAME drive: automatically enqueues sequentially.
    /// - If another job is running on a DIFFERENT HDD/SSD: prompts user (defaulting to sequential, warning parallel is not recommended).
    pub fn request_start_job_by_id(&mut self, job_id: u64, cx: &mut Context<Self>) {
        self.save_active_job_state();

        if let Some(handle) = self.active_handles.get(&job_id) {
            if handle.is_paused() {
                self.toggle_pause_job(job_id, cx);
            }
            return;
        }

        let Some(target_job) = self.jobs.iter().find(|j| j.id == job_id).cloned() else {
            return;
        };
        if !target_job.queue.iter().any(|i| !i.is_dir && i.enabled) {
            self.status_banner =
                Some("No files queued — click Source or drag & drop files here.".to_string());
            cx.notify();
            return;
        }

        if self.active_handles.is_empty() {
            self.master_queue_paused = false;
            self.launch_job_by_id(job_id, None, cx);
            return;
        }

        let target_vol = target_volume_key(&target_job.destination);
        let running_vols: Vec<String> = self
            .active_handles
            .keys()
            .filter_map(|rid| self.jobs.iter().find(|j| j.id == *rid))
            .map(|j| target_volume_key(&j.destination))
            .collect();

        if running_vols.iter().any(|v| v == &target_vol) {
            // Same drive: never run in parallel — enqueue automatically!
            self.enqueue_job_by_id(job_id, cx);
        } else {
            // Different HDD/SSD: ask user whether to run in parallel (not recommended) or enqueue sequentially
            let active_drive = running_vols
                .first()
                .cloned()
                .unwrap_or_else(|| "Active Drive".to_string());
            self.modal_seq = self.modal_seq.wrapping_add(1);
            self.pending_parallel_prompt = Some(PendingParallelPrompt {
                job_id,
                job_label: target_job.created_label,
                active_drive,
                target_drive: target_vol,
            });
            cx.notify();
        }
    }

    pub fn resolve_parallel_prompt(&mut self, run_parallel: bool, cx: &mut Context<Self>) {
        let Some(prompt) = self.pending_parallel_prompt.take() else {
            return;
        };
        if run_parallel {
            self.launch_job_by_id(prompt.job_id, None, cx);
        } else {
            self.enqueue_job_by_id(prompt.job_id, cx);
        }
    }

    pub fn start_full_queue(&mut self, cx: &mut Context<Self>) {
        let aid = self.active_job_id();
        self.request_start_job_by_id(aid, cx);
    }

    /// Per-queue Play / Pause / Unqueue control displayed directly on each sidebar row.
    pub fn toggle_job_play_pause(&mut self, job_id: u64, cx: &mut Context<Self>) {
        if self.is_job_running(job_id) {
            self.toggle_pause_job(job_id, cx);
            return;
        }
        if let Some(job) = self.jobs.iter_mut().find(|j| j.id == job_id)
            && job.queued_to_run
        {
            job.queued_to_run = false;
            job.phase = TransferPhase::Paused;
            if job_id == self.active_job_id() {
                self.telemetry.phase = TransferPhase::Paused;
            }
            self.persist_history();
            self.status_banner = Some(format!("Paused queued job #{job_id}."));
            cx.notify();
            return;
        }
        self.request_start_job_by_id(job_id, cx);
    }

    /// Master Queue Play: resumes all paused transfers & automatically queues/runs all pending jobs sequentially.
    pub fn master_play_all(&mut self, cx: &mut Context<Self>) {
        self.save_active_job_state();
        self.master_queue_paused = false;

        // Resume any currently paused running jobs
        let running_ids: Vec<u64> = self.active_handles.keys().copied().collect();
        for rid in &running_ids {
            if let Some(h) = self.active_handles.get(rid)
                && h.is_paused()
            {
                h.resume();
                if let Some(tel) = self.job_telemetries.get_mut(rid) {
                    tel.phase = TransferPhase::Running;
                }
                if let Some(j) = self.jobs.iter_mut().find(|j| j.id == *rid) {
                    j.phase = TransferPhase::Running;
                }
            }
        }

        // Line up any Idle/Paused jobs with enabled files so they run sequentially automatically
        for job in &mut self.jobs {
            if !running_ids.contains(&job.id)
                && matches!(job.phase, TransferPhase::Idle | TransferPhase::Paused)
                && job.queue.iter().any(|i| !i.is_dir && i.enabled)
            {
                job.queued_to_run = true;
                job.phase = TransferPhase::Queued;
            }
        }
        self.persist_history();

        if self.active_handles.is_empty() {
            self.advance_next_queued_job(cx);
        } else {
            self.status_banner = Some("Master queue processing active.".to_string());
            cx.notify();
        }
    }

    /// Master Queue Pause: pauses all active transfers and holds queued jobs until resumed.
    pub fn master_pause_all(&mut self, cx: &mut Context<Self>) {
        self.master_queue_paused = true;
        for (rid, handle) in &self.active_handles {
            if !handle.is_paused() {
                handle.pause();
            }
            if let Some(tel) = self.job_telemetries.get_mut(rid) {
                tel.phase = TransferPhase::Paused;
            }
            if let Some(j) = self.jobs.iter_mut().find(|j| j.id == *rid) {
                j.phase = TransferPhase::Paused;
            }
        }
        if self.is_active_job_running() {
            self.telemetry.phase = TransferPhase::Paused;
        }
        update_taskbar_progress(
            TaskbarState::Paused,
            self.telemetry.bytes_done,
            self.telemetry.bytes_total.max(1),
        );
        self.status_banner = Some("All queue processing paused.".to_string());
        self.push_log("Master queue paused.", LogLevel::Warn);
        cx.notify();
    }

    fn advance_next_queued_job(&mut self, cx: &mut Context<Self>) {
        if self.master_queue_paused || !self.active_handles.is_empty() {
            return;
        }
        let next_id = self
            .jobs
            .iter()
            .find(|j| {
                (j.queued_to_run || j.phase == TransferPhase::Queued)
                    && j.queue.iter().any(|i| !i.is_dir && i.enabled)
            })
            .map(|j| j.id);
        if let Some(nid) = next_id {
            self.launch_job_by_id(nid, None, cx);
        }
    }

    pub fn retry_failed_items(&mut self, target_id: Option<u64>, cx: &mut Context<Self>) {
        let aid = self.active_job_id();
        if self.is_job_running(aid) {
            return;
        }
        let mut to_retry = Vec::new();
        for item in &mut self.queue {
            let matches_target = target_id.map(|t| t == item.id).unwrap_or(true);
            if matches_target && matches!(item.status, ItemStatus::Failed { .. }) {
                item.enabled = true;
                item.status = ItemStatus::Pending;
                to_retry.push(item.clone());
            }
        }
        if to_retry.is_empty() {
            return;
        }
        self.save_active_job_state();
        self.launch_job_by_id(aid, Some(to_retry), cx);
    }

    pub fn toggle_pause_job(&mut self, job_id: u64, cx: &mut Context<Self>) {
        if let Some(handle) = self.active_handles.get(&job_id) {
            let now_paused = if handle.is_paused() {
                handle.resume();
                false
            } else {
                handle.pause();
                true
            };
            let new_phase = if now_paused {
                TransferPhase::Paused
            } else {
                TransferPhase::Running
            };
            if let Some(tel) = self.job_telemetries.get_mut(&job_id) {
                tel.phase = new_phase;
            }
            if let Some(j) = self.jobs.iter_mut().find(|j| j.id == job_id) {
                j.phase = new_phase;
            }
            if job_id == self.active_job_id() {
                self.telemetry.phase = new_phase;
            }
            self.push_log(
                if now_paused {
                    format!("Transfer #{job_id} paused.")
                } else {
                    format!("Transfer #{job_id} resumed.")
                },
                if now_paused {
                    LogLevel::Warn
                } else {
                    LogLevel::Info
                },
            );
            update_taskbar_progress(
                if now_paused {
                    TaskbarState::Paused
                } else {
                    TaskbarState::Normal
                },
                self.telemetry.bytes_done,
                self.telemetry.bytes_total.max(1),
            );
            cx.notify();
        }
    }

    pub fn toggle_pause(&mut self, cx: &mut Context<Self>) {
        let aid = self.active_job_id();
        self.toggle_pause_job(aid, cx);
    }

    pub fn cancel_job(&mut self, job_id: u64, cx: &mut Context<Self>) {
        if let Some(handle) = self.active_handles.get(&job_id) {
            handle.cancel();
            if self
                .pending_conflict
                .as_ref()
                .is_some_and(|c| c.job_id == job_id)
            {
                self.pending_conflict = None;
            }
            self.status_banner = Some(format!("Cancelling Transfer #{job_id}..."));
            self.push_log(
                format!("Transfer #{job_id} cancellation requested."),
                LogLevel::Warn,
            );
            cx.notify();
        }
    }

    pub fn cancel_transfer(&mut self, cx: &mut Context<Self>) {
        let aid = self.active_job_id();
        self.cancel_job(aid, cx);
    }

    pub fn resolve_active_conflict(&mut self, decision: ConflictDecision, cx: &mut Context<Self>) {
        if let Some(conflict) = self.pending_conflict.take()
            && let Some(handle) = self.active_handles.get(&conflict.job_id)
        {
            handle.resolve_conflict(conflict.item_id, decision, conflict.apply_to_all);
            cx.notify();
        }
    }

    fn poll_engine_events(&mut self, cx: &mut Context<Self>) -> bool {
        if self.active_handles.is_empty() {
            self.engine_poller_running = false;
            return false;
        }

        let job_ids: Vec<u64> = self.active_handles.keys().copied().collect();
        let active_id = self.active_job_id();
        let mut finished_jobs: Vec<(u64, TransferSummary)> = Vec::new();
        let mut any_event = false;

        for running_id in job_ids {
            let mut drained = Vec::new();
            if let Some(handle) = self.active_handles.get(&running_id) {
                while let Ok(ev) = handle.event_rx.try_recv() {
                    drained.push(ev);
                }
            }
            if drained.is_empty() {
                continue;
            }
            any_event = true;
            let is_viewing = running_id == active_id;

            for ev in drained {
                match ev {
                    TransferEvent::PhaseChanged(phase) => {
                        if let Some(tel) = self.job_telemetries.get_mut(&running_id) {
                            tel.phase = phase;
                        }
                        if is_viewing {
                            self.telemetry.phase = phase;
                        }
                        if let Some(j) = self.jobs.iter_mut().find(|j| j.id == running_id) {
                            j.phase = phase;
                        }
                    }
                    TransferEvent::ItemUpdated {
                        id,
                        status,
                        destination,
                    } => {
                        let mut log_entry: Option<(String, LogLevel)> = None;
                        if let Some(j) = self.jobs.iter_mut().find(|j| j.id == running_id)
                            && let Some(item) = j.queue.iter_mut().find(|i| i.id == id)
                        {
                            if !item.is_dir {
                                match &status {
                                    ItemStatus::Done { hash, duration_ms } => {
                                        let h = hash
                                            .as_deref()
                                            .map(|s| format!(" [{}…]", &s[..s.len().min(8)]))
                                            .unwrap_or_default();
                                        log_entry = Some((
                                            format!(
                                                "OK: {}{} ({duration_ms}ms)",
                                                item.relative_path.display(),
                                                h
                                            ),
                                            LogLevel::Success,
                                        ));
                                    }
                                    ItemStatus::Skipped { reason } => {
                                        log_entry = Some((
                                            format!(
                                                "SKIP: {} — {reason}",
                                                item.relative_path.display()
                                            ),
                                            LogLevel::Warn,
                                        ));
                                    }
                                    ItemStatus::Failed { error, .. } => {
                                        log_entry = Some((
                                            format!(
                                                "ERR: {} — {error}",
                                                item.relative_path.display()
                                            ),
                                            LogLevel::Error,
                                        ));
                                    }
                                    _ => {}
                                }
                            }
                            item.status = status.clone();
                            if let Some(dest) = destination.clone() {
                                item.destination = dest;
                            }
                        }

                        if is_viewing && let Some(item) = self.queue.iter_mut().find(|i| i.id == id)
                        {
                            item.status = status;
                            if let Some(dest) = destination {
                                item.destination = dest;
                            }
                        }

                        if let Some((msg, lvl)) = log_entry {
                            self.push_log(msg, lvl);
                        }
                    }
                    TransferEvent::ConflictEncountered {
                        id,
                        source,
                        destination,
                        source_size,
                        dest_size,
                        ..
                    } => {
                        self.pending_conflict = Some(PendingConflict {
                            job_id: running_id,
                            item_id: id,
                            source,
                            destination,
                            source_size,
                            dest_size,
                            apply_to_all: false,
                        });
                        update_taskbar_progress(
                            TaskbarState::Paused,
                            self.telemetry.bytes_done,
                            self.telemetry.bytes_total.max(1),
                        );
                    }
                    TransferEvent::Telemetry(snap) => {
                        self.job_speed_histories
                            .entry(running_id)
                            .or_insert_with(|| SpeedHistory::new(80))
                            .push_bps(snap.current_speed_bps);
                        self.job_telemetries.insert(running_id, snap.clone());
                        if is_viewing {
                            self.speed_history.push_bps(snap.current_speed_bps);
                            self.telemetry = snap.clone();
                        }
                        let tb_state = match snap.phase {
                            TransferPhase::Paused | TransferPhase::AwaitingConflict => {
                                TaskbarState::Paused
                            }
                            TransferPhase::CompletedWithErrors => TaskbarState::Error,
                            TransferPhase::Running | TransferPhase::Verifying => {
                                TaskbarState::Normal
                            }
                            _ => TaskbarState::None,
                        };
                        update_taskbar_progress(tb_state, snap.bytes_done, snap.bytes_total.max(1));
                    }
                    TransferEvent::Finished(summary) => {
                        finished_jobs.push((running_id, summary));
                    }
                }
            }
        }

        let mut trigger_post_action = false;
        for (fid, summary) in finished_jobs {
            self.active_handles.remove(&fid);
            if self
                .pending_conflict
                .as_ref()
                .is_some_and(|c| c.job_id == fid)
            {
                self.pending_conflict = None;
            }
            let had_errors = summary.files_failed > 0;
            let cancelled = summary.cancelled;
            let final_phase = if cancelled {
                TransferPhase::Cancelled
            } else if had_errors {
                TransferPhase::CompletedWithErrors
            } else {
                TransferPhase::Completed
            };

            if let Some(j) = self.jobs.iter_mut().find(|j| j.id == fid) {
                j.phase = final_phase;
                j.queued_to_run = false;
                j.last_summary = Some(summary.clone());
                if fid == active_id {
                    j.queue = self.queue.clone();
                    self.last_summary = Some(summary.clone());
                    self.telemetry.phase = final_phase;
                }
            }

            let msg = if cancelled {
                format!("Transfer #{fid} cancelled.")
            } else if had_errors {
                format!(
                    "Transfer #{fid} completed with {} error(s) — {} copied, {} skipped.",
                    summary.files_failed, summary.files_copied, summary.files_skipped
                )
            } else {
                format!(
                    "Transfer #{fid} done — {} copied, {} skipped in {:.1}s.",
                    summary.files_copied, summary.files_skipped, summary.elapsed_secs
                )
            };
            self.status_banner = Some(msg.clone());
            self.push_log(
                msg,
                if had_errors {
                    LogLevel::Error
                } else if cancelled {
                    LogLevel::Warn
                } else {
                    LogLevel::Success
                },
            );

            self.persist_history();

            if !cancelled && !had_errors {
                trigger_post_action = true;
            }
        }

        // Auto-start the next sequentially queued job when the active drive finishes!
        if self.active_handles.is_empty() && !self.master_queue_paused {
            self.advance_next_queued_job(cx);
        }

        if self.active_handles.is_empty() {
            if self.queued_jobs_count() == 0 {
                let any_failed = self
                    .last_summary
                    .as_ref()
                    .is_some_and(|s| s.files_failed > 0);
                update_taskbar_progress(
                    if any_failed {
                        TaskbarState::Error
                    } else {
                        TaskbarState::None
                    },
                    if any_failed { 100 } else { 0 },
                    100,
                );
                if trigger_post_action {
                    self.trigger_post_copy_action(cx);
                }
            }
            self.engine_poller_running = false;
            cx.notify();
            return false;
        }

        if any_event {
            cx.notify();
        }
        true
    }

    fn trigger_post_copy_action(&mut self, cx: &mut Context<Self>) {
        match self.options.post_copy_action {
            PostCopyAction::None => {}
            PostCopyAction::PlaySound => {
                execute_post_copy_action(PostCopyAction::PlaySound);
            }
            action @ (PostCopyAction::CloseApp
            | PostCopyAction::Sleep
            | PostCopyAction::Shutdown) => {
                self.post_action_countdown = Some((action, 10));
                cx.spawn(async move |this, cx| {
                    loop {
                        smol::Timer::after(Duration::from_secs(1)).await;
                        let continue_tick = this
                            .update(cx, |app, cx| {
                                let Some((act, remaining)) = app.post_action_countdown else {
                                    return false;
                                };
                                if remaining <= 1 {
                                    app.post_action_countdown = None;
                                    match act {
                                        PostCopyAction::CloseApp => cx.quit(),
                                        other => execute_post_copy_action(other),
                                    }
                                    cx.notify();
                                    return false;
                                }
                                app.post_action_countdown = Some((act, remaining - 1));
                                cx.notify();
                                true
                            })
                            .unwrap_or(false);
                        if !continue_tick {
                            break;
                        }
                    }
                })
                .detach();
            }
        }
    }

    pub fn filtered_queue_indices(&self) -> Vec<usize> {
        self.queue
            .iter()
            .enumerate()
            .filter(|(_, item)| {
                if item.is_dir {
                    return false;
                }
                match self.queue_filter {
                    QueueFilter::All => true,
                    QueueFilter::Queued => matches!(
                        item.status,
                        ItemStatus::Pending
                            | ItemStatus::Copying { .. }
                            | ItemStatus::Verifying { .. }
                    ),
                    QueueFilter::Conflicts => {
                        matches!(item.planned_action, PlannedAction::Conflict)
                            || matches!(item.status, ItemStatus::Conflict { .. })
                    }
                    QueueFilter::Errors => matches!(item.status, ItemStatus::Failed { .. }),
                    QueueFilter::Skipped => {
                        matches!(
                            item.status,
                            ItemStatus::Skipped { .. } | ItemStatus::Excluded
                        ) || !item.enabled
                    }
                    QueueFilter::Done => matches!(item.status, ItemStatus::Done { .. }),
                }
            })
            .map(|(idx, _)| idx)
            .collect()
    }

    pub fn error_count(&self) -> usize {
        self.queue
            .iter()
            .filter(|i| !i.is_dir && matches!(i.status, ItemStatus::Failed { .. }))
            .count()
    }

    // --- Disk Tools runners (FastDelete, Formatter, FATSorter) ---

    pub fn run_fast_delete(&mut self, cx: &mut Context<Self>) {
        if self.tool_busy {
            return;
        }
        let targets = self.fast_delete_targets.clone();
        if targets.is_empty() {
            self.fast_delete_armed = false;
            cx.notify();
            return;
        }

        let threads = self.fast_delete_threads;
        self.fast_delete_armed = false;
        self.tool_busy = true;
        self.tool_status = Some(format!(
            "FastDelete running on {} target(s)...",
            targets.len()
        ));
        self.push_log(
            format!("FastDelete started on {} target(s).", targets.len()),
            LogLevel::Warn,
        );
        cx.notify();

        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let cancel = AtomicBool::new(false);
            let summary = fast_delete_paths(&targets, threads, &cancel, |_| {});
            let _ = tx.send(summary);
        });

        cx.spawn(async move |this, cx| {
            loop {
                smol::Timer::after(Duration::from_millis(50)).await;
                if let Ok(summary) = rx.try_recv() {
                    let _ = this.update(cx, |app, cx| {
                        app.tool_busy = false;
                        let rate = (summary.files_deleted + summary.dirs_deleted) as f64
                            / summary.elapsed_secs.max(0.001);
                        let msg = format!(
                            "FastDelete complete: {} file(s), {} folder(s) freed {} in {:.2}s ({:.0} items/s, {} error(s)).",
                            summary.files_deleted,
                            summary.dirs_deleted,
                            format_bytes(summary.bytes_freed),
                            summary.elapsed_secs,
                            rate,
                            summary.errors.len()
                        );
                        app.tool_status = Some(msg.clone());
                        app.status_banner = Some(msg.clone());
                        app.push_log(
                            msg,
                            if summary.errors.is_empty() {
                                LogLevel::Success
                            } else {
                                LogLevel::Error
                            },
                        );
                        app.fast_delete_targets.retain(|p| p.exists());
                        app.refresh_browser();
                        cx.notify();
                    });
                    break;
                }
            }
        })
        .detach();
    }

    pub fn run_format_volume(&mut self, cx: &mut Context<Self>) {
        if self.tool_busy {
            return;
        }
        let Some(vol) = self.tool_volume.clone() else {
            return;
        };
        let opts = FormatOptions {
            volume_path: vol.clone(),
            filesystem: self.format_fs,
            cluster_size: self.format_cluster,
            volume_label: self.format_label.clone(),
            quick_format: true,
        };
        self.format_armed = false;
        self.tool_busy = true;
        self.tool_status = Some(format!(
            "Formatting {} as {}...",
            vol.display(),
            opts.filesystem.label()
        ));
        self.push_log(
            format!(
                "Format started: {} ({})",
                vol.display(),
                opts.filesystem.label()
            ),
            LogLevel::Warn,
        );
        cx.notify();

        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let res = format_volume(&opts);
            let _ = tx.send(res);
        });

        cx.spawn(async move |this, cx| {
            loop {
                smol::Timer::after(Duration::from_millis(80)).await;
                if let Ok(res) = rx.try_recv() {
                    let _ = this.update(cx, |app, cx| {
                        app.tool_busy = false;
                        match res {
                            Ok(msg) => {
                                app.tool_status = Some(msg.clone());
                                app.status_banner = Some(msg.clone());
                                app.push_log(msg, LogLevel::Success);
                            }
                            Err(e) => {
                                let msg = format!("Format error: {e}");
                                app.tool_status = Some(msg.clone());
                                app.report_internal_error(
                                    DiagnosticReportKind::ToolError,
                                    "Formatter",
                                    "Volume format failed",
                                    msg,
                                    true,
                                    cx,
                                );
                            }
                        }
                        app.refresh_browser();
                        cx.notify();
                    });
                    break;
                }
            }
        })
        .detach();
    }

    pub fn run_fatsort(&mut self, dry_run: bool, cx: &mut Context<Self>) {
        if self.tool_busy {
            return;
        }
        let Some(vol) = self.tool_volume.clone() else {
            self.tool_status = Some("Select a non-system FAT32 volume first.".to_string());
            cx.notify();
            return;
        };
        let mut opts = self.fatsort_opts.clone();
        opts.dry_run = dry_run;

        self.tool_busy = true;
        self.tool_status = Some(format!(
            "{} FAT32 directory tables on {}...",
            if dry_run { "Scanning" } else { "Sorting" },
            vol.display()
        ));
        cx.notify();

        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let res = sort_fat32_volume(&vol, &opts);
            let _ = tx.send(res);
        });

        cx.spawn(async move |this, cx| {
            loop {
                smol::Timer::after(Duration::from_millis(60)).await;
                if let Ok(res) = rx.try_recv() {
                    let _ = this.update(cx, |app, cx| {
                        app.tool_busy = false;
                        match res {
                            Ok(report) => {
                                let prefix = if report.dry_run {
                                    "FATSorter Dry Run"
                                } else {
                                    "FATSorter Complete"
                                };
                                let msg = format!(
                                    "{prefix}: scanned {} dir(s), {} reordered, {} entries in {}ms.",
                                    report.directories_scanned,
                                    report.directories_reordered,
                                    report.entries_sorted,
                                    report.elapsed_ms
                                );
                                app.tool_status = Some(msg.clone());
                                app.status_banner = Some(msg.clone());
                                app.push_log(msg, LogLevel::Success);
                            }
                            Err(e) => {
                                let msg = format!("FATSorter error: {e}");
                                app.tool_status = Some(msg.clone());
                                app.report_internal_error(
                                    DiagnosticReportKind::ToolError,
                                    "FATSorter",
                                    "FAT32 directory sort failed",
                                    msg,
                                    true,
                                    cx,
                                );
                            }
                        }
                        cx.notify();
                    });
                    break;
                }
            }
        })
        .detach();
    }
}

impl Render for MacrocopyApp {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme();
        let tr = self.tr();

        // Vibrant Windows XP / 95-Inspired Gradient Titlebar
        let top_bar = div()
            .flex()
            .items_center()
            .justify_between()
            .w_full()
            .h(px(44.0))
            .pl(if cfg!(target_os = "macos") {
                px(76.0)
            } else {
                px(10.0)
            })
            .pr(if cfg!(target_os = "macos") {
                px(12.0)
            } else {
                px(0.0)
            })
            .bg(linear_gradient(
                90.0,
                linear_color_stop(theme.titlebar_start, 0.0),
                linear_color_stop(theme.titlebar_end, 1.0),
            ))
            .border_t_1()
            .border_color(rgba(0xffffff38))
            .border_b_1()
            .border_color(theme.titlebar_border)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2p5()
                    .child(
                        branding_img("app-icon-sm.png")
                            .w(px(26.0))
                            .h(px(26.0))
                            .flex_shrink_0(),
                    )
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::BOLD)
                            .text_color(theme.titlebar_text)
                            .child("Macrocopy"),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(theme.titlebar_muted)
                            .child(SharedString::from(format!("— {}", tr.slogan()))),
                    ),
            )
            // Draggable window titlebar spacer (supports Windows Aero Snap & double-click maximize!)
            .child(
                div()
                    .id("titlebar-drag-region")
                    .flex_1()
                    .h_full()
                    .window_control_area(WindowControlArea::Drag),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .h_full()
                    .gap_1p5()
                    .child(
                        div()
                            .id("open-global-settings-btn")
                            .flex()
                            .items_center()
                            .justify_center()
                            .w(px(36.0))
                            .h(px(34.0))
                            .rounded_md()
                            .cursor_pointer()
                            .bg(if self.show_global_settings {
                                theme.titlebar_hover
                            } else {
                                rgba(0x00000000)
                            })
                            .hover(|s| s.bg(theme.titlebar_hover))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.toggle_global_settings(cx);
                            }))
                            .child(icon_img("settings", 24.0)),
                    )
                    .child(
                        div()
                            .id("about-btn")
                            .flex()
                            .items_center()
                            .justify_center()
                            .w(px(36.0))
                            .h(px(34.0))
                            .rounded_md()
                            .cursor_pointer()
                            .bg(if self.show_about {
                                theme.titlebar_hover
                            } else {
                                rgba(0x00000000)
                            })
                            .hover(|s| s.bg(theme.titlebar_hover))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.toggle_about(cx);
                            }))
                            .child(icon_img("about", 24.0)),
                    )
                    .when(!cfg!(target_os = "macos"), |el| {
                        el.child(div().w(px(1.0)).h(px(20.0)).mx_1().bg(rgba(0xffffff38)))
                            .child(
                                div()
                                    .id("win-btn-min")
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .w(px(46.0))
                                    .h_full()
                                    .cursor_pointer()
                                    .window_control_area(WindowControlArea::Min)
                                    .text_sm()
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(theme.titlebar_text)
                                    .hover(|s| s.bg(theme.titlebar_hover))
                                    .on_click(|_, window, _| {
                                        window.minimize_window();
                                    })
                                    .child("─"),
                            )
                            .child(
                                div()
                                    .id("win-btn-max")
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .w(px(46.0))
                                    .h_full()
                                    .cursor_pointer()
                                    .window_control_area(WindowControlArea::Max)
                                    .text_sm()
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(theme.titlebar_text)
                                    .hover(|s| s.bg(theme.titlebar_hover))
                                    .on_click(|_, window, _| {
                                        window.zoom_window();
                                    })
                                    .child("□"),
                            )
                            .child(
                                div()
                                    .id("win-btn-close")
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .w(px(48.0))
                                    .h_full()
                                    .cursor_pointer()
                                    .window_control_area(WindowControlArea::Close)
                                    .text_base()
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(theme.titlebar_text)
                                    .hover(|s| {
                                        s.bg(theme.accent_red).text_color(theme.titlebar_text)
                                    })
                                    .on_click(|_, _, cx| {
                                        cx.quit();
                                    })
                                    .child("×"),
                            )
                    }),
            );

        // WinRAR / Early-2000s Big Square-Icon Workspace Toolbar (controls active workbench below)
        let active_section_desc = match self.active_section {
            AppSection::Transfer => "Copy • Move • One-Way Sync • Hash Verify",
            AppSection::FastDelete => "Multi-Threaded Parallel Shredder",
            AppSection::Checksums => "BLAKE3 • SHA-256 • xxHash3 • MD5 • CRC32 (SFV)",
            AppSection::Formatter => "GUIFormat FAT32 (>32 GB–2 TB) • exFAT • NTFS",
            AppSection::FatSorter => "Physical FAT32 Directory Table Sorter",
            AppSection::ImageFlasher => "Raw .img / .iso / .img.gz Flasher & Drive Backup",
            AppSection::FlashTest => "Counterfeit USB / MicroSD Capacity Tester",
            AppSection::Benchmark => "SEQ1M • SEQ128K • RND4K Read/Write Speed Test",
        };

        let section_bar = div()
            .flex()
            .items_center()
            .justify_between()
            .w_full()
            .h(px(76.0))
            .px_3()
            .bg(theme.toolbar_bg())
            .border_b_1()
            .border_color(theme.border)
            .child(
                div()
                    .flex()
                    .items_end()
                    .h_full()
                    .gap_1()
                    .pb_1()
                    .pt_1p5()
                    .children(AppSection::all().iter().enumerate().map(|(i, &sec)| {
                        let active = self.active_section == sec;
                        let show_sep = i == 3;
                        div()
                            .flex()
                            .items_center()
                            .h_full()
                            .gap_1()
                            .when(show_sep, |el| {
                                el.child(div().w(px(1.0)).h(px(44.0)).mx_1().bg(theme.border))
                            })
                            .child(
                                div()
                                    .id(("app-sec", i))
                                    .flex()
                                    .flex_col()
                                    .items_center()
                                    .justify_center()
                                    .min_w(px(86.0))
                                    .h_full()
                                    .px_2()
                                    .gap_1()
                                    .rounded_md()
                                    .cursor_pointer()
                                    .when(active, |el| {
                                        el.bg(theme.grad_active_pill())
                                            .border_1()
                                            .border_color(theme.accent_teal)
                                            .shadow_sm()
                                    })
                                    .when(!active, |el| {
                                        el.border_1().border_color(rgba(0x00000000)).hover(|s| {
                                            s.bg(theme.bg_hover)
                                                .border_color(theme.border)
                                                .text_color(theme.text_primary)
                                        })
                                    })
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        if this.active_section != sec {
                                            this.active_section = sec;
                                            this.section_seq = this.section_seq.wrapping_add(1);
                                            if matches!(
                                                sec,
                                                AppSection::Formatter
                                                    | AppSection::FatSorter
                                                    | AppSection::ImageFlasher
                                                    | AppSection::FlashTest
                                                    | AppSection::Benchmark
                                            ) {
                                                this.reload_volumes(cx);
                                            }
                                            cx.notify();
                                        }
                                    }))
                                    .child(icon_img(sec.icon(), 34.0))
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_weight(if active {
                                                FontWeight::BOLD
                                            } else {
                                                FontWeight::SEMIBOLD
                                            })
                                            .text_color(if active {
                                                theme.text_primary
                                            } else {
                                                theme.text_secondary
                                            })
                                            .whitespace_nowrap()
                                            .child(sec.label(tr)),
                                    ),
                            )
                    })),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .items_end()
                    .justify_center()
                    .pr_2()
                    .gap_0p5()
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::BOLD)
                            .text_color(theme.accent_teal)
                            .child(self.active_section.label(tr)),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(theme.text_muted)
                            .child(active_section_desc),
                    ),
            );

        let tab_bar = div()
            .flex()
            .items_center()
            .w_full()
            .h(px(40.0))
            .px_3()
            .gap_1p5()
            .bg(theme.bg_panel)
            .border_b_1()
            .border_color(theme.border)
            .children(MainTab::all().iter().enumerate().map(|(i, &tab)| {
                let active = self.active_tab == tab;
                div()
                    .id(("main-tab", i))
                    .flex()
                    .items_center()
                    .h(px(32.0))
                    .px_3p5()
                    .rounded_md()
                    .cursor_pointer()
                    .when(active, |el| {
                        el.bg(theme.grad_active_pill())
                            .border_1()
                            .border_color(theme.accent_teal)
                    })
                    .when(!active, |el| {
                        el.border_1()
                            .border_color(rgba(0x00000000))
                            .hover(|s| s.bg(theme.bg_hover).text_color(theme.text_primary))
                    })
                    .text_sm()
                    .font_weight(if active {
                        FontWeight::BOLD
                    } else {
                        FontWeight::MEDIUM
                    })
                    .text_color(if active {
                        theme.text_primary
                    } else {
                        theme.text_muted
                    })
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if this.active_tab != tab {
                            this.active_tab = tab;
                            this.tab_seq = this.tab_seq.wrapping_add(1);
                            cx.notify();
                        }
                    }))
                    .child(tab.label(tr))
            }));

        let active_tab_content = animate_view_enter(
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_h_0()
                .w_full()
                .overflow_hidden()
                .child(match self.active_tab {
                    MainTab::FileList => queue_panel::render_file_list_tab(self, cx),
                    MainTab::Activity => tabs::render_activity_tab(self, cx),
                    MainTab::Target => tabs::render_target_tab(self, cx),
                    MainTab::Options => tabs::render_options_tab(self, cx),
                }),
            "main-tab",
            self.tab_seq,
        );

        let main_workspace = animate_view_enter(
            div()
                .flex()
                .flex_1()
                .w_full()
                .min_h_0()
                .overflow_hidden()
                .child(match self.active_section {
                    AppSection::Transfer => div()
                        .flex()
                        .flex_1()
                        .w_full()
                        .min_h_0()
                        .overflow_hidden()
                        .child(jobs_sidebar::render_jobs_sidebar(self, cx))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .flex_1()
                                .min_w_0()
                                .h_full()
                                .overflow_hidden()
                                .child(transfer_stage::render_command_header(self, cx))
                                .child(tab_bar)
                                .child(active_tab_content),
                        )
                        .into_any_element(),
                    AppSection::FastDelete => tools_tab::render_fast_delete_workspace(self, cx),
                    AppSection::Checksums => power_tools::render_checksums_workspace(self, cx),
                    AppSection::Formatter => tools_tab::render_formatter_workspace(self, cx),
                    AppSection::FatSorter => tools_tab::render_fatsorter_workspace(self, cx),
                    AppSection::ImageFlasher => {
                        power_tools::render_image_flasher_workspace(self, cx)
                    }
                    AppSection::FlashTest => power_tools::render_flash_test_workspace(self, cx),
                    AppSection::Benchmark => power_tools::render_benchmark_workspace(self, cx),
                }),
            "app-sec",
            self.section_seq,
        );

        let led_color = if self.has_any_running_job() {
            theme.accent_green
        } else if self.tool_busy {
            theme.accent_amber
        } else {
            theme.accent_teal
        };
        let status_footer = div()
            .flex()
            .items_center()
            .justify_between()
            .w_full()
            .h(px(28.0))
            .px_3()
            .bg(theme.bg_panel)
            .border_t_1()
            .border_color(theme.border)
            .text_xs()
            .text_color(theme.text_muted)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(animate_pulse_glow(
                        div().w(px(7.0)).h(px(7.0)).rounded_full().bg(led_color),
                        "footer-led",
                        if self.has_any_running_job() || self.tool_busy {
                            750
                        } else {
                            2200
                        },
                        0.38,
                    ))
                    .child(
                        self.status_banner
                            .clone()
                            .unwrap_or_else(|| "Ready".to_string()),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .id("footer-diagnostics-btn")
                            .flex()
                            .items_center()
                            .gap_1()
                            .px_2()
                            .py_0p5()
                            .rounded_sm()
                            .cursor_pointer()
                            .bg(if self.session_error_count > 0 {
                                rgba(0xf8717126)
                            } else {
                                theme.bg_card
                            })
                            .border_1()
                            .border_color(if self.session_error_count > 0 {
                                theme.accent_red
                            } else {
                                theme.border
                            })
                            .text_color(if self.session_error_count > 0 {
                                theme.accent_red
                            } else {
                                theme.text_secondary
                            })
                            .hover(|s| s.bg(theme.bg_hover).text_color(theme.text_primary))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.reopen_last_error_or_diagnostics(cx);
                            }))
                            .child(icon_img(
                                if self.session_error_count > 0 {
                                    "error"
                                } else {
                                    "globe"
                                },
                                13.0,
                            ))
                            .child(if self.session_error_count > 0 {
                                format!("{} Error(s) • Report", self.session_error_count)
                            } else {
                                "Logs & Report".to_string()
                            }),
                    )
                    .child(format!(
                        "Portable • {}",
                        self.config_path
                            .file_name()
                            .map(|f| f.to_string_lossy().into_owned())
                            .unwrap_or_else(|| "macrocopy.toml".to_string())
                    )),
            );

        div()
            .id("macrocopy-root")
            .relative()
            .flex()
            .flex_col()
            .size_full()
            .bg(theme.bg_app)
            .text_color(theme.text_primary)
            .on_drop(cx.listener(|this, paths: &ExternalPaths, _window, cx| {
                let dropped: Vec<PathBuf> = paths.paths().to_vec();
                match this.active_section {
                    AppSection::FastDelete => {
                        for p in dropped {
                            if !this.fast_delete_targets.contains(&p) {
                                this.fast_delete_targets.push(p);
                            }
                        }
                        this.fast_delete_armed = false;
                        cx.notify();
                    }
                    AppSection::Checksums => {
                        this.run_checksums_on_paths(dropped, cx);
                    }
                    AppSection::ImageFlasher => {
                        if let Some(first) = dropped.into_iter().find(|p| p.is_file()) {
                            this.flasher_image_path = Some(first);
                            this.flasher_mode = FlasherMode::WriteImage;
                            this.flasher_armed = false;
                            cx.notify();
                        }
                    }
                    _ => {
                        this.add_paths_to_queue(dropped, cx);
                    }
                }
            }))
            .child(top_bar)
            .child(section_bar)
            .when_some(self.post_action_countdown, |el, (action, secs)| {
                el.child(modals::render_post_action_banner(action, secs, theme, cx))
            })
            .child(main_workspace)
            .child(status_footer)
            .when_some(self.pending_conflict.clone(), |el, conflict| {
                el.child(modals::render_conflict_modal(conflict, theme, cx))
            })
            .when_some(self.pending_parallel_prompt.clone(), |el, prompt| {
                el.child(modals::render_parallel_prompt_modal(
                    prompt,
                    self.modal_seq,
                    theme,
                    cx,
                ))
            })
            .when(self.show_source_picker, |el| {
                el.child(source_picker_modal::render_source_picker_modal(self, cx))
            })
            .when(self.show_target_picker, |el| {
                el.child(modals::render_target_picker_modal(self, cx))
            })
            .when(self.show_global_settings, |el| {
                el.child(modals::render_global_settings_modal(self, cx))
            })
            .when(self.show_about, |el| {
                el.child(modals::render_about_modal(self, cx))
            })
            .when(self.active_error_report.is_some(), |el| {
                el.child(error_modal::render_error_report_modal(self, cx))
            })
    }
}
