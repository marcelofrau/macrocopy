//! Embedded visual assets for single-binary portable distribution:
//! - Custom Macrocopy glossy XP x Severance branding & action icons (PNG)
//! - Official Papirus Yellow (GPL-3.0) vector SVG icons for folders, drives, and file MIME types

use anyhow::Result;
use gpui::{AssetSource, ImageSource, Img, SharedString, img, px};
use std::borrow::Cow;

pub struct EmbeddedAssets;

impl EmbeddedAssets {
    fn get_bytes(path: &str) -> Option<&'static [u8]> {
        match path {
            "branding/app-icon.png" => {
                Some(include_bytes!("../../../assets/branding/app-icon.png"))
            }
            "branding/app-icon-sm.png" => {
                Some(include_bytes!("../../../assets/branding/app-icon-sm.png"))
            }
            "branding/social-preview.png" => Some(include_bytes!(
                "../../../assets/branding/social-preview.png"
            )),
            // Crisp 32x32 unified 40-icon XP x Severance UI icon set
            "icons/copy.png" => Some(include_bytes!("../../../assets/icons/copy.png")),
            "icons/move.png" => Some(include_bytes!("../../../assets/icons/move.png")),
            "icons/sync.png" => Some(include_bytes!("../../../assets/icons/sync.png")),
            "icons/verify.png" => Some(include_bytes!("../../../assets/icons/verify.png")),
            "icons/play.png" => Some(include_bytes!("../../../assets/icons/play.png")),
            "icons/pause.png" => Some(include_bytes!("../../../assets/icons/pause.png")),
            "icons/retry.png" => Some(include_bytes!("../../../assets/icons/retry.png")),
            "icons/stop.png" => Some(include_bytes!("../../../assets/icons/stop.png")),
            "icons/new-job.png" => Some(include_bytes!("../../../assets/icons/new-job.png")),
            "icons/source.png" => Some(include_bytes!("../../../assets/icons/source.png")),
            "icons/target.png" => Some(include_bytes!("../../../assets/icons/target.png")),
            "icons/new-folder.png" => Some(include_bytes!("../../../assets/icons/new-folder.png")),
            "icons/globe.png" => Some(include_bytes!("../../../assets/icons/globe.png")),
            "icons/palette.png" => Some(include_bytes!("../../../assets/icons/palette.png")),
            "icons/fast-delete.png" => {
                Some(include_bytes!("../../../assets/icons/fast-delete.png"))
            }
            "icons/disk-format.png" => {
                Some(include_bytes!("../../../assets/icons/disk-format.png"))
            }
            "icons/fat-sorter.png" => Some(include_bytes!("../../../assets/icons/fat-sorter.png")),
            "icons/dry-run.png" => Some(include_bytes!("../../../assets/icons/dry-run.png")),
            "icons/check-all.png" => Some(include_bytes!("../../../assets/icons/check-all.png")),
            "icons/uncheck-all.png" => {
                Some(include_bytes!("../../../assets/icons/uncheck-all.png"))
            }
            "icons/clear.png" => Some(include_bytes!("../../../assets/icons/clear.png")),
            "icons/paste.png" => Some(include_bytes!("../../../assets/icons/paste.png")),
            "icons/conflict.png" => Some(include_bytes!("../../../assets/icons/conflict.png")),
            "icons/skip.png" => Some(include_bytes!("../../../assets/icons/skip.png")),
            "icons/rename.png" => Some(include_bytes!("../../../assets/icons/rename.png")),
            "icons/overwrite.png" => Some(include_bytes!("../../../assets/icons/overwrite.png")),
            "icons/add.png" => Some(include_bytes!("../../../assets/icons/add.png")),
            "icons/close.png" => Some(include_bytes!("../../../assets/icons/close.png")),
            "icons/folder.png" => Some(include_bytes!("../../../assets/icons/folder.png")),
            "icons/file.png" => Some(include_bytes!("../../../assets/icons/file.png")),
            "icons/drive.png" => Some(include_bytes!("../../../assets/icons/drive.png")),
            "icons/bin.png" => Some(include_bytes!("../../../assets/icons/bin.png")),
            "icons/settings.png" => Some(include_bytes!("../../../assets/icons/settings.png")),
            "icons/about.png" => Some(include_bytes!("../../../assets/icons/about.png")),
            "icons/error.png" => Some(include_bytes!("../../../assets/icons/error.png")),
            "icons/done.png" => Some(include_bytes!("../../../assets/icons/done.png")),
            "icons/image-flasher.png" => {
                Some(include_bytes!("../../../assets/icons/image-flasher.png"))
            }
            "icons/drive-backup.png" => {
                Some(include_bytes!("../../../assets/icons/drive-backup.png"))
            }
            "icons/flash-test.png" => Some(include_bytes!("../../../assets/icons/flash-test.png")),
            "icons/benchmark.png" => Some(include_bytes!("../../../assets/icons/benchmark.png")),
            "icons/checksums.png" => Some(include_bytes!("../../../assets/icons/checksums.png")),
            "icons/export-manifest.png" => {
                Some(include_bytes!("../../../assets/icons/export-manifest.png"))
            }
            "icons/speed-graph.png" => {
                Some(include_bytes!("../../../assets/icons/speed-graph.png"))
            }
            "icons/factory-reset.png" => {
                Some(include_bytes!("../../../assets/icons/factory-reset.png"))
            }
            // Crisp 64x64 hero icons
            "icons/copy-lg.png" => Some(include_bytes!("../../../assets/icons/copy-lg.png")),
            "icons/move-lg.png" => Some(include_bytes!("../../../assets/icons/move-lg.png")),
            "icons/sync-lg.png" => Some(include_bytes!("../../../assets/icons/sync-lg.png")),
            "icons/verify-lg.png" => Some(include_bytes!("../../../assets/icons/verify-lg.png")),
            "icons/play-lg.png" => Some(include_bytes!("../../../assets/icons/play-lg.png")),
            "icons/pause-lg.png" => Some(include_bytes!("../../../assets/icons/pause-lg.png")),
            "icons/retry-lg.png" => Some(include_bytes!("../../../assets/icons/retry-lg.png")),
            "icons/stop-lg.png" => Some(include_bytes!("../../../assets/icons/stop-lg.png")),
            "icons/new-job-lg.png" => Some(include_bytes!("../../../assets/icons/new-job-lg.png")),
            "icons/source-lg.png" => Some(include_bytes!("../../../assets/icons/source-lg.png")),
            "icons/target-lg.png" => Some(include_bytes!("../../../assets/icons/target-lg.png")),
            "icons/new-folder-lg.png" => {
                Some(include_bytes!("../../../assets/icons/new-folder-lg.png"))
            }
            "icons/globe-lg.png" => Some(include_bytes!("../../../assets/icons/globe-lg.png")),
            "icons/palette-lg.png" => Some(include_bytes!("../../../assets/icons/palette-lg.png")),
            "icons/fast-delete-lg.png" => {
                Some(include_bytes!("../../../assets/icons/fast-delete-lg.png"))
            }
            "icons/disk-format-lg.png" => {
                Some(include_bytes!("../../../assets/icons/disk-format-lg.png"))
            }
            "icons/fat-sorter-lg.png" => {
                Some(include_bytes!("../../../assets/icons/fat-sorter-lg.png"))
            }
            "icons/dry-run-lg.png" => Some(include_bytes!("../../../assets/icons/dry-run-lg.png")),
            "icons/check-all-lg.png" => {
                Some(include_bytes!("../../../assets/icons/check-all-lg.png"))
            }
            "icons/uncheck-all-lg.png" => {
                Some(include_bytes!("../../../assets/icons/uncheck-all-lg.png"))
            }
            "icons/clear-lg.png" => Some(include_bytes!("../../../assets/icons/clear-lg.png")),
            "icons/paste-lg.png" => Some(include_bytes!("../../../assets/icons/paste-lg.png")),
            "icons/conflict-lg.png" => {
                Some(include_bytes!("../../../assets/icons/conflict-lg.png"))
            }
            "icons/skip-lg.png" => Some(include_bytes!("../../../assets/icons/skip-lg.png")),
            "icons/rename-lg.png" => Some(include_bytes!("../../../assets/icons/rename-lg.png")),
            "icons/overwrite-lg.png" => {
                Some(include_bytes!("../../../assets/icons/overwrite-lg.png"))
            }
            "icons/add-lg.png" => Some(include_bytes!("../../../assets/icons/add-lg.png")),
            "icons/close-lg.png" => Some(include_bytes!("../../../assets/icons/close-lg.png")),
            "icons/folder-lg.png" => Some(include_bytes!("../../../assets/icons/folder-lg.png")),
            "icons/file-lg.png" => Some(include_bytes!("../../../assets/icons/file-lg.png")),
            "icons/drive-lg.png" => Some(include_bytes!("../../../assets/icons/drive-lg.png")),
            "icons/bin-lg.png" => Some(include_bytes!("../../../assets/icons/bin-lg.png")),
            "icons/settings-lg.png" => {
                Some(include_bytes!("../../../assets/icons/settings-lg.png"))
            }
            "icons/about-lg.png" => Some(include_bytes!("../../../assets/icons/about-lg.png")),
            "icons/error-lg.png" => Some(include_bytes!("../../../assets/icons/error-lg.png")),
            "icons/done-lg.png" => Some(include_bytes!("../../../assets/icons/done-lg.png")),
            "icons/image-flasher-lg.png" => {
                Some(include_bytes!("../../../assets/icons/image-flasher-lg.png"))
            }
            "icons/drive-backup-lg.png" => {
                Some(include_bytes!("../../../assets/icons/drive-backup-lg.png"))
            }
            "icons/flash-test-lg.png" => {
                Some(include_bytes!("../../../assets/icons/flash-test-lg.png"))
            }
            "icons/benchmark-lg.png" => {
                Some(include_bytes!("../../../assets/icons/benchmark-lg.png"))
            }
            "icons/checksums-lg.png" => {
                Some(include_bytes!("../../../assets/icons/checksums-lg.png"))
            }
            "icons/export-manifest-lg.png" => Some(include_bytes!(
                "../../../assets/icons/export-manifest-lg.png"
            )),
            "icons/speed-graph-lg.png" => {
                Some(include_bytes!("../../../assets/icons/speed-graph-lg.png"))
            }
            "icons/factory-reset-lg.png" => {
                Some(include_bytes!("../../../assets/icons/factory-reset-lg.png"))
            }
            // Official Papirus Yellow (GPL-3.0) full-color vector SVGs for File Explorer & Files
            "icons/papirus/folder.svg" => {
                Some(include_bytes!("../../../assets/icons/papirus/folder.svg"))
            }
            "icons/papirus/folder-home.svg" => Some(include_bytes!(
                "../../../assets/icons/papirus/folder-home.svg"
            )),
            "icons/papirus/folder-desktop.svg" => Some(include_bytes!(
                "../../../assets/icons/papirus/folder-desktop.svg"
            )),
            "icons/papirus/folder-documents.svg" => Some(include_bytes!(
                "../../../assets/icons/papirus/folder-documents.svg"
            )),
            "icons/papirus/folder-download.svg" => Some(include_bytes!(
                "../../../assets/icons/papirus/folder-download.svg"
            )),
            "icons/papirus/folder-pictures.svg" => Some(include_bytes!(
                "../../../assets/icons/papirus/folder-pictures.svg"
            )),
            "icons/papirus/folder-videos.svg" => Some(include_bytes!(
                "../../../assets/icons/papirus/folder-videos.svg"
            )),
            "icons/papirus/drive.svg" => {
                Some(include_bytes!("../../../assets/icons/papirus/drive.svg"))
            }
            "icons/papirus/file-generic.svg" => Some(include_bytes!(
                "../../../assets/icons/papirus/file-generic.svg"
            )),
            "icons/papirus/file-image.svg" => Some(include_bytes!(
                "../../../assets/icons/papirus/file-image.svg"
            )),
            "icons/papirus/file-video.svg" => Some(include_bytes!(
                "../../../assets/icons/papirus/file-video.svg"
            )),
            "icons/papirus/file-audio.svg" => Some(include_bytes!(
                "../../../assets/icons/papirus/file-audio.svg"
            )),
            "icons/papirus/file-archive.svg" => Some(include_bytes!(
                "../../../assets/icons/papirus/file-archive.svg"
            )),
            "icons/papirus/file-pdf.svg" => {
                Some(include_bytes!("../../../assets/icons/papirus/file-pdf.svg"))
            }
            "icons/papirus/file-code.svg" => Some(include_bytes!(
                "../../../assets/icons/papirus/file-code.svg"
            )),
            "icons/papirus/file-exec.svg" => Some(include_bytes!(
                "../../../assets/icons/papirus/file-exec.svg"
            )),
            _ => None,
        }
    }
}

