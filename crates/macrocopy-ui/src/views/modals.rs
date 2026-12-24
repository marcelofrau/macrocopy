//! Modal dialogs: Interactive Conflict Resolver, Post-Copy Countdown Banner,
//! and the flagship About Macrocopy dialog (with GPL-3.0 Legal Notice).

use crate::app::{MacrocopyApp, PendingConflict, PendingParallelPrompt, TreeRowKind};
use crate::assets::{branding_img, icon_img};
use crate::theme::Theme;
use crate::widgets::about_demo::{AboutEffectMode, render_about_marquee};
use crate::widgets::anim::{animate_modal_backdrop, animate_modal_card, animate_pulse_glow};

use gpui::{
    Animation, AnimationExt as _, AnyElement, Context, FontWeight, KeyDownEvent, MouseButton,
    MouseDownEvent, MouseMoveEvent, SharedString, bounce, div, ease_in_out, prelude::*, px, rgba,
    uniform_list,
};
use macrocopy_core::engine::ConflictDecision;
use macrocopy_core::job::{ConflictPolicy, HashAlgorithm, Language, PostCopyAction, ThemeMode};
use macrocopy_core::telemetry::format_bytes;
use std::path::Path;
use std::time::Duration;

pub fn render_post_action_banner(
    action: PostCopyAction,
    secs_left: u8,
    theme: Theme,
    cx: &mut Context<MacrocopyApp>,
) -> AnyElement {
    div()
        .flex()
        .items_center()
        .justify_between()
        .w_full()
        .px_4()
        .py_1p5()
        .bg(theme.accent_amber)
        .text_color(theme.bg_app)
        .text_xs()
        .font_weight(FontWeight::BOLD)
        .child(format!(
            "Transfer complete! Executing \"{}\" in {}s...",
            action.label(),
            secs_left
        ))
        .child(
            div()
                .id("cancel-post-action-btn")
                .px_3p5()
                .py_1p5()
                .rounded_md()
                .cursor_pointer()
                .bg(theme.bg_app)
                .text_color(theme.text_primary)
                .on_click(cx.listener(|this, _, _, cx| {
                    this.post_action_countdown = None;
                    this.status_banner = Some("Post-copy power action cancelled.".to_string());
                    cx.notify();
                }))
                .child("Cancel"),
        )
        .into_any_element()
}

pub fn render_conflict_modal(
    conflict: PendingConflict,
    theme: Theme,
    cx: &mut Context<MacrocopyApp>,
) -> AnyElement {
    let apply_all = conflict.apply_to_all;

    animate_modal_backdrop(
        div()
            .id("conflict-modal-backdrop")
            .occlude()
            .absolute()
            .inset_0()
            .flex()
            .items_center()
            .justify_center()
            .bg(rgba(0x040b12cc))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(animate_modal_card(
                div()
                    .flex()
                    .flex_col()
                    .w(px(520.0))
                    .rounded_lg()
                    .bg(theme.bg_panel)
                    .border_1()
                    .border_color(theme.accent_amber)
                    .shadow_lg()
                    .p_5()
                    .gap_4()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_3()
                            .child(icon_img("error", 28.0))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .child(
                                        div()
                                            .text_sm()
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(theme.text_primary)
                                            .child("File Already Exists at Destination"),
                                    )
                                    .child(div().text_xs().text_color(theme.text_muted).child(
                                        "Choose how Macrocopy should resolve this collision.",
                                    )),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_2()
                            .py_2()
                            .border_t_1()
                            .border_b_1()
                            .border_color(theme.border)
                            .text_xs()
                            .child(
                                div()
                                    .flex()
                                    .justify_between()
                                    .child(
                                        div()
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(theme.accent_teal)
                                            .child("SOURCE"),
                                    )
                                    .child(format_bytes(conflict.source_size)),
                            )
                            .child(
                                div()
                                    .text_color(theme.text_primary)
                                    .child(conflict.source.display().to_string()),
                            )
                            .child(
                                div()
                                    .pt_2()
                                    .flex()
                                    .justify_between()
                                    .child(
                                        div()
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(theme.accent_amber)
                                            .child("EXISTING TARGET"),
                                    )
                                    .child(format_bytes(conflict.dest_size)),
                            )
                            .child(
                                div()
                                    .text_color(theme.text_primary)
                                    .child(conflict.destination.display().to_string()),
                            ),
                    )
                    .child(
                        div()
                            .id("conflict-apply-all")
                            .flex()
                            .items_center()
                            .gap_2()
                            .cursor_pointer()
                            .on_click(cx.listener(|this, _, _, cx| {
                                if let Some(c) = &mut this.pending_conflict {
                                    c.apply_to_all = !c.apply_to_all;
                                    cx.notify();
                                }
                            }))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .w(px(14.0))
                                    .h(px(14.0))
                                    .rounded_sm()
                                    .bg(if apply_all {
                                        theme.accent_teal
                                    } else {
                                        theme.bg_app
                                    })
                                    .border_1()
                                    .border_color(theme.border_accent)
                                    .text_xs()
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(theme.bg_app)
                                    .child(if apply_all { "x" } else { "" }),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(theme.text_secondary)
                                    .child("Apply to all remaining conflicts"),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_end()
                            .gap_2p5()
                            .child(
                                div()
                                    .id("conflict-skip-btn")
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
                                    .hover(|s| s.bg(theme.bg_hover))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.resolve_active_conflict(ConflictDecision::Skip, cx);
                                    }))
                                    .child(icon_img("skip", 24.0))
                                    .child("Skip"),
                            )
                            .child(
                                div()
                                    .id("conflict-rename-btn")
                                    .flex()
                                    .items_center()
                                    .gap_1p5()
                                    .px_4()
                                    .py_2()
                                    .rounded_md()
                                    .cursor_pointer()
                                    .bg(theme.grad_blue())
                                    .border_1()
                                    .border_color(theme.accent_blue)
                                    .shadow_sm()
                                    .text_sm()
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(theme.bg_app)
                                    .hover(|s| s.opacity(0.92))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.resolve_active_conflict(ConflictDecision::Rename, cx);
                                    }))
                                    .child(icon_img("rename", 24.0))
                                    .child("Auto-Rename"),
                            )
                            .child(
                                div()
                                    .id("conflict-overwrite-btn")
                                    .flex()
                                    .items_center()
                                    .gap_1p5()
                                    .px_5()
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
                                        this.resolve_active_conflict(
                                            ConflictDecision::Overwrite,
                                            cx,
                                        );
                                    }))
                                    .child(icon_img("overwrite", 24.0))
                                    .child("Overwrite"),
                            ),
                    ),
                "conflict",
                conflict.item_id,
                false,
            )),
        "conflict",
        conflict.item_id,
        false,
    )
    .into_any_element()
}

