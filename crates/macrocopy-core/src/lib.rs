//! Macrocopy Core Engine
//!
//! Cross-platform, high-performance file copy, move, one-way sync, integrity verification,
//! and built-in filesystem browsing engine.

pub mod benchmark;
pub mod browser;
pub mod checksum;
pub mod diagnostics;
pub mod engine;
pub mod fast_delete;
pub mod fat_sorter;
pub mod flash_test;
pub mod flasher;
pub mod formatter;
pub mod job;
pub mod planner;
pub mod platform;
pub mod telemetry;
pub mod verify;

use thiserror::Error;

#[derive(Debug, Error)]
pub enum MacrocopyError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    #[error("Checksum mismatch: source={source_hash}, destination={dest_hash}")]
    ChecksumMismatch {
        source_hash: String,
        dest_hash: String,
    },

    #[error("Operation cancelled by user")]
    Cancelled,

    #[error("Invalid path: {0}")]
    InvalidPath(String),

    #[error("Configuration error: {0}")]
    Config(String),
}

pub type Result<T> = std::result::Result<T, MacrocopyError>;