impl AssetSource for EmbeddedAssets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        Ok(Self::get_bytes(path).map(Cow::Borrowed))
    }

    fn list(&self, _path: &str) -> Result<Vec<SharedString>> {
        Ok(Vec::new())
    }
}

/// Renders a Macrocopy UI icon OR a Papirus Yellow SVG if `name` starts with `"papirus:"`.
pub fn icon_img(name: &str, size_px: f32) -> Img {
    use gpui::Styled;
    let resource = if let Some(papirus_name) = name.strip_prefix("papirus:") {
        SharedString::from(format!("icons/papirus/{papirus_name}.svg"))
    } else if size_px >= 20.0 {
        SharedString::from(format!("icons/{name}-lg.png"))
    } else {
        SharedString::from(format!("icons/{name}.png"))
    };
    img(ImageSource::Resource(gpui::Resource::Embedded(resource)))
        .w(px(size_px))
        .h(px(size_px))
        .flex_shrink_0()
}

/// Picks the best Papirus Yellow / MIME SVG icon for a file extension.
pub fn papirus_file_icon(ext: Option<&str>, size_px: f32) -> Img {
    let key = match ext.map(|s| s.to_ascii_lowercase()).as_deref() {
        Some(
            "png" | "jpg" | "jpeg" | "gif" | "webp" | "svg" | "bmp" | "ico" | "tif" | "tiff"
            | "avif" | "heic" | "psd",
        ) => "papirus:file-image",
        Some("mp4" | "mkv" | "avi" | "mov" | "webm" | "wmv" | "flv" | "m4v") => {
            "papirus:file-video"
        }
        Some("mp3" | "wav" | "flac" | "ogg" | "m4a" | "aac" | "opus" | "wma") => {
            "papirus:file-audio"
        }
        Some("zip" | "rar" | "7z" | "tar" | "gz" | "xz" | "bz2" | "zst" | "iso" | "cab") => {
            "papirus:file-archive"
        }
        Some("pdf") => "papirus:file-pdf",
        Some(
            "rs" | "py" | "js" | "ts" | "tsx" | "jsx" | "c" | "cpp" | "cc" | "h" | "hpp" | "cs"
            | "go" | "zig" | "java" | "kt" | "swift" | "json" | "toml" | "yaml" | "yml" | "xml"
            | "html" | "css" | "scss" | "sh" | "bash" | "ps1" | "bat" | "cmd" | "sql" | "md"
            | "lua" | "rb" | "php",
        ) => "papirus:file-code",
        Some("exe" | "msi" | "dll" | "app" | "dmg" | "deb" | "rpm" | "appimage" | "bin") => {
            "papirus:file-exec"
        }
        _ => "papirus:file-generic",
    };
    icon_img(key, size_px)
}

pub fn branding_img(name: &str) -> Img {
    let resource = SharedString::from(format!("branding/{name}"));
    img(ImageSource::Resource(gpui::Resource::Embedded(resource)))
}
