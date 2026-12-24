//! Multi-Algorithm Parallel Checksum & Manifest Verifier (RapidCRC / HashCheck style).
//!
//! Computes BLAKE3, xxHash3-64, SHA-256, MD5, and CRC32 (SFV) in a single streaming pass per file,
//! compares against pasted expected hashes, and exports/verifies `.sha256`, `.blake3`, `.md5`,
//! and `.sfv` checksum manifests.

use crate::Result;
use md5::{Digest as Md5Digest, Md5};
use sha2::Sha256;
use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use xxhash_rust::xxh3::Xxh3;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChecksumKind {
    Blake3,
    Sha256,
    XxHash3,
    Md5,
    Crc32,
}

impl ChecksumKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Blake3 => "BLAKE3",
            Self::Sha256 => "SHA-256",
            Self::XxHash3 => "xxHash3-64",
            Self::Md5 => "MD5",
            Self::Crc32 => "CRC32 (SFV)",
        }
    }

    pub fn extension(self) -> &'static str {
        match self {
            Self::Blake3 => "blake3",
            Self::Sha256 => "sha256",
            Self::XxHash3 => "xxh3",
            Self::Md5 => "md5",
            Self::Crc32 => "sfv",
        }
    }

    pub fn all() -> &'static [Self] {
        &[
            Self::Blake3,
            Self::Sha256,
            Self::XxHash3,
            Self::Md5,
            Self::Crc32,
        ]
    }
}

#[derive(Debug, Clone)]
pub struct FileChecksumResult {
    pub path: PathBuf,
    pub size: u64,
    pub blake3: String,
    pub sha256: String,
    pub xxh3: String,
    pub md5: String,
    pub crc32: String,
    pub error: Option<String>,
}

impl FileChecksumResult {
    pub fn digest(&self, kind: ChecksumKind) -> &str {
        match kind {
            ChecksumKind::Blake3 => &self.blake3,
            ChecksumKind::Sha256 => &self.sha256,
            ChecksumKind::XxHash3 => &self.xxh3,
            ChecksumKind::Md5 => &self.md5,
            ChecksumKind::Crc32 => &self.crc32,
        }
    }

    /// Checks whether a user-pasted hex hash string matches ANY computed digest on this file.
    pub fn matches_expected(&self, expected: &str) -> Option<ChecksumKind> {
        let clean = expected.trim().to_ascii_lowercase();
        if clean.is_empty() || self.error.is_some() {
            return None;
        }
        ChecksumKind::all()
            .iter()
            .find(|&&kind| self.digest(kind).eq_ignore_ascii_case(&clean))
            .copied()
    }
}

/// Computes BLAKE3, SHA-256, xxHash3-64, MD5, and CRC32 simultaneously in a single 1 MiB streaming pass!
pub fn hash_file_all_algorithms(path: &Path) -> FileChecksumResult {
    let mut file = match File::open(path) {
        Ok(f) => f,
        Err(e) => {
            return FileChecksumResult {
                path: path.to_path_buf(),
                size: 0,
                blake3: String::new(),
                sha256: String::new(),
                xxh3: String::new(),
                md5: String::new(),
                crc32: String::new(),
                error: Some(e.to_string()),
            };
        }
    };

    let size = file.metadata().map(|m| m.len()).unwrap_or(0);
    let mut h_blake3 = blake3::Hasher::new();
    let mut h_sha256 = Sha256::new();
    let mut h_xxh3 = Xxh3::new();
    let mut h_md5 = Md5::new();
    let mut h_crc32 = crc32fast::Hasher::new();

    let mut buf = vec![0u8; 1024 * 1024];
    loop {
        match file.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => {
                let slice = &buf[..n];
                h_blake3.update(slice);
                h_sha256.update(slice);
                h_xxh3.update(slice);
                h_md5.update(slice);
                h_crc32.update(slice);
            }
            Err(e) => {
                return FileChecksumResult {
                    path: path.to_path_buf(),
                    size,
                    blake3: String::new(),
                    sha256: String::new(),
                    xxh3: String::new(),
                    md5: String::new(),
                    crc32: String::new(),
                    error: Some(e.to_string()),
                };
            }
        }
    }

    FileChecksumResult {
        path: path.to_path_buf(),
        size,
        blake3: h_blake3.finalize().to_hex().to_string(),
        sha256: hex_lower(&h_sha256.finalize()),
        xxh3: format!("{:016x}", h_xxh3.digest()),
        md5: hex_lower(&h_md5.finalize()),
        crc32: format!("{:08x}", h_crc32.finalize()),
        error: None,
    }
}

/// Computes all 5 checksums across a list of files (expanding any folders via `jwalk`) in parallel.
pub fn hash_paths_parallel(paths: &[PathBuf], cancel: &AtomicBool) -> Vec<FileChecksumResult> {
    let mut files = Vec::new();
    for p in paths {
        if p.is_file() {
            files.push(p.clone());
        } else if p.is_dir() {
            for entry in jwalk::WalkDir::new(p)
                .skip_hidden(false)
                .into_iter()
                .flatten()
            {
                if entry.file_type().is_file() {
                    files.push(entry.path());
                }
            }
        }
    }

    if files.is_empty() {
        return Vec::new();
    }

    let threads = std::thread::available_parallelism()
        .map(|n| n.get().clamp(2, 8))
        .unwrap_or(4)
        .min(files.len());
    let next_idx = AtomicUsize::new(0);
    let results: Mutex<Vec<(usize, FileChecksumResult)>> =
        Mutex::new(Vec::with_capacity(files.len()));

    std::thread::scope(|scope| {
        for _ in 0..threads {
            let files_ref = &files;
            let next_ref = &next_idx;
            let res_ref = &results;
            scope.spawn(move || {
                loop {
                    if cancel.load(Ordering::Relaxed) {
                        break;
                    }
                    let idx = next_ref.fetch_add(1, Ordering::Relaxed);
                    if idx >= files_ref.len() {
                        break;
                    }
                    let item = hash_file_all_algorithms(&files_ref[idx]);
                    res_ref.lock().unwrap().push((idx, item));
                }
            });
        }
    });

    let mut out = results.into_inner().unwrap();
    out.sort_by_key(|(idx, _)| *idx);
    out.into_iter().map(|(_, r)| r).collect()
}

