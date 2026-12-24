//! Full-bleed edge-to-edge virtualized `File list` tab (zero outer nested cards).

use crate::app::{MacrocopyApp, QueueFilter};
use crate::assets::{icon_img, papirus_file_icon};
use crate::widgets::anim::{animate_gentle_float, animate_pulse_glow};
use gpui::{AnyElement, Context, FontWeight, SharedString, div, prelude::*, px, uniform_list};
use macrocopy_core::planner::{ItemStatus, PlannedAction};
use macrocopy_core::telemetry::format_bytes;

pub fn render_file_list_tab(app: &MacrocopyApp, cx: &mut Context<MacrocopyApp>) -> AnyElement {
    let theme = app.theme();
    let tr = app.tr();
    let visible_indices = app.filtered_queue_indices();
    let visible_count = visible_indices.len();
    let error_count = app.error_count();
    let is_running = app.active_handle.is_some();

    let toolbar = div()
        .flex()
        .items_center()
        .justify_between()
        .w_full()
        .h(px(46.0))
        .px_3()
        .gap_2()
        .bg(theme.bg_app)
        .border_b_1()
        .border_color(theme.border)
        .child(div().flex().items_center().gap_1p5().children(
            QueueFilter::all().iter().enumerate().map(|(i, &f)| {
                let active = app.queue_filter == f;
                let label = if f == QueueFilter::Errors && error_count > 0 {
                    format!("{} ({error_count})", tr.filter_errors())
                } else {
                    f.label(tr).to_string()
                };
                div()
                    .id(("q-filter", i))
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
                        el.bg(theme.bg_app)
                            .border_1()
                            .border_color(gpui::rgba(0x00000000))
                            .hover(|s| s.bg(theme.bg_hover).text_color(theme.text_primary))
                    })
                    .text_xs()
                    .font_weight(if active {
                        FontWeight::BOLD
                    } else {
                        FontWeight::MEDIUM
                    })
                    .text_color(if f == QueueFilter::Errors && error_count > 0 {
                        theme.accent_red
                    } else if active {
                        theme.accent_teal
                    } else {
                        theme.text_muted
                    })
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.queue_filter = f;
                        cx.notify();
                    }))
                    .child(label)
            }),
        ))
        .child(
            div()
                .flex()
                .items_center()
                .gap_1p5()
                .child(
                    div()
                        .id("q-check-all")
                        .flex()
                        .items_center()
                        .gap_1p5()
                        .px_2p5()
                        .py_1p5()
                        .rounded_md()
                        .cursor_pointer()
                        .bg(theme.bg_panel)
                        .border_1()
                        .border_color(theme.border)
                        .text_xs()
                        .text_color(theme.text_secondary)
                        .hover(|s| s.bg(theme.bg_hover).text_color(theme.text_primary))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.set_all_queue_enabled(true, cx);
                        }))
                        .child(icon_img("check-all", 20.0))
                        .child(tr.check_all()),
                )
                .child(
                    div()
                        .id("q-uncheck-all")
                        .flex()
                        .items_center()
                        .gap_1p5()
                        .px_2p5()
                        .py_1p5()
                        .rounded_md()
                        .cursor_pointer()
                        .bg(theme.bg_panel)
                        .border_1()
                        .border_color(theme.border)
                        .text_xs()
                        .text_color(theme.text_secondary)
                        .hover(|s| s.bg(theme.bg_hover).text_color(theme.text_primary))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.set_all_queue_enabled(false, cx);
                        }))
                        .child(icon_img("uncheck-all", 20.0))
                        .child(tr.uncheck_all()),
                )
                .when(error_count > 0 && !is_running, |el| {
                    el.child(
                        div()
                            .id("q-retry-all")
                            .flex()
                            .items_center()
                            .gap_1p5()
                            .px_3()
                            .py_1p5()
                            .rounded_md()
                            .cursor_pointer()
                            .bg(theme.grad_amber())
                            .border_1()
                            .border_color(theme.accent_amber)
                            .shadow_sm()
                            .text_xs()
                            .font_weight(FontWeight::BOLD)
                            .text_color(theme.bg_app)
                            .hover(|s| s.opacity(0.92))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.retry_failed_items(None, cx);
                            }))
                            .child(icon_img("retry", 20.0))
                            .child(format!("{} ({error_count})", tr.retry())),
                    )
                })
                .when(!is_running && !app.queue.is_empty(), |el| {
                    el.child(
                        div()
                            .id("q-clear-all")
                            .flex()
                            .items_center()
                            .gap_1p5()
                            .px_2p5()
                            .py_1p5()
                            .rounded_md()
                            .cursor_pointer()
                            .bg(theme.bg_panel)
                            .border_1()
                            .border_color(theme.border)
                            .text_xs()
                            .text_color(theme.accent_red)
                            .hover(|s| s.bg(theme.bg_hover))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.clear_queue(cx);
                            }))
                            .child(icon_img("clear", 20.0))
                            .child(tr.clear()),
                    )
                }),
        );

    let table_header = div()
        .flex()
        .items_center()
        .w_full()
        .h(px(26.0))
        .px_3()
        .gap_2()
        .bg(theme.bg_panel)
        .border_b_1()
        .border_color(theme.border)
        .text_xs()
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(theme.text_muted)
        .child(div().w(px(20.0)).child(""))
        .child(div().flex_1().child(tr.col_file()))
        .child(div().w(px(80.0)).child(tr.col_size()))
        .child(div().w(px(108.0)).child(tr.col_action()))
        .child(div().w(px(210.0)).child(tr.col_status()))
        .child(div().w(px(52.0)).child(""));

    let list_body = if visible_count == 0 {
        div()
            .id("empty-queue-drop-cta")
            .flex()
            .flex_col()
            .size_full()
            .items_center()
            .justify_center()
            .gap_2()
            .cursor_pointer()
            .on_click(cx.listener(|this, _, _, cx| {
                if !this.has_open_modal() && this.queue.is_empty() {
                    this.open_source_picker(cx);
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
                    .bg(theme.accent_teal_soft)
                    .border_1()
                    .border_color(theme.border_accent)
                    .child(animate_pulse_glow(
                        div()
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(icon_img("target", 44.0)),
                        "empty-queue-glow",
                        2400,
                        0.82,
                    )),
                "empty-queue-float",
            ))
            .child(
                div()
                    .text_sm()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(theme.text_secondary)
                    .child(if app.queue.is_empty() {
                        tr.drag_files_here()
                    } else {
                        "—"
                    }),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(theme.accent_teal)
                    .child(tr.drag_files_sub()),
            )
            .into_any_element()
    } else {
        let indices = visible_indices;
        uniform_list(
            "queue-items-list",
            visible_count,
            cx.processor(move |this, range: std::ops::Range<usize>, _window, cx| {
                let theme = this.theme();
                let tr = this.tr();
                let running = this.is_active_job_running();
                let mut rows = Vec::with_capacity(range.len());

                for row_ix in range {
                    let Some(&real_idx) = indices.get(row_ix) else {
                        continue;
                    };
                    let Some(item) = this.queue.get(real_idx) else {
                        continue;
                    };

                    let item_id = item.id;
                    let enabled = item.enabled;
                    let row_bg = if row_ix % 2 == 1 {
                        theme.bg_row_alt
                    } else {
                        theme.bg_app
                    };

                    let (status_icon, status_text, status_color) = match &item.status {
                        ItemStatus::Pending => (
                            "file",
                            if enabled {
                                "Queued".to_string()
                            } else {
                                "Excluded".to_string()
                            },
                            theme.text_muted,
                        ),
                        ItemStatus::Copying { bytes_done } => {
                            let pct = if item.size > 0 {
                                (*bytes_done as f64 / item.size as f64 * 100.0).min(100.0)
                            } else {
                                100.0
                            };
                            ("copy", format!("Copying {pct:.0}%"), theme.accent_teal)
                        }
                        ItemStatus::Verifying { bytes_done } => {
                            let pct = if item.size > 0 {
                                (*bytes_done as f64 / item.size as f64 * 100.0).min(100.0)
                            } else {
                                100.0
                            };
                            ("verify", format!("Verifying {pct:.0}%"), theme.accent_green)
                        }
                        ItemStatus::Done { hash, duration_ms } => {
                            let detail = if let Some(h) = hash {
                                let short = &h[..h.len().min(10)];
                                format!("Verified • {short}… ({duration_ms}ms)")
                            } else {
                                format!("Done ({duration_ms}ms)")
                            };
                            ("done", detail, theme.accent_green)
                        }
                        ItemStatus::Skipped { reason } => {
                            ("sync", format!("Skipped — {reason}"), theme.text_muted)
                        }
                        ItemStatus::Conflict { .. } => (
                            "error",
                            "Conflict — awaiting decision".to_string(),
                            theme.accent_amber,
                        ),
                        ItemStatus::Failed { error, retry_count } => {
                            let prefix = if *retry_count > 0 {
                                format!("Err (#{}): ", retry_count + 1)
                            } else {
                                "Err: ".to_string()
                            };
                            ("error", format!("{prefix}{error}"), theme.accent_red)
                        }
                        ItemStatus::Excluded => ("file", "Excluded".to_string(), theme.text_muted),
                    };

                    let plan_color = match item.planned_action {
                        PlannedAction::SkipExisting => theme.text_muted,
                        PlannedAction::Conflict => theme.accent_amber,
                        PlannedAction::UpdateNewer => theme.accent_blue,
                        PlannedAction::Rename(_) => theme.accent_teal,
                        _ => theme.text_secondary,
                    };

                    let is_failed = matches!(item.status, ItemStatus::Failed { .. });

                    rows.push(
                        div()
                            .id(("queue-row", row_ix))
                            .flex()
                            .items_center()
                            .w_full()
                            .h(px(28.0))
                            .px_3()
                            .gap_2()
                            .bg(row_bg)
                            .border_b_1()
                            .border_color(theme.bg_panel)
                            .hover(|s| s.bg(theme.bg_hover))
                            .child(
                                div()
                                    .id(("q-chk", row_ix))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .w(px(14.0))
                                    .h(px(14.0))
                                    .rounded_sm()
                                    .cursor_pointer()
                                    .bg(if enabled {
                                        theme.accent_teal
                                    } else {
                                        theme.bg_panel
                                    })
                                    .border_1()
                                    .border_color(if enabled {
                                        theme.accent_teal
                                    } else {
                                        theme.border
                                    })
                                    .text_xs()
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(theme.bg_app)
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.toggle_queue_item(item_id, cx);
                                    }))
                                    .child(if enabled { "x" } else { "" }),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_1p5()
                                    .flex_1()
                                    .min_w_0()
                                    .child(if status_icon == "file" {
                                        let ext = item.source.extension().and_then(|e| e.to_str());
                                        papirus_file_icon(ext, 16.0)
                                    } else {
                                        icon_img(status_icon, 15.0)
                                    })
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .overflow_hidden()
                                            .whitespace_nowrap()
                                            .text_xs()
                                            .text_color(if enabled {
                                                theme.text_primary
                                            } else {
                                                theme.text_muted
                                            })
                                            .child(item.relative_path.display().to_string()),
                                    ),
                            )
                            .child(
                                div()
                                    .w(px(80.0))
                                    .text_xs()
                                    .text_color(theme.text_secondary)
                                    .child(format_bytes(item.size)),
                            )
                            .child(
                                div()
                                    .w(px(108.0))
                                    .text_xs()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(plan_color)
                                    .child(tr.planned_action_label(&item.planned_action)),
                            )
                            .child(
                                div()
                                    .w(px(210.0))
                                    .overflow_hidden()
                                    .whitespace_nowrap()
                                    .text_xs()
                                    .text_color(status_color)
                                    .child(SharedString::from(status_text)),
                            )
                            .child(
                                div()
                                    .w(px(52.0))
                                    .flex()
                                    .justify_end()
                                    .when(is_failed && !running, |el| {
                                        el.child(
                                            div()
                                                .id(("q-retry-row", row_ix))
                                                .px_1p5()
                                                .py_0p5()
                                                .rounded_sm()
                                                .cursor_pointer()
                                                .bg(theme.accent_amber)
                                                .text_xs()
                                                .font_weight(FontWeight::BOLD)
                                                .text_color(theme.bg_app)
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    this.retry_failed_items(Some(item_id), cx);
                                                }))
                                                .child("Retry"),
                                        )
                                    })
                                    .when(!is_failed && !running, |el| {
                                        el.child(
                                            div()
                                                .id(("q-rm-row", row_ix))
                                                .px_1()
                                                .rounded_sm()
                                                .cursor_pointer()
                                                .text_xs()
                                                .text_color(theme.text_muted)
                                                .hover(|s| s.text_color(theme.accent_red))
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    this.remove_queue_item(item_id, cx);
                                                }))
                                                .child("×"),
                                        )
                                    }),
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
        .child(toolbar)
        .child(table_header)
        .child(
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_h_0()
                .w_full()
                .child(list_body),
        )
        .into_any_element()
}