pub fn render_parallel_prompt_modal(
    prompt: PendingParallelPrompt,
    seq: u64,
    theme: Theme,
    cx: &mut Context<MacrocopyApp>,
) -> AnyElement {
    animate_modal_backdrop(
        div()
            .id("parallel-prompt-backdrop")
            .occlude()
            .absolute()
            .inset_0()
            .flex()
            .items_center()
            .justify_center()
            .bg(rgba(0x040b12d4))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(animate_modal_card(
                div()
                    .flex()
                    .flex_col()
                    .w(px(540.0))
                    .rounded_xl()
                    .bg(theme.bg_panel)
                    .border_1()
                    .border_color(theme.accent_amber)
                    .shadow_lg()
                    .p_5()
                    .gap_4()
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_3()
                            .child(icon_img("error", 32.0))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap_0p5()
                                    .child(
                                        div()
                                            .text_sm()
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(theme.text_primary)
                                            .child("Different Target Drive Detected"),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(theme.accent_amber)
                                            .child("Parallel execution is NOT recommended"),
                                    ),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_2()
                            .p_3()
                            .rounded_md()
                            .bg(theme.bg_app)
                            .border_1()
                            .border_color(theme.border)
                            .text_xs()
                            .text_color(theme.text_secondary)
                            .child(SharedString::from(format!(
                                "A transfer is already running on drive {}, while \"{}\" targets a different drive ({}).",
                                prompt.active_drive, prompt.job_label, prompt.target_drive
                            )))
                            .child(
                                "Running two queues in parallel can increase CPU, bus, and source-disk contention. Enqueueing sequentially is safer and recommended.",
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_end()
                            .gap_2()
                            .child(
                                div()
                                    .id("parallel-cancel-btn")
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
                                        this.pending_parallel_prompt = None;
                                        cx.notify();
                                    }))
                                    .child(icon_img("close", 20.0))
                                    .child("Cancel"),
                            )
                            .child(
                                div()
                                    .id("parallel-run-anyway-btn")
                                    .flex()
                                    .items_center()
                                    .gap_1p5()
                                    .px_4()
                                    .py_2()
                                    .rounded_md()
                                    .cursor_pointer()
                                    .bg(theme.bg_card)
                                    .border_1()
                                    .border_color(theme.accent_amber)
                                    .text_sm()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(theme.accent_amber)
                                    .hover(|s| s.bg(theme.bg_hover))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        cx.stop_propagation();
                                        this.resolve_parallel_prompt(true, cx);
                                    }))
                                    .child(icon_img("play", 20.0))
                                    .child("Run in Parallel"),
                            )
                            .child(
                                div()
                                    .id("parallel-enqueue-rec-btn")
                                    .flex()
                                    .items_center()
                                    .gap_1p5()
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
                                        this.resolve_parallel_prompt(false, cx);
                                    }))
                                    .child(icon_img("done", 22.0))
                                    .child("Enqueue (Recommended)"),
                            ),
                    ),
                "parallel-prompt",
                seq,
                false,
            )),
        "parallel-prompt",
        seq,
        false,
    )
    .into_any_element()
}

