#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod assets;
mod i18n;
mod theme;
mod views;
mod widgets;

use app::MacrocopyApp;
use assets::EmbeddedAssets;
use gpui::{
    App, AppContext, Bounds, TaskExt, TitlebarOptions, WindowBounds, WindowOptions, point, px, size,
};
use gpui_platform::application;

fn main() {
    // Initialize portable rotating logger (`macrocopy.log`) & global panic crash hook
    // BEFORE launching the GPU window so even early startup panics are captured & recoverable.
    let cfg_path = macrocopy_core::job::AppConfig::resolve_config_path();
    macrocopy_core::diagnostics::init_diagnostics(&cfg_path);

    application()
        .with_assets(EmbeddedAssets)
        .run(|cx: &mut App| {
            let bounds = Bounds::centered(None, size(px(1340.0), px(840.0)), cx);
            cx.open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    titlebar: Some(TitlebarOptions {
                        title: Some("Macrocopy".into()),
                        appears_transparent: true,
                        traffic_light_position: Some(point(px(12.0), px(12.0))),
                    }),
                    ..Default::default()
                },
                |_window, cx| cx.new(MacrocopyApp::new),
            )
            .detach_and_log_err(cx);
            cx.activate(true);
        });
}
