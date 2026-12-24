//! Secondary tabs in the TeraCopy-inspired flat workspace:
//! - `Activity & Graph`: animated MDR flow indicator, full-width GPU throughput chart, live transfer log
//! - `Target`: destination overview, recent targets, and drive free-space meters
//! - `Options`: flat preference panel (conflicts, hashing, post-copy, buffers, theme, portable config)

use crate::app::{LogLevel, MacrocopyApp};
use crate::assets::icon_img;
use crate::widgets::checkbox::render_checkbox;
use crate::widgets::throughput_chart::render_throughput_chart;

use gpui::{
    Animation, AnimationExt as _, AnyElement, Context, FontWeight, div, ease_in_out, prelude::*,
    px, relative, uniform_list,
};
use macrocopy_core::job::{ConflictPolicy, HashAlgorithm, PostCopyAction};
use macrocopy_core::telemetry::{format_bytes, format_duration, format_speed};
use std::time::Duration;

pub fn render_activity_tab(app: &MacrocopyApp, cx: &mut Context<MacrocopyApp>) -> AnyElement {
    let theme = app.theme();
    let is_running = app.is_active_job_running();
    let is_paused = is_running && app.is_active_job_paused();
    let tel = app.active_job_telemetry();
    let hist = app.active_job_speed_history();
    let active_stream = is_running && !is_paused;
    let log_count = app.activity_log.len();

    let metrics_strip = div()
        .flex()
        .items_center()
        .justify_between()
        .w_full()
        .py_2()
        .px_4()
        .border_b_1()
        .border_color(theme.border)
        .bg(theme.bg_panel)
        .children(
            [
                (
                    "CURRENT",
                    format_speed(tel.current_speed_bps),
                    theme.accent_teal,
                ),
                ("PEAK", format_speed(tel.peak_speed_bps), theme.accent_blue),
                (
                    "AVERAGE",
                    format_speed(tel.avg_speed_bps),
                    theme.text_primary,
                ),
                (
                    "ELAPSED",
                    format_duration(tel.elapsed_secs),
                    theme.text_secondary,
                ),
                (
                    "ETA",
                    tel.eta_secs
                        .map(format_duration)
                        .unwrap_or_else(|| "—".to_string()),
                    theme.text_secondary,
                ),
                ("MEDIA", tel.media_profile.clone(), theme.accent_amber),
            ]
            .into_iter()
            .map(|(k, v, col)| {
                div()
                    .flex()
                    .flex_col()
                    .gap_0p5()
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::BOLD)
                            .text_color(theme.text_muted)
                            .child(k),
                    )
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::BOLD)
                            .text_color(col)
                            .child(v),
                    )
            }),
        );

    let flow_visualizer = div()
        .flex()
        .items_center()
        .justify_between()
        .w_full()
        .px_4()
        .py_2p5()
        .border_b_1()
        .border_color(theme.border)
        .gap_4()
        .child(
            div()
                .flex()
                .items_center()
                .gap_2()
                .child(icon_img("folder", 26.0))
                .child(
                    div()
                        .text_xs()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme.text_primary)
                        .child(format!("{} files", app.telemetry.files_total)),
                ),
        )
        .child(
            div()
                .relative()
                .flex()
                .flex_1()
                .items_center()
                .h(px(20.0))
                .rounded_full()
                .bg(theme.bg_panel)
                .border_1()
                .border_color(theme.border)
                .overflow_hidden()
                .px_1()
                .when(active_stream, |el| {
                    el.child(
                        div()
                            .px_2()
                            .py_0p5()
                            .rounded_full()
                            .bg(if app.telemetry.active_is_verifying {
                                theme.accent_green
                            } else {
                                theme.accent_teal
                            })
                            .text_xs()
                            .font_weight(FontWeight::BOLD)
                            .text_color(theme.bg_app)
                            .child(if app.telemetry.active_is_verifying {
                                "VERIFY"
                            } else {
                                "04•71•88"
                            })
                            .with_animation(
                                "activity-stream-pill",
                                Animation::new(Duration::from_millis(1400))
                                    .repeat()
                                    .with_easing(ease_in_out),
                                |pill, delta| pill.left(relative(delta * 0.82)),
                            ),
                    )
                })
                .when(!active_stream, |el| {
                    el.justify_center().child(
                        div()
                            .text_xs()
                            .text_color(theme.text_muted)
                            .child(app.telemetry.phase.label()),
                    )
                }),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap_2()
                .child(icon_img("bin", 26.0))
                .child(
                    div()
                        .text_xs()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme.accent_teal)
                        .child(app.options.hash_algorithm.short_label()),
                ),
        );

    let log_list = uniform_list(
        "activity-log-list",
        log_count,
        cx.processor(|this, range: std::ops::Range<usize>, _window, _cx| {
            let theme = this.theme();
            let mut rows = Vec::with_capacity(range.len());
            for ix in range {
                // Show newest entries at the top
                let rev_idx = this.activity_log.len().saturating_sub(1 + ix);
                let Some(entry) = this.activity_log.get(rev_idx) else {
                    continue;
                };
                let col = match entry.level {
                    LogLevel::Info => theme.text_secondary,
                    LogLevel::Success => theme.accent_green,
                    LogLevel::Warn => theme.accent_amber,
                    LogLevel::Error => theme.accent_red,
                };
                rows.push(
                    div()
                        .id(("log-row", ix))
                        .flex()
                        .items_center()
                        .gap_3()
                        .w_full()
                        .h(px(24.0))
                        .px_4()
                        .bg(if ix % 2 == 1 {
                            theme.bg_row_alt
                        } else {
                            theme.bg_app
                        })
                        .text_xs()
                        .child(
                            div()
                                .w(px(64.0))
                                .text_color(theme.text_muted)
                                .child(entry.timestamp.clone()),
                        )
                        .child(
                            div()
                                .flex_1()
                                .overflow_hidden()
                                .whitespace_nowrap()
                                .text_color(col)
                                .child(entry.message.clone()),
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
        .flex_1()
        .min_h_0()
        .w_full()
        .bg(theme.bg_app)
        .overflow_hidden()
        .child(metrics_strip)
        .child(flow_visualizer)
        .child(
            div()
                .w_full()
                .p_4()
                .border_b_1()
                .border_color(theme.border)
                .child(render_throughput_chart(hist, 170.0, active_stream, theme)),
        )
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .h(px(36.0))
                .px_4()
                .bg(theme.bg_panel)
                .border_b_1()
                .border_color(theme.border)
                .text_xs()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(theme.text_muted)
                .child(format!("Session Log ({log_count}) • macrocopy.log"))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_1p5()
                        .child(
                            div()
                                .id("open-log-file-btn")
                                .flex()
                                .items_center()
                                .gap_1()
                                .px_2p5()
                                .py_1()
                                .rounded_md()
                                .cursor_pointer()
                                .bg(theme.bg_card)
                                .border_1()
                                .border_color(theme.border)
                                .text_color(theme.text_secondary)
                                .hover(|s| s.bg(theme.bg_hover).text_color(theme.text_primary))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.open_portable_log_file(cx);
                                }))
                                .child(icon_img("folder", 16.0))
                                .child("Open Log"),
                        )
                        .child(
                            div()
                                .id("copy-log-btn")
                                .flex()
                                .items_center()
                                .gap_1()
                                .px_2p5()
                                .py_1()
                                .rounded_md()
                                .cursor_pointer()
                                .bg(theme.bg_card)
                                .border_1()
                                .border_color(theme.border)
                                .text_color(theme.text_secondary)
                                .hover(|s| s.bg(theme.bg_hover).text_color(theme.text_primary))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.copy_session_log(cx);
                                }))
                                .child(icon_img("copy", 16.0))
                                .child("Copy"),
                        )
                        .child(
                            div()
                                .id("log-report-issue-btn")
                                .flex()
                                .items_center()
                                .gap_1()
                                .px_2p5()
                                .py_1()
                                .rounded_md()
                                .cursor_pointer()
                                .bg(theme.bg_card)
                                .border_1()
                                .border_color(theme.accent_teal)
                                .text_color(theme.accent_teal)
                                .hover(|s| s.bg(theme.bg_hover))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.open_manual_diagnostic_report(cx);
                                }))
                                .child(icon_img("globe", 16.0))
                                .child("Report Bug"),
                        )
                        .child(
                            div()
                                .id("clear-log-btn")
                                .flex()
                                .items_center()
                                .gap_1()
                                .px_2p5()
                                .py_1()
                                .rounded_md()
                                .cursor_pointer()
                                .bg(theme.bg_card)
                                .border_1()
                                .border_color(theme.border)
                                .text_color(theme.text_secondary)
                                .hover(|s| s.bg(theme.bg_hover).text_color(theme.text_primary))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.activity_log.clear();
                                    cx.notify();
                                }))
                                .child(icon_img("clear", 16.0))
                                .child("Clear"),
                        ),
                ),
        )
        .child(div().flex_1().min_h_0().w_full().child(log_list))
        .into_any_element()
}