pub fn render_target_picker_modal(
    app: &MacrocopyApp,
    cx: &mut Context<MacrocopyApp>,
) -> AnyElement {
    let theme = app.theme();
    let tr = app.tr();
    let draft = app.target_picker_input.trim().trim_matches('"');
    let (hint_text, hint_color) = if let Some(err) = &app.target_picker_error {
        (err.clone(), theme.accent_red)
    } else if draft.is_empty() {
        (
            "Type a path, paste (Ctrl+V), or pick a folder below.".to_string(),
            theme.text_muted,
        )
    } else {
        let p = Path::new(draft);
        if p.is_dir() {
            ("Existing folder — ready".to_string(), theme.accent_green)
        } else if p.is_file() {
            (
                "Points to a file — please specify a folder".to_string(),
                theme.accent_red,
            )
        } else {
            (
                "Folder does not exist yet — Macrocopy will create it on confirm".to_string(),
                theme.accent_amber,
            )
        }
    };

    let tree_count = app.tree_rows.len();
    let popup_tree = uniform_list(
        "target-picker-tree",
        tree_count,
        cx.processor(|this, range: std::ops::Range<usize>, _window, cx| {
            let theme = this.theme();
            let draft_path = Path::new(this.target_picker_input.trim().trim_matches('"'));
            let mut rows = Vec::with_capacity(range.len());

            for ix in range {
                let Some(node) = this.tree_rows.get(ix) else {
                    continue;
                };
                match &node.kind {
                    TreeRowKind::SectionHeader(title) => {
                        rows.push(
                            div()
                                .id(("tp-sec", ix))
                                .flex()
                                .items_center()
                                .w_full()
                                .h(px(22.0))
                                .px_3()
                                .text_xs()
                                .font_weight(FontWeight::BOLD)
                                .text_color(theme.text_muted)
                                .child(title.clone()),
                        );
                    }
                    TreeRowKind::Folder {
                        path,
                        label,
                        depth,
                        expanded,
                        icon_key,
                        meta_hint,
                    } => {
                        let selected = draft_path == path.as_path();
                        let toggle_path = path.clone();
                        let pick_path = path.clone();
                        let indent = 10.0 + (*depth as f32) * 14.0;

                        rows.push(
                            div()
                                .id(("tp-row", ix))
                                .flex()
                                .items_center()
                                .justify_between()
                                .w_full()
                                .h(px(26.0))
                                .pl(px(indent))
                                .pr_3()
                                .gap_1p5()
                                .bg(if selected {
                                    theme.bg_selected
                                } else {
                                    theme.bg_app
                                })
                                .hover(|s| s.bg(theme.bg_hover))
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap_1p5()
                                        .flex_1()
                                        .min_w_0()
                                        .child(
                                            div()
                                                .id(("tp-exp", ix))
                                                .flex()
                                                .items_center()
                                                .justify_center()
                                                .w(px(16.0))
                                                .h(px(18.0))
                                                .rounded_sm()
                                                .cursor_pointer()
                                                .text_xs()
                                                .text_color(theme.text_muted)
                                                .hover(|s| s.bg(theme.bg_elevated))
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    this.toggle_tree_expand(
                                                        toggle_path.clone(),
                                                        cx,
                                                    );
                                                }))
                                                .child(if *expanded { "▾" } else { "▸" }),
                                        )
                                        .child(icon_img(icon_key, 15.0))
                                        .child(
                                            div()
                                                .id(("tp-pick", ix))
                                                .flex_1()
                                                .min_w_0()
                                                .overflow_hidden()
                                                .whitespace_nowrap()
                                                .cursor_pointer()
                                                .text_xs()
                                                .font_weight(if selected {
                                                    FontWeight::BOLD
                                                } else {
                                                    FontWeight::NORMAL
                                                })
                                                .text_color(if selected {
                                                    theme.accent_teal
                                                } else {
                                                    theme.text_primary
                                                })
                                                .on_click(cx.listener(
                                                    move |this, _, window, cx| {
                                                        this.target_picker_input =
                                                            pick_path.display().to_string();
                                                        this.target_picker_error = None;
                                                        window.focus(&this.target_picker_focus, cx);
                                                        cx.notify();
                                                    },
                                                ))
                                                .child(label.clone()),
                                        ),
                                )
                                .when_some(meta_hint.clone(), |el, hint| {
                                    el.child(
                                        div().text_xs().text_color(theme.text_muted).child(hint),
                                    )
                                }),
                        );
                    }
                }
            }
            rows
        }),
    )
    .size_full();

    animate_modal_backdrop(
        div()
            .id("target-picker-backdrop")
            .occlude()
            .absolute()
            .inset_0()
            .flex()
            .items_center()
            .justify_center()
            .bg(rgba(0x040b12cc))
            .track_focus(&app.target_picker_focus)
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                this.handle_target_picker_key(event, window, cx);
            }))
            .child(animate_modal_card(
                div()
                    .flex()
                    .flex_col()
                    .w(px(620.0))
                    .h(px(520.0))
                    .rounded_xl()
                    .bg(theme.bg_panel)
                    .border_1()
                    .border_color(theme.border_accent)
                    .shadow_lg()
                    .overflow_hidden()
                .child(
                    // Header
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .px_4()
                        .py_3()
                        .border_b_1()
                        .border_color(theme.border)
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_2()
                                .child(icon_img("bin", 20.0))
                                .child(
                                    div()
                                        .text_sm()
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(theme.text_primary)
                                        .child(tr.choose_target_title()),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_2p5()
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(theme.text_muted)
                                        .child("Type path • Ctrl+V Paste • Enter Confirm • Esc Close"),
                                )
                                .child(
                                    div()
                                        .id("tp-reload-vols-btn")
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
                                        .child(tr.reload()),
                                ),
                        ),
                )
                .child(
                    // Editable Path Input Bar
                    div()
                        .flex()
                        .flex_col()
                        .px_4()
                        .py_3()
                        .gap_1p5()
                        .border_b_1()
                        .border_color(theme.border)
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_2()
                                .child(
                                    div()
                                        .id("target-path-input-box")
                                        .flex()
                                        .flex_1()
                                        .items_center()
                                        .h(px(34.0))
                                        .px_2p5()
                                        .rounded_md()
                                        .bg(theme.bg_app)
                                        .border_1()
                                        .border_color(theme.accent_teal)
                                        .overflow_hidden()
                                        .cursor_text()
                                        .on_click(cx.listener(|this, _, window, cx| {
                                            window.focus(&this.target_picker_focus, cx);
                                        }))
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(if app.target_picker_input.is_empty() {
                                                    theme.text_muted
                                                } else {
                                                    theme.text_primary
                                                })
                                                .whitespace_nowrap()
                                                .child(if app.target_picker_input.is_empty() {
                                                    "Type or paste destination path (e.g. D:\\Backups\\Photos)".to_string()
                                                } else {
                                                    app.target_picker_input.clone()
                                                }),
                                        )
                                        .child(
                                            div()
                                                .w(px(2.0))
                                                .h(px(14.0))
                                                .ml_0p5()
                                                .bg(theme.accent_teal)
                                                .with_animation(
                                                    "input-caret-blink",
                                                    Animation::new(Duration::from_millis(650))
                                                        .repeat()
                                                        .with_easing(bounce(ease_in_out)),
                                                    |el, d| el.opacity(d),
                                                ),
                                        ),
                                )
                                .child(
                                    div()
                                        .id("tp-paste-btn")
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
                                        .text_xs()
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(theme.text_secondary)
                                        .hover(|s| {
                                            s.bg(theme.bg_hover).text_color(theme.text_primary)
                                        })
                                        .on_click(cx.listener(|this, _, window, cx| {
                                            if let Some(clip) = cx
                                                .read_from_clipboard()
                                                .and_then(|item| item.text())
                                            {
                                                this.target_picker_input =
                                                    clip.trim().replace(['\r', '\n'], "");
                                                this.target_picker_error = None;
                                                window.focus(&this.target_picker_focus, cx);
                                                cx.notify();
                                            }
                                        }))
                                        .child(icon_img("paste", 20.0))
                                        .child(tr.paste()),
                                )
                                .child(
                                    div()
                                        .id("tp-clear-btn")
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
                                        .text_color(theme.text_muted)
                                        .hover(|s| {
                                            s.bg(theme.bg_hover).text_color(theme.text_primary)
                                        })
                                        .on_click(cx.listener(|this, _, window, cx| {
                                            this.target_picker_input.clear();
                                            this.target_picker_error = None;
                                            window.focus(&this.target_picker_focus, cx);
                                            cx.notify();
                                        }))
                                        .child(icon_img("clear", 20.0))
                                        .child(tr.clear()),
                                ),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(hint_color)
                                .child(hint_text),
                        ),
                )
                .when(!app.config.recent_destinations.is_empty(), |el| {
                    el.child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .gap_1()
                            .px_4()
                            .py_2()
                            .border_b_1()
                            .border_color(theme.border)
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(theme.text_muted)
                                    .mr_1()
                                    .child("Recent:"),
                            )
                            .children(
                                app.config
                                    .recent_destinations
                                    .iter()
                                    .take(4)
                                    .enumerate()
                                    .map(|(i, p)| {
                                        let p_str = p.display().to_string();
                                        let short = p
                                            .file_name()
                                            .map(|n| n.to_string_lossy().into_owned())
                                            .filter(|s| !s.is_empty())
                                            .unwrap_or_else(|| p_str.clone());
                                        div()
                                            .id(("tp-recent", i))
                                            .px_2p5()
                                            .py_1()
                                            .rounded_md()
                                            .cursor_pointer()
                                            .bg(theme.bg_card)
                                            .border_1()
                                            .border_color(theme.border)
                                            .text_xs()
                                            .text_color(theme.text_secondary)
                                            .hover(|s| {
                                                s.bg(theme.bg_hover)
                                                    .text_color(theme.text_primary)
                                            })
                                            .on_click(cx.listener(move |this, _, window, cx| {
                                                this.target_picker_input = p_str.clone();
                                                this.target_picker_error = None;
                                                window.focus(&this.target_picker_focus, cx);
                                                cx.notify();
                                            }))
                                            .child(short)
                                    }),
                            ),
                    )
                })
                .child(
                    // Folder TreeView inside popup
                    div()
                        .flex_1()
                        .min_h_0()
                        .w_full()
                        .bg(theme.bg_app)
                        .overflow_hidden()
                        .child(popup_tree),
                )
                .when(app.creating_new_folder, |el| {
                    el.child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .px_4()
                            .py_2()
                            .bg(theme.bg_elevated)
                            .border_t_1()
                            .border_color(theme.border_accent)
                            .child(icon_img("papirus:folder", 16.0))
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(theme.text_secondary)
                                    .child("New folder:"),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_1()
                                    .items_center()
                                    .h(px(26.0))
                                    .px_2()
                                    .rounded_sm()
                                    .bg(theme.bg_app)
                                    .border_1()
                                    .border_color(theme.accent_teal)
                                    .text_xs()
                                    .text_color(theme.text_primary)
                                    .child(if app.new_folder_name.is_empty() {
                                        "Type folder name and press Enter...".to_string()
                                    } else {
                                        app.new_folder_name.clone()
                                    }),
                            )
                            .child(
                                div()
                                    .id("tp-create-folder-ok")
                                    .px_3p5()
                                    .py_1p5()
                                    .rounded_md()
                                    .cursor_pointer()
                                    .bg(theme.accent_green)
                                    .text_xs()
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(theme.bg_app)
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.confirm_new_folder(window, cx);
                                    }))
                                    .child("Create"),
                            )
                            .child(
                                div()
                                    .id("tp-create-folder-cancel")
                                    .px_3()
                                    .py_1p5()
                                    .rounded_md()
                                    .cursor_pointer()
                                    .text_xs()
                                    .text_color(theme.text_muted)
                                    .hover(|s| s.bg(theme.bg_hover).text_color(theme.text_primary))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.creating_new_folder = false;
                                        this.new_folder_name.clear();
                                        cx.notify();
                                    }))
                                    .child("Cancel"),
                            ),
                    )
                })
                .child(
                    // Footer buttons
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .px_4()
                        .py_3()
                        .border_t_1()
                        .border_color(theme.border)
                        .child(
                            div()
                                .id("tp-new-folder-btn")
                                .flex()
                                .items_center()
                                .gap_2()
                                .px_3p5()
                                .py_2()
                                .rounded_md()
                                .cursor_pointer()
                                .bg(theme.bg_card)
                                .border_1()
                                .border_color(theme.border)
                                .text_sm()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(theme.text_primary)
                                .hover(|s| s.bg(theme.bg_hover).border_color(theme.accent_teal))
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.start_new_folder_prompt(window, cx);
                                }))
                                .child(icon_img("new-folder", 24.0))
                                .child(tr.new_folder_btn().trim_start_matches("+ ")),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_2()
                                .child(
                                    div()
                                        .id("tp-cancel-btn")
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
                                        .text_color(theme.text_secondary)
                                        .hover(|s| {
                                            s.bg(theme.bg_hover).text_color(theme.text_primary)
                                        })
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.close_target_picker(cx);
                                        }))
                                        .child(icon_img("close", 22.0))
                                        .child(tr.cancel()),
                                )
                                .child(
                                    div()
                                        .id("tp-confirm-btn")
                                        .flex()
                                        .items_center()
                                        .gap_1p5()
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
                                            this.confirm_target_picker(cx);
                                        }))
                                        .child(icon_img("target", 24.0))
                                        .child(tr.set_target_btn()),
                                ),
                        ),
                ),
                "target-picker",
                app.modal_seq,
                app.closing_target_picker,
            )),
        "target-picker",
        app.modal_seq,
        app.closing_target_picker,
    )
    .into_any_element()
}

