//! Dedicated full-window Power Tool workspaces:
//! - `FastDelete`: multi-threaded parallel file & folder tree deletion
//! - `Disk Formatter`: GUIFormat-style FAT32 (> 32 GB up to 2 TB), exFAT, NTFS with clean drive list
//! - `FATSorter`: physical FAT32 directory table sorter for retro consoles & legacy devices

use crate::app::MacrocopyApp;
use crate::assets::{icon_img, papirus_file_icon};
use crate::widgets::anim::{animate_gentle_float, animate_pulse_glow};
use gpui::{
    Animation, AnimationExt as _, AnyElement, Context, FontWeight, KeyDownEvent, SharedString,
    bounce, div, ease_in_out, prelude::*, px, relative, uniform_list,
};
use macrocopy_core::fat_sorter::FatSortOrder;
use macrocopy_core::formatter::{
    ClusterSize, FilesystemType, compute_fat32_geometry, validate_format_target,
};
use macrocopy_core::telemetry::format_bytes;
use std::time::Duration;

/// Clean full-height scrollable Drive List Table shared by Disk Formatter and FATSorter.
fn render_drive_column(app: &MacrocopyApp, cx: &mut Context<MacrocopyApp>) -> AnyElement {
    let theme = app.theme();
    let vol_count = app.volumes.len();

    let drive_list = uniform_list(
        "tools-drive-list",
        vol_count,
        cx.processor(|this, range: std::ops::Range<usize>, _window, cx| {
            let theme = this.theme();
            let mut rows = Vec::with_capacity(range.len());

            for i in range {
                let Some(vol) = this.volumes.get(i) else {
                    continue;
                };
                let is_safe = validate_format_target(&vol.path).is_ok();
                let selected = this.tool_volume.as_ref() == Some(&vol.path);
                let vpath = vol.path.clone();

                let used_frac = match (vol.total_bytes, vol.free_bytes) {
                    (Some(t), Some(f)) if t > 0 => {
                        ((t.saturating_sub(f)) as f64 / t as f64).clamp(0.0, 1.0) as f32
                    }
                    _ => 0.0,
                };
                let cap_label = match (vol.free_bytes, vol.total_bytes) {
                    (Some(f), Some(t)) => {
                        format!("{} free / {}", format_bytes(f), format_bytes(t))
                    }
                    _ => "Mounted volume".to_string(),
                };

                let row_bg = if selected {
                    theme.sel_fill
                } else {
                    theme.bg_panel
                };
                let title_col = if selected {
                    theme.sel_text
                } else if !is_safe {
                    theme.text_muted
                } else {
                    theme.text_primary
                };
                let sub_col = if selected {
                    theme.sel_muted
                } else {
                    theme.text_muted
                };
                let track_col = if selected {
                    theme.sel_track
                } else {
                    theme.bg_app
                };
                let fill_col = if selected {
                    theme.sel_text
                } else if !is_safe {
                    theme.text_muted
                } else if used_frac > 0.9 {
                    theme.accent_red
                } else {
                    theme.accent_teal
                };

                rows.push(
                    div()
                        .id(("drive-col-row", i))
                        .flex()
                        .flex_col()
                        .justify_center()
                        .w_full()
                        .h(px(74.0))
                        .px_3p5()
                        .py_2()
                        .gap_1p5()
                        .cursor_pointer()
                        .when(selected, |el| {
                            el.bg(theme.grad_selected_row())
                                .border_b_1()
                                .border_color(theme.sel_fill)
                        })
                        .when(!selected, |el| {
                            el.bg(row_bg)
                                .border_b_1()
                                .border_color(theme.border)
                                .hover(|s| {
                                    s.bg(if !is_safe {
                                        theme.bg_panel
                                    } else {
                                        theme.bg_hover
                                    })
                                })
                        })
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if is_safe {
                                this.tool_volume = Some(vpath.clone());
                                this.format_armed = false;
                                cx.notify();
                            }
                        }))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap_2()
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap_2()
                                        .min_w_0()
                                        .child(icon_img("papirus:drive", 20.0))
                                        .child(
                                            div()
                                                .text_sm()
                                                .font_weight(if selected {
                                                    FontWeight::BOLD
                                                } else {
                                                    FontWeight::SEMIBOLD
                                                })
                                                .text_color(title_col)
                                                .overflow_hidden()
                                                .whitespace_nowrap()
                                                .child(vol.label.clone()),
                                        ),
                                )
                                .when(selected, |el| {
                                    el.child(
                                        div()
                                            .px_2()
                                            .py_0p5()
                                            .rounded_sm()
                                            .bg(theme.sel_text)
                                            .text_xs()
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(theme.sel_fill)
                                            .flex_shrink_0()
                                            .child("ACTIVE"),
                                    )
                                })
                                .when(!is_safe, |el| {
                                    el.child(
                                        div()
                                            .px_1p5()
                                            .py_0p5()
                                            .rounded_sm()
                                            .bg(theme.bg_app)
                                            .text_xs()
                                            .text_color(theme.text_muted)
                                            .flex_shrink_0()
                                            .child("OS Locked"),
                                    )
                                }),
                        )
                        .child(
                            div()
                                .w_full()
                                .h(px(5.0))
                                .rounded_full()
                                .bg(track_col)
                                .overflow_hidden()
                                .child(div().h_full().w(relative(used_frac)).bg(fill_col)),
                        )
                        .child(
                            div()
                                .text_xs()
                                .font_weight(if selected {
                                    FontWeight::MEDIUM
                                } else {
                                    FontWeight::NORMAL
                                })
                                .text_color(sub_col)
                                .child(cap_label),
                        ),
                );
            }
            rows
        }),
    )
    .size_full();

    div()
        .flex()
        .flex_col()
        .w(px(340.0))
        .flex_shrink_0()
        .h_full()
        .bg(theme.bg_panel)
        .border_r_1()
        .border_color(theme.border)
        .overflow_hidden()
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .h(px(40.0))
                .px_3p5()
                .border_b_1()
                .border_color(theme.border)
                .child(
                    div()
                        .text_xs()
                        .font_weight(FontWeight::BOLD)
                        .text_color(theme.text_muted)
                        .child(format!("STORAGE VOLUMES ({vol_count})")),
                )
                .child(
                    div()
                        .id("tools-refresh-vols")
                        .flex()
                        .items_center()
                        .gap_1p5()
                        .px_2p5()
                        .py_1()
                        .rounded_md()
                        .cursor_pointer()
                        .bg(theme.bg_card)
                        .border_1()
                        .border_color(theme.border)
                        .text_xs()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(theme.text_secondary)
                        .hover(|s| {
                            s.bg(theme.bg_hover)
                                .border_color(theme.accent_teal)
                                .text_color(theme.text_primary)
                        })
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.reload_volumes(cx);
                        }))
                        .child(icon_img("retry", 20.0))
                        .child(app.tr().reload()),
                ),
        )
        .child(
            div()
                .flex_1()
                .min_h_0()
                .w_full()
                .overflow_hidden()
                .child(drive_list),
        )
        .into_any_element()
}