pub fn render_target_tab(app: &MacrocopyApp, cx: &mut Context<MacrocopyApp>) -> AnyElement {
    let theme = app.theme();
    let tr = app.tr();

    div()
        .id("target-tab-scroll")
        .flex()
        .flex_col()
        .flex_1()
        .min_h_0()
        .w_full()
        .bg(theme.bg_app)
        .p_4()
        .gap_5()
        .overflow_y_scroll()
        .child(
            div()
                .flex()
                .flex_col()
                .gap_1p5()
                .child(
                    div()
                        .text_xs()
                        .font_weight(FontWeight::BOLD)
                        .text_color(theme.text_muted)
                        .child("ACTIVE TARGET FOLDER"),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .py_2()
                        .px_3()
                        .rounded_md()
                        .bg(theme.bg_panel)
                        .border_1()
                        .border_color(theme.border_accent)
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_2()
                                .child(icon_img("bin", 20.0))
                                .child(
                                    div()
                                        .text_sm()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(theme.text_primary)
                                        .child(app.destination.display().to_string()),
                                ),
                        )
                        .child(
                            div()
                                .id("open-target-picker-tab-btn")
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
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.open_target_picker(window, cx);
                                }))
                                .child(icon_img("target", 24.0))
                                .child(tr.change_target()),
                        ),
                ),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap_1p5()
                .child(
                    div()
                        .text_xs()
                        .font_weight(FontWeight::BOLD)
                        .text_color(theme.text_muted)
                        .child("RECENT TARGETS"),
                )
                .when(app.config.recent_destinations.is_empty(), |el| {
                    el.child(div().text_xs().text_color(theme.text_muted).child(
                        "Select any folder in the left Explorer and click Target to save it here.",
                    ))
                })
                .children(
                    app.config
                        .recent_destinations
                        .iter()
                        .enumerate()
                        .map(|(i, p)| {
                            let path_clone = p.clone();
                            let active = *p == app.destination;
                            div()
                                .id(("recent-tgt", i))
                                .flex()
                                .items_center()
                                .justify_between()
                                .px_3()
                                .py_1p5()
                                .rounded_sm()
                                .cursor_pointer()
                                .bg(if active {
                                    theme.bg_selected
                                } else {
                                    theme.bg_panel
                                })
                                .border_b_1()
                                .border_color(theme.border)
                                .hover(|s| s.bg(theme.bg_hover))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.set_destination(path_clone.clone(), cx);
                                }))
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap_2()
                                        .child(icon_img("papirus:folder", 16.0))
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(theme.text_primary)
                                                .child(p.display().to_string()),
                                        ),
                                )
                                .when(active, |e| {
                                    e.child(
                                        div()
                                            .text_xs()
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(theme.accent_teal)
                                            .child("Active"),
                                    )
                                })
                        }),
                ),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap_1p5()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .text_xs()
                                .font_weight(FontWeight::BOLD)
                                .text_color(theme.text_muted)
                                .child("VOLUME FREE SPACE"),
                        )
                        .child(
                            div()
                                .id("target-tab-reload-vols")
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
                                .child(tr.reload()),
                        ),
                )
                .children(app.volumes.iter().enumerate().map(|(i, vol)| {
                    let vpath = vol.path.clone();
                    let used_frac = match (vol.total_bytes, vol.free_bytes) {
                        (Some(t), Some(f)) if t > 0 => {
                            ((t.saturating_sub(f)) as f64 / t as f64).clamp(0.0, 1.0) as f32
                        }
                        _ => 0.0,
                    };
                    let space_label = match (vol.free_bytes, vol.total_bytes) {
                        (Some(f), Some(t)) => {
                            format!("{} free of {}", format_bytes(f), format_bytes(t))
                        }
                        _ => "Mounted".to_string(),
                    };
                    div()
                        .id(("vol-space", i))
                        .flex()
                        .items_center()
                        .gap_3()
                        .px_3()
                        .py_1p5()
                        .cursor_pointer()
                        .border_b_1()
                        .border_color(theme.border)
                        .hover(|s| s.bg(theme.bg_hover))
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.open_target_picker(window, cx);
                            this.target_picker_input = vpath.display().to_string();
                            cx.notify();
                        }))
                        .child(icon_img("papirus:drive", 16.0))
                        .child(
                            div()
                                .w(px(170.0))
                                .text_xs()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(theme.text_primary)
                                .child(vol.label.clone()),
                        )
                        .child(
                            div()
                                .flex_1()
                                .h(px(6.0))
                                .rounded_full()
                                .bg(theme.bg_panel)
                                .overflow_hidden()
                                .child(div().h_full().w(relative(used_frac)).bg(
                                    if used_frac > 0.9 {
                                        theme.accent_red
                                    } else {
                                        theme.accent_teal
                                    },
                                )),
                        )
                        .child(
                            div()
                                .w(px(160.0))
                                .text_xs()
                                .text_color(theme.text_muted)
                                .child(space_label),
                        )
                })),
        )
        .into_any_element()
}

