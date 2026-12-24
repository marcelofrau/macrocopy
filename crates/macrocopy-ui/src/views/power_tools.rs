//! Dedicated full-window workspaces for the 4 new Storage & Checksum Power Tools:
//! 1. `Checksums`: Parallel BLAKE3 / SHA-256 / xxHash3 / MD5 / CRC32 (SFV) + manifest export & verify
//! 2. `Image Flasher`: Raw `.img` / `.iso` / `.img.gz` writer (Etcher/Rufus DD) & drive backup cloner
//! 3. `Flash Tester`: H2testw / ValiDrive-style counterfeit capacity detector
//! 4. `Benchmark`: CrystalDiskMark-style SEQ1M / SEQ128K / RND4K Read & Write speed tester

use crate::app::{FlasherMode, MacrocopyApp};
use crate::assets::{icon_img, papirus_file_icon};
use crate::views::tools_tab::render_drive_column;
use crate::widgets::anim::{animate_pulse_glow, render_dropzone_hero};
use crate::widgets::checkbox::render_checkbox;
use crate::widgets::throughput_chart::render_throughput_chart;

use gpui::{
    AnyElement, Context, FontWeight, SharedString, div, prelude::*, px, relative, uniform_list,
};
use macrocopy_core::benchmark::BenchmarkSize;
use macrocopy_core::checksum::ChecksumKind;
use macrocopy_core::telemetry::{format_bytes, format_speed};