/// Full-window dedicated FastDelete workspace.
pub fn render_fast_delete_workspace(
    app: &MacrocopyApp,
    cx: &mut Context<MacrocopyApp>,
) -> AnyElement {
    let theme = app.theme();
    let count = app.fast_delete_targets.len();
    let thread_choices: [(&str, Option<usize>); 4] = [
        ("Auto", None),
        ("4 Threads", Some(4)),
        ("8 Threads", Some(8)),
        ("16 Threads", Some(16)),
    ];

    let list_body = if count == 0 {
        div()
            .id("fd-empty-drop")
            .flex()
            .flex_col()
            .size_full()
            .items_center()
            .justify_center()
            .gap_2()
            .cursor_pointer()
            .on_click(cx.listener(|this, _, _, cx| {
                if !this.has_open_modal() {
                    this.open_source_picker_for_delete(cx);
                }
            }))
            .child(animate_gentle_float(
                div()
                    .flex()
                    .items_center()
                    .justify_center()
                    .w(px(76.0))
                    .h(px(76.0))
                    .rounded_full()
                    .bg(gpui::rgba(0xf8717122))
                    .border_1()
                    .border_color(theme.accent_red)
                    .child(animate_pulse_glow(
                        div()
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(icon_img("fast-delete", 44.0)),
                        "fd-empty-glow",
                        2200,
                        0.82,
                    )),
                "fd-empty-float",
            ))
            .child(
                div()
                    .text_sm()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(theme.text_secondary)
                    .child("Drop files or folders here for parallel FastDelete"),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(theme.accent_teal)
                    .child("Or click here / + Add Targets to browse folders to shred"),
            )
            .into_any_element()
    } else {
        uniform_list(
            "fd-targets-list",
            count,
            cx.processor(|this, range: std::ops::Range<usize>, _window, cx| {
                let theme = this.theme();
                let mut rows = Vec::with_capacity(range.len());
                for ix in range {
                    let Some(path) = this.fast_delete_targets.get(ix) else {
                        continue;
                    };
                    let is_dir = path.is_dir();
                    let ext = path.extension().and_then(|e| e.to_str());
                    let rm_path = path.clone();
                    rows.push(
                        div()
                            .id(("fd-row", ix))
                            .flex()
                            .items_center()
                            .justify_between()
                            .w_full()
                            .h(px(30.0))
                            .px_4()
                            .gap_2()
                            .bg(if ix % 2 == 1 {
                                theme.bg_row_alt
                            } else {
                                theme.bg_app
                            })
                            .border_b_1()
                            .border_color(theme.bg_panel)
                            .hover(|s| s.bg(theme.bg_hover))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .flex_1()
                                    .min_w_0()
                                    .child(if is_dir {
                                        icon_img("papirus:folder", 16.0)
                                    } else {
                                        papirus_file_icon(ext, 16.0)
                                    })
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .overflow_hidden()
                                            .whitespace_nowrap()
                                            .text_xs()
                                            .text_color(theme.text_primary)
                                            .child(path.display().to_string()),
                                    ),
                            )
                            .child(
                                div()
                                    .id(("fd-rm", ix))
                                    .px_1p5()
                                    .cursor_pointer()
                                    .text_xs()
                                    .text_color(theme.text_muted)
                                    .hover(|s| s.text_color(theme.accent_red))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.fast_delete_targets.retain(|p| p != &rm_path);
                                        this.fast_delete_armed = false;
                                        cx.notify();
                                    }))
                                    .child("×"),
                            ),
                    );
                }
                rows
            }),
        )
        .size_full()
        .into_any_element()
    };

    div()
        .flex()
        .flex_col()
        .flex_1()
        .min_h_0()
        .w_full()
        .bg(theme.bg_app)
        .overflow_hidden()
        // Dedicated FastDelete Command Bar
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .w_full()
                .px_4()
                .py_3()
                .bg(theme.bg_panel)
                .border_b_1()
                .border_color(theme.border)
                .gap_3()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2p5()
                        .child(icon_img("fast-delete", 26.0))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .child(
                                    div()
                                        .text_sm()
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(theme.text_primary)
                                        .child("FastDelete — Multi-Threaded Parallel Deletion"),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(theme.text_muted)
                                        .child("Bypasses Recycle Bin, clears read-only flags & handles paths > 260 chars in parallel."),
                                ),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(
                            div()
                                .id("fd-add-btn")
                                .flex()
                                .items_center()
                                .gap_2()
                                .px_4()
                                .py_2()
                                .rounded_md()
                                .cursor_pointer()
                                .bg(theme.bg_card)
                                .border_1()
                                .border_color(theme.border)
                                .text_sm()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(theme.text_primary)
                                .hover(|s| s.bg(theme.bg_hover).border_color(theme.accent_teal))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.open_source_picker_for_delete(cx);
                                }))
                                .child(icon_img("add", 24.0))
                                .child("Add Targets"),
                        )
                        .when(!app.fast_delete_armed, |el| {
                            el.child(
                                div()
                                    .id("fd-arm-btn")
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .px_4()
                                    .py_2()
                                    .rounded_md()
                                    .cursor_pointer()
                                    .bg(theme.bg_card)
                                    .border_1()
                                    .border_color(theme.accent_red)
                                    .text_sm()
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(theme.accent_red)
                                    .hover(|s| s.bg(theme.bg_hover))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        if !this.tool_busy && !this.fast_delete_targets.is_empty() {
                                            this.fast_delete_armed = true;
                                            cx.notify();
                                        }
                                    }))
                                    .child(icon_img("fast-delete", 24.0))
                                    .child(format!("Arm FastDelete ({count})")),
                            )
                        })
                        .when(app.fast_delete_armed, |el| {
                            el.child(
                                div()
                                    .id("fd-cancel-arm")
                                    .flex()
                                    .items_center()
                                    .gap_1p5()
                                    .px_3p5()
                                    .py_2()
                                    .rounded_md()
                                    .cursor_pointer()
                                    .bg(theme.bg_card)
                                    .border_1()
                                    .border_color(theme.border)
                                    .text_sm()
                                    .text_color(theme.text_secondary)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.fast_delete_armed = false;
                                        cx.notify();
                                    }))
                                    .child(icon_img("close", 22.0))
                                    .child("Cancel"),
                            )
                            .child(animate_pulse_glow(
                                div()
                                    .id("fd-confirm-exec")
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .px_4()
                                    .py_2()
                                    .rounded_md()
                                    .cursor_pointer()
                                    .bg(theme.grad_red())
                                    .border_1()
                                    .border_color(theme.accent_red)
                                    .shadow_sm()
                                    .text_sm()
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(theme.titlebar_text)
                                    .hover(|s| s.opacity(0.92))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.run_fast_delete(cx);
                                    }))
                                    .child(icon_img("fast-delete", 24.0))
                                    .child(format!("Permanently Delete ({count})")),
                                "fd-armed-pulse",
                                850,
                                0.78,
                            ))
                        }),
                ),
        )
        // Thread tuning + clear strip
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .h(px(34.0))
                .px_4()
                .bg(theme.bg_app)
                .border_b_1()
                .border_color(theme.border)
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_1p5()
                        .child(
                            div()
                                .text_xs()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(theme.text_muted)
                                .mr_1()
                                .child("Workers:"),
                        )
                        .children(thread_choices.iter().enumerate().map(|(i, &(lbl, val))| {
                            let active = app.fast_delete_threads == val;
                            div()
                                .id(("fd-thr", i))
                                .px_2()
                                .py_0p5()
                                .rounded_sm()
                                .cursor_pointer()
                                .bg(if active {
                                    theme.accent_teal_soft
                                } else {
                                    theme.bg_panel
                                })
                                .text_xs()
                                .text_color(if active {
                                    theme.accent_teal
                                } else {
                                    theme.text_secondary
                                })
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.fast_delete_threads = val;
                                    cx.notify();
                                }))
                                .child(lbl)
                        })),
                )
                .when(count > 0, |el| {
                    el.child(
                        div()
                            .id("fd-clear-all")
                            .flex()
                            .items_center()
                            .gap_1p5()
                            .px_2p5()
                            .py_1()
                            .rounded_md()
                            .cursor_pointer()
                            .bg(theme.bg_panel)
                            .border_1()
                            .border_color(theme.border)
                            .text_xs()
                            .text_color(theme.accent_red)
                            .hover(|s| s.bg(theme.bg_hover))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.fast_delete_targets.clear();
                                this.fast_delete_armed = false;
                                cx.notify();
                            }))
                            .child(icon_img("clear", 20.0))
                            .child("Clear List"),
                    )
                }),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_h_0()
                .w_full()
                .child(list_body),
        )
        .when_some(app.tool_status.clone(), |el, msg| {
            el.child(
                div()
                    .px_4()
                    .py_2()
                    .bg(theme.bg_panel)
                    .border_t_1()
                    .border_color(theme.border)
                    .text_xs()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(if app.tool_busy {
                        theme.accent_amber
                    } else {
                        theme.accent_teal
                    })
                    .child(msg),
            )
        })
        .into_any_element()
}