pub fn render_global_settings_modal(
    app: &MacrocopyApp,
    cx: &mut Context<MacrocopyApp>,
) -> AnyElement {
    let theme = app.theme();
    let tr = app.tr();
    let buffer_choices: [(&str, usize); 4] = [
        ("1 MiB", 1024 * 1024),
        ("4 MiB", 4 * 1024 * 1024),
        ("8 MiB", 8 * 1024 * 1024),
        ("16 MiB", 16 * 1024 * 1024),
    ];

    let setting_row = |label: &'static str, body: AnyElement| {
        div()
            .flex()
            .items_start()
            .w_full()
            .py_2p5()
            .border_b_1()
            .border_color(theme.border)
            .gap_3()
            .child(
                div()
                    .w(px(160.0))
                    .flex_shrink_0()
                    .text_xs()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(theme.text_secondary)
                    .child(label),
            )
            .child(div().flex_1().child(body))
    };

    animate_modal_backdrop(
        div()
            .id("global-settings-backdrop")
            .occlude()
            .absolute()
            .inset_0()
            .flex()
            .items_center()
            .justify_center()
            .bg(rgba(0x040b12d4))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    cx.stop_propagation();
                    this.close_global_settings(cx);
                }),
            )
            .child(animate_modal_card(
                div()
                    .flex()
                    .flex_col()
                    .w(px(640.0))
                    .rounded_xl()
                    .bg(theme.bg_panel)
                    .border_1()
                    .border_color(theme.border_accent)
                    .shadow_lg()
                    .overflow_hidden()
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .px_5()
                            .py_3p5()
                            .border_b_1()
                            .border_color(theme.border)
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2p5()
                                    .child(icon_img("settings", 22.0))
                                    .child(
                                        div()
                                            .flex()
                                            .flex_col()
                                            .child(
                                                div()
                                                    .text_sm()
                                                    .font_weight(FontWeight::BOLD)
                                                    .text_color(theme.text_primary)
                                                    .child(tr.settings_title()),
                                            )
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .text_color(theme.text_muted)
                                                    .child(tr.settings_subtitle()),
                                            ),
                                    ),
                            )
                            .child(
                                div()
                                    .id("close-global-settings-x")
                                    .px_3p5()
                                    .py_1p5()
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
                                        cx.stop_propagation();
                                        this.close_global_settings(cx);
                                    }))
                                    .child(tr.close()),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .px_5()
                            .py_2()
                            .child(setting_row(
                                tr.language_label(),
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_1p5()
                                    .child(icon_img("globe", 22.0))
                                    .children(Language::all().iter().enumerate().map(
                                        |(i, &lang)| {
                                            let active = app.language == lang;
                                            div()
                                                .id(("gs-lang", i))
                                                .px_3p5()
                                                .py_1p5()
                                                .rounded_md()
                                                .cursor_pointer()
                                                .bg(if active {
                                                    theme.accent_teal_soft
                                                } else {
                                                    theme.bg_card
                                                })
                                                .border_1()
                                                .border_color(if active {
                                                    theme.accent_teal
                                                } else {
                                                    theme.border
                                                })
                                                .text_xs()
                                                .font_weight(if active {
                                                    FontWeight::BOLD
                                                } else {
                                                    FontWeight::NORMAL
                                                })
                                                .text_color(if active {
                                                    theme.accent_teal
                                                } else {
                                                    theme.text_primary
                                                })
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    this.set_language(lang, cx);
                                                }))
                                                .child(lang.label())
                                        },
                                    ))
                                    .into_any_element(),
                            ))
                            .child(setting_row(
                                tr.theme_label(),
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_1p5()
                                    .child(icon_img("palette", 22.0))
                                    .children(
                                        [
                                            ThemeMode::LumonDark,
                                            ThemeMode::XpDaylight,
                                            ThemeMode::MdrTerminal,
                                        ]
                                        .into_iter()
                                        .enumerate()
                                        .map(
                                            |(i, mode)| {
                                                let active = app.theme_mode == mode;
                                                div()
                                                    .id(("gs-theme", i))
                                                    .px_3p5()
                                                    .py_1p5()
                                                    .rounded_md()
                                                    .cursor_pointer()
                                                    .bg(if active {
                                                        theme.accent_teal_soft
                                                    } else {
                                                        theme.bg_card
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
                                                        this.theme_mode = mode;
                                                        this.persist_config();
                                                        cx.notify();
                                                    }))
                                                    .child(mode.label())
                                            },
                                        ),
                                    )
                                    .into_any_element(),
                            ))
                            .child(setting_row(
                                tr.explorer_label(),
                                div()
                                    .id("gs-hidden-toggle")
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .cursor_pointer()
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.show_hidden = !this.show_hidden;
                                        this.refresh_browser();
                                        this.persist_config();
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
                                            .bg(if app.show_hidden {
                                                theme.accent_teal
                                            } else {
                                                theme.bg_app
                                            })
                                            .border_1()
                                            .border_color(theme.border_accent)
                                            .text_xs()
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(theme.bg_app)
                                            .child(if app.show_hidden { "x" } else { "" }),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(theme.text_primary)
                                            .child(tr.show_hidden_desc()),
                                    )
                                    .into_any_element(),
                            ))
                            .child(setting_row(
                                tr.defaults_label(),
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap_2()
                                    .child(div().flex().flex_wrap().gap_1().children(
                                        HashAlgorithm::all().iter().enumerate().map(
                                            |(i, &algo)| {
                                                let active =
                                                    app.config.default_options.hash_algorithm
                                                        == algo;
                                                div()
                                                    .id(("gs-hash", i))
                                                    .px_3()
                                                    .py_1p5()
                                                    .rounded_md()
                                                    .cursor_pointer()
                                                    .bg(if active {
                                                        theme.accent_teal_soft
                                                    } else {
                                                        theme.bg_card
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
                                                        this.config
                                                            .default_options
                                                            .hash_algorithm = algo;
                                                        this.persist_config();
                                                        cx.notify();
                                                    }))
                                                    .child(algo.short_label())
                                            },
                                        ),
                                    ))
                                    .child(div().flex().flex_wrap().gap_1().children(
                                        ConflictPolicy::all().iter().enumerate().map(
                                            |(i, &pol)| {
                                                let active =
                                                    app.config.default_options.conflict_policy
                                                        == pol;
                                                div()
                                                    .id(("gs-conf", i))
                                                    .px_3()
                                                    .py_1p5()
                                                    .rounded_md()
                                                    .cursor_pointer()
                                                    .bg(if active {
                                                        theme.accent_teal_soft
                                                    } else {
                                                        theme.bg_card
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
                                                        this.config
                                                            .default_options
                                                            .conflict_policy = pol;
                                                        this.persist_config();
                                                        cx.notify();
                                                    }))
                                                    .child(tr.conflict_label(pol))
                                            },
                                        ),
                                    ))
                                    .into_any_element(),
                            ))
                            .child(setting_row(
                                tr.buffer_label(),
                                div()
                                    .flex()
                                    .gap_1p5()
                                    .children(buffer_choices.iter().enumerate().map(
                                        |(i, &(label, bytes))| {
                                            let active =
                                                app.config.default_options.buffer_size == bytes;
                                            div()
                                                .id(("gs-buf", i))
                                                .px_3()
                                                .py_1p5()
                                                .rounded_md()
                                                .cursor_pointer()
                                                .bg(if active {
                                                    theme.accent_teal_soft
                                                } else {
                                                    theme.bg_card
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
                                                    this.config.default_options.buffer_size = bytes;
                                                    this.options.buffer_size = bytes;
                                                    this.persist_config();
                                                    cx.notify();
                                                }))
                                                .child(label)
                                        },
                                    ))
                                    .into_any_element(),
                            ))
                            .child(setting_row(
                                tr.safety_label(),
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap_1p5()
                                    .child(
                                        div()
                                            .id("gs-part-toggle")
                                            .flex()
                                            .items_center()
                                            .gap_2()
                                            .cursor_pointer()
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                let next =
                                                    !this.config.default_options.use_temp_part_file;
                                                this.config.default_options.use_temp_part_file =
                                                    next;
                                                this.options.use_temp_part_file = next;
                                                this.persist_config();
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
                                                    .bg(
                                                        if app
                                                            .config
                                                            .default_options
                                                            .use_temp_part_file
                                                        {
                                                            theme.accent_teal
                                                        } else {
                                                            theme.bg_app
                                                        },
                                                    )
                                                    .border_1()
                                                    .border_color(theme.border_accent)
                                                    .text_xs()
                                                    .font_weight(FontWeight::BOLD)
                                                    .text_color(theme.bg_app)
                                                    .child(
                                                        if app
                                                            .config
                                                            .default_options
                                                            .use_temp_part_file
                                                        {
                                                            "x"
                                                        } else {
                                                            ""
                                                        },
                                                    ),
                                            )
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .text_color(theme.text_primary)
                                                    .child(tr.atomic_part_desc()),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .id("gs-mtime-toggle")
                                            .flex()
                                            .items_center()
                                            .gap_2()
                                            .cursor_pointer()
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                let next = !this
                                                    .config
                                                    .default_options
                                                    .preserve_timestamps;
                                                this.config.default_options.preserve_timestamps =
                                                    next;
                                                this.options.preserve_timestamps = next;
                                                this.persist_config();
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
                                                    .bg(
                                                        if app
                                                            .config
                                                            .default_options
                                                            .preserve_timestamps
                                                        {
                                                            theme.accent_teal
                                                        } else {
                                                            theme.bg_app
                                                        },
                                                    )
                                                    .border_1()
                                                    .border_color(theme.border_accent)
                                                    .text_xs()
                                                    .font_weight(FontWeight::BOLD)
                                                    .text_color(theme.bg_app)
                                                    .child(
                                                        if app
                                                            .config
                                                            .default_options
                                                            .preserve_timestamps
                                                        {
                                                            "x"
                                                        } else {
                                                            ""
                                                        },
                                                    ),
                                            )
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .text_color(theme.text_primary)
                                                    .child(tr.preserve_mtime_desc()),
                                            ),
                                    )
                                    .into_any_element(),
                            ))
                            .child(setting_row(
                                "History & Reset",
                                div()
                                    .flex()
                                    .flex_wrap()
                                    .items_center()
                                    .gap_2()
                                    .child(
                                        div()
                                            .id("gs-clear-processed-btn")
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
                                                this.clear_processed_jobs(cx);
                                            }))
                                            .child(icon_img("clear", 20.0))
                                            .child("Clear Processed Queues"),
                                    )
                                    .when(!app.reset_armed, |el| {
                                        el.child(
                                            div()
                                                .id("gs-arm-reset-btn")
                                                .flex()
                                                .items_center()
                                                .gap_1p5()
                                                .px_3()
                                                .py_1p5()
                                                .rounded_md()
                                                .cursor_pointer()
                                                .bg(theme.bg_card)
                                                .border_1()
                                                .border_color(theme.accent_red)
                                                .text_xs()
                                                .font_weight(FontWeight::BOLD)
                                                .text_color(theme.accent_red)
                                                .hover(|s| s.bg(theme.bg_hover))
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    cx.stop_propagation();
                                                    this.reset_armed = true;
                                                    cx.notify();
                                                }))
                                                .child(icon_img("fast-delete", 20.0))
                                                .child("Reset Application..."),
                                        )
                                    })
                                    .when(app.reset_armed, |el| {
                                        el.child(
                                            div()
                                                .id("gs-cancel-reset-btn")
                                                .px_2p5()
                                                .py_1p5()
                                                .rounded_md()
                                                .cursor_pointer()
                                                .bg(theme.bg_card)
                                                .border_1()
                                                .border_color(theme.border)
                                                .text_xs()
                                                .text_color(theme.text_secondary)
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    cx.stop_propagation();
                                                    this.reset_armed = false;
                                                    cx.notify();
                                                }))
                                                .child("Cancel"),
                                        )
                                        .child(
                                            animate_pulse_glow(
                                                div()
                                                    .id("gs-confirm-reset-btn")
                                                    .flex()
                                                    .items_center()
                                                    .gap_1p5()
                                                    .px_3()
                                                    .py_1p5()
                                                    .rounded_md()
                                                    .cursor_pointer()
                                                    .bg(theme.grad_red())
                                                    .border_1()
                                                    .border_color(theme.accent_red)
                                                    .text_xs()
                                                    .font_weight(FontWeight::BOLD)
                                                    .text_color(theme.titlebar_text)
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        cx.stop_propagation();
                                                        this.reset_application(cx);
                                                    }))
                                                    .child(icon_img("fast-delete", 20.0))
                                                    .child("Delete Config & History"),
                                                "gs-reset-pulse",
                                                850,
                                                0.78,
                                            ),
                                        )
                                    })
                                    .into_any_element(),
                            )),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .px_5()
                            .py_3()
                            .bg(theme.bg_app)
                            .border_t_1()
                            .border_color(theme.border)
                            .child(div().text_xs().text_color(theme.text_muted).child(
                                SharedString::from(format!(
                                    "Portable: {}",
                                    app.config_path.display()
                                )),
                            ))
                            .child(
                                div()
                                    .id("close-global-settings-btn")
                                    .flex()
                                    .items_center()
                                    .gap_1p5()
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
                                        this.close_global_settings(cx);
                                    }))
                                    .child(icon_img("done", 22.0))
                                    .child(tr.close()),
                            ),
                    ),
                "global-settings",
                app.modal_seq,
                app.closing_global_settings,
            )),
        "global-settings",
        app.modal_seq,
        app.closing_global_settings,
    )
    .into_any_element()
}