/// Full-window Parallel Checksum & Manifest Verifier workspace.
pub fn render_checksums_workspace(
    app: &MacrocopyApp,
    cx: &mut Context<MacrocopyApp>,
) -> AnyElement {
    let theme = app.theme();
    let count = app.checksum_results.len();
    let active_kind = app.checksum_kind;
    let expected = app.checksum_expected.trim().to_string();

    let list_body = if count == 0 {
        div()
            .id("chk-empty-drop")
            .flex()
            .flex_col()
            .size_full()
            .items_center()
            .justify_center()
            .gap_2()
            .cursor_pointer()
            .on_click(cx.listener(|this, _, _, cx| {
                if !this.has_open_modal() {
                    this.open_source_picker_for_checksums(cx);
                }
            }))
            .child(render_dropzone_hero(
                "checksums",
                theme.accent_teal,
                theme.accent_teal_soft,
                "chk-empty-sonar",
            ))
            .child(
                div()
                    .text_sm()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(theme.text_secondary)
                    .child(
                        "Drop files, folders, or .sha256 / .sfv manifests here to hash & verify",
                    ),
            )
            .child(div().text_xs().text_color(theme.accent_teal).child(
                "Computes BLAKE3, SHA-256, xxHash3, MD5 & CRC32 simultaneously in a single pass",
            ))
            .into_any_element()
    } else {
        uniform_list(
            "checksum-results-list",
            count,
            cx.processor(|this, range: std::ops::Range<usize>, _window, cx| {
                let theme = this.theme();
                let kind = this.checksum_kind;
                let expected = this.checksum_expected.trim().to_string();
                let mut rows = Vec::with_capacity(range.len());

                for ix in range {
                    let Some(item) = this.checksum_results.get(ix) else {
                        continue;
                    };
                    let fname = item
                        .path
                        .file_name()
                        .map(|n| n.to_string_lossy().into_owned())
                        .unwrap_or_else(|| item.path.display().to_string());
                    let ext = item.path.extension().and_then(|e| e.to_str());
                    let digest_str = if let Some(err) = &item.error {
                        format!("Error: {err}")
                    } else {
                        item.digest(kind).to_string()
                    };
                    let digest_copy = digest_str.clone();
                    let matched_kind = if expected.is_empty() {
                        None
                    } else {
                        item.matches_expected(&expected)
                    };

                    rows.push(
                        div()
                            .id(("chk-row", ix))
                            .flex()
                            .items_center()
                            .w_full()
                            .h(px(34.0))
                            .px_4()
                            .gap_3()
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
                                    .w(px(260.0))
                                    .flex_shrink_0()
                                    .min_w_0()
                                    .child(papirus_file_icon(ext, 17.0))
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .overflow_hidden()
                                            .whitespace_nowrap()
                                            .text_xs()
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(theme.text_primary)
                                            .child(fname),
                                    ),
                            )
                            .child(
                                div()
                                    .w(px(76.0))
                                    .flex_shrink_0()
                                    .text_xs()
                                    .text_color(theme.text_muted)
                                    .child(format_bytes(item.size)),
                            )
                            .child(
                                div()
                                    .id(("chk-copy", ix))
                                    .flex_1()
                                    .min_w_0()
                                    .overflow_hidden()
                                    .whitespace_nowrap()
                                    .cursor_pointer()
                                    .text_xs()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(if item.error.is_some() {
                                        theme.accent_red
                                    } else if matched_kind.is_some() {
                                        theme.accent_green
                                    } else {
                                        theme.accent_teal
                                    })
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        cx.write_to_clipboard(gpui::ClipboardItem::new_string(
                                            digest_copy.clone(),
                                        ));
                                        this.status_banner =
                                            Some("Checksum copied to clipboard.".to_string());
                                        cx.notify();
                                    }))
                                    .child(digest_str),
                            )
                            .when(!expected.is_empty(), |el| {
                                el.child(
                                    div()
                                        .px_2()
                                        .py_0p5()
                                        .rounded_sm()
                                        .flex_shrink_0()
                                        .bg(if matched_kind.is_some() {
                                            theme.accent_teal_soft
                                        } else {
                                            theme.bg_panel
                                        })
                                        .text_xs()
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(if matched_kind.is_some() {
                                            theme.accent_green
                                        } else {
                                            theme.accent_red
                                        })
                                        .child(match matched_kind {
                                            Some(k) => format!("MATCH ({})", k.label()),
                                            None => "MISMATCH".to_string(),
                                        }),
                                )
                            }),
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
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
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
                        .child(icon_img("checksums", 26.0))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .child(
                                    div()
                                        .text_sm()
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(theme.text_primary)
                                        .child("Checksum & Manifest Verifier"),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(theme.text_muted)
                                        .child("Single-pass parallel BLAKE3, SHA-256, xxHash3, MD5 & CRC32 (SFV). Click any hash to copy."),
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
                                .id("chk-add-btn")
                                .flex()
                                .items_center()
                                .gap_1p5()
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
                                    this.open_source_picker_for_checksums(cx);
                                }))
                                .child(icon_img("add", 22.0))
                                .child("Add Files"),
                        )
                        .when(count > 0, |el| {
                            el.child(
                                div()
                                    .id("chk-export-btn")
                                    .flex()
                                    .items_center()
                                    .gap_1p5()
                                    .px_4()
                                    .py_2()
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
                                        this.export_checksum_manifest(cx);
                                    }))
                                    .child(icon_img("export-manifest", 22.0))
                                    .child(format!("Export .{}", active_kind.extension())),
                            )
                        }),
                ),
        )
        // Algorithm tabs + expected hash compare bar
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .px_4()
                .py_2()
                .gap_3()
                .bg(theme.bg_app)
                .border_b_1()
                .border_color(theme.border)
                .child(div().flex().items_center().gap_1p5().children(
                    ChecksumKind::all().iter().enumerate().map(|(i, &k)| {
                        let active = active_kind == k;
                        div()
                            .id(("chk-alg", i))
                            .px_3()
                            .py_1()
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
                            .font_weight(if active {
                                FontWeight::BOLD
                            } else {
                                FontWeight::MEDIUM
                            })
                            .text_color(if active {
                                theme.accent_teal
                            } else {
                                theme.text_secondary
                            })
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.checksum_kind = k;
                                cx.notify();
                            }))
                            .child(k.label())
                    }),
                ))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_1p5()
                        .child(
                            div()
                                .id("chk-paste-expected")
                                .flex()
                                .items_center()
                                .gap_1p5()
                                .px_3()
                                .py_1()
                                .rounded_md()
                                .cursor_pointer()
                                .bg(theme.bg_panel)
                                .border_1()
                                .border_color(theme.border)
                                .text_xs()
                                .text_color(theme.text_primary)
                                .hover(|s| s.bg(theme.bg_hover).border_color(theme.accent_teal))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    if let Some(clip) =
                                        cx.read_from_clipboard().and_then(|item| item.text())
                                    {
                                        this.checksum_expected =
                                            clip.trim().replace(['\r', '\n'], "");
                                        cx.notify();
                                    }
                                }))
                                .child(icon_img("paste", 18.0))
                                .child(if expected.is_empty() {
                                    "Compare Hash (Paste)".to_string()
                                } else {
                                    format!(
                                        "Compare: {}…",
                                        &expected[..expected.len().min(12)]
                                    )
                                }),
                        )
                        .when(!expected.is_empty() || count > 0, |el| {
                            el.child(
                                div()
                                    .id("chk-clear-btn")
                                    .flex()
                                    .items_center()
                                    .gap_1()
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
                                        this.checksum_results.clear();
                                        this.checksum_expected.clear();
                                        cx.notify();
                                    }))
                                    .child(icon_img("clear", 18.0))
                                    .child("Clear"),
                            )
                        }),
                ),
        )
        .child(div().flex_1().min_h_0().w_full().child(list_body))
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