/// Full-window dedicated GUIFormat-style Disk Formatter workspace.
pub fn render_formatter_workspace(
    app: &MacrocopyApp,
    cx: &mut Context<MacrocopyApp>,
) -> AnyElement {
    let theme = app.theme();
    let selected_vol = app
        .tool_volume
        .as_ref()
        .and_then(|p| app.volumes.iter().find(|v| &v.path == p));

    let vol_title = selected_vol
        .map(|v| v.label.clone())
        .unwrap_or_else(|| "Select a non-system volume on the left".to_string());

    let fat32_preview = selected_vol.and_then(|v| {
        if app.format_fs == FilesystemType::Fat32 {
            v.total_bytes
                .and_then(|b| compute_fat32_geometry(b, app.format_cluster).ok())
        } else {
            None
        }
    });

    let form_row = |label: &'static str, content: AnyElement| {
        div()
            .flex()
            .items_center()
            .w_full()
            .py_3()
            .px_5()
            .border_b_1()
            .border_color(theme.border)
            .gap_4()
            .child(
                div()
                    .w(px(165.0))
                    .flex_shrink_0()
                    .text_xs()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(theme.text_secondary)
                    .child(label),
            )
            .child(div().flex_1().child(content))
    };

    div()
        .flex()
        .flex_1()
        .min_h_0()
        .w_full()
        .bg(theme.bg_app)
        .overflow_hidden()
        .child(render_drive_column(app, cx))
        .child(
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_w_0()
                .h_full()
                .overflow_hidden()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .px_5()
                        .py_3p5()
                        .bg(theme.bg_panel)
                        .border_b_1()
                        .border_color(theme.border)
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_2p5()
                                .child(icon_img("disk-format", 26.0))
                                .child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .child(
                                            div()
                                                .text_sm()
                                                .font_weight(FontWeight::BOLD)
                                                .text_color(theme.text_primary)
                                                .child("Disk Formatter — GUIFormat FAT32 (> 32 GB up to 2 TB), exFAT & NTFS"),
                                        )
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(theme.text_muted)
                                                .child("Pure-Rust FAT32 formatter built for retro consoles, SD cards, flashcarts & legacy hardware."),
                                        ),
                                ),
                        ),
                )
                .child(form_row(
                    "Selected Drive",
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .text_sm()
                        .font_weight(FontWeight::BOLD)
                        .text_color(if selected_vol.is_some() {
                            theme.accent_teal
                        } else {
                            theme.text_muted
                        })
                        .child(vol_title.clone())
                        .into_any_element(),
                ))
                .child(form_row(
                    "File System",
                    div()
                        .flex()
                        .gap_2()
                        .children(FilesystemType::all().iter().enumerate().map(|(i, &fs)| {
                            let active = app.format_fs == fs;
                            div()
                                .id(("fmt-ws-fs", i))
                                .px_3p5()
                                .py_2()
                                .rounded_md()
                                .cursor_pointer()
                                .when(active, |el| {
                                    el.bg(theme.grad_active_pill())
                                        .border_1()
                                        .border_color(theme.accent_teal)
                                })
                                .when(!active, |el| {
                                    el.bg(theme.bg_panel)
                                        .border_1()
                                        .border_color(theme.border)
                                        .hover(|s| s.bg(theme.bg_hover))
                                })
                                .text_sm()
                                .font_weight(if active {
                                    FontWeight::BOLD
                                } else {
                                    FontWeight::MEDIUM
                                })
                                .text_color(if active {
                                    theme.accent_teal
                                } else {
                                    theme.text_primary
                                })
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.format_fs = fs;
                                    this.format_armed = false;
                                    cx.notify();
                                }))
                                .child(fs.label())
                        }))
                        .into_any_element(),
                ))
                .child(form_row(
                    "Allocation Unit Size",
                    div()
                        .flex()
                        .flex_wrap()
                        .gap_1p5()
                        .children(ClusterSize::all().iter().enumerate().map(|(i, &cs)| {
                            let active = app.format_cluster == cs;
                            div()
                                .id(("fmt-ws-cs", i))
                                .px_3()
                                .py_1p5()
                                .rounded_md()
                                .cursor_pointer()
                                .when(active, |el| {
                                    el.bg(theme.grad_active_pill())
                                        .border_1()
                                        .border_color(theme.accent_teal)
                                })
                                .when(!active, |el| {
                                    el.bg(theme.bg_panel)
                                        .border_1()
                                        .border_color(theme.border)
                                        .hover(|s| s.bg(theme.bg_hover))
                                })
                                .text_xs()
                                .text_color(if active {
                                    theme.accent_teal
                                } else {
                                    theme.text_primary
                                })
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.format_cluster = cs;
                                    cx.notify();
                                }))
                                .child(cs.label())
                        }))
                        .into_any_element(),
                ))
                .child(form_row(
                    "Volume Label",
                    div()
                        .id("fmt-label-input")
                        .flex()
                        .items_center()
                        .w(px(260.0))
                        .h(px(32.0))
                        .px_2p5()
                        .rounded_sm()
                        .bg(theme.bg_panel)
                        .border_1()
                        .border_color(theme.border_accent)
                        .cursor_text()
                        .track_focus(&app.format_label_focus)
                        .on_click(cx.listener(|this, _, window, cx| {
                            window.focus(&this.format_label_focus, cx);
                        }))
                        .on_key_down(cx.listener(|this, ev: &KeyDownEvent, window, cx| {
                            this.handle_format_label_key(ev, window, cx);
                        }))
                        .child(
                            div()
                                .text_xs()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(if app.format_label.is_empty() {
                                    theme.text_muted
                                } else {
                                    theme.text_primary
                                })
                                .child(if app.format_label.is_empty() {
                                    "Click & type label (e.g. RETRO_SD)".to_string()
                                } else {
                                    app.format_label.clone()
                                }),
                        )
                        .child(
                            div()
                                .w(px(2.0))
                                .h(px(13.0))
                                .ml_0p5()
                                .bg(theme.accent_teal)
                                .with_animation(
                                    "fmt-lbl-caret",
                                    Animation::new(Duration::from_millis(700))
                                        .repeat()
                                        .with_easing(bounce(ease_in_out)),
                                    |el, d| el.opacity(d),
                                ),
                        )
                        .into_any_element(),
                ))
                .when_some(fat32_preview, |el, geom| {
                    el.child(form_row(
                        "FAT32 Geometry Preview",
                        div()
                            .flex()
                            .flex_wrap()
                            .gap_4()
                            .text_xs()
                            .text_color(theme.text_secondary)
                            .child(format!("Cluster: {} B", geom.sectors_per_cluster as u32 * 512))
                            .child(format!("Clusters: {}", geom.total_clusters))
                            .child(format!("FAT Table: {} sectors × 2", geom.fat_size_sectors))
                            .child("Backup Boot: Sector 6")
                            .into_any_element(),
                    ))
                })
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .px_5()
                        .py_4()
                        .child(
                            div()
                                .text_xs()
                                .text_color(theme.accent_amber)
                                .child("Warning: Formatting permanently erases all data on the selected volume. Run as Administrator on Windows."),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_2()
                                .when(!app.format_armed, |el| {
                                    el.child(
                                        div()
                                            .id("fmt-ws-arm")
                                            .flex()
                                            .items_center()
                                            .gap_2()
                                            .px_5()
                                            .py_2p5()
                                            .rounded_md()
                                            .cursor_pointer()
                                            .bg(theme.bg_panel)
                                            .border_1()
                                            .border_color(theme.accent_amber)
                                            .text_sm()
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(theme.accent_amber)
                                            .hover(|s| s.bg(theme.bg_hover))
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                if !this.tool_busy && this.tool_volume.is_some() {
                                                    this.format_armed = true;
                                                    cx.notify();
                                                }
                                            }))
                                            .child(icon_img("disk-format", 24.0))
                                            .child("Arm Format..."),
                                    )
                                })
                                .when(app.format_armed, |el| {
                                    el.child(
                                        div()
                                            .id("fmt-ws-cancel")
                                            .flex()
                                            .items_center()
                                            .gap_1p5()
                                            .px_3p5()
                                            .py_2()
                                            .rounded_md()
                                            .cursor_pointer()
                                            .bg(theme.bg_panel)
                                            .border_1()
                                            .border_color(theme.border)
                                            .text_sm()
                                            .text_color(theme.text_secondary)
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.format_armed = false;
                                                cx.notify();
                                            }))
                                            .child(icon_img("close", 22.0))
                                            .child("Cancel"),
                                    )
                                    .child(animate_pulse_glow(
                                        div()
                                            .id("fmt-ws-exec")
                                            .flex()
                                            .items_center()
                                            .gap_2()
                                            .px_5()
                                            .py_2p5()
                                            .rounded_md()
                                            .cursor_pointer()
                                            .bg(theme.grad_red())
                                            .border_1()
                                            .border_color(theme.accent_red)
                                            .shadow_sm()
                                            .text_sm()
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(theme.titlebar_text)
                                            .hover(|s| s.opacity(0.92))
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.run_format_volume(cx);
                                            }))
                                            .child(icon_img("disk-format", 24.0))
                                            .child(SharedString::from(format!(
                                                "Erase & Format {vol_title}"
                                            ))),
                                        "fmt-armed-pulse",
                                        850,
                                        0.78,
                                    ))
                                }),
                        ),
                )
                .child(div().flex_1())
                .when_some(app.tool_status.clone(), |el, msg| {
                    el.child(
                        div()
                            .px_5()
                            .py_2p5()
                            .bg(theme.bg_panel)
                            .border_t_1()
                            .border_color(theme.border)
                            .text_xs()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(if app.tool_busy {
                                theme.accent_amber
                            } else {
                                theme.accent_teal
                            })
                            .child(msg),
                    )
                }),
        )
        .into_any_element()
}

