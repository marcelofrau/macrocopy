//! Flat hairline-separated TeraCopy-inspired command header & animated progress strip.
//! Zero nested card boxes: clean information hierarchy, direct action buttons, live telemetry.

use crate::app::MacrocopyApp;
use crate::assets::icon_img;
use crate::widgets::anim::animate_view_enter;
use crate::widgets::throughput_chart::render_throughput_chart;

use gpui::{
    Animation, AnimationExt as _, AnyElement, Context, FontWeight, SharedString, bounce, div,
    ease_in_out, prelude::*, px, relative,
};
use macrocopy_core::job::TransferMode;
use macrocopy_core::planner::summarize_plan;
use macrocopy_core::telemetry::{TransferPhase, format_bytes, format_duration, format_speed};
use std::time::Duration;

pub fn render_command_header(app: &MacrocopyApp, cx: &mut Context<MacrocopyApp>) -> AnyElement {
    let theme = app.theme();
    let tr = app.tr();
    let plan = summarize_plan(&app.queue);
    let is_running = app.is_active_job_running();
    let is_paused = is_running && app.is_active_job_paused();
    let show_live = is_running || app.demo_mode;
    let tel = app.active_job_telemetry();
    let hist = app.active_job_speed_history();

    let overall_pct = if show_live || app.last_summary.is_some() {
        tel.overall_fraction()
    } else {
        0.0
    };

    let phase = tel.phase;
    let phase_color = match phase {
        TransferPhase::Running => theme.accent_teal,
        TransferPhase::Queued => theme.accent_blue,
        TransferPhase::Verifying => theme.accent_green,
        TransferPhase::Paused | TransferPhase::AwaitingConflict => theme.accent_amber,
        TransferPhase::Completed => theme.accent_green,
        TransferPhase::CompletedWithErrors | TransferPhase::Cancelled => theme.accent_red,
        _ => theme.text_muted,
    };

    let source_summary = if plan.total_files == 0 {
        format!("{} — {}", tr.no_files_added(), tr.drag_files_sub())
    } else {
        format!(
            "{}/{} {} • {}",
            plan.enabled_files,
            plan.total_files,
            tr.files_word(),
            format_bytes(plan.enabled_bytes),
        )
    };

    let files_counter = format!(
        "{} / {}",
        tel.files_done,
        tel.files_total.max(plan.enabled_files)
    );
    let bytes_counter = format!(
        "{} / {}",
        format_bytes(tel.bytes_done),
        format_bytes(tel.bytes_total.max(plan.enabled_bytes))
    );

    let right_metrics = div()
        .flex()
        .flex_col()
        .items_end()
        .justify_center()
        .gap_0p5()
        .flex_shrink_0()
        .child(
            div()
                .flex()
                .items_center()
                .gap_2()
                .text_xs()
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(if show_live {
                            theme.accent_teal
                        } else {
                            theme.text_secondary
                        })
                        .child(if show_live {
                            format_speed(tel.current_speed_bps)
                        } else {
                            tr.phase_label(phase).to_string()
                        }),
                )
                .child(div().text_color(theme.text_muted).child(files_counter)),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap_2()
                .text_xs()
                .text_color(theme.text_muted)
                .when_some(tel.eta_secs.filter(|_| show_live), |el, eta| {
                    el.child(format!("ETA {}", format_duration(eta)))
                })
                .child(bytes_counter),
        );

    // Row 1: Source & Target clean rows (TeraCopy-style compact grid, zero nested cards)
    let source_target_block = div()
        .flex()
        .items_center()
        .justify_between()
        .w_full()
        .gap_4()
        .child(
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_w_0()
                .gap_1()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(
                            div()
                                .id("header-source-btn")
                                .flex()
                                .items_center()
                                .justify_center()
                                .gap_2()
                                .w(px(116.0))
                                .px_3()
                                .py_1p5()
                                .rounded_md()
                                .cursor_pointer()
                                .bg(theme.bg_card)
                                .border_1()
                                .border_color(theme.border)
                                .text_xs()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(theme.text_primary)
                                .hover(|s| s.bg(theme.bg_hover).border_color(theme.accent_teal))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.open_source_picker(cx);
                                }))
                                .child(icon_img("source", 22.0))
                                .child(tr.source()),
                        )
                        .child(
                            div()
                                .id("header-source-link")
                                .flex()
                                .items_center()
                                .gap_1p5()
                                .flex_1()
                                .min_w_0()
                                .cursor_pointer()
                                .px_1p5()
                                .py_0p5()
                                .rounded_sm()
                                .hover(|s| s.bg(theme.bg_hover))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.open_source_picker(cx);
                                }))
                                .child(icon_img("papirus:folder", 15.0))
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .overflow_hidden()
                                        .whitespace_nowrap()
                                        .text_xs()
                                        .text_color(if plan.total_files > 0 {
                                            theme.text_primary
                                        } else {
                                            theme.text_muted
                                        })
                                        .child(source_summary),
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
                                .id("header-target-btn")
                                .flex()
                                .items_center()
                                .justify_center()
                                .gap_2()
                                .w(px(116.0))
                                .px_3()
                                .py_1p5()
                                .rounded_md()
                                .cursor_pointer()
                                .bg(theme.bg_card)
                                .border_1()
                                .border_color(theme.border)
                                .text_xs()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(theme.text_primary)
                                .hover(|s| s.bg(theme.bg_hover).border_color(theme.accent_teal))
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.open_target_picker(window, cx);
                                }))
                                .child(icon_img("target", 22.0))
                                .child(tr.target()),
                        )
                        .child(
                            div()
                                .id("header-target-link")
                                .flex()
                                .items_center()
                                .gap_1p5()
                                .flex_1()
                                .min_w_0()
                                .cursor_pointer()
                                .px_1p5()
                                .py_0p5()
                                .rounded_sm()
                                .hover(|s| s.bg(theme.bg_hover))
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.open_target_picker(window, cx);
                                }))
                                .child(icon_img("bin", 14.0))
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .overflow_hidden()
                                        .whitespace_nowrap()
                                        .text_xs()
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(theme.accent_teal)
                                        .child(app.destination.display().to_string()),
                                ),
                        ),
                ),
        )
        .child(right_metrics);

    // Row 2: Action Command Bar (Mode segment + Primary Start/Pause/Stop + Hash/Conflict pill)
    let command_bar = div()
        .flex()
        .items_center()
        .justify_between()
        .w_full()
        .gap_2()
        .child(
            div()
                .flex()
                .items_center()
                .gap_1p5()
                // Mode buttons (TeraCopy-style direct horizontal strip)
                .children(TransferMode::all().iter().enumerate().map(|(i, &mode)| {
                    let selected = app.options.mode == mode;
                    let icon_key = match mode {
                        TransferMode::Copy => "copy",
                        TransferMode::Move => "move",
                        TransferMode::OneWaySyncAdditive | TransferMode::OneWaySyncUpdate => "sync",
                    };
                    div()
                        .id(("cmd-mode", i))
                        .flex()
                        .items_center()
                        .gap_2()
                        .px_3p5()
                        .py_2()
                        .rounded_md()
                        .cursor_pointer()
                        .when(selected, |el| {
                            el.bg(theme.grad_active_pill())
                                .border_1()
                                .border_color(theme.accent_teal)
                        })
                        .when(!selected, |el| {
                            el.bg(theme.bg_card)
                                .border_1()
                                .border_color(theme.border)
                                .hover(|s| s.bg(theme.bg_hover))
                        })
                        .text_sm()
                        .font_weight(if selected {
                            FontWeight::BOLD
                        } else {
                            FontWeight::MEDIUM
                        })
                        .text_color(if selected {
                            theme.accent_teal
                        } else {
                            theme.text_primary
                        })
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.set_mode(mode, cx);
                        }))
                        .child(icon_img(icon_key, 24.0))
                        .child(tr.mode_label(mode))
                }))
                .child(div().w(px(6.0)))
                // Primary Execute / Pause / Stop
                .when(!is_running, |el| {
                    el.child(
                        div()
                            .id("cmd-start-btn")
                            .flex()
                            .items_center()
                            .gap_2()
                            .px_5()
                            .py_2()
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
                                this.start_full_queue(cx);
                            }))
                            .child(icon_img("play", 24.0))
                            .child(tr.start()),
                    )
                })
                .when(is_running, |el| {
                    el.child(
                        div()
                            .id("cmd-pause-btn")
                            .flex()
                            .items_center()
                            .gap_2()
                            .px_4()
                            .py_2()
                            .rounded_md()
                            .cursor_pointer()
                            .bg(theme.grad_amber())
                            .border_1()
                            .border_color(theme.accent_amber)
                            .shadow_sm()
                            .text_sm()
                            .font_weight(FontWeight::BOLD)
                            .text_color(theme.bg_app)
                            .hover(|s| s.opacity(0.92))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.toggle_pause(cx);
                            }))
                            .child(icon_img(if is_paused { "play" } else { "pause" }, 24.0))
                            .child(if is_paused { tr.resume() } else { tr.pause() }),
                    )
                    .child(
                        div()
                            .id("cmd-stop-btn")
                            .flex()
                            .items_center()
                            .gap_2()
                            .px_3p5()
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
                                this.cancel_transfer(cx);
                            }))
                            .child(icon_img("stop", 24.0))
                            .child(tr.stop()),
                    )
                }),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap_2()
                .child(
                    div()
                        .id("cmd-conflict-btn")
                        .flex()
                        .items_center()
                        .gap_1p5()
                        .px_3()
                        .py_2()
                        .rounded_md()
                        .cursor_pointer()
                        .bg(theme.bg_card)
                        .border_1()
                        .border_color(theme.border)
                        .text_xs()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(theme.text_secondary)
                        .hover(|s| s.bg(theme.bg_hover).text_color(theme.text_primary))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.cycle_conflict_policy(cx);
                        }))
                        .child(icon_img("conflict", 22.0))
                        .child(SharedString::from(
                            tr.conflict_label(app.options.conflict_policy),
                        )),
                )
                .child(
                    div()
                        .id("cmd-hash-btn")
                        .flex()
                        .items_center()
                        .gap_1p5()
                        .px_3()
                        .py_2()
                        .rounded_md()
                        .cursor_pointer()
                        .bg(theme.bg_card)
                        .border_1()
                        .border_color(theme.border)
                        .text_xs()
                        .font_weight(FontWeight::BOLD)
                        .text_color(theme.accent_green)
                        .hover(|s| s.bg(theme.bg_hover))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.cycle_hash_algo(cx);
                        }))
                        .child(icon_img("verify", 22.0))
                        .child(app.options.hash_algorithm.short_label()),
                ),
        );

    // Row 3: Sleek Animated Progress Ribbon + Expandable Windows-Style Live Throughput Graph
    let active_stream = (is_running && !is_paused) || app.demo_mode;
    let graph_expanded = show_live || app.show_inline_graph;
    let progress_ribbon = div()
        .flex()
        .flex_col()
        .w_full()
        .gap_1p5()
        .child(
            div()
                .relative()
                .w_full()
                .h(px(7.0))
                .rounded_full()
                .bg(theme.bg_app)
                .overflow_hidden()
                .child(
                    div()
                        .h_full()
                        .w(relative(overall_pct.clamp(0.0, 1.0)))
                        .rounded_full()
                        .bg(if tel.active_is_verifying {
                            theme.accent_green
                        } else {
                            theme.accent_teal
                        }),
                )
                .when(active_stream, |el| {
                    el.child(
                        div()
                            .absolute()
                            .top_0()
                            .bottom_0()
                            .w(px(72.0))
                            .rounded_full()
                            .bg(gpui::rgba(0xffffff55))
                            .with_animation(
                                "progress-ribbon-shimmer",
                                Animation::new(Duration::from_millis(1300))
                                    .repeat()
                                    .with_easing(ease_in_out),
                                |bar, delta| bar.left(relative(delta)),
                            ),
                    )
                }),
        )
        .when(
            show_live || app.last_summary.is_some() || app.show_inline_graph,
            |el| {
                el.child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .text_xs()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_1p5()
                                .min_w_0()
                                .child(if active_stream {
                                    div()
                                        .w(px(7.0))
                                        .h(px(7.0))
                                        .rounded_full()
                                        .bg(phase_color)
                                        .with_animation(
                                            "live-dot",
                                            Animation::new(Duration::from_millis(850))
                                                .repeat()
                                                .with_easing(bounce(ease_in_out)),
                                            |d, delta| d.opacity(0.25 + 0.75 * delta),
                                        )
                                        .into_any_element()
                                } else {
                                    div()
                                        .w(px(7.0))
                                        .h(px(7.0))
                                        .rounded_full()
                                        .bg(phase_color)
                                        .into_any_element()
                                })
                                .child(
                                    div()
                                        .text_color(theme.text_secondary)
                                        .overflow_hidden()
                                        .whitespace_nowrap()
                                        .child(if !tel.active_file_name.is_empty() {
                                            format!(
                                                "{}: {} ({} / {})",
                                                if tel.active_is_verifying {
                                                    "Verifying"
                                                } else {
                                                    "Copying"
                                                },
                                                tel.active_file_name,
                                                format_bytes(tel.active_file_done),
                                                format_bytes(tel.active_file_total),
                                            )
                                        } else {
                                            tr.phase_label(phase).to_string()
                                        }),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_2()
                                .when(active_stream, |el| {
                                    el.child(
                                        div()
                                            .px_2()
                                            .py_0p5()
                                            .rounded_sm()
                                            .bg(theme.accent_teal_soft)
                                            .border_1()
                                            .border_color(theme.border_accent)
                                            .text_xs()
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(if tel.active_is_verifying {
                                                theme.accent_green
                                            } else {
                                                theme.accent_teal
                                            })
                                            .child(if tel.active_is_verifying {
                                                "MDR • VERIFY"
                                            } else {
                                                "MDR • 04•71•88"
                                            })
                                            .with_animation(
                                                "mdr-stream-chip",
                                                Animation::new(Duration::from_millis(1200))
                                                    .repeat()
                                                    .with_easing(bounce(ease_in_out)),
                                                |chip, d| chip.opacity(0.60 + d * 0.40),
                                            ),
                                    )
                                })
                                .child(
                                    div()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(theme.text_muted)
                                        .child(format!("{:.1}%", overall_pct * 100.0)),
                                )
                                .when(!is_running, |el| {
                                    el.child(
                                        div()
                                            .id("toggle-inline-graph-btn")
                                            .flex()
                                            .items_center()
                                            .gap_1()
                                            .px_2()
                                            .py_0p5()
                                            .rounded_sm()
                                            .cursor_pointer()
                                            .bg(theme.bg_card)
                                            .border_1()
                                            .border_color(theme.border)
                                            .text_xs()
                                            .text_color(theme.text_secondary)
                                            .hover(|s| {
                                                s.bg(theme.bg_hover).text_color(theme.text_primary)
                                            })
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.show_inline_graph = !this.show_inline_graph;
                                                cx.notify();
                                            }))
                                            .child(icon_img("speed-graph", 15.0))
                                            .child(if app.show_inline_graph {
                                                "Graph ▴"
                                            } else {
                                                "Graph ▾"
                                            }),
                                    )
                                }),
                        ),
                )
            },
        )
        .when(graph_expanded, |el| {
            el.child(animate_view_enter(
                div()
                    .flex()
                    .flex_col()
                    .w_full()
                    .mt_1()
                    .p_2p5()
                    .gap_1p5()
                    .rounded_md()
                    .bg(theme.bg_app)
                    .border_1()
                    .border_color(theme.border)
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .text_xs()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_3()
                                    .child(
                                        div()
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(theme.accent_teal)
                                            .child(format!(
                                                "Speed: {}",
                                                format_speed(tel.current_speed_bps)
                                            )),
                                    )
                                    .child(div().text_color(theme.text_secondary).child(format!(
                                        "Peak: {}",
                                        format_speed(tel.peak_speed_bps)
                                    )))
                                    .child(div().text_color(theme.text_muted).child(format!(
                                        "Avg: {}",
                                        format_speed(tel.avg_speed_bps)
                                    ))),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_3()
                                    .text_color(theme.text_muted)
                                    .when_some(tel.eta_secs.filter(|_| is_running), |e, eta| {
                                        e.child(format!("Remaining: {}", format_duration(eta)))
                                    })
                                    .child(tel.media_profile.clone()),
                            ),
                    )
                    .child(render_throughput_chart(hist, 92.0, active_stream, theme)),
                "inline-copy-graph",
                app.active_job_id(),
            ))
        });

    div()
        .flex()
        .flex_col()
        .w_full()
        .px_4()
        .py_3()
        .gap_2p5()
        .bg(theme.bg_panel)
        .border_b_1()
        .border_color(theme.border)
        .child(source_target_block)
        .child(command_bar)
        .child(progress_ribbon)
        .into_any_element()
}
