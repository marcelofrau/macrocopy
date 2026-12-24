//! Flat Disk & Storage Power Tools tab:
//! - FastDelete: multi-threaded parallel deletion of queued items
//! - Disk Formatter (GUIFormat-style): FAT32 > 32 GB up to 2 TB, exFAT, NTFS with OS drive lock
//! - FATSorter: physical FAT32 directory table sorter for retro consoles & legacy hardware

use crate::app::MacrocopyApp;
use crate::assets::icon_img;
use gpui::{AnyElement, Context, FontWeight, SharedString, div, prelude::*};
use macrocopy_core::fat_sorter::FatSortOrder;
use macrocopy_core::formatter::{ClusterSize, FilesystemType, validate_format_target};
use macrocopy_core::planner::summarize_plan;
use macrocopy_core::telemetry::format_bytes;

pub fn render_tools_tab(app: &MacrocopyApp, cx: &mut Context<MacrocopyApp>) -> AnyElement {
    let theme = app.theme();
    let plan = summarize_plan(&app.queue);
    let busy = app.tool_busy;

    let section_hdr = |icon: &'static str, title: &'static str, subtitle: &'static str| {
        div()
            .flex()
            .items_center()
            .justify_between()
            .w_full()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(icon_img(icon, 18.0))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .child(
                                div()
                                    .text_sm()
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(theme.text_primary)
                                    .child(title),
                            )
                            .child(div().text_xs().text_color(theme.text_muted).child(subtitle)),
                    ),
            )
    };

    // --- 1. FastDelete Section ---
    let fast_delete_sec = div()
        .flex()
        .flex_col()
        .w_full()
        .px_4()
        .py_3()
        .gap_2()
        .border_b_1()
        .border_color(theme.border)
        .child(section_hdr(
            "stop",
            "FastDelete — Multi-Threaded Parallel Deletion",
            "Deletes massive folder trees in parallel, bypassing read-only locks & 260-char path limits.",
        ))
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap_3()
                .child(
                    div()
                        .text_xs()
                        .text_color(theme.text_secondary)
                        .child(if plan.enabled_files > 0 {
                            format!(
                                "Targets from active queue: {} file(s) ({})",
                                plan.enabled_files,
                                format_bytes(plan.enabled_bytes)
                            )
                        } else {
                            "Add files or folders to the active queue (Source or drag & drop) to FastDelete them.".to_string()
                        }),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .when(!app.fast_delete_armed, |el| {
                            el.child(
                                div()
                                    .id("tool-fd-arm")
                                    .px_3()
                                    .py_1()
                                    .rounded_sm()
                                    .cursor_pointer()
                                    .bg(theme.bg_panel)
                                    .border_1()
                                    .border_color(theme.accent_red)
                                    .text_xs()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(theme.accent_red)
                                    .hover(|s| s.bg(theme.bg_hover))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        if !this.tool_busy && !this.queue.is_empty() {
                                            this.fast_delete_armed = true;
                                            cx.notify();
                                        }
                                    }))
                                    .child("Arm FastDelete..."),
                            )
                        })
                        .when(app.fast_delete_armed, |el| {
                            el.child(
                                div()
                                    .id("tool-fd-cancel")
                                    .px_2p5()
                                    .py_1()
                                    .rounded_sm()
                                    .cursor_pointer()
                                    .bg(theme.bg_panel)
                                    .border_1()
                                    .border_color(theme.border)
                                    .text_xs()
                                    .text_color(theme.text_secondary)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.fast_delete_armed = false;
                                        cx.notify();
                                    }))
                                    .child("Cancel"),
                            )
                            .child(
                                div()
                                    .id("tool-fd-exec")
                                    .px_3()
                                    .py_1()
                                    .rounded_sm()
                                    .cursor_pointer()
                                    .bg(theme.accent_red)
                                    .text_xs()
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(theme.bg_app)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.run_fast_delete(cx);
                                    }))
                                    .child(format!("Permanently Delete ({})", plan.enabled_files)),
                            )
                        }),
                ),
        );

    // Drive selector shared by Formatter & FATSorter (safely flags OS system volume)
    let drive_pills =
        div()
            .flex()
            .flex_wrap()
            .gap_1p5()
            .children(app.volumes.iter().enumerate().map(|(i, vol)| {
                let is_safe = validate_format_target(&vol.path).is_ok();
                let selected = app.tool_volume.as_ref() == Some(&vol.path);
                let vpath = vol.path.clone();
                let free_str = vol
                    .total_bytes
                    .map(|b| format!(" ({})", format_bytes(b)))
                    .unwrap_or_default();

                div()
                    .id(("tool-vol", i))
                    .flex()
                    .items_center()
                    .gap_1()
                    .px_2p5()
                    .py_1()
                    .rounded_sm()
                    .cursor_pointer()
                    .bg(if selected {
                        theme.accent_teal_soft
                    } else {
                        theme.bg_panel
                    })
                    .border_1()
                    .border_color(if !is_safe {
                        theme.border
                    } else if selected {
                        theme.accent_teal
                    } else {
                        theme.border
                    })
                    .text_xs()
                    .text_color(if !is_safe {
                        theme.text_muted
                    } else if selected {
                        theme.accent_teal
                    } else {
                        theme.text_primary
                    })
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if is_safe {
                            this.tool_volume = Some(vpath.clone());
                            this.format_armed = false;
                            cx.notify();
                        }
                    }))
                    .child(icon_img("papirus:drive", 15.0))
                    .child(SharedString::from(if is_safe {
                        format!("{}{}", vol.label, free_str)
                    } else {
                        format!("{} [OS Locked]", vol.label)
                    }))
            }));

    let selected_vol_str = app
        .tool_volume
        .as_ref()
        .map(|p| p.display().to_string())
        .unwrap_or_else(|| "Select a non-system drive above".to_string());

    // --- 2. GUIFormat-style Disk Formatter ---
    let formatter_sec = div()
        .flex()
        .flex_col()
        .w_full()
        .px_4()
        .py_3()
        .gap_2p5()
        .border_b_1()
        .border_color(theme.border)
        .child(section_hdr(
            "papirus:drive",
            "Disk Formatter (GUIFormat-style FAT32 > 32 GB, exFAT, NTFS)",
            "Pure-Rust FAT32 formatter up to 2 TB for legacy consoles, SD cards & flashcarts. System drive locked.",
        ))
        .child(drive_pills)
        .child(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap_3()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_1()
                        .children(FilesystemType::all().iter().enumerate().map(|(i, &fs)| {
                            let active = app.format_fs == fs;
                            div()
                                .id(("fmt-fs", i))
                                .px_2()
                                .py_0p5()
                                .rounded_sm()
                                .cursor_pointer()
                                .bg(if active {
                                    theme.accent_teal_soft
                                } else {
                                    theme.bg_panel
                                })
                                .border_1()
                                .border_color(if active {
                                    theme.accent_teal
                                } else {
                                    theme.border
                                })
                                .text_xs()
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
                        })),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_1()
                        .children(ClusterSize::all().iter().enumerate().map(|(i, &cs)| {
                            let active = app.format_cluster == cs;
                            div()
                                .id(("fmt-cs", i))
                                .px_2()
                                .py_0p5()
                                .rounded_sm()
                                .cursor_pointer()
                                .bg(if active {
                                    theme.accent_teal_soft
                                } else {
                                    theme.bg_panel
                                })
                                .border_1()
                                .border_color(if active {
                                    theme.accent_teal
                                } else {
                                    theme.border
                                })
                                .text_xs()
                                .text_color(theme.text_secondary)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.format_cluster = cs;
                                    cx.notify();
                                }))
                                .child(cs.label())
                        })),
                ),
        )
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .text_xs()
                        .text_color(theme.text_muted)
                        .child(format!(
                            "Target: {} • Label: {} • Quick Format",
                            selected_vol_str, app.format_label
                        )),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .when(!app.format_armed, |el| {
                            el.child(
                                div()
                                    .id("tool-fmt-arm")
                                    .px_3()
                                    .py_1()
                                    .rounded_sm()
                                    .cursor_pointer()
                                    .bg(theme.bg_panel)
                                    .border_1()
                                    .border_color(theme.accent_amber)
                                    .text_xs()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(theme.accent_amber)
                                    .hover(|s| s.bg(theme.bg_hover))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        if !this.tool_busy && this.tool_volume.is_some() {
                                            this.format_armed = true;
                                            cx.notify();
                                        }
                                    }))
                                    .child("Arm Format..."),
                            )
                        })
                        .when(app.format_armed, |el| {
                            el.child(
                                div()
                                    .id("tool-fmt-cancel")
                                    .px_2p5()
                                    .py_1()
                                    .rounded_sm()
                                    .cursor_pointer()
                                    .bg(theme.bg_panel)
                                    .border_1()
                                    .border_color(theme.border)
                                    .text_xs()
                                    .text_color(theme.text_secondary)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.format_armed = false;
                                        cx.notify();
                                    }))
                                    .child("Cancel"),
                            )
                            .child(
                                div()
                                    .id("tool-fmt-exec")
                                    .px_3()
                                    .py_1()
                                    .rounded_sm()
                                    .cursor_pointer()
                                    .bg(theme.accent_red)
                                    .text_xs()
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(theme.bg_app)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.run_format_volume(cx);
                                    }))
                                    .child(format!("Erase & Format {selected_vol_str}")),
                            )
                        }),
                ),
        );

    // --- 3. FATSorter Section ---
    let fatsort_sec = div()
        .flex()
        .flex_col()
        .w_full()
        .px_4()
        .py_3()
        .gap_2p5()
        .border_b_1()
        .border_color(theme.border)
        .child(section_hdr(
            "sync",
            "FATSorter — Physical FAT32 Directory Table Sorter",
            "Reorders physical FAT32 directory entries (preserving LFN + 8.3 SFN & dot entries) for legacy devices.",
        ))
        .child(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .justify_between()
                .gap_2()
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap_1p5()
                        .children(FatSortOrder::all().iter().enumerate().map(|(i, &ord)| {
                            let active = app.fatsort_opts.order == ord;
                            div()
                                .id(("fs-ord", i))
                                .px_2()
                                .py_0p5()
                                .rounded_sm()
                                .cursor_pointer()
                                .bg(if active {
                                    theme.accent_teal_soft
                                } else {
                                    theme.bg_panel
                                })
                                .border_1()
                                .border_color(if active {
                                    theme.accent_teal
                                } else {
                                    theme.border
                                })
                                .text_xs()
                                .text_color(theme.text_primary)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.fatsort_opts.order = ord;
                                    cx.notify();
                                }))
                                .child(ord.label())
                        }))
                        .child(
                            div()
                                .id("fs-folders-first")
                                .px_2()
                                .py_0p5()
                                .rounded_sm()
                                .cursor_pointer()
                                .bg(if app.fatsort_opts.folders_first {
                                    theme.accent_teal_soft
                                } else {
                                    theme.bg_panel
                                })
                                .border_1()
                                .border_color(theme.border)
                                .text_xs()
                                .text_color(theme.text_secondary)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.fatsort_opts.folders_first =
                                        !this.fatsort_opts.folders_first;
                                    cx.notify();
                                }))
                                .child(if app.fatsort_opts.folders_first {
                                    "Folders First ✓"
                                } else {
                                    "Folders First"
                                }),
                        )
                        .child(
                            div()
                                .id("fs-recursive")
                                .px_2()
                                .py_0p5()
                                .rounded_sm()
                                .cursor_pointer()
                                .bg(if app.fatsort_opts.recursive {
                                    theme.accent_teal_soft
                                } else {
                                    theme.bg_panel
                                })
                                .border_1()
                                .border_color(theme.border)
                                .text_xs()
                                .text_color(theme.text_secondary)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.fatsort_opts.recursive = !this.fatsort_opts.recursive;
                                    cx.notify();
                                }))
                                .child(if app.fatsort_opts.recursive {
                                    "Recursive ✓"
                                } else {
                                    "Recursive"
                                }),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(
                            div()
                                .id("tool-fs-dry")
                                .px_2p5()
                                .py_1()
                                .rounded_sm()
                                .cursor_pointer()
                                .bg(theme.bg_panel)
                                .border_1()
                                .border_color(theme.border)
                                .text_xs()
                                .text_color(theme.text_primary)
                                .hover(|s| s.bg(theme.bg_hover))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.run_fatsort(true, cx);
                                }))
                                .child("Dry Run"),
                        )
                        .child(
                            div()
                                .id("tool-fs-exec")
                                .px_3()
                                .py_1()
                                .rounded_sm()
                                .cursor_pointer()
                                .bg(theme.accent_teal)
                                .text_xs()
                                .font_weight(FontWeight::BOLD)
                                .text_color(theme.bg_app)
                                .hover(|s| s.opacity(0.9))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.run_fatsort(false, cx);
                                }))
                                .child("Sort FAT32"),
                        ),
                ),
        );

    div()
        .flex()
        .flex_col()
        .flex_1()
        .min_h_0()
        .w_full()
        .bg(theme.bg_app)
        .overflow_hidden()
        .child(fast_delete_sec)
        .child(formatter_sec)
        .child(fatsort_sec)
        .when_some(app.tool_status.clone(), |el, msg| {
            el.child(
                div()
                    .px_4()
                    .py_2p5()
                    .bg(theme.bg_panel)
                    .text_xs()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(if busy {
                        theme.accent_amber
                    } else {
                        theme.accent_teal
                    })
                    .child(msg),
            )
        })
        .into_any_element()
}
