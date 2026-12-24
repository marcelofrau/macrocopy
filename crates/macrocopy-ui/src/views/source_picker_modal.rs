//! Decoupled Master-Detail Source File & Folder Picker Popup (100% self-contained GPUI).
//! Features a lazy-expandable Folder TreeView on the left and a sortable multi-column
//! file table (Name, Type, Size, Modified) on the right.

use crate::app::{BrowserSortColumn, MacrocopyApp, SourcePickerPurpose, TreeRowKind};
use crate::assets::{icon_img, papirus_file_icon};
use crate::widgets::anim::{animate_modal_backdrop, animate_modal_card};
use crate::widgets::checkbox::render_checkbox;
use gpui::{
    AnyElement, Context, FontWeight, MouseButton, SharedString, div, prelude::*, px, rgba,
    uniform_list,
};
use macrocopy_core::telemetry::{format_bytes, format_modified_time};

pub fn render_source_picker_modal(
    app: &MacrocopyApp,
    cx: &mut Context<MacrocopyApp>,
) -> AnyElement {
    let theme = app.theme();
    let tr = app.tr();
    let tree_count = app.tree_rows.len();
    let detail_count = app.browser_entries.len();
    let selected_count = app.browser_selected.len();
    let sort_col = app.browser_sort_col;
    let sort_asc = app.browser_sort_asc;

    let sort_indicator = |col: BrowserSortColumn| -> &'static str {
        if sort_col == col {
            if sort_asc { " ▲" } else { " ▼" }
        } else {
            ""
        }
    };

    let tree_list = uniform_list(
        "src-picker-tree",
        tree_count,
        cx.processor(|this, range: std::ops::Range<usize>, _window, cx| {
            let theme = this.theme();
            let mut rows = Vec::with_capacity(range.len());

            for ix in range {
                let Some(node) = this.tree_rows.get(ix) else {
                    continue;
                };
                match &node.kind {
                    TreeRowKind::SectionHeader(title) => {
                        rows.push(
                            div()
                                .id(("sp-sec", ix))
                                .flex()
                                .items_center()
                                .w_full()
                                .h(px(24.0))
                                .px_3()
                                .pt_1()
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
                        let is_active = this.browser_dir == *path;
                        let toggle_path = path.clone();
                        let select_path = path.clone();
                        let indent = 8.0 + (*depth as f32) * 14.0;

                        rows.push(
                            div()
                                .id(("sp-tree", ix))
                                .flex()
                                .items_center()
                                .justify_between()
                                .w_full()
                                .h(px(26.0))
                                .pl(px(indent))
                                .pr_2()
                                .gap_1()
                                .bg(if is_active {
                                    theme.bg_selected
                                } else {
                                    theme.bg_panel
                                })
                                .hover(|s| {
                                    s.bg(if is_active {
                                        theme.bg_selected
                                    } else {
                                        theme.bg_hover
                                    })
                                })
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap_1p5()
                                        .flex_1()
                                        .min_w_0()
                                        .child(
                                            div()
                                                .id(("sp-exp", ix))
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
                                                .id(("sp-sel", ix))
                                                .flex_1()
                                                .min_w_0()
                                                .overflow_hidden()
                                                .whitespace_nowrap()
                                                .cursor_pointer()
                                                .text_xs()
                                                .font_weight(if is_active {
                                                    FontWeight::SEMIBOLD
                                                } else {
                                                    FontWeight::NORMAL
                                                })
                                                .text_color(if is_active {
                                                    theme.text_primary
                                                } else {
                                                    theme.text_secondary
                                                })
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    this.select_browser_dir(
                                                        select_path.clone(),
                                                        cx,
                                                    );
                                                }))
                                                .child(label.clone()),
                                        ),
                                )
                                .when_some(meta_hint.clone(), |el, hint| {
                                    el.child(
                                        div()
                                            .text_xs()
                                            .text_color(theme.text_muted)
                                            .flex_shrink_0()
                                            .child(hint),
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

    // Sortable Column Header Row (Name | Type | Size | Modified)
    let columns_header = div()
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
        .child(div().w(px(16.0)).flex_shrink_0())
        .child(
            div()
                .id("sp-sort-name")
                .flex_1()
                .min_w_0()
                .cursor_pointer()
                .text_color(if sort_col == BrowserSortColumn::Name {
                    theme.accent_teal
                } else {
                    theme.text_muted
                })
                .hover(|s| s.text_color(theme.text_primary))
                .on_click(cx.listener(|this, _, _, cx| {
                    this.set_browser_sort(BrowserSortColumn::Name, cx);
                }))
                .child(SharedString::from(format!(
                    "{}{}",
                    tr.col_name(),
                    sort_indicator(BrowserSortColumn::Name)
                ))),
        )
        .child(
            div()
                .id("sp-sort-type")
                .w(px(74.0))
                .flex_shrink_0()
                .cursor_pointer()
                .text_color(if sort_col == BrowserSortColumn::Kind {
                    theme.accent_teal
                } else {
                    theme.text_muted
                })
                .hover(|s| s.text_color(theme.text_primary))
                .on_click(cx.listener(|this, _, _, cx| {
                    this.set_browser_sort(BrowserSortColumn::Kind, cx);
                }))
                .child(SharedString::from(format!(
                    "{}{}",
                    tr.col_type(),
                    sort_indicator(BrowserSortColumn::Kind)
                ))),
        )
        .child(
            div()
                .id("sp-sort-size")
                .w(px(76.0))
                .flex_shrink_0()
                .cursor_pointer()
                .text_color(if sort_col == BrowserSortColumn::Size {
                    theme.accent_teal
                } else {
                    theme.text_muted
                })
                .hover(|s| s.text_color(theme.text_primary))
                .on_click(cx.listener(|this, _, _, cx| {
                    this.set_browser_sort(BrowserSortColumn::Size, cx);
                }))
                .child(SharedString::from(format!(
                    "{}{}",
                    tr.col_size(),
                    sort_indicator(BrowserSortColumn::Size)
                ))),
        )
        .child(
            div()
                .id("sp-sort-mod")
                .w(px(116.0))
                .flex_shrink_0()
                .cursor_pointer()
                .text_color(if sort_col == BrowserSortColumn::Modified {
                    theme.accent_teal
                } else {
                    theme.text_muted
                })
                .hover(|s| s.text_color(theme.text_primary))
                .on_click(cx.listener(|this, _, _, cx| {
                    this.set_browser_sort(BrowserSortColumn::Modified, cx);
                }))
                .child(SharedString::from(format!(
                    "{}{}",
                    tr.col_modified(),
                    sort_indicator(BrowserSortColumn::Modified)
                ))),
        );

    let detail_list = uniform_list(
        "src-picker-files",
        detail_count,
        cx.processor(|this, range: std::ops::Range<usize>, _window, cx| {
            let theme = this.theme();
            let mut rows = Vec::with_capacity(range.len());

            for ix in range {
                let Some(entry) = this.browser_entries.get(ix) else {
                    continue;
                };
                let is_selected = this.browser_selected.contains(&entry.path);
                let is_dir = entry.is_dir;
                let check_path = entry.path.clone();
                let open_path = entry.path.clone();
                let row_bg = if is_selected {
                    theme.bg_selected
                } else if ix % 2 == 1 {
                    theme.bg_row_alt
                } else {
                    theme.bg_app
                };

                let kind_label = if is_dir {
                    "Folder".to_string()
                } else {
                    entry
                        .extension
                        .as_deref()
                        .map(|e| e.to_ascii_uppercase())
                        .unwrap_or_else(|| "File".to_string())
                };
                let size_label = if is_dir {
                    "—".to_string()
                } else {
                    format_bytes(entry.size)
                };
                let mod_label = format_modified_time(entry.modified);

                rows.push(
                    div()
                        .id(("sp-file-row", ix))
                        .flex()
                        .items_center()
                        .w_full()
                        .h(px(28.0))
                        .px_3()
                        .gap_2()
                        .bg(row_bg)
                        .hover(|s| s.bg(theme.bg_hover))
                        .child(
                            div()
                                .id(("sp-chk", ix))
                                .flex_shrink_0()
                                .cursor_pointer()
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.toggle_browser_select(check_path.clone(), cx);
                                }))
                                .child(render_checkbox(is_selected, theme)),
                        )
                        .child(
                            div()
                                .id(("sp-open", ix))
                                .flex()
                                .items_center()
                                .gap_1p5()
                                .flex_1()
                                .min_w_0()
                                .cursor_pointer()
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    if is_dir {
                                        this.select_and_reveal_dir(open_path.clone(), cx);
                                    } else {
                                        this.toggle_browser_select(open_path.clone(), cx);
                                    }
                                }))
                                .child(if is_dir {
                                    icon_img("papirus:folder", 17.0)
                                } else {
                                    papirus_file_icon(entry.extension.as_deref(), 17.0)
                                })
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .overflow_hidden()
                                        .whitespace_nowrap()
                                        .text_xs()
                                        .font_weight(if is_dir {
                                            FontWeight::MEDIUM
                                        } else {
                                            FontWeight::NORMAL
                                        })
                                        .text_color(if entry.hidden {
                                            theme.text_muted
                                        } else {
                                            theme.text_primary
                                        })
                                        .child(entry.name.clone()),
                                ),
                        )
                        .child(
                            div()
                                .w(px(74.0))
                                .flex_shrink_0()
                                .overflow_hidden()
                                .whitespace_nowrap()
                                .text_xs()
                                .text_color(theme.text_muted)
                                .child(kind_label),
                        )
                        .child(
                            div()
                                .w(px(76.0))
                                .flex_shrink_0()
                                .text_xs()
                                .text_color(theme.text_secondary)
                                .child(size_label),
                        )
                        .child(
                            div()
                                .w(px(116.0))
                                .flex_shrink_0()
                                .text_xs()
                                .text_color(theme.text_muted)
                                .child(mod_label),
                        ),
                );
            }
            rows
        }),
    )
    .size_full();

    animate_modal_backdrop(
        div()
            .id("source-picker-backdrop")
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
                    .w(px(940.0))
                    .h(px(600.0))
                    .rounded_xl()
                    .bg(theme.bg_panel)
                    .border_1()
                    .border_color(theme.border_accent)
                    .shadow_lg()
                    .overflow_hidden()
                .child(
                    // Modal Header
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
                                .child(icon_img("papirus:folder", 20.0))
                                .child(
                                    div()
                                        .text_sm()
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(theme.text_primary)
                                        .child(tr.add_source_title()),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_2()
                                .child(
                                    div()
                                        .id("sp-hidden-toggle")
                                        .px_2()
                                        .py_0p5()
                                        .rounded_sm()
                                        .cursor_pointer()
                                        .text_xs()
                                        .text_color(if app.show_hidden {
                                            theme.accent_teal
                                        } else {
                                            theme.text_muted
                                        })
                                        .hover(|s| s.bg(theme.bg_hover))
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.show_hidden = !this.show_hidden;
                                            this.refresh_browser();
                                            this.persist_config();
                                            cx.notify();
                                        }))
                                        .child(if app.show_hidden {
                                            format!("{} ✓", tr.hidden())
                                        } else {
                                            tr.hidden().to_string()
                                        }),
                                )
                                .child(
                                    div()
                                        .id("sp-refresh-btn")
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
                    // Split Master-Detail Body: Left TreeView | Right Sortable File Table
                    div()
                        .flex()
                        .flex_1()
                        .min_h_0()
                        .w_full()
                        .overflow_hidden()
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .w(px(260.0))
                                .flex_shrink_0()
                                .h_full()
                                .bg(theme.bg_panel)
                                .border_r_1()
                                .border_color(theme.border)
                                .overflow_hidden()
                                .child(tree_list),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .flex_1()
                                .min_w_0()
                                .h_full()
                                .bg(theme.bg_app)
                                .overflow_hidden()
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .justify_between()
                                        .h(px(30.0))
                                        .px_3()
                                        .bg(theme.bg_elevated)
                                        .border_b_1()
                                        .border_color(theme.border)
                                        .child(
                                            div()
                                                .flex_1()
                                                .min_w_0()
                                                .overflow_hidden()
                                                .whitespace_nowrap()
                                                .text_xs()
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(theme.text_primary)
                                                .child(SharedString::from(
                                                    app.browser_dir.display().to_string(),
                                                )),
                                        )
                                        .child(
                                            div()
                                                .id("sp-sel-all")
                                                .ml_2()
                                                .cursor_pointer()
                                                .text_xs()
                                                .text_color(theme.accent_teal)
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.select_all_browser(cx);
                                                }))
                                                .child(
                                                    if selected_count == detail_count
                                                        && detail_count > 0
                                                    {
                                                        tr.clear_all()
                                                    } else {
                                                        tr.select_all()
                                                    },
                                                ),
                                        ),
                                )
                                .child(columns_header)
                                .child(
                                    div()
                                        .flex_1()
                                        .min_h_0()
                                        .w_full()
                                        .overflow_hidden()
                                        .when_some(app.browser_error.clone(), |el, err| {
                                            el.child(
                                                div()
                                                    .p_4()
                                                    .text_xs()
                                                    .text_color(theme.accent_red)
                                                    .child(format!("Cannot read folder: {err}")),
                                            )
                                        })
                                        .when(app.browser_error.is_none(), |el| {
                                            el.child(detail_list)
                                        }),
                                ),
                        ),
                )
                .child(
                    // Footer Actions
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
                                .text_xs()
                                .text_color(theme.text_muted)
                                .child(if selected_count > 0 {
                                    format!("{selected_count} item(s) checked — click checkboxes on folders or files")
                                } else {
                                    "Check files/folders above, or add the entire current folder"
                                        .to_string()
                                }),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_2()
                                .child(
                                    div()
                                        .id("sp-cancel-btn")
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
                                            this.close_source_picker(cx);
                                        }))
                                        .child(icon_img("close", 22.0))
                                        .child(tr.cancel()),
                                )
                                .child(
                                    div()
                                        .id("sp-add-btn")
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
                                            match this.source_picker_purpose {
                                                SourcePickerPurpose::TransferQueue => {
                                                    this.add_selected_from_browser(cx);
                                                }
                                                SourcePickerPurpose::FastDelete => {
                                                    this.add_selected_for_delete(cx);
                                                }
                                                SourcePickerPurpose::Checksums => {
                                                    this.add_selected_for_checksums(cx);
                                                }
                                                SourcePickerPurpose::FlasherImage => {
                                                    this.pick_selected_image_for_flasher(cx);
                                                }
                                            }
                                            this.close_source_picker(cx);
                                        }))
                                        .child(icon_img(
                                            match app.source_picker_purpose {
                                                SourcePickerPurpose::FastDelete => "fast-delete",
                                                SourcePickerPurpose::Checksums => "checksums",
                                                SourcePickerPurpose::FlasherImage => "image-flasher",
                                                SourcePickerPurpose::TransferQueue => "add",
                                            },
                                            24.0,
                                        ))
                                        .child(match app.source_picker_purpose {
                                            SourcePickerPurpose::FastDelete => {
                                                if selected_count > 0 {
                                                    format!("Add {selected_count} to FastDelete")
                                                } else {
                                                    "Add Current Folder to FastDelete".to_string()
                                                }
                                            }
                                            SourcePickerPurpose::Checksums => {
                                                if selected_count > 0 {
                                                    format!("Hash {selected_count} Selected")
                                                } else {
                                                    "Hash Current Folder".to_string()
                                                }
                                            }
                                            SourcePickerPurpose::FlasherImage => {
                                                "Select Image File".to_string()
                                            }
                                            SourcePickerPurpose::TransferQueue => {
                                                if selected_count > 0 {
                                                    format!("Add {selected_count} Selected to Queue")
                                                } else {
                                                    "Add Current Folder to Queue".to_string()
                                                }
                                            }
                                        }),
                                ),
                        ),
                ),
                "source-picker",
                app.modal_seq,
                app.closing_source_picker,
            )),
        "source-picker",
        app.modal_seq,
        app.closing_source_picker,
    )
    .into_any_element()
}
