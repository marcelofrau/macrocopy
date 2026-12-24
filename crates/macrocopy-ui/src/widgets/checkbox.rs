//! Pixel-perfect GPU vector checkbox widget (zero font-baseline offset at any DPI).

use crate::theme::Theme;
use gpui::{AnyElement, Bounds, PathBuilder, Pixels, canvas, div, point, prelude::*, px};

/// Renders a crisp 16x16 glossy checkbox with a mathematically centered vector checkmark.
pub fn render_checkbox(checked: bool, theme: Theme) -> AnyElement {
    let mark_color = theme.bg_app;

    div()
        .relative()
        .flex()
        .items_center()
        .justify_center()
        .w(px(16.0))
        .h(px(16.0))
        .flex_shrink_0()
        .rounded_sm()
        .when(checked, |el| {
            el.bg(theme.grad_teal())
                .border_1()
                .border_color(theme.accent_teal)
                .child(
                    canvas(
                        |_bounds, _window, _cx| (),
                        move |bounds: Bounds<Pixels>, (), window, _cx| {
                            let ox = f32::from(bounds.origin.x);
                            let oy = f32::from(bounds.origin.y);
                            let w = f32::from(bounds.size.width);
                            let h = f32::from(bounds.size.height);

                            let mut check = PathBuilder::stroke(px(2.1));
                            check.move_to(point(px(ox + w * 0.22), px(oy + h * 0.53)));
                            check.line_to(point(px(ox + w * 0.42), px(oy + h * 0.73)));
                            check.line_to(point(px(ox + w * 0.79), px(oy + h * 0.29)));
                            if let Ok(path) = check.build() {
                                window.paint_path(path, mark_color);
                            }
                        },
                    )
                    .size_full(),
                )
        })
        .when(!checked, |el| {
            el.bg(theme.bg_app)
                .border_1()
                .border_color(theme.border_accent)
        })
        .into_any_element()
}