/// Full-window Raw Image Flasher & Drive Backup workspace (Etcher / Win32DiskImager / Rufus DD style).
pub fn render_image_flasher_workspace(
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
        .unwrap_or_else(|| "Select a non-system removable drive on the left".to_string());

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
        .child(render_drive_column(app, false, cx))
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
                        .child(icon_img("image-flasher", 26.0))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .child(
                                    div()
                                        .text_sm()
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(theme.text_primary)
                                        .child("Image Flasher & Backup — Raw .img / .iso / .img.gz Writer"),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(theme.text_muted)
                                        .child("Flash Linux/retro images with streaming gzip & BLAKE3 read-back verification, or clone USB/SD drives to .img."),
                                ),
                        ),
                )
                .child(form_row(
                    "Operation Mode",
                    div()
                        .flex()
                        .gap_2()
                        .children(
                            [
                                (FlasherMode::WriteImage, "image-flasher", "Write Image → Drive"),
                                (FlasherMode::BackupDrive, "drive-backup", "Backup Drive → .img"),
                            ]
                            .into_iter()
                            .enumerate()
                            .map(|(i, (m, ic, lbl))| {
                                let active = app.flasher_mode == m;
                                div()
                                    .id(("fl-mode", i))
                                    .flex()
                                    .items_center()
                                    .gap_2()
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
                                        this.flasher_mode = m;
                                        this.flasher_armed = false;
                                        cx.notify();
                                    }))
                                    .child(icon_img(ic, 20.0))
                                    .child(lbl)
                            }),
                        )
                        .into_any_element(),
                ))
                .child(form_row(
                    "Target Removable Drive",
                    div()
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
                    if app.flasher_mode == FlasherMode::WriteImage {
                        "Source Image File"
                    } else {
                        "Backup Output File"
                    },
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .overflow_hidden()
                                .whitespace_nowrap()
                                .text_xs()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(if app.flasher_image_path.is_some() {
                                    theme.text_primary
                                } else {
                                    theme.text_muted
                                })
                                .child(
                                    app.flasher_image_path
                                        .as_ref()
                                        .map(|p| p.display().to_string())
                                        .unwrap_or_else(|| {
                                            if app.flasher_mode == FlasherMode::WriteImage {
                                                "Drop an .img / .iso / .img.gz file here or click Browse...".to_string()
                                            } else {
                                                format!(
                                                    "Default: {}",
                                                    app.destination
                                                        .join(if app.flasher_compress_gzip {
                                                            "drive_backup.img.gz"
                                                        } else {
                                                            "drive_backup.img"
                                                        })
                                                        .display()
                                                )
                                            }
                                        }),
                                ),
                        )
                        .when(app.flasher_mode == FlasherMode::WriteImage, |el| {
                            el.child(
                                div()
                                    .id("fl-browse-img")
                                    .flex()
                                    .items_center()
                                    .gap_1p5()
                                    .px_3p5()
                                    .py_1p5()
                                    .rounded_md()
                                    .cursor_pointer()
                                    .bg(theme.bg_panel)
                                    .border_1()
                                    .border_color(theme.border)
                                    .text_xs()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(theme.text_primary)
                                    .hover(|s| {
                                        s.bg(theme.bg_hover).border_color(theme.accent_teal)
                                    })
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.open_source_picker_for_image(cx);
                                    }))
                                    .child(icon_img("source", 20.0))
                                    .child("Browse Image..."),
                            )
                        })
                        .into_any_element(),
                ))
                .child(form_row(
                    "Options",
                    div()
                        .id("fl-opt-toggle")
                        .flex()
                        .items_center()
                        .gap_2()
                        .cursor_pointer()
                        .on_click(cx.listener(|this, _, _, cx| {
                            if this.flasher_mode == FlasherMode::WriteImage {
                                this.flasher_verify = !this.flasher_verify;
                            } else {
                                this.flasher_compress_gzip = !this.flasher_compress_gzip;
                            }
                            cx.notify();
                        }))
                        .child(render_checkbox(
                            if app.flasher_mode == FlasherMode::WriteImage {
                                app.flasher_verify
                            } else {
                                app.flasher_compress_gzip
                            },
                            theme,
                        ))
                        .child(
                            div()
                                .text_xs()
                                .text_color(theme.text_primary)
                                .child(if app.flasher_mode == FlasherMode::WriteImage {
                                    "Verify written sectors via full BLAKE3 read-back (recommended)"
                                } else {
                                    "Compress drive backup with fast Gzip (.img.gz)"
                                }),
                        )
                        .into_any_element(),
                ))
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
                                .child("Write mode overwrites raw sectors on the selected drive. Run as Administrator on Windows."),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_2()
                                .when(app.tool_busy, |el| {
                                    el.child(
                                        div()
                                            .id("fl-stop-btn")
                                            .flex()
                                            .items_center()
                                            .gap_1p5()
                                            .px_4()
                                            .py_2()
                                            .rounded_md()
                                            .cursor_pointer()
                                            .bg(theme.grad_red())
                                            .border_1()
                                            .border_color(theme.accent_red)
                                            .text_sm()
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(theme.titlebar_text)
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.cancel_active_tool(cx);
                                            }))
                                            .child(icon_img("stop", 22.0))
                                            .child("Stop"),
                                    )
                                })
                                .when(
                                    !app.tool_busy && app.flasher_mode == FlasherMode::BackupDrive,
                                    |el| {
                                        el.child(
                                            div()
                                                .id("fl-backup-start")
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
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.run_image_flasher(cx);
                                                }))
                                                .child(icon_img("drive-backup", 22.0))
                                                .child("Start Drive Backup"),
                                        )
                                    },
                                )
                                .when(
                                    !app.tool_busy
                                        && app.flasher_mode == FlasherMode::WriteImage
                                        && !app.flasher_armed,
                                    |el| {
                                        el.child(
                                            div()
                                                .id("fl-arm-btn")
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
                                                    if this.tool_volume.is_some()
                                                        && this.flasher_image_path.is_some()
                                                    {
                                                        this.flasher_armed = true;
                                                        cx.notify();
                                                    } else {
                                                        this.tool_status = Some(
                                                            "Select both an image file and a target removable drive first."
                                                                .into(),
                                                        );
                                                        cx.notify();
                                                    }
                                                }))
                                                .child(icon_img("image-flasher", 22.0))
                                                .child("Arm Flash..."),
                                        )
                                    },
                                )
                                .when(
                                    !app.tool_busy
                                        && app.flasher_mode == FlasherMode::WriteImage
                                        && app.flasher_armed,
                                    |el| {
                                        el.child(
                                            div()
                                                .id("fl-cancel-arm")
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
                                                    this.flasher_armed = false;
                                                    cx.notify();
                                                }))
                                                .child("Cancel"),
                                        )
                                        .child(animate_pulse_glow(
                                            div()
                                                .id("fl-exec-btn")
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
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.run_image_flasher(cx);
                                                }))
                                                .child(icon_img("image-flasher", 22.0))
                                                .child(SharedString::from(format!(
                                                    "Erase & Flash {vol_title}"
                                                ))),
                                            "fl-armed-pulse",
                                            850,
                                            0.78,
                                        ))
                                    },
                                ),
                        ),
                )
                // Live Progress & GPU Speed Graph
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .flex_1()
                        .px_5()
                        .gap_2()
                        .child(
                            div()
                                .w_full()
                                .h(px(8.0))
                                .rounded_full()
                                .bg(theme.bg_panel)
                                .overflow_hidden()
                                .child(
                                    div()
                                        .h_full()
                                        .w(relative(app.tool_progress.clamp(0.0, 1.0)))
                                        .bg(theme.accent_teal),
                                ),
                        )
                        .child(render_throughput_chart(
                            &app.tool_speed_history,
                            135.0,
                            app.tool_busy,
                            theme,
                        )),
                )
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

