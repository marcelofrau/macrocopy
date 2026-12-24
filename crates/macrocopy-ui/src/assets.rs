//! Embedded multi-scale visual assets for single-binary portable distribution.
//! Uses progressive-Lanczos 32x32 (@2x HiDPI) PNGs for small UI icons (14-20px)
//! and 64x64 PNGs for larger icons to eliminate GPU downscale aliasing.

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
            // Crisp 32x32 (@2x HiDPI for 14-20px UI rendering)
            "icons/copy.png" => Some(include_bytes!("../../../assets/icons/copy.png")),
            "icons/move.png" => Some(include_bytes!("../../../assets/icons/move.png")),
            "icons/sync.png" => Some(include_bytes!("../../../assets/icons/sync.png")),
            "icons/verify.png" => Some(include_bytes!("../../../assets/icons/verify.png")),
            "icons/play.png" => Some(include_bytes!("../../../assets/icons/play.png")),
            "icons/pause.png" => Some(include_bytes!("../../../assets/icons/pause.png")),
            "icons/retry.png" => Some(include_bytes!("../../../assets/icons/retry.png")),
            "icons/stop.png" => Some(include_bytes!("../../../assets/icons/stop.png")),
            "icons/folder.png" => Some(include_bytes!("../../../assets/icons/folder.png")),
            "icons/file.png" => Some(include_bytes!("../../../assets/icons/file.png")),
            "icons/drive.png" => Some(include_bytes!("../../../assets/icons/drive.png")),
            "icons/bin.png" => Some(include_bytes!("../../../assets/icons/bin.png")),
            "icons/settings.png" => Some(include_bytes!("../../../assets/icons/settings.png")),
            "icons/about.png" => Some(include_bytes!("../../../assets/icons/about.png")),
            "icons/error.png" => Some(include_bytes!("../../../assets/icons/error.png")),
            "icons/done.png" => Some(include_bytes!("../../../assets/icons/done.png")),
            // Crisp 64x64 (@2x HiDPI for 22-48px hero rendering)
            "icons/copy-lg.png" => Some(include_bytes!("../../../assets/icons/copy-lg.png")),
            "icons/move-lg.png" => Some(include_bytes!("../../../assets/icons/move-lg.png")),
            "icons/sync-lg.png" => Some(include_bytes!("../../../assets/icons/sync-lg.png")),
            "icons/verify-lg.png" => Some(include_bytes!("../../../assets/icons/verify-lg.png")),
            "icons/play-lg.png" => Some(include_bytes!("../../../assets/icons/play-lg.png")),
            "icons/pause-lg.png" => Some(include_bytes!("../../../assets/icons/pause-lg.png")),
            "icons/retry-lg.png" => Some(include_bytes!("../../../assets/icons/retry-lg.png")),
            "icons/stop-lg.png" => Some(include_bytes!("../../../assets/icons/stop-lg.png")),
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

/// Automatically picks the 32px or 64px progressive-Lanczos asset matching `size_px`
/// so icons render sharply without aliasing.
pub fn icon_img(name: &str, size_px: f32) -> Img {
    use gpui::Styled;
    let resource = if size_px > 20.0 {
        SharedString::from(format!("icons/{name}-lg.png"))
    } else {
        SharedString::from(format!("icons/{name}.png"))
    };
    img(ImageSource::Resource(gpui::Resource::Embedded(resource)))
        .w(px(size_px))
        .h(px(size_px))
        .flex_shrink_0()
}

pub fn branding_img(name: &str) -> Img {
    let resource = SharedString::from(format!("branding/{name}"));
    img(ImageSource::Resource(gpui::Resource::Embedded(resource)))
}