pub fn render_options_tab(app: &MacrocopyApp, cx: &mut Context<MacrocopyApp>) -> AnyElement {
    let theme = app.theme();
    let tr = app.tr();
    let buffer_choices: [(&str, usize); 4] = [
        ("1 MiB", 1024 * 1024),
        ("4 MiB (Balanced)", 4 * 1024 * 1024),
        ("8 MiB", 8 * 1024 * 1024),
        ("16 MiB (NVMe)", 16 * 1024 * 1024),
    ];

    let row_section = |title: &'static str, content: AnyElement| {
        div()
            .flex()
            .items_start()
            .w_full()
            .py_3()
            .px_4()
            .border_b_1()
            .border_color(theme.border)
            .gap_4()
            .child(
                div()
                    .w(px(180.0))
                    .flex_shrink_0()
                    .text_xs()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(theme.text_secondary)
                    .child(title),
            )
            .child(div().flex_1().child(content))
    };

    div()
        .id("options-tab-scroll")
        .flex()
        .flex_col()
        .flex_1()
        .min_h_0()
        .w_full()
        .bg(theme.bg_app)
        .overflow_y_scroll()
        .child(row_section(
            "Conflict Handling",
            div()
                .flex()
                .flex_wrap()
                .gap_1p5()
                .children(ConflictPolicy::all().iter().enumerate().map(|(i, &pol)| {
                    let active = app.options.conflict_policy == pol;
                    div()
                        .id(("opt-conf", i))
                        .px_3p5()
                        .py_1p5()
                        .rounded_md()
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
                            if !this.is_active_job_running() {
                                this.options.conflict_policy = pol;
                                this.replan_current_queue();
                                this.persist_config();
                                cx.notify();
                            }
                        }))
                        .child(tr.conflict_label(pol))
                }))
                .into_any_element(),
        ))
        .child(row_section(
            "Integrity Verification",
            div()
                .flex()
                .flex_wrap()
                .gap_1p5()
                .children(HashAlgorithm::all().iter().enumerate().map(|(i, &algo)| {
                    let active = app.options.hash_algorithm == algo;
                    div()
                        .id(("opt-hash", i))
                        .px_3p5()
                        .py_1p5()
                        .rounded_md()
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
                            theme.accent_green
                        } else {
                            theme.text_primary
                        })
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if !this.is_active_job_running() {
                                this.options.hash_algorithm = algo;
                                this.persist_config();
                                cx.notify();
                            }
                        }))
                        .child(tr.hash_label(algo))
                }))
                .into_any_element(),
        ))
        .child(row_section(
            "After Transfer Completes",
            div()
                .flex()
                .flex_wrap()
                .gap_1p5()
                .children(PostCopyAction::all().iter().enumerate().map(|(i, &act)| {
                    let active = app.options.post_copy_action == act;
                    div()
                        .id(("opt-post", i))
                        .px_3p5()
                        .py_1p5()
                        .rounded_md()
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
                            this.options.post_copy_action = act;
                            this.persist_config();
                            cx.notify();
                        }))
                        .child(tr.post_action_label(act))
                }))
                .into_any_element(),
        ))
        .child(row_section(
            "Pipeline Buffer Size",
            div()
                .flex()
                .flex_wrap()
                .gap_1p5()
                .children(
                    buffer_choices
                        .iter()
                        .enumerate()
                        .map(|(i, &(label, bytes))| {
                            let active = app.options.buffer_size == bytes;
                            div()
                                .id(("opt-buf", i))
                                .px_3p5()
                                .py_1p5()
                                .rounded_md()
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
                                    this.options.buffer_size = bytes;
                                    this.persist_config();
                                    cx.notify();
                                }))
                                .child(label)
                        }),
                )
                .into_any_element(),
        ))
        .child(row_section(
            tr.safety_label(),
            div()
                .flex()
                .flex_col()
                .gap_2()
                .child(
                    div()
                        .id("opt-part-toggle")
                        .flex()
                        .items_center()
                        .gap_2()
                        .cursor_pointer()
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.options.use_temp_part_file = !this.options.use_temp_part_file;
                            this.persist_config();
                            cx.notify();
                        }))
                        .child(render_checkbox(app.options.use_temp_part_file, theme))
                        .child(
                            div()
                                .text_xs()
                                .text_color(theme.text_primary)
                                .child(tr.atomic_part_desc()),
                        ),
                )
                .child(
                    div()
                        .id("opt-mtime-toggle")
                        .flex()
                        .items_center()
                        .gap_2()
                        .cursor_pointer()
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.options.preserve_timestamps = !this.options.preserve_timestamps;
                            this.persist_config();
                            cx.notify();
                        }))
                        .child(render_checkbox(app.options.preserve_timestamps, theme))
                        .child(
                            div()
                                .text_xs()
                                .text_color(theme.text_primary)
                                .child(tr.preserve_mtime_desc()),
                        ),
                )
                .into_any_element(),
        ))
        .into_any_element()
}