/// Full-window dedicated FATSorter workspace.
pub fn render_fatsorter_workspace(
    app: &MacrocopyApp,
    cx: &mut Context<MacrocopyApp>,
) -> AnyElement {
    let theme = app.theme();
    let selected_vol = app
        .tool_volume
        .as_ref()
        .and_then(|p| app.volumes.iter().find(|v| &v.path == p));

    let vol_title = selected_vol
        .map(|v| v.label.clone())
        .unwrap_or_else(|| "Select a FAT32 volume on the left".to_string());

    let form_row = |label: &'static str, content: AnyElement| {
        div()
            .flex()
            .items_center()
            .w_full()
            .py_3()
            .px_5()
            .border_b_1()
            .border_color(theme.border)
            .gap_4()
            .child(
                div()
                    .w(px(165.0))
                    .flex_shrink_0()
                    .text_xs()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(theme.text_secondary)
                    .child(label),
            )
            .child(div().flex_1().child(content))
    };

    div()
        .flex()
        .flex_1()
        .min_h_0()
        .w_full()
        .bg(theme.bg_app)
        .overflow_hidden()
        .child(render_drive_column(app, cx))
        .child(
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_w_0()
                .h_full()
                .overflow_hidden()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2p5()
                        .px_5()
                        .py_3p5()
                        .bg(theme.bg_panel)
                        .border_b_1()
                        .border_color(theme.border)
                        .child(icon_img("fat-sorter", 26.0))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .child(
                                    div()
                                        .text_sm()
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(theme.text_primary)
                                        .child("FATSorter — Physical FAT32 Directory Table Sorter"),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(theme.text_muted)
                                        .child("Physically reorders FAT32 directory entries so legacy consoles, flashcarts & car stereos list files in order."),
                                ),
                        ),
                )
                .child(form_row(
                    "Selected FAT32 Volume",
                    div()
                        .text_sm()
                        .font_weight(FontWeight::BOLD)
                        .text_color(if selected_vol.is_some() {
                            theme.accent_teal
                        } else {
                            theme.text_muted
                        })
                        .child(vol_title)
                        .into_any_element(),
                ))
                .child(form_row(
                    "Sort Order",
                    div()
                        .flex()
                        .gap_2()
                        .children(FatSortOrder::all().iter().enumerate().map(|(i, &ord)| {
                            let active = app.fatsort_opts.order == ord;
                            div()
                                .id(("fs-ws-ord", i))
                                .px_3p5()
                                .py_2()
                                .rounded_md()
                                .cursor_pointer()
                                .when(active, |el| {
                                    el.bg(theme.grad_active_pill())
                                        .border_1()
                                        .border_color(theme.accent_teal)
                                })
                                .when(!active, |el| {
                                    el.bg(theme.bg_panel)
                                        .border_1()
                                        .border_color(theme.border)
                                        .hover(|s| s.bg(theme.bg_hover))
                                })
                                .text_sm()
                                .font_weight(if active {
                                    FontWeight::BOLD
                                } else {
                                    FontWeight::MEDIUM
                                })
                                .text_color(if active {
                                    theme.accent_teal
                                } else {
                                    theme.text_primary
                                })
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.fatsort_opts.order = ord;
                                    cx.notify();
                                }))
                                .child(ord.label())
                        }))
                        .into_any_element(),
                ))
                .child(form_row(
                    "Directory Rules",
                    div()
                        .flex()
                        .gap_3()
                        .child(
                            div()
                                .id("fs-ws-folders")
                                .flex()
                                .items_center()
                                .gap_2()
                                .cursor_pointer()
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.fatsort_opts.folders_first =
                                        !this.fatsort_opts.folders_first;
                                    cx.notify();
                                }))
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .w(px(14.0))
                                        .h(px(14.0))
                                        .rounded_sm()
                                        .bg(if app.fatsort_opts.folders_first {
                                            theme.accent_teal
                                        } else {
                                            theme.bg_panel
                                        })
                                        .border_1()
                                        .border_color(theme.border_accent)
                                        .text_xs()
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(theme.bg_app)
                                        .child(if app.fatsort_opts.folders_first {
                                            "x"
                                        } else {
                                            ""
                                        }),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(theme.text_primary)
                                        .child("Sort folders before files"),
                                ),
                        )
                        .child(
                            div()
                                .id("fs-ws-rec")
                                .flex()
                                .items_center()
                                .gap_2()
                                .cursor_pointer()
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.fatsort_opts.recursive = !this.fatsort_opts.recursive;
                                    cx.notify();
                                }))
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .w(px(14.0))
                                        .h(px(14.0))
                                        .rounded_sm()
                                        .bg(if app.fatsort_opts.recursive {
                                            theme.accent_teal
                                        } else {
                                            theme.bg_panel
                                        })
                                        .border_1()
                                        .border_color(theme.border_accent)
                                        .text_xs()
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(theme.bg_app)
                                        .child(if app.fatsort_opts.recursive { "x" } else { "" }),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(theme.text_primary)
                                        .child("Sort all subdirectories recursively"),
                                ),
                        )
                        .into_any_element(),
                ))
                .child(form_row(
                    "Integrity Guarantees",
                    div()
                        .text_xs()
                        .text_color(theme.text_muted)
                        .child("Atomically keeps Long File Name (LFN 0x0F) entries bound to their 8.3 SFN entry, pins Volume Label + `.` / `..`, and compacts deleted slots.")
                        .into_any_element(),
                ))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_end()
                        .gap_2()
                        .px_5()
                        .py_4()
                        .child(
                            div()
                                .id("fs-ws-dry")
                                .flex()
                                .items_center()
                                .gap_2()
                                .px_4()
                                .py_2p5()
                                .rounded_md()
                                .cursor_pointer()
                                .bg(theme.bg_panel)
                                .border_1()
                                .border_color(theme.border)
                                .text_sm()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(theme.text_primary)
                                .hover(|s| s.bg(theme.bg_hover))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.run_fatsort(true, cx);
                                }))
                                .child(icon_img("dry-run", 24.0))
                                .child("Preview (Dry Run)"),
                        )
                        .child(
                            div()
                                .id("fs-ws-exec")
                                .flex()
                                .items_center()
                                .gap_2()
                                .px_5()
                                .py_2p5()
                                .rounded_md()
                                .cursor_pointer()
                                .bg(theme.grad_teal())
                                .border_1()
                                .border_color(theme.accent_teal)
                                .shadow_sm()
                                .text_sm()
                                .font_weight(FontWeight::BOLD)
                                .text_color(theme.bg_app)
                                .hover(|s| s.opacity(0.92))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.run_fatsort(false, cx);
                                }))
                                .child(icon_img("fat-sorter", 24.0))
                                .child("Sort FAT32 Volume"),
                        ),
                )
                .child(div().flex_1())
                .when_some(app.tool_status.clone(), |el, msg| {
                    el.child(
                        div()
                            .px_5()
                            .py_2p5()
                            .bg(theme.bg_panel)
                            .border_t_1()
                            .border_color(theme.border)
                            .text_xs()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(if app.tool_busy {
                                theme.accent_amber
                            } else {
                                theme.accent_teal
                            })
                            .child(msg),
                    )
                }),
        )
        .into_any_element()
}