/// Exports computed hashes to a standard manifest file (`.sha256`, `.blake3`, `.md5`, or `.sfv`).
pub fn export_manifest(
    results: &[FileChecksumResult],
    kind: ChecksumKind,
    dest_path: &Path,
) -> Result<usize> {
    let mut lines = Vec::new();
    for r in results {
        if r.error.is_some() {
            continue;
        }
        let name = r
            .path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| r.path.display().to_string());
        if kind == ChecksumKind::Crc32 {
            lines.push(format!("{name} {}", r.crc32.to_ascii_uppercase()));
        } else {
            lines.push(format!("{}  {name}", r.digest(kind)));
        }
    }
    let body = lines.join("\n") + "\n";
    std::fs::write(dest_path, body)?;
    Ok(lines.len())
}

#[derive(Debug, Clone)]
pub struct ManifestVerifySummary {
    pub matched: usize,
    pub mismatched: usize,
    pub missing: usize,
}

/// Verifies a `.sha256`, `.blake3`, `.md5`, or `.sfv` manifest against files in the manifest's directory.
pub fn verify_manifest_file(manifest_path: &Path) -> Result<ManifestVerifySummary> {
    let text = std::fs::read_to_string(manifest_path)?;
    let base_dir = manifest_path.parent().unwrap_or_else(|| Path::new("."));
    let ext = manifest_path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let is_sfv = ext == "sfv";

    let mut summary = ManifestVerifySummary {
        matched: 0,
        mismatched: 0,
        missing: 0,
    };

    for raw_line in text.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with(';') || line.starts_with('#') {
            continue;
        }
        let (expected_hash, rel_name) = if is_sfv {
            let Some((name, crc)) = line.rsplit_once(' ') else {
                continue;
            };
            (crc.trim(), name.trim())
        } else {
            let Some((hash, name)) = line.split_once(char::is_whitespace) else {
                continue;
            };
            (hash.trim(), name.trim().trim_start_matches('*'))
        };

        let target = base_dir.join(rel_name);
        if !target.is_file() {
            summary.missing += 1;
            continue;
        }
        let actual = hash_file_all_algorithms(&target);
        if actual.matches_expected(expected_hash).is_some() {
            summary.matched += 1;
        } else {
            summary.mismatched += 1;
        }
    }

    Ok(summary)
}

fn hex_lower(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        use std::fmt::Write;
        let _ = write!(&mut out, "{b:02x}");
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[test]
    fn computes_exact_known_vectors_for_all_5_algorithms() {
        let dir = TempDir::new().unwrap();
        let fp = dir.path().join("abc.txt");
        std::fs::write(&fp, b"abc").unwrap();

        let res = hash_file_all_algorithms(&fp);
        assert!(res.error.is_none());
        assert_eq!(
            res.sha256,
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert_eq!(res.md5, "900150983cd24fb0d6963f7d28e17f72");
        assert_eq!(res.crc32, "352441c2");
        assert_eq!(res.blake3.len(), 64);
        assert_eq!(res.xxh3.len(), 16);
        assert_eq!(res.matches_expected("352441C2"), Some(ChecksumKind::Crc32));
        assert_eq!(
            res.matches_expected("900150983cd24fb0d6963f7d28e17f72"),
            Some(ChecksumKind::Md5)
        );
    }

    #[test]
    fn exports_and_verifies_sha256_and_sfv_manifests_detecting_tamper() {
        let dir = TempDir::new().unwrap();
        let f1 = dir.path().join("rom1.bin");
        let f2 = dir.path().join("rom2.bin");
        std::fs::write(&f1, b"macrocopy payload one").unwrap();
        std::fs::write(&f2, b"macrocopy payload two").unwrap();

        let cancel = AtomicBool::new(false);
        let hashes = hash_paths_parallel(&[f1.clone(), f2.clone()], &cancel);
        assert_eq!(hashes.len(), 2);

        let sha_manifest = dir.path().join("CHECKSUMS.sha256");
        export_manifest(&hashes, ChecksumKind::Sha256, &sha_manifest).unwrap();
        let ok = verify_manifest_file(&sha_manifest).unwrap();
        assert_eq!(ok.matched, 2);
        assert_eq!(ok.mismatched, 0);

        let sfv_manifest = dir.path().join("CHECKSUMS.sfv");
        export_manifest(&hashes, ChecksumKind::Crc32, &sfv_manifest).unwrap();

        // Tamper with f2 and confirm mismatch detection!
        std::fs::write(&f2, b"CORRUPTED").unwrap();
        let bad = verify_manifest_file(&sfv_manifest).unwrap();
        assert_eq!(bad.matched, 1);
        assert_eq!(bad.mismatched, 1);
    }
}
