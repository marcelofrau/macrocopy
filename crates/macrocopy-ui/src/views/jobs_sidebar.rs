//! TeraCopy-4-inspired Left Sidebar: Persistent Multi-Job Transfer Queue History,
//! Master Processing Controls (Play All / Pause All / Clean Done), and per-queue Play/Pause/Remove.

use crate::app::MacrocopyApp;
use crate::assets::icon_img;
use crate::widgets::anim::animate_pulse_glow;
use gpui::{
    AnyElement, Context, FontWeight, SharedString, div, prelude::*, px, relative, uniform_list,
};
use macrocopy_core::planner::summarize_plan;
use macrocopy_core::telemetry::{TransferPhase, format_bytes};

pub fn render_jobs_sidebar(app: &MacrocopyApp, cx: &mut Context<MacrocopyApp>) -> AnyElement {
    let theme = app.theme();
    let tr = app.tr();
    let job_count = app.jobs.len();
    let processed_count = app.processed_jobs_count();
    let any_running = app.has_any_running_job();
    let master_paused = app.master_queue_paused;

    let jobs_list = uniform_list(
        "jobs-sidebar-list",
        job_count,
        cx.processor(|this, range: std::ops::Range<usize>, _window, cx| {
            let theme = this.theme();
            let tr = this.tr();
            let mut rows = Vec::with_capacity(range.len());

            for idx in range {
                let Some(job) = this.jobs.get(idx) else {
                    continue;
                };
                let job_id = job.id;
                let is_selected = idx == this.active_job_idx;
                let is_running_this = this.is_job_running(job_id);
                let is_paused_this = this.is_job_paused(job_id);
                let plan = summarize_plan(&job.queue);

                let (phase, frac, files_label, bytes_label) = if is_running_this {
                    let tel = this.job_telemetries.get(&job_id).unwrap_or(&this.telemetry);
                    (
                        tel.phase,
                        tel.overall_fraction(),
                        format!(
                            "{}/{} {}",
                            tel.files_done,
                            tel.files_total.max(plan.enabled_files),
                            tr.files_word(),
                        ),
                        format_bytes(tel.bytes_total.max(plan.enabled_bytes)),
                    )
                } else {
                    let f = if job.last_summary.is_some()
                        && matches!(
                            job.phase,
                            TransferPhase::Completed | TransferPhase::CompletedWithErrors
                        ) {
                        1.0
                    } else {
                        0.0
                    };
                    let fl = if plan.total_files == 0 {
                        tr.no_files_added().to_string()
                    } else {
                        format!("{} {}", plan.enabled_files, tr.files_word())
                    };
                    (job.phase, f, fl, format_bytes(plan.enabled_bytes))
                };

                let (bar_color, badge_text, badge_col) = match phase {
                    TransferPhase::Running => (theme.accent_teal, "RUN", theme.accent_teal),
                    TransferPhase::Queued => (theme.accent_blue, "QUEUED", theme.accent_blue),
                    TransferPhase::Verifying => (theme.accent_green, "HASH", theme.accent_green),
                    TransferPhase::Completed => (theme.accent_green, "DONE", theme.accent_green),
                    TransferPhase::Paused | TransferPhase::AwaitingConflict => {
                        (theme.accent_amber, "PAUSED", theme.accent_amber)
                    }
                    TransferPhase::CompletedWithErrors => {
                        (theme.accent_red, "ERRORS", theme.accent_red)
                    }
                    TransferPhase::Cancelled => (theme.accent_red, "STOP", theme.accent_red),
                    _ => (theme.border, "IDLE", theme.text_muted),
                };

                let target_short = job
                    .destination
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .filter(|s| !s.is_empty())
                    .unwrap_or_else(|| job.destination.display().to_string());

                let mode_icon = match job.options.mode {
                    macrocopy_core::job::TransferMode::Copy => "copy",
                    macrocopy_core::job::TransferMode::Move => "move",
                    _ => "sync",
                };

                let has_files = plan.enabled_files > 0;
                let show_pause_icon = (is_running_this && !is_paused_this) || job.queued_to_run;

                rows.push(
                    div()
                        .id(("job-item", idx))
                        .flex()
                        .flex_col()
                        .justify_center()
                        .w_full()
                        .h(px(98.0))
                        .px_3()
                        .py_2()
                        .gap_1p5()
                        .cursor_pointer()
                        .bg(if is_selected {
                            theme.bg_selected
                        } else {
                            theme.bg_panel
                        })
                        .border_b_1()
                        .border_color(theme.border)
                        .hover(|s| {
                            s.bg(if is_selected {
                                theme.bg_selected
                            } else {
                                theme.bg_hover
                            })
                        })
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.select_job(idx, cx);
                        }))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap_1()
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap_1p5()
                                        .min_w_0()
                                        .child(icon_img(mode_icon, 16.0))
                                        .when(is_running_this, |el| {
                                            el.child(animate_pulse_glow(
                                                div()
                                                    .w(px(7.0))
                                                    .h(px(7.0))
                                                    .rounded_full()
                                                    .bg(bar_color),
                                                "job-run-beacon",
                                                750,
                                                0.28,
                                            ))
                                        })
                                        .child(
                                            div()
                                                .text_xs()
                                                .font_weight(if is_selected {
                                                    FontWeight::BOLD
                                                } else {
                                                    FontWeight::SEMIBOLD
                                                })
                                                .text_color(if is_selected {
                                                    theme.accent_teal
                                                } else {
                                                    theme.text_primary
                                                })
                                                .overflow_hidden()
                                                .whitespace_nowrap()
                                                .child(job.created_label.clone()),
                                        ),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap_1()
                                        .flex_shrink_0()
                                        .when(has_files || is_running_this, |el| {
                                            el.child(
                                                div()
                                                    .id(("job-play-pause", idx))
                                                    .flex()
                                                    .items_center()
                                                    .justify_center()
                                                    .w(px(22.0))
                                                    .h(px(22.0))
                                                    .rounded_sm()
                                                    .cursor_pointer()
                                                    .bg(theme.bg_card)
                                                    .border_1()
                                                    .border_color(theme.border)
                                                    .hover(|s| {
                                                        s.bg(theme.bg_hover)
                                                            .border_color(theme.accent_teal)
                                                    })
                                                    .on_click(cx.listener(move |this, _, _, cx| {
                                                        cx.stop_propagation();
                                                        this.toggle_job_play_pause(job_id, cx);
                                                    }))
                                                    .child(icon_img(
                                                        if show_pause_icon {
                                                            "pause"
                                                        } else {
                                                            "play"
                                                        },
                                                        14.0,
                                                    )),
                                            )
                                        })
                                        .when(!is_running_this, |el| {
                                            el.child(
                                                div()
                                                    .id(("rm-job", idx))
                                                    .flex()
                                                    .items_center()
                                                    .justify_center()
                                                    .w(px(20.0))
                                                    .h(px(22.0))
                                                    .rounded_sm()
                                                    .text_xs()
                                                    .font_weight(FontWeight::BOLD)
                                                    .text_color(theme.text_muted)
                                                    .hover(|s| {
                                                        s.bg(theme.bg_hover)
                                                            .text_color(theme.accent_red)
                                                    })
                                                    .on_click(cx.listener(move |this, _, _, cx| {
                                                        cx.stop_propagation();
                                                        this.remove_job(job_id, cx);
                                                    }))
                                                    .child("×"),
                                            )
                                        }),
                                ),
                        )
                        .child(
                            div()
                                .w_full()
                                .h(px(4.0))
                                .rounded_full()
                                .bg(theme.bg_app)
                                .overflow_hidden()
                                .child(
                                    div()
                                        .h_full()
                                        .w(relative(frac.clamp(0.0, 1.0)))
                                        .bg(bar_color),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .text_xs()
                                .text_color(theme.text_secondary)
                                .child(files_label)
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap_1p5()
                                        .child(bytes_label)
                                        .child(
                                            div()
                                                .px_1()
                                                .rounded_sm()
                                                .bg(theme.bg_app)
                                                .text_xs()
                                                .font_weight(FontWeight::BOLD)
                                                .text_color(badge_col)
                                                .child(badge_text),
                                        ),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .text_xs()
                                .text_color(theme.text_muted)
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .overflow_hidden()
                                        .whitespace_nowrap()
                                        .child(SharedString::from(format!("→ {target_short}"))),
                                )
                                .child(
                                    div()
                                        .text_color(if is_running_this {
                                            theme.accent_teal
                                        } else {
                                            theme.text_muted
                                        })
                                        .child(tr.mode_label(job.options.mode)),
                                ),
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
        .w(px(264.0))
        .flex_shrink_0()
        .h_full()
        .bg(theme.bg_panel)
        .border_r_1()
        .border_color(theme.border)
        .overflow_hidden()
        .child(
            // Sidebar header with "New" queue button
            div()
                .flex()
                .items_center()
                .justify_between()
                .h(px(46.0))
                .px_3()
                .border_b_1()
                .border_color(theme.border)
                .child(
                    div()
                        .text_xs()
                        .font_weight(FontWeight::BOLD)
                        .text_color(theme.text_muted)
                        .child(format!("{} ({job_count})", tr.transfers_header())),
                )
                .child(
                    div()
                        .id("new-job-btn")
                        .flex()
                        .items_center()
                        .gap_1p5()
                        .px_3()
                        .py_1p5()
                        .rounded_md()
                        .cursor_pointer()
                        .bg(theme.grad_active_pill())
                        .border_1()
                        .border_color(theme.accent_teal)
                        .text_xs()
                        .font_weight(FontWeight::BOLD)
                        .text_color(theme.accent_teal)
                        .hover(|s| s.bg(theme.grad_teal()).text_color(theme.bg_app))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.create_new_job(cx);
                        }))
                        .child(icon_img("new-job", 20.0))
                        .child(tr.new_btn()),
                ),
        )
        .child(
            // Master Queue Processing Controls (Play All / Pause All + Clean Processed History)
            div()
                .flex()
                .items_center()
                .justify_between()
                .h(px(38.0))
                .px_2p5()
                .gap_1p5()
                .bg(theme.bg_app)
                .border_b_1()
                .border_color(theme.border)
                .child(div().flex().items_center().gap_1p5().child(
                    if any_running && !master_paused {
                        div()
                            .id("master-pause-btn")
                            .flex()
                            .items_center()
                            .gap_1()
                            .px_2p5()
                            .py_1()
                            .rounded_md()
                            .cursor_pointer()
                            .bg(theme.grad_amber())
                            .border_1()
                            .border_color(theme.accent_amber)
                            .text_xs()
                            .font_weight(FontWeight::BOLD)
                            .text_color(theme.bg_app)
                            .hover(|s| s.opacity(0.92))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.master_pause_all(cx);
                            }))
                            .child(icon_img("pause", 16.0))
                            .child("Pause All")
                            .into_any_element()
                    } else {
                        div()
                            .id("master-play-btn")
                            .flex()
                            .items_center()
                            .gap_1()
                            .px_2p5()
                            .py_1()
                            .rounded_md()
                            .cursor_pointer()
                            .bg(theme.grad_green())
                            .border_1()
                            .border_color(theme.accent_green)
                            .text_xs()
                            .font_weight(FontWeight::BOLD)
                            .text_color(theme.bg_app)
                            .hover(|s| s.opacity(0.92))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.master_play_all(cx);
                            }))
                            .child(icon_img("play", 16.0))
                            .child(if master_paused {
                                "Resume All"
                            } else {
                                "Run Queue"
                            })
                            .into_any_element()
                    },
                ))
                .child(
                    div()
                        .id("clean-processed-jobs-btn")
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
                        .text_color(if processed_count > 0 {
                            theme.text_secondary
                        } else {
                            theme.text_muted
                        })
                        .hover(|s| s.bg(theme.bg_hover).text_color(theme.text_primary))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.clear_processed_jobs(cx);
                        }))
                        .child(icon_img("clear", 16.0))
                        .child(if processed_count > 0 {
                            format!("Clean ({processed_count})")
                        } else {
                            "Clean".to_string()
                        }),
                ),
        )
        .child(
            div()
                .flex_1()
                .min_h_0()
                .w_full()
                .overflow_hidden()
                .child(jobs_list),
        )
        .into_any_element()
}