/// Full-window Fake Flash / SD Capacity Tester workspace (H2testw / ValiDrive style).
pub fn render_flash_test_workspace(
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
        .unwrap_or_else(|| "Select any drive on the left to test".to_string());

    let size_choices: [(&str, u64); 4] = [
        ("64 MiB (Quick)", 64 * 1024 * 1024),
        ("512 MiB", 512 * 1024 * 1024),
        ("2 GiB", 2 * 1024 * 1024 * 1024),
        ("Full Free Space", 0),
    ];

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
        .child(render_drive_column(app, true, cx))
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
                        .child(icon_img("flash-test", 26.0))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .child(
                                    div()
                                        .text_sm()
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(theme.text_primary)
                                        .child("Fake Flash & MicroSD Capacity Tester (H2testw-style)"),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(theme.text_muted)
                                        .child("Non-destructively writes unique BLAKE3-keyed blocks into free space & reads them back to expose counterfeit flash drives."),
                                ),
                        ),
                )
                .child(form_row(
                    "Target Drive",
                    div()
                        .text_sm()
                        .font_weight(FontWeight::BOLD)
                        .text_color(theme.accent_teal)
                        .child(vol_title)
                        .into_any_element(),
                ))
                .child(form_row(
                    "Test Span",
                    div()
                        .flex()
                        .flex_wrap()
                        .gap_2()
                        .children(size_choices.iter().enumerate().map(|(i, &(lbl, bytes))| {
                            let active = app.flash_test_bytes == bytes;
                            div()
                                .id(("ft-sz", i))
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
                                .text_xs()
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
                                    this.flash_test_bytes = bytes;
                                    cx.notify();
                                }))
                                .child(lbl)
                        }))
                        .into_any_element(),
                ))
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
                                .text_color(theme.text_muted)
                                .child("Safe & non-destructive: existing files are untouched and all temporary .h2w chunks are automatically removed."),
                        )
                        .child(if app.tool_busy {
                            div()
                                .id("ft-stop-btn")
                                .flex()
                                .items_center()
                                .gap_1p5()
                                .px_4()
                                .py_2()
                                .rounded_md()
                                .cursor_pointer()
                                .bg(theme.grad_red())
                                .border_1()
                                .border_color(theme.accent_red)
                                .text_sm()
                                .font_weight(FontWeight::BOLD)
                                .text_color(theme.titlebar_text)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.cancel_active_tool(cx);
                                }))
                                .child(icon_img("stop", 22.0))
                                .child("Stop Test")
                                .into_any_element()
                        } else {
                            div()
                                .id("ft-start-btn")
                                .flex()
                                .items_center()
                                .gap_2()
                                .px_5()
                                .py_2p5()
                                .rounded_md()
                                .cursor_pointer()
                                .bg(theme.grad_green())
                                .border_1()
                                .border_color(theme.accent_green)
                                .shadow_sm()
                                .text_sm()
                                .font_weight(FontWeight::BOLD)
                                .text_color(theme.bg_app)
                                .hover(|s| s.opacity(0.92))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.run_flash_test(cx);
                                }))
                                .child(icon_img("flash-test", 22.0))
                                .child("Start Capacity Test")
                                .into_any_element()
                        }),
                )
                .when_some(app.last_flash_test.clone(), |el, rep| {
                    el.child(
                        div()
                            .mx_5()
                            .mb_3()
                            .p_3p5()
                            .rounded_md()
                            .bg(theme.bg_panel)
                            .border_1()
                            .border_color(if rep.is_genuine {
                                theme.accent_green
                            } else {
                                theme.accent_red
                            })
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2p5()
                                    .child(icon_img(
                                        if rep.is_genuine { "done" } else { "error" },
                                        26.0,
                                    ))
                                    .child(
                                        div()
                                            .flex()
                                            .flex_col()
                                            .child(
                                                div()
                                                    .text_sm()
                                                    .font_weight(FontWeight::BOLD)
                                                    .text_color(if rep.is_genuine {
                                                        theme.accent_green
                                                    } else {
                                                        theme.accent_red
                                                    })
                                                    .child(if rep.is_genuine {
                                                        format!(
                                                            "GENUINE DRIVE — {} verified with 0 errors",
                                                            format_bytes(rep.bytes_valid)
                                                        )
                                                    } else {
                                                        format!(
                                                            "COUNTERFEIT / CORRUPTED — {} failed (first error at {})",
                                                            format_bytes(rep.bytes_corrupted),
                                                            format_bytes(
                                                                rep.first_corruption_offset
                                                                    .unwrap_or(0)
                                                            )
                                                        )
                                                    }),
                                            )
                                            .child(
                                                div().text_xs().text_color(theme.text_muted).child(
                                                    format!(
                                                        "Write avg: {}  •  Verify avg: {}  •  Elapsed: {:.1}s",
                                                        format_speed(rep.write_avg_bps),
                                                        format_speed(rep.verify_avg_bps),
                                                        rep.elapsed_secs
                                                    ),
                                                ),
                                            ),
                                    ),
                            ),
                    )
                })
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .flex_1()
                        .px_5()
                        .gap_2()
                        .child(
                            div()
                                .w_full()
                                .h(px(8.0))
                                .rounded_full()
                                .bg(theme.bg_panel)
                                .overflow_hidden()
                                .child(
                                    div()
                                        .h_full()
                                        .w(relative(app.tool_progress.clamp(0.0, 1.0)))
                                        .bg(theme.accent_green),
                                ),
                        )
                        .child(render_throughput_chart(
                            &app.tool_speed_history,
                            135.0,
                            app.tool_busy,
                            theme,
                        )),
                )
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

