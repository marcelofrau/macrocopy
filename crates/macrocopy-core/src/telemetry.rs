//! Real-time throughput telemetry, ETA calculation, and formatting utilities.

use serde::{Deserialize, Serialize};
use std::collections::VecDeque;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TransferPhase {
    Idle,
    Queued,
    Scanning,
    Running,
    Verifying,
    Paused,
    AwaitingConflict,
    Completed,
    CompletedWithErrors,
    Cancelled,
}

impl TransferPhase {
    pub fn label(self) -> &'static str {
        match self {
            Self::Idle => "Ready",
            Self::Queued => "Queued",
            Self::Scanning => "Scanning Sources",
            Self::Running => "Transferring",
            Self::Verifying => "Verifying Integrity",
            Self::Paused => "Paused",
            Self::AwaitingConflict => "Awaiting Conflict Decision",
            Self::Completed => "Completed & Verified",
            Self::CompletedWithErrors => "Completed With Errors",
            Self::Cancelled => "Cancelled",
        }
    }

    pub fn is_active(self) -> bool {
        matches!(
            self,
            Self::Scanning
                | Self::Running
                | Self::Verifying
                | Self::Paused
                | Self::AwaitingConflict
        )
    }

    pub fn is_processed(self) -> bool {
        matches!(
            self,
            Self::Completed | Self::CompletedWithErrors | Self::Cancelled
        )
    }
}

#[derive(Debug, Clone)]
pub struct TelemetrySnapshot {
    pub phase: TransferPhase,
    pub bytes_done: u64,
    pub bytes_total: u64,
    pub files_done: usize,
    pub files_total: usize,
    pub files_skipped: usize,
    pub files_failed: usize,
    pub current_speed_bps: f64,
    pub avg_speed_bps: f64,
    pub peak_speed_bps: f64,
    pub eta_secs: Option<f64>,
    pub elapsed_secs: f64,
    pub active_file_name: String,
    pub active_file_done: u64,
    pub active_file_total: u64,
    pub active_is_verifying: bool,
    pub media_profile: String,
}

impl Default for TelemetrySnapshot {
    fn default() -> Self {
        Self {
            phase: TransferPhase::Idle,
            bytes_done: 0,
            bytes_total: 0,
            files_done: 0,
            files_total: 0,
            files_skipped: 0,
            files_failed: 0,
            current_speed_bps: 0.0,
            avg_speed_bps: 0.0,
            peak_speed_bps: 0.0,
            eta_secs: None,
            elapsed_secs: 0.0,
            active_file_name: String::new(),
            active_file_done: 0,
            active_file_total: 0,
            active_is_verifying: false,
            media_profile: "Auto".to_string(),
        }
    }
}

impl TelemetrySnapshot {
    pub fn overall_fraction(&self) -> f32 {
        if self.bytes_total == 0 {
            if self.files_total > 0 {
                (self.files_done + self.files_skipped) as f32 / self.files_total as f32
            } else {
                0.0
            }
        } else {
            (self.bytes_done as f64 / self.bytes_total as f64).clamp(0.0, 1.0) as f32
        }
    }

    pub fn active_file_fraction(&self) -> f32 {
        if self.active_file_total == 0 {
            0.0
        } else {
            (self.active_file_done as f64 / self.active_file_total as f64).clamp(0.0, 1.0) as f32
        }
    }
}

/// Fixed-window ring buffer storing recent speed samples (MB/s) for smooth chart rendering.
#[derive(Debug, Clone)]
pub struct SpeedHistory {
    samples_mbps: VecDeque<f32>,
    capacity: usize,
    peak_mbps: f32,
}

impl SpeedHistory {
    pub fn new(capacity: usize) -> Self {
        Self {
            samples_mbps: VecDeque::with_capacity(capacity),
            capacity,
            peak_mbps: 10.0,
        }
    }

    pub fn push_bps(&mut self, bps: f64) {
        let mbps = (bps / (1024.0 * 1024.0)).max(0.0) as f32;
        if self.samples_mbps.len() >= self.capacity {
            self.samples_mbps.pop_front();
        }
        self.samples_mbps.push_back(mbps);
        if mbps > self.peak_mbps {
            self.peak_mbps = mbps;
        }
    }

    pub fn clear(&mut self) {
        self.samples_mbps.clear();
        self.peak_mbps = 10.0;
    }

    pub fn samples(&self) -> &VecDeque<f32> {
        &self.samples_mbps
    }

    pub fn capacity(&self) -> usize {
        self.capacity
    }

    pub fn scale_max_mbps(&self) -> f32 {
        let recent_max = self.samples_mbps.iter().copied().fold(0.0f32, f32::max);
        (recent_max * 1.15).max(5.0)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TransferSummary {
    pub files_copied: usize,
    pub files_skipped: usize,
    pub files_failed: usize,
    pub bytes_transferred: u64,
    pub elapsed_secs: f64,
    pub avg_speed_bps: f64,
    pub peak_speed_bps: f64,
    pub cancelled: bool,
}

pub fn format_bytes(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut val = bytes as f64;
    let mut idx = 0;
    while val >= 1024.0 && idx < UNITS.len() - 1 {
        val /= 1024.0;
        idx += 1;
    }
    if idx == 0 {
        format!("{bytes} B")
    } else if val >= 100.0 {
        format!("{val:.1} {}", UNITS[idx])
    } else {
        format!("{val:.2} {}", UNITS[idx])
    }
}

pub fn format_speed(bps: f64) -> String {
    if bps <= 1.0 {
        return "0.0 MB/s".to_string();
    }
    let mbps = bps / (1024.0 * 1024.0);
    if mbps >= 1024.0 {
        format!("{:.2} GB/s", mbps / 1024.0)
    } else if mbps >= 100.0 {
        format!("{mbps:.1} MB/s")
    } else if mbps >= 1.0 {
        format!("{mbps:.2} MB/s")
    } else {
        format!("{:.1} KB/s", bps / 1024.0)
    }
}

pub fn format_duration(secs: f64) -> String {
    let total = secs.max(0.0).round() as u64;
    let hours = total / 3600;
    let mins = (total % 3600) / 60;
    let s = total % 60;
    if hours > 0 {
        format!("{hours}h {mins:02}m {s:02}s")
    } else if mins > 0 {
        format!("{mins}m {s:02}s")
    } else {
        format!("{s}s")
    }
}

pub fn format_modified_time(time: Option<std::time::SystemTime>) -> String {
    let Some(ts) = time else {
        return "—".to_string();
    };
    let dt: chrono::DateTime<chrono::Local> = ts.into();
    dt.format("%Y-%m-%d %H:%M").to_string()
}
