//! Portable structured logging, panic crash-hook persistence, privacy redaction,
//! and one-click GitHub Issue reporting with embedded diagnostic logs.

use crate::Result;
use chrono::Local;
use serde::{Deserialize, Serialize};
use std::backtrace::Backtrace;
use std::collections::VecDeque;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

pub const GITHUB_ISSUES_NEW_URL: &str = "https://github.com/marcelofrau/macrocopy/issues/new";
pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");

const MAX_LOG_FILE_BYTES: u64 = 2 * 1024 * 1024; // 2 MiB automatic rotation
const MAX_RING_ENTRIES: usize = 800;
const MAX_GITHUB_URL_LEN: usize = 6800;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DiagnosticSeverity {
    Info,
    Success,
    Warn,
    Error,
    Crash,
}

impl DiagnosticSeverity {
    pub fn tag(self) -> &'static str {
        match self {
            Self::Info => "INFO",
            Self::Success => "OK",
            Self::Warn => "WARN",
            Self::Error => "ERROR",
            Self::Crash => "CRASH",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiagnosticLogEntry {
    pub timestamp: String,
    pub level: DiagnosticSeverity,
    pub component: String,
    pub message: String,
}

impl DiagnosticLogEntry {
    pub fn format_line(&self) -> String {
        format!(
            "[{}] [{}] [{}] {}",
            self.timestamp,
            self.level.tag(),
            self.component,
            self.message
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DiagnosticReportKind {
    UnexpectedCrash,
    ToolError,
    TransferError,
    ManualReport,
}

impl DiagnosticReportKind {
    pub fn badge_label(self) -> &'static str {
        match self {
            Self::UnexpectedCrash => "CRASH RECOVERY",
            Self::ToolError => "INTERNAL TOOL ERROR",
            Self::TransferError => "TRANSFER FAILURE",
            Self::ManualReport => "DIAGNOSTIC REPORT",
        }
    }

    pub fn issue_prefix(self) -> &'static str {
        match self {
            Self::UnexpectedCrash => "[Crash]",
            Self::ToolError => "[Bug]",
            Self::TransferError => "[Transfer]",
            Self::ManualReport => "[Report]",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SystemInfo {
    pub app_version: String,
    pub os: String,
    pub arch: String,
    pub cpu_cores: usize,
    pub theme: String,
    pub language: String,
    pub log_path: String,
}

impl SystemInfo {
    pub fn capture(theme: impl Into<String>, language: impl Into<String>, log_path: &Path) -> Self {
        let cpu_cores = std::thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(1);
        Self {
            app_version: APP_VERSION.to_string(),
            os: std::env::consts::OS.to_string(),
            arch: std::env::consts::ARCH.to_string(),
            cpu_cores,
            theme: theme.into(),
            language: language.into(),
            log_path: log_path.display().to_string(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiagnosticReport {
    pub id: String,
    pub kind: DiagnosticReportKind,
    pub title: String,
    pub component: String,
    pub error_message: String,
    pub backtrace: Option<String>,
    pub recent_logs: Vec<String>,
    pub system_info: SystemInfo,
    pub occurred_at: String,
}

impl DiagnosticReport {
    /// Generates a new structured diagnostic report capturing the current log ring tail.
    pub fn new(
        kind: DiagnosticReportKind,
        component: impl Into<String>,
        title: impl Into<String>,
        error_message: impl Into<String>,
        backtrace: Option<String>,
        theme: impl Into<String>,
        language: impl Into<String>,
    ) -> Self {
        let now = Local::now();
        let id = format!("MC-{}", now.format("%Y%m%d-%H%M%S"));
        let log_path = current_log_path();
        Self {
            id,
            kind,
            title: title.into(),
            component: component.into(),
            error_message: error_message.into(),
            backtrace,
            recent_logs: recent_log_lines(45),
            system_info: SystemInfo::capture(theme, language, &log_path),
            occurred_at: now.format("%Y-%m-%d %H:%M:%S").to_string(),
        }
    }

    /// Formats the full Markdown issue body (with optional username path redaction).
    pub fn to_markdown(&self, redact_paths: bool) -> String {
        let clean = |s: &str| -> String {
            if redact_paths {
                redact_sensitive_paths(s)
            } else {
                s.to_string()
            }
        };

        let mut md = String::with_capacity(2048);
        md.push_str("## Summary\n");
        md.push_str(&format!(
            "- **Incident ID:** `{}`\n- **Category:** `{}`\n- **Component:** `{}`\n- **Occurred At:** `{}`\n\n",
            self.id,
            self.kind.badge_label(),
            self.component,
            self.occurred_at
        ));

        md.push_str("## Error Details\n```text\n");
        md.push_str(&clean(&self.error_message));
        md.push_str("\n```\n\n");

        md.push_str("## Environment\n");
        md.push_str("| Property | Value |\n| :--- | :--- |\n");
        md.push_str(&format!(
            "| Macrocopy | `v{}` |\n| OS / Arch | `{} ({})` |\n| CPU Cores | `{}` |\n| Theme / Language | `{} / {}` |\n\n",
            self.system_info.app_version,
            self.system_info.os,
            self.system_info.arch,
            self.system_info.cpu_cores,
            self.system_info.theme,
            self.system_info.language,
        ));

        if let Some(bt) = &self.backtrace
            && !bt.trim().is_empty()
        {
            md.push_str("<details>\n<summary>Stack Backtrace</summary>\n\n```text\n");
            md.push_str(&clean(bt));
            md.push_str("\n```\n\n</details>\n\n");
        }

        if !self.recent_logs.is_empty() {
            md.push_str("## Recent Application Log\n```text\n");
            for line in &self.recent_logs {
                md.push_str(&clean(line));
                md.push('\n');
            }
            md.push_str("```\n\n");
        }

        md.push_str("## Steps to Reproduce\n1. \n2. \n3. \n");
        md
    }

    /// Builds a percent-encoded GitHub `issues/new` URL pre-filled with title, labels, and log body,
    /// guaranteed to fit safely below GitHub & browser query-string URL limits.
    pub fn github_issue_url(&self, redact_paths: bool) -> String {
        let raw_title = format!(
            "{} {}: {}",
            self.kind.issue_prefix(),
            self.component,
            self.title
        );
        let title_clean = if redact_paths {
            redact_sensitive_paths(&raw_title)
        } else {
            raw_title
        };
        let title_short: String = title_clean.chars().take(120).collect();

        let labels = match self.kind {
            DiagnosticReportKind::UnexpectedCrash => "bug,crash,auto-report",
            _ => "bug,auto-report",
        };

        let prefix = format!(
            "{GITHUB_ISSUES_NEW_URL}?title={}&labels={}&body=",
            percent_encode(&title_short),
            percent_encode(labels)
        );

        let full_body = self.to_markdown(redact_paths);
        let encoded_full = percent_encode(&full_body);
        if prefix.len() + encoded_full.len() <= MAX_GITHUB_URL_LEN {
            return format!("{prefix}{encoded_full}");
        }

        // Trim recent logs progressively so the URL never overflows browser/GitHub limits
        let mut trimmed = self.clone();
        if let Some(bt) = &trimmed.backtrace {
            let short_bt: String = bt.lines().take(24).collect::<Vec<_>>().join("\n");
            trimmed.backtrace = Some(short_bt);
        }
        while trimmed.recent_logs.len() > 8 {
            let keep = trimmed.recent_logs.len() / 2;
            let drop_n = trimmed.recent_logs.len() - keep;
            trimmed.recent_logs.drain(0..drop_n);
            let mut body = trimmed.to_markdown(redact_paths);
            body.push_str("\n> *(Log truncated to fit URL limit — click **Copy Report** in Macrocopy to paste the full log if needed.)*\n");
            let enc = percent_encode(&body);
            if prefix.len() + enc.len() <= MAX_GITHUB_URL_LEN {
                return format!("{prefix}{enc}");
            }
        }

        // Last-resort hard trim on raw body text
        let mut fallback = trimmed.to_markdown(redact_paths);
        fallback.truncate(fallback.len().min(2200));
        fallback.push_str("\n...\n*(Truncated — paste full report from Macrocopy clipboard)*");
        format!("{prefix}{}", percent_encode(&fallback))
    }
}

struct LoggerState {
    log_path: PathBuf,
    crash_path: PathBuf,
    ring: VecDeque<DiagnosticLogEntry>,
}

static LOGGER: OnceLock<Mutex<LoggerState>> = OnceLock::new();

/// Resolves the portable log file path (`macrocopy.log`) alongside `macrocopy.toml`.
pub fn resolve_log_path(config_path: &Path) -> PathBuf {
    config_path
        .parent()
        .map(|d| d.join("macrocopy.log"))
        .unwrap_or_else(|| PathBuf::from("macrocopy.log"))
}

/// Resolves the crash persistence artifact (`macrocopy-last-crash.json`) alongside `macrocopy.toml`.
pub fn resolve_crash_report_path(config_path: &Path) -> PathBuf {
    config_path
        .parent()
        .map(|d| d.join("macrocopy-last-crash.json"))
        .unwrap_or_else(|| PathBuf::from("macrocopy-last-crash.json"))
}

pub fn current_log_path() -> PathBuf {
    LOGGER
        .get()
        .and_then(|m| m.lock().ok().map(|s| s.log_path.clone()))
        .unwrap_or_else(|| PathBuf::from("macrocopy.log"))
}

/// Initializes the portable rotating file logger and installs the global Rust panic hook.
/// Call once at application startup before launching the UI loop.
pub fn init_diagnostics(config_path: &Path) {
    let log_path = resolve_log_path(config_path);
    let crash_path = resolve_crash_report_path(config_path);

    let _ = LOGGER.get_or_init(|| {
        Mutex::new(LoggerState {
            log_path: log_path.clone(),
            crash_path: crash_path.clone(),
            ring: VecDeque::with_capacity(MAX_RING_ENTRIES),
        })
    });

    log_event(
        DiagnosticSeverity::Info,
        "App",
        format!(
            "Macrocopy v{APP_VERSION} started ({} / {}) — log: {}",
            std::env::consts::OS,
            std::env::consts::ARCH,
            log_path.display()
        ),
    );

    install_panic_hook();
}

fn install_panic_hook() {
    let prev = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let payload = if let Some(s) = info.payload().downcast_ref::<&str>() {
            (*s).to_string()
        } else if let Some(s) = info.payload().downcast_ref::<String>() {
            s.clone()
        } else {
            "Unexpected internal panic".to_string()
        };

        let location = info
            .location()
            .map(|l| format!("{}:{}:{}", l.file(), l.line(), l.column()))
            .unwrap_or_else(|| "unknown location".to_string());

        let thread_name = std::thread::current()
            .name()
            .unwrap_or("unnamed")
            .to_string();

        let err_msg = format!("Panic on thread '{thread_name}' at {location}: {payload}");
        let bt_raw = Backtrace::force_capture().to_string();
        let bt_trimmed: String = bt_raw.lines().take(55).collect::<Vec<_>>().join("\n");

        log_event(DiagnosticSeverity::Crash, "PanicHook", &err_msg);

        let now = Local::now();
        let (log_path, crash_path, logs) = LOGGER
            .get()
            .and_then(|m| {
                m.lock().ok().map(|s| {
                    let tail = s
                        .ring
                        .iter()
                        .rev()
                        .take(45)
                        .rev()
                        .map(DiagnosticLogEntry::format_line)
                        .collect();
                    (s.log_path.clone(), s.crash_path.clone(), tail)
                })
            })
            .unwrap_or_else(|| {
                (
                    PathBuf::from("macrocopy.log"),
                    PathBuf::from("macrocopy-last-crash.json"),
                    Vec::new(),
                )
            });

        let report = DiagnosticReport {
            id: format!("MC-CRASH-{}", now.format("%Y%m%d-%H%M%S")),
            kind: DiagnosticReportKind::UnexpectedCrash,
            title: format!("Panic at {location}"),
            component: format!("PanicHook ({thread_name})"),
            error_message: err_msg,
            backtrace: Some(bt_trimmed),
            recent_logs: logs,
            system_info: SystemInfo::capture("unknown", "unknown", &log_path),
            occurred_at: now.format("%Y-%m-%d %H:%M:%S").to_string(),
        };

        let _ = persist_crash_report(&crash_path, &report);
        prev(info);
    }));
}

pub fn persist_crash_report(crash_path: &Path, report: &DiagnosticReport) -> Result<()> {
    if let Some(parent) = crash_path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let body = serde_json::to_string_pretty(report)
        .map_err(|e| crate::MacrocopyError::Config(e.to_string()))?;
    fs::write(crash_path, body)?;
    Ok(())
}

/// Checks if a previous session crashed (`macrocopy-last-crash.json`), loads it, and deletes the file
/// so the recovery dialog is displayed once.
pub fn take_pending_crash_report(config_path: &Path) -> Option<DiagnosticReport> {
    let crash_path = resolve_crash_report_path(config_path);
    if !crash_path.exists() {
        return None;
    }
    let text = fs::read_to_string(&crash_path).ok()?;
    let _ = fs::remove_file(&crash_path);
    serde_json::from_str::<DiagnosticReport>(&text).ok()
}

/// Appends a structured log event to both the in-memory ring buffer and the portable `macrocopy.log`.
pub fn log_event(
    level: DiagnosticSeverity,
    component: impl Into<String>,
    message: impl Into<String>,
) -> DiagnosticLogEntry {
    let entry = DiagnosticLogEntry {
        timestamp: Local::now().format("%H:%M:%S").to_string(),
        level,
        component: component.into(),
        message: message.into(),
    };

    if let Some(mutex) = LOGGER.get()
        && let Ok(mut state) = mutex.lock()
    {
        if state.ring.len() >= MAX_RING_ENTRIES {
            state.ring.pop_front();
        }
        state.ring.push_back(entry.clone());
        let _ = append_line_rotating(&state.log_path, &entry.format_line());
    }

    entry
}

fn append_line_rotating(path: &Path, line: &str) -> std::io::Result<()> {
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        let _ = fs::create_dir_all(parent);
    }

    if let Ok(meta) = fs::metadata(path)
        && meta.len() >= MAX_LOG_FILE_BYTES
    {
        let rotated = path.with_extension("log.1");
        let _ = fs::remove_file(&rotated);
        let _ = fs::rename(path, rotated);
    }

    let mut f = OpenOptions::new().create(true).append(true).open(path)?;
    writeln!(f, "{line}")
}

/// Returns the most recent `limit` formatted log lines from the in-memory diagnostic ring.
pub fn recent_log_lines(limit: usize) -> Vec<String> {
    LOGGER
        .get()
        .and_then(|m| {
            m.lock().ok().map(|s| {
                let len = s.ring.len();
                let start = len.saturating_sub(limit);
                s.ring
                    .iter()
                    .skip(start)
                    .map(DiagnosticLogEntry::format_line)
                    .collect()
            })
        })
        .unwrap_or_default()
}

/// Saves a full un-truncated Markdown diagnostic bundle beside the portable log file.
pub fn export_diagnostic_bundle(
    report: &DiagnosticReport,
    config_path: &Path,
    redact_paths: bool,
) -> Result<PathBuf> {
    let dir = config_path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let filename = format!("macrocopy-report-{}.md", report.id);
    let out_path = dir.join(filename);
    let md = report.to_markdown(redact_paths);
    fs::write(&out_path, md)?;
    Ok(out_path)
}

/// Removes portable diagnostic log files during factory reset.
pub fn remove_diagnostic_files(config_path: &Path) {
    let log = resolve_log_path(config_path);
    let rotated = log.with_extension("log.1");
    let crash = resolve_crash_report_path(config_path);
    let _ = fs::remove_file(log);
    let _ = fs::remove_file(rotated);
    let _ = fs::remove_file(crash);
}

/// Masks OS usernames inside file paths (`C:\Users\<name>`, `/Users/<name>`, `/home/<name>`)
/// before sharing logs publicly on GitHub.
pub fn redact_sensitive_paths(input: &str) -> String {
    let mut out = input.to_string();

    for marker in [r":\Users\", ":/Users/", "/Users/", "/home/"] {
        out = redact_segment_after_marker(&out, marker);
    }

    if let Ok(user) = std::env::var("USERNAME").or_else(|_| std::env::var("USER"))
        && user.len() >= 2
    {
        let win_pat = format!(r"\{user}\");
        let unix_pat = format!("/{user}/");
        out = out.replace(&win_pat, r"\<USER>\");
        out = out.replace(&unix_pat, "/<USER>/");
    }

    out
}

fn redact_segment_after_marker(text: &str, marker: &str) -> String {
    let mut result = String::with_capacity(text.len());
    let mut rest = text;
    let marker_lower = marker.to_ascii_lowercase();

    while let Some(pos) = rest.to_ascii_lowercase().find(&marker_lower) {
        let end_marker = pos + marker.len();
        result.push_str(&rest[..end_marker]);
        let after = &rest[end_marker..];
        let seg_len = after
            .find(['\\', '/', '"', '\'', ' ', '\n', '\r', ')', ']', '`'])
            .unwrap_or(after.len());
        if seg_len > 0 && &after[..seg_len] != "<USER>" {
            result.push_str("<USER>");
            rest = &after[seg_len..];
        } else {
            rest = after;
        }
    }
    result.push_str(rest);
    result
}

/// RFC 3986 percent-encoding for safe query parameters in GitHub issue URLs.
pub fn percent_encode(input: &str) -> String {
    let mut out = String::with_capacity(input.len() + input.len() / 3);
    for b in input.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char);
            }
            _ => {
                out.push('%');
                const HEX: &[u8; 16] = b"0123456789ABCDEF";
                out.push(HEX[(b >> 4) as usize] as char);
                out.push(HEX[(b & 0x0F) as usize] as char);
            }
        }
    }
    out
}

/// Opens an external HTTP(S) URL in the user's default web browser (cross-platform, zero console flash).
pub fn open_url_in_browser(url: &str) -> Result<()> {
    #[cfg(target_os = "windows")]
    {
        use windows::Win32::UI::Shell::ShellExecuteW;
        use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
        use windows::core::PCWSTR;

        let verb: Vec<u16> = "open\0".encode_utf16().collect();
        let target: Vec<u16> = url.encode_utf16().chain(std::iter::once(0)).collect();
        let res = unsafe {
            ShellExecuteW(
                None,
                PCWSTR(verb.as_ptr()),
                PCWSTR(target.as_ptr()),
                PCWSTR::null(),
                PCWSTR::null(),
                SW_SHOWNORMAL,
            )
        };
        if (res.0 as isize) <= 32 {
            return Err(crate::MacrocopyError::Io(std::io::Error::other(format!(
                "ShellExecuteW failed with code {}",
                res.0 as isize
            ))));
        }
        Ok(())
    }

    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open").arg(url).spawn()?;
        Ok(())
    }

    #[cfg(all(not(target_os = "windows"), not(target_os = "macos")))]
    {
        std::process::Command::new("xdg-open").arg(url).spawn()?;
        Ok(())
    }
}

/// Opens a local file or folder in the OS file manager / default viewer.
pub fn open_path_in_os(path: &Path) -> Result<()> {
    let target = if path.exists() {
        path
    } else if let Some(parent) = path.parent().filter(|p| p.exists()) {
        parent
    } else {
        Path::new(".")
    };
    open_url_in_browser(&target.display().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[test]
    fn redacts_user_paths_across_platforms() {
        let raw = r"Failed opening C:\Users\Alice\Documents\secret.bin and /home/bob/data.img and /Users/carol/Desktop/a.txt";
        let clean = redact_sensitive_paths(raw);
        assert!(!clean.contains("Alice"));
        assert!(!clean.contains("bob"));
        assert!(!clean.contains("carol"));
        assert!(clean.contains(r"C:\Users\<USER>\Documents\secret.bin"));
        assert!(clean.contains("/home/<USER>/data.img"));
        assert!(clean.contains("/Users/<USER>/Desktop/a.txt"));
    }

    #[test]
    fn builds_valid_encoded_github_issue_url_within_limit() {
        let mut rep = DiagnosticReport {
            id: "MC-TEST-01".into(),
            kind: DiagnosticReportKind::ToolError,
            title: "Access denied on C:\\Users\\Alice\\test".into(),
            component: "Benchmark".into(),
            error_message: r"I/O error at C:\Users\Alice\AppData\Local\Temp\bench.bin".into(),
            backtrace: Some(
                (0..120)
                    .map(|i| format!("  {i}: frame::fn"))
                    .collect::<Vec<_>>()
                    .join("\n"),
            ),
            recent_logs: (0..80)
                .map(|i| {
                    format!(
                        "[12:00:{i:02}] [INFO] [App] sample line {i} C:\\Users\\Alice\\file.bin"
                    )
                })
                .collect(),
            system_info: SystemInfo {
                app_version: "0.1.0".into(),
                os: "windows".into(),
                arch: "x86_64".into(),
                cpu_cores: 16,
                theme: "Lumon Dark".into(),
                language: "English".into(),
                log_path: "macrocopy.log".into(),
            },
            occurred_at: "2026-12-24 18:00:00".into(),
        };
        let url = rep.github_issue_url(true);
        assert!(url.starts_with(GITHUB_ISSUES_NEW_URL));
        assert!(url.len() <= MAX_GITHUB_URL_LEN);
        assert!(!url.contains("Alice"));
        assert!(url.contains("labels=bug%2Cauto-report"));

        // Non-redacted preserves original path when user explicitly disables redaction
        rep.recent_logs.truncate(2);
        rep.backtrace = None;
        let raw_url = rep.github_issue_url(false);
        assert!(raw_url.contains("Alice"));
    }

    #[test]
    fn persists_and_consumes_crash_report_json() {
        let dir = TempDir::new().unwrap();
        let cfg = dir.path().join("macrocopy.toml");
        let crash_path = resolve_crash_report_path(&cfg);
        let report = DiagnosticReport {
            id: "MC-CRASH-99".into(),
            kind: DiagnosticReportKind::UnexpectedCrash,
            title: "Simulated panic".into(),
            component: "PanicHook".into(),
            error_message: "index out of bounds".into(),
            backtrace: Some("frame 0".into()),
            recent_logs: vec!["[12:00:00] [CRASH] [PanicHook] boom".into()],
            system_info: SystemInfo::capture("Lumon Dark", "English", &resolve_log_path(&cfg)),
            occurred_at: "2026-12-24 18:01:00".into(),
        };

        persist_crash_report(&crash_path, &report).unwrap();
        assert!(crash_path.exists());

        let loaded = take_pending_crash_report(&cfg).expect("crash report should load");
        assert_eq!(loaded.id, "MC-CRASH-99");
        assert!(!crash_path.exists());
        assert!(take_pending_crash_report(&cfg).is_none());
    }

    #[test]
    fn rotating_log_appends_and_exports_bundle() {
        let dir = TempDir::new().unwrap();
        let cfg = dir.path().join("macrocopy.toml");
        let log = resolve_log_path(&cfg);
        append_line_rotating(&log, "[12:00:00] [INFO] [Test] hello").unwrap();
        let content = fs::read_to_string(&log).unwrap();
        assert!(content.contains("hello"));

        let report = DiagnosticReport {
            id: "MC-BUNDLE-01".into(),
            kind: DiagnosticReportKind::ManualReport,
            title: "Bundle test".into(),
            component: "App".into(),
            error_message: "Sample diagnostic".into(),
            backtrace: None,
            recent_logs: vec![content.trim().to_string()],
            system_info: SystemInfo::capture("Lumon Dark", "English", &log),
            occurred_at: "2026-12-24 18:02:00".into(),
        };
        let bundle = export_diagnostic_bundle(&report, &cfg, true).unwrap();
        assert!(bundle.exists());
        remove_diagnostic_files(&cfg);
        assert!(!log.exists());
    }
}