/// Full-window Drive Speed Benchmark workspace (CrystalDiskMark-inspired).
pub fn render_benchmark_workspace(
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
        .unwrap_or_else(|| "Select any drive on the left to benchmark".to_string());

    let metrics = app.last_benchmark.clone().unwrap_or_default();
    let max_seq = metrics
        .seq1m_read_mbps
        .max(metrics.seq1m_write_mbps)
        .max(metrics.seq128k_read_mbps)
        .max(metrics.seq128k_write_mbps)
        .max(100.0);

    let score_row =
        |title: &'static str, read_mbps: f64, write_mbps: f64, iops_opt: Option<(f64, f64)>| {
            let r_frac = (read_mbps / max_seq).clamp(0.0, 1.0) as f32;
            let w_frac = (write_mbps / max_seq).clamp(0.0, 1.0) as f32;
            let (r_sub, w_sub) = match iops_opt {
                Some((ri, wi)) => (format!("{ri:.0} IOPS"), format!("{wi:.0} IOPS")),
                None => ("Sequential".to_string(), "Sequential".to_string()),
            };

            div()
                .flex()
                .items_center()
                .w_full()
                .py_2p5()
                .px_5()
                .gap_4()
                .border_b_1()
                .border_color(theme.border)
                .child(
                    div()
                        .w(px(110.0))
                        .flex_shrink_0()
                        .text_sm()
                        .font_weight(FontWeight::BOLD)
                        .text_color(theme.text_primary)
                        .child(title),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .flex_1()
                        .gap_1()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .child(
                                    div()
                                        .text_sm()
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(theme.accent_teal)
                                        .child(format!("{read_mbps:.1} MB/s")),
                                )
                                .child(div().text_xs().text_color(theme.text_muted).child(r_sub)),
                        )
                        .child(
                            div()
                                .w_full()
                                .h(px(6.0))
                                .rounded_full()
                                .bg(theme.bg_panel)
                                .overflow_hidden()
                                .child(div().h_full().w(relative(r_frac)).bg(theme.accent_teal)),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .flex_1()
                        .gap_1()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .child(
                                    div()
                                        .text_sm()
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(theme.accent_blue)
                                        .child(format!("{write_mbps:.1} MB/s")),
                                )
                                .child(div().text_xs().text_color(theme.text_muted).child(w_sub)),
                        )
                        .child(
                            div()
                                .w_full()
                                .h(px(6.0))
                                .rounded_full()
                                .bg(theme.bg_panel)
                                .overflow_hidden()
                                .child(div().h_full().w(relative(w_frac)).bg(theme.accent_blue)),
                        ),
                )
        };

    div()
        .flex()
        .flex_1()
        .min_h_0()
        .w_full()
        .bg(theme.bg_app)
        .overflow_hidden()
        .child(render_drive_column(app, true, cx))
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
                                .child(icon_img("benchmark", 26.0))
                                .child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .child(
                                            div()
                                                .text_sm()
                                                .font_weight(FontWeight::BOLD)
                                                .text_color(theme.text_primary)
                                                .child(format!("Drive Speed Benchmark — {vol_title}")),
                                        )
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(theme.text_muted)
                                                .child("Direct Unbuffered I/O (bypasses OS RAM cache) • Sustained 2s/stage SEQ1M, SEQ128K & RND4K + IOPS."),
                                        ),
                                ),
                        )
                        .child(if app.tool_busy {
                            div()
                                .id("bm-stop-btn")
                                .flex()
                                .items_center()
                                .gap_1p5()
                                .px_4()
                                .py_2()
                                .rounded_md()
                                .cursor_pointer()
                                .bg(theme.grad_red())
                                .border_1()
                                .border_color(theme.accent_red)
                                .text_sm()
                                .font_weight(FontWeight::BOLD)
                                .text_color(theme.titlebar_text)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.cancel_active_tool(cx);
                                }))
                                .child(icon_img("stop", 22.0))
                                .child("Stop")
                                .into_any_element()
                        } else {
                            div()
                                .id("bm-run-btn")
                                .flex()
                                .items_center()
                                .gap_2()
                                .px_5()
                                .py_2p5()
                                .rounded_md()
                                .cursor_pointer()
                                .bg(theme.grad_green())
                                .border_1()
                                .border_color(theme.accent_green)
                                .shadow_sm()
                                .text_sm()
                                .font_weight(FontWeight::BOLD)
                                .text_color(theme.bg_app)
                                .hover(|s| s.opacity(0.92))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.run_benchmark(cx);
                                }))
                                .child(icon_img("benchmark", 22.0))
                                .child("Run Benchmark")
                                .into_any_element()
                        }),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .px_5()
                        .py_2p5()
                        .border_b_1()
                        .border_color(theme.border)
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_2()
                                .child(
                                    div()
                                        .text_xs()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(theme.text_muted)
                                        .child("Test Size:"),
                                )
                                .children(BenchmarkSize::all().iter().enumerate().map(
                                    |(i, &sz)| {
                                        let active = app.benchmark_size == sz;
                                        div()
                                            .id(("bm-sz", i))
                                            .px_3()
                                            .py_1()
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
                                                this.benchmark_size = sz;
                                                cx.notify();
                                            }))
                                            .child(sz.label())
                                    },
                                )),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_4()
                                .text_xs()
                                .font_weight(FontWeight::BOLD)
                                .when(metrics.direct_io, |el| {
                                    el.child(
                                        div()
                                            .px_2()
                                            .py_0p5()
                                            .rounded_sm()
                                            .bg(theme.accent_teal_soft)
                                            .border_1()
                                            .border_color(theme.border_accent)
                                            .text_color(theme.accent_teal)
                                            .child("DIRECT I/O • NO CACHE"),
                                    )
                                })
                                .child(div().text_color(theme.accent_teal).child("READ"))
                                .child(div().text_color(theme.accent_blue).child("WRITE")),
                        ),
                )
                .child(score_row(
                    "SEQ1M",
                    metrics.seq1m_read_mbps,
                    metrics.seq1m_write_mbps,
                    None,
                ))
                .child(score_row(
                    "SEQ128K",
                    metrics.seq128k_read_mbps,
                    metrics.seq128k_write_mbps,
                    None,
                ))
                .child(score_row(
                    "RND4K",
                    metrics.rnd4k_read_mbps,
                    metrics.rnd4k_write_mbps,
                    Some((metrics.rnd4k_read_iops, metrics.rnd4k_write_iops)),
                ))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .flex_1()
                        .px_5()
                        .py_3()
                        .gap_2()
                        .child(
                            div()
                                .w_full()
                                .h(px(8.0))
                                .rounded_full()
                                .bg(theme.bg_panel)
                                .overflow_hidden()
                                .child(
                                    div()
                                        .h_full()
                                        .w(relative(app.tool_progress.clamp(0.0, 1.0)))
                                        .bg(theme.accent_teal),
                                ),
                        )
                        .child(render_throughput_chart(
                            &app.tool_speed_history,
                            135.0,
                            app.tool_busy,
                            theme,
                        )),
                )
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