pub fn render_about_modal(app: &MacrocopyApp, cx: &mut Context<MacrocopyApp>) -> AnyElement {
    let theme = app.theme();
    let tr = app.tr();
    let current_mode = app.about_demo.mode;
    let is_paused = app.about_demo.paused;

    animate_modal_backdrop(
        div()
            .id("about-modal-backdrop")
            .occlude()
            .absolute()
            .inset_0()
            .flex()
            .items_center()
            .justify_center()
            .bg(rgba(0x040b12dc))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    cx.stop_propagation();
                    this.close_about(cx);
                }),
            )
            .child(animate_modal_card(
                div()
                    .flex()
                    .flex_col()
                    .w(px(670.0))
                    .rounded_xl()
                    .bg(theme.bg_panel)
                    .border_1()
                    .border_color(theme.border_accent)
                    .shadow_lg()
                    .overflow_hidden()
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                // Interactive ZSNES Water Ripple / Snow / Lumon MDR Hero Stage
                .child(
                    div()
                        .id("about-ripple-stage")
                        .relative()
                        .w_full()
                        .h(px(252.0))
                        .bg(theme.bg_app)
                        .overflow_hidden()
                        .cursor_pointer()
                        .on_mouse_move(cx.listener(|this, ev: &MouseMoveEvent, _, cx| {
                            this.about_demo.handle_pointer(ev.position, false);
                            cx.notify();
                        }))
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, ev: &MouseDownEvent, _, cx| {
                                this.about_demo.handle_pointer(ev.position, true);
                                cx.notify();
                            }),
                        )
                        // Base artwork: Severance Lumon MDR CRT showcase
                        .child(branding_img("social-preview.png").w_full().h_full())
                        // Real-time GPU effect overlay (ZSNES Water Ripple / Snow / Lumon MDR)
                        .child(
                            div()
                                .absolute()
                                .inset_0()
                                .child(app.about_demo.render_overlay_canvas()),
                        )
                        // Top-right retro effect switcher toolbar (just like ZSNES GUI Effects!)
                        .child(
                            div()
                                .absolute()
                                .top_2p5()
                                .right_2p5()
                                .flex()
                                .items_center()
                                .gap_1()
                                .px_2()
                                .py_1()
                                .rounded_md()
                                .bg(rgba(0x040f17cc))
                                .border_1()
                                .border_color(rgba(0x2dd4bf55))
                                .children(AboutEffectMode::all().iter().enumerate().map(
                                    |(i, &mode)| {
                                        let active = current_mode == mode;
                                        div()
                                            .id(("about-fx", i))
                                            .px_2p5()
                                            .py_1()
                                            .rounded_sm()
                                            .cursor_pointer()
                                            .bg(if active {
                                                theme.accent_teal
                                            } else {
                                                rgba(0x00000000)
                                            })
                                            .text_xs()
                                            .font_weight(if active {
                                                FontWeight::BOLD
                                            } else {
                                                FontWeight::MEDIUM
                                            })
                                            .text_color(if active {
                                                rgba(0x041018ff)
                                            } else {
                                                rgba(0xd4f4f8ee)
                                            })
                                            .hover(|s| {
                                                s.bg(if active {
                                                    theme.accent_teal
                                                } else {
                                                    rgba(0xffffff22)
                                                })
                                            })
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.about_demo.mode = mode;
                                                if mode == AboutEffectMode::Water {
                                                    this.about_demo.splash_uv(0.50, 0.50, 5.2, 3);
                                                }
                                                cx.notify();
                                            }))
                                            .child(mode.label())
                                    },
                                ))
                                .child(
                                    div()
                                        .id("about-fx-splash")
                                        .px_2()
                                        .py_1()
                                        .rounded_sm()
                                        .cursor_pointer()
                                        .bg(rgba(0xffffff1a))
                                        .text_xs()
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(rgba(0x7ef9eaff))
                                        .hover(|s| s.bg(rgba(0xffffff30)))
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.about_demo.mode = AboutEffectMode::Water;
                                            this.about_demo.splash_uv(0.32, 0.45, 5.5, 3);
                                            this.about_demo.splash_uv(0.68, 0.55, 5.5, 3);
                                            cx.notify();
                                        }))
                                        .child("Splash!"),
                                )
                                .child(
                                    div()
                                        .id("about-fx-pause")
                                        .px_2()
                                        .py_1()
                                        .rounded_sm()
                                        .cursor_pointer()
                                        .text_xs()
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(rgba(0xd4f4f8ee))
                                        .hover(|s| s.bg(rgba(0xffffff22)))
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.about_demo.paused = !this.about_demo.paused;
                                            cx.notify();
                                        }))
                                        .child(if is_paused { "▶" } else { "❚❚" }),
                                ),
                        )
                        // Subtle bottom-left interaction hint pill
                        .child(
                            div()
                                .absolute()
                                .bottom_2()
                                .left_2p5()
                                .px_2p5()
                                .py_1()
                                .rounded_md()
                                .bg(rgba(0x040f17bb))
                                .border_1()
                                .border_color(rgba(0x2dd4bf38))
                                .text_xs()
                                .text_color(rgba(0xbef8f2ee))
                                .child(match current_mode {
                                    AboutEffectMode::Water => {
                                        "Move or click over the artwork to create ZSNES water ripples"
                                    }
                                    AboutEffectMode::Snow => {
                                        "Classic ZSNES snowfall — move mouse left/right to steer wind"
                                    }
                                    AboutEffectMode::Mdr => {
                                        "Lumon MDR CRT terminal — sweep cursor to refine macrodata"
                                    }
                                }),
                        ),
                )
                // Demoscene Animated Neon Copper-Bar + Classic Horizontal Marquee Ticker
                .child(render_about_marquee(&app.about_demo))
                // Body content
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .p_5()
                        .gap_3()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap_3()
                                        .child(
                                            div()
                                                .p_1()
                                                .rounded_lg()
                                                .bg(theme.accent_teal_soft)
                                                .border_1()
                                                .border_color(theme.border_accent)
                                                .child(
                                                    branding_img("app-icon.png")
                                                        .w(px(46.0))
                                                        .h(px(46.0)),
                                                )
                                                .with_animation(
                                                    "about-icon-breathe",
                                                    Animation::new(Duration::from_millis(2200))
                                                        .repeat()
                                                        .with_easing(bounce(ease_in_out)),
                                                    |el, d| el.opacity(0.84 + d * 0.16),
                                                ),
                                        )
                                        .child(
                                            div()
                                                .flex()
                                                .flex_col()
                                                .child(
                                                    div()
                                                        .text_base()
                                                        .font_weight(FontWeight::BOLD)
                                                        .text_color(theme.text_primary)
                                                        .child("Macrocopy  0.1.0"),
                                                )
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .font_weight(FontWeight::MEDIUM)
                                                        .text_color(theme.accent_teal)
                                                        .child(tr.slogan()),
                                                ),
                                        ),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap_1p5()
                                        .child(
                                            div()
                                                .px_2p5()
                                                .py_1()
                                                .rounded_md()
                                                .bg(theme.bg_card)
                                                .border_1()
                                                .border_color(theme.border)
                                                .text_xs()
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_color(theme.text_secondary)
                                                .child("Rust + GPUI 0.3"),
                                        )
                                        .child(
                                            div()
                                                .px_2p5()
                                                .py_1()
                                                .rounded_md()
                                                .bg(theme.accent_teal_soft)
                                                .border_1()
                                                .border_color(theme.accent_teal)
                                                .text_xs()
                                                .font_weight(FontWeight::BOLD)
                                                .text_color(theme.accent_teal)
                                                .child("GNU GPL-3.0"),
                                        ),
                                ),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(theme.text_secondary)
                                .child(tr.about_desc()),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_1()
                                .py_2()
                                .border_t_1()
                                .border_b_1()
                                .border_color(theme.border)
                                .text_xs()
                                .children(
                                    [
                                        ("Engine", "Rust Double-Buffered Pipeline • NTFS Pre-Alloc • SSD/HDD Auto-Tune"),
                                        ("Disk Tools", "GUIFormat FAT32 (>32 GB–2 TB) • Physical FATSorter • Parallel FastDelete"),
                                        ("Renderer", "GPUI 0.3 Native GPU (DirectX / Metal / Vulkan) + ZSNES Ripple Canvas"),
                                        ("Verification", "BLAKE3 • xxHash3 • SHA-256 (on-the-fly source + destination readback)"),
                                        ("Explorer Icons", "Papirus Yellow Icon Theme (GPL-3.0)"),
                                        ("Portable Config", &app.config_path.display().to_string()),
                                    ]
                                    .into_iter()
                                    .map(|(k, v)| {
                                        div()
                                            .flex()
                                            .gap_2()
                                            .child(
                                                div()
                                                    .w(px(112.0))
                                                    .font_weight(FontWeight::SEMIBOLD)
                                                    .text_color(theme.text_muted)
                                                    .child(k),
                                            )
                                            .child(
                                                div()
                                                    .flex_1()
                                                    .text_color(theme.text_primary)
                                                    .child(v.to_string()),
                                            )
                                    }),
                                ),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(theme.text_muted)
                                .child(SharedString::from(
                                    "Copyright (C) 2026 Macrocopy Contributors. Licensed under GNU GPL v3.0 or later — comes with ABSOLUTELY NO WARRANTY.",
                                )),
                        )
                        .child(
                            div()
                                .flex()
                                .justify_end()
                                .child(
                                    div()
                                        .id("close-about-btn")
                                        .flex()
                                        .items_center()
                                        .gap_1p5()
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
                                            this.close_about(cx);
                                        }))
                                        .child(icon_img("close", 22.0))
                                        .child(tr.close()),
                                ),
                        ),
                ),
                "about",
                app.modal_seq,
                app.closing_about,
            )),
        "about",
        app.modal_seq,
        app.closing_about,
    )
    .into_any_element()
}
