//! Internal Error, Crash Recovery & One-Click GitHub Issue Reporter Modal.
//!
//! Displays structured error context, environment metadata, privacy-redacted diagnostic logs,
//! stack backtrace (on panics), and opens a pre-filled GitHub Issue directly in the browser.

use crate::app::{ErrorModalTab, MacrocopyApp};
use crate::assets::icon_img;
use crate::widgets::anim::{animate_modal_backdrop, animate_modal_card};
use crate::widgets::checkbox::render_checkbox;

use gpui::{
    AnyElement, Context, FontWeight, MouseButton, SharedString, div, linear_color_stop,
    linear_gradient, prelude::*, px, rgba, uniform_list,
};
use macrocopy_core::diagnostics::{DiagnosticReportKind, redact_sensitive_paths};

pub fn render_error_report_modal(app: &MacrocopyApp, cx: &mut Context<MacrocopyApp>) -> AnyElement {
    let Some(report) = app.active_error_report.clone() else {
        return div().into_any_element();
    };

    let theme = app.theme();
    let redact = app.error_redact_paths;
    let active_tab = app.error_modal_tab;
    let is_crash = report.kind == DiagnosticReportKind::UnexpectedCrash;
    let is_manual = report.kind == DiagnosticReportKind::ManualReport;
    let has_backtrace = report
        .backtrace
        .as_ref()
        .is_some_and(|b| !b.trim().is_empty());

    let accent_color = if is_manual {
        theme.accent_teal
    } else if is_crash {
        theme.accent_red
    } else {
        theme.accent_amber
    };

    let display_error = if redact {
        redact_sensitive_paths(&report.error_message)
    } else {
        report.error_message.clone()
    };

    let display_lines: Vec<String> = match active_tab {
        ErrorModalTab::Logs => {
            if report.recent_logs.is_empty() {
                vec!["(No recent log entries recorded yet.)".to_string()]
            } else {
                report
                    .recent_logs
                    .iter()
                    .map(|l| {
                        if redact {
                            redact_sensitive_paths(l)
                        } else {
                            l.clone()
                        }
                    })
                    .collect()
            }
        }
        ErrorModalTab::Backtrace => report
            .backtrace
            .as_deref()
            .map(|b| {
                let text = if redact {
                    redact_sensitive_paths(b)
                } else {
                    b.to_string()
                };
                text.lines().map(String::from).collect()
            })
            .unwrap_or_else(|| vec!["(No stack backtrace attached to this report.)".to_string()]),
        ErrorModalTab::Markdown => report
            .to_markdown(redact)
            .lines()
            .map(String::from)
            .collect(),
    };

    let line_count = display_lines.len();
    let lines_for_list = std::sync::Arc::new(display_lines);
    let log_viewer = uniform_list(
        "err-report-lines",
        line_count,
        cx.processor(move |this, range: std::ops::Range<usize>, _window, _cx| {
            let theme = this.theme();
            let mut rows = Vec::with_capacity(range.len());
            for ix in range {
                let Some(line) = lines_for_list.get(ix) else {
                    continue;
                };
                let text_col = if line.contains("[CRASH]") || line.contains("[ERROR]") {
                    theme.accent_red
                } else if line.contains("[WARN]") {
                    theme.accent_amber
                } else if line.contains("[OK]") {
                    theme.accent_green
                } else if line.starts_with("## ") || line.starts_with("| ") {
                    theme.accent_teal
                } else {
                    theme.text_secondary
                };
                rows.push(
                    div()
                        .id(("err-line", ix))
                        .flex()
                        .items_center()
                        .gap_2p5()
                        .w_full()
                        .h(px(21.0))
                        .px_3()
                        .bg(if ix % 2 == 1 {
                            theme.bg_row_alt
                        } else {
                            theme.bg_app
                        })
                        .text_xs()
                        .child(
                            div()
                                .w(px(28.0))
                                .flex_shrink_0()
                                .text_color(theme.text_muted)
                                .child(format!("{:>3}", ix + 1)),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .overflow_hidden()
                                .whitespace_nowrap()
                                .text_color(text_col)
                                .child(line.clone()),
                        ),
                );
            }
            rows
        }),
    )
    .size_full();

    let header_gradient = if is_manual {
        linear_gradient(
            90.0,
            linear_color_stop(theme.titlebar_start, 0.0),
            linear_color_stop(theme.titlebar_end, 1.0),
        )
    } else if is_crash {
        linear_gradient(
            90.0,
            linear_color_stop(rgba(0x7f1d1dff), 0.0),
            linear_color_stop(rgba(0x450a0aff), 1.0),
        )
    } else {
        linear_gradient(
            90.0,
            linear_color_stop(rgba(0x78350fff), 0.0),
            linear_color_stop(rgba(0x451a03ff), 1.0),
        )
    };

    let heading_title = match report.kind {
        DiagnosticReportKind::UnexpectedCrash => "Macrocopy Recovered From an Unexpected Crash",
        DiagnosticReportKind::ToolError => "Internal Operation Error Captured",
        DiagnosticReportKind::TransferError => "Transfer Completed With Errors",
        DiagnosticReportKind::ManualReport => "Diagnostics & GitHub Issue Reporter",
    };

    let heading_sub = match report.kind {
        DiagnosticReportKind::UnexpectedCrash => {
            "A crash log & backtrace were saved automatically. Send it to GitHub in one click so we can fix it."
        }
        DiagnosticReportKind::ToolError => {
            "Macrocopy caught this failure safely and recorded the full diagnostic trail to macrocopy.log."
        }
        DiagnosticReportKind::TransferError => {
            "Some files failed during transfer. Review the log below or submit an issue with diagnostics attached."
        }
        DiagnosticReportKind::ManualReport => {
            "Review your environment & recent diagnostic log, then open a pre-filled GitHub Issue with one click."
        }
    };

    let tabs_bar = div()
        .flex()
        .items_center()
        .justify_between()
        .w_full()
        .px_4()
        .py_2()
        .bg(theme.bg_panel)
        .border_b_1()
        .border_color(theme.border)
        .child(
            div().flex().items_center().gap_1p5().children(
                [
                    (
                        ErrorModalTab::Logs,
                        format!("Diagnostic Log ({})", report.recent_logs.len()),
                        true,
                    ),
                    (
                        ErrorModalTab::Backtrace,
                        "Stack Backtrace".to_string(),
                        has_backtrace,
                    ),
                    (
                        ErrorModalTab::Markdown,
                        "GitHub Issue Preview".to_string(),
                        true,
                    ),
                ]
                .into_iter()
                .filter(|(_, _, show)| *show)
                .enumerate()
                .map(|(i, (tab, lbl, _))| {
                    let active = active_tab == tab;
                    div()
                        .id(("err-tab", i))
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
                            el.bg(theme.bg_card)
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
                            cx.stop_propagation();
                            this.error_modal_tab = tab;
                            cx.notify();
                        }))
                        .child(lbl)
                }),
            ),
        )
        .child(
            div()
                .id("err-redact-toggle")
                .flex()
                .items_center()
                .gap_1p5()
                .cursor_pointer()
                .on_click(cx.listener(|this, _, _, cx| {
                    cx.stop_propagation();
                    this.error_redact_paths = !this.error_redact_paths;
                    cx.notify();
                }))
                .child(render_checkbox(redact, theme))
                .child(
                    div()
                        .text_xs()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(theme.text_secondary)
                        .child("Mask usernames in paths"),
                ),
        );

    animate_modal_backdrop(
        div()
            .id("error-modal-backdrop")
            .occlude()
            .absolute()
            .inset_0()
            .flex()
            .items_center()
            .justify_center()
            .bg(rgba(0x030910dd))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    cx.stop_propagation();
                    this.close_error_report(cx);
                }),
            )
            .child(animate_modal_card(
                div()
                    .flex()
                    .flex_col()
                    .w(px(780.0))
                    .h(px(590.0))
                    .rounded_xl()
                    .bg(theme.bg_panel)
                    .border_1()
                    .border_color(accent_color)
                    .shadow_lg()
                    .overflow_hidden()
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    // Dramatic XP x Severance Alert Header
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .px_5()
                            .py_3p5()
                            .bg(header_gradient)
                            .border_b_1()
                            .border_color(rgba(0xffffff26))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_3()
                                    .child(icon_img(
                                        if is_manual { "about" } else { "error" },
                                        32.0,
                                    ))
                                    .child(
                                        div()
                                            .flex()
                                            .flex_col()
                                            .gap_0p5()
                                            .child(
                                                div()
                                                    .flex()
                                                    .items_center()
                                                    .gap_2()
                                                    .child(
                                                        div()
                                                            .text_base()
                                                            .font_weight(FontWeight::BOLD)
                                                            .text_color(rgba(0xffffffff))
                                                            .child(heading_title),
                                                    )
                                                    .child(
                                                        div()
                                                            .px_2()
                                                            .py_0p5()
                                                            .rounded_sm()
                                                            .bg(rgba(0x00000044))
                                                            .border_1()
                                                            .border_color(rgba(0xffffff33))
                                                            .text_xs()
                                                            .font_weight(FontWeight::BOLD)
                                                            .text_color(rgba(0xf8fafcff))
                                                            .child(report.kind.badge_label()),
                                                    ),
                                            )
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .text_color(rgba(0xe2e8f0dd))
                                                    .child(heading_sub),
                                            ),
                                    ),
                            )
                            .child(
                                div()
                                    .id("err-x-close")
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .w(px(28.0))
                                    .h(px(28.0))
                                    .rounded_md()
                                    .cursor_pointer()
                                    .text_base()
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(rgba(0xffffffdd))
                                    .hover(|s| s.bg(rgba(0xffffff22)))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        cx.stop_propagation();
                                        this.close_error_report(cx);
                                    }))
                                    .child("×"),
                            ),
                    )
                    // Error Summary + System Environment Strip
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .px_5()
                            .py_3()
                            .gap_2p5()
                            .bg(theme.bg_app)
                            .border_b_1()
                            .border_color(theme.border)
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
                                            .gap_1p5()
                                            .child(
                                                div()
                                                    .px_2()
                                                    .py_0p5()
                                                    .rounded_sm()
                                                    .bg(theme.bg_panel)
                                                    .border_1()
                                                    .border_color(theme.border)
                                                    .text_xs()
                                                    .font_weight(FontWeight::BOLD)
                                                    .text_color(theme.accent_teal)
                                                    .child(report.id.clone()),
                                            )
                                            .child(
                                                div()
                                                    .px_2()
                                                    .py_0p5()
                                                    .rounded_sm()
                                                    .bg(theme.bg_panel)
                                                    .border_1()
                                                    .border_color(theme.border)
                                                    .text_xs()
                                                    .font_weight(FontWeight::SEMIBOLD)
                                                    .text_color(theme.text_primary)
                                                    .child(format!("Module: {}", report.component)),
                                            )
                                            .child(
                                                div()
                                                    .px_2()
                                                    .py_0p5()
                                                    .rounded_sm()
                                                    .bg(theme.bg_panel)
                                                    .border_1()
                                                    .border_color(theme.border)
                                                    .text_xs()
                                                    .text_color(theme.text_muted)
                                                    .child(format!(
                                                        "v{} • {} ({}) • {} CPUs",
                                                        report.system_info.app_version,
                                                        report.system_info.os,
                                                        report.system_info.arch,
                                                        report.system_info.cpu_cores
                                                    )),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(theme.text_muted)
                                            .child(report.occurred_at.clone()),
                                    ),
                            )
                            .child(
                                div()
                                    .w_full()
                                    .px_3p5()
                                    .py_2p5()
                                    .rounded_md()
                                    .bg(theme.bg_panel)
                                    .border_1()
                                    .border_color(if is_manual {
                                        theme.border
                                    } else {
                                        accent_color
                                    })
                                    .text_xs()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(if is_manual {
                                        theme.text_primary
                                    } else {
                                        theme.accent_red
                                    })
                                    .child(SharedString::from(display_error)),
                            ),
                    )
                    // Diagnostic Viewer Tabs + Scrollable Body
                    .child(tabs_bar)
                    .child(
                        div()
                            .flex_1()
                            .min_h_0()
                            .w_full()
                            .bg(theme.bg_app)
                            .overflow_hidden()
                            .child(log_viewer),
                    )
                    // Feedback Banner (e.g. "Copied to clipboard!" / "Saved bundle")
                    .when_some(app.error_modal_feedback.clone(), |el, fb| {
                        el.child(
                            div()
                                .px_5()
                                .py_1p5()
                                .bg(theme.accent_teal_soft)
                                .border_t_1()
                                .border_color(theme.border_accent)
                                .text_xs()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(theme.accent_teal)
                                .child(fb),
                        )
                    })
                    // Footer Controls: Open Log / Copy / Save Bundle  <-->  Dismiss / Open GitHub Issue
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .px_5()
                            .py_3()
                            .bg(theme.bg_panel)
                            .border_t_1()
                            .border_color(theme.border)
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .child(
                                        div()
                                            .id("err-open-log-btn")
                                            .flex()
                                            .items_center()
                                            .gap_1p5()
                                            .px_3()
                                            .py_1p5()
                                            .rounded_md()
                                            .cursor_pointer()
                                            .bg(theme.bg_card)
                                            .border_1()
                                            .border_color(theme.border)
                                            .text_xs()
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(theme.text_primary)
                                            .hover(|s| {
                                                s.bg(theme.bg_hover).border_color(theme.accent_teal)
                                            })
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                cx.stop_propagation();
                                                this.open_portable_log_file(cx);
                                            }))
                                            .child(icon_img("folder", 18.0))
                                            .child("Open Log"),
                                    )
                                    .child(
                                        div()
                                            .id("err-copy-md-btn")
                                            .flex()
                                            .items_center()
                                            .gap_1p5()
                                            .px_3()
                                            .py_1p5()
                                            .rounded_md()
                                            .cursor_pointer()
                                            .bg(theme.bg_card)
                                            .border_1()
                                            .border_color(theme.border)
                                            .text_xs()
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(theme.text_primary)
                                            .hover(|s| {
                                                s.bg(theme.bg_hover).border_color(theme.accent_teal)
                                            })
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                cx.stop_propagation();
                                                this.copy_active_error_report(cx);
                                            }))
                                            .child(icon_img("copy", 18.0))
                                            .child("Copy Report"),
                                    )
                                    .child(
                                        div()
                                            .id("err-save-bundle-btn")
                                            .flex()
                                            .items_center()
                                            .gap_1p5()
                                            .px_3()
                                            .py_1p5()
                                            .rounded_md()
                                            .cursor_pointer()
                                            .bg(theme.bg_card)
                                            .border_1()
                                            .border_color(theme.border)
                                            .text_xs()
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(theme.text_primary)
                                            .hover(|s| {
                                                s.bg(theme.bg_hover).border_color(theme.accent_teal)
                                            })
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                cx.stop_propagation();
                                                this.export_active_error_bundle(cx);
                                            }))
                                            .child(icon_img("export-manifest", 18.0))
                                            .child("Save .md"),
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .child(
                                        div()
                                            .id("err-dismiss-btn")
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
                                            .hover(|s| {
                                                s.bg(theme.bg_hover).text_color(theme.text_primary)
                                            })
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                cx.stop_propagation();
                                                this.close_error_report(cx);
                                            }))
                                            .child(icon_img("close", 20.0))
                                            .child("Dismiss"),
                                    )
                                    .child(
                                        div()
                                            .id("err-open-github-btn")
                                            .flex()
                                            .items_center()
                                            .gap_2()
                                            .px_5()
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
                                                cx.stop_propagation();
                                                this.submit_error_to_github(cx);
                                            }))
                                            .child(icon_img("globe", 22.0))
                                            .child("Report on GitHub →"),
                                    ),
                            ),
                    ),
                "error-report",
                app.modal_seq,
                app.closing_error_report,
            )),
        "error-report",
        app.modal_seq,
        app.closing_error_report,
    )
    .into_any_element()
}
