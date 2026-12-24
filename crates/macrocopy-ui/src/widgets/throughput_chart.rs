//! GPU-accelerated real-time throughput area chart rendered with GPUI `canvas` + `PathBuilder`.

use crate::theme::Theme;
use gpui::{
    AnyElement, Bounds, PathBuilder, Pixels, canvas, div, linear_color_stop, linear_gradient,
    point, prelude::*, px,
};
use macrocopy_core::telemetry::SpeedHistory;

pub fn render_throughput_chart(
    history: &SpeedHistory,
    height_px: f32,
    is_active: bool,
    theme: Theme,
) -> AnyElement {
    let samples: Vec<f32> = history.samples().iter().copied().collect();
    let max_mbps = history.scale_max_mbps();
    let line_col = theme.chart_line;
    let fill_top = theme.chart_fill_top;
    let fill_bot = theme.chart_fill_bot;
    let grid_col = theme.chart_grid;

    let chart_canvas = canvas(
        |_bounds, _window, _cx| (),
        move |bounds: Bounds<Pixels>, (), window, _cx| {
            let left = bounds.origin.x + px(4.0);
            let top = bounds.origin.y + px(6.0);
            let width = (bounds.size.width - px(8.0)).max(px(1.0));
            let height = (bounds.size.height - px(12.0)).max(px(1.0));
            let bottom = top + height;

            for i in 0..=3 {
                let frac = i as f32 / 3.0;
                let y = top + height * frac;
                let mut grid = PathBuilder::stroke(px(1.0));
                grid.move_to(point(left, y));
                grid.line_to(point(left + width, y));
                if let Ok(path) = grid.build() {
                    window.paint_path(path, grid_col);
                }
            }

            if samples.len() < 2 {
                let mut idle = PathBuilder::stroke(px(1.5));
                idle.move_to(point(left, bottom - px(2.0)));
                idle.line_to(point(left + width, bottom - px(2.0)));
                if let Ok(path) = idle.build() {
                    window.paint_path(path, line_col.opacity(0.35));
                }
                return;
            }

            let count = samples.len();
            let mut pts = Vec::with_capacity(count);
            for (idx, &mbps) in samples.iter().enumerate() {
                let x_frac = idx as f32 / (count - 1) as f32;
                let y_frac = (mbps / max_mbps).clamp(0.0, 1.0);
                let x = left + width * x_frac;
                let y = bottom - height * y_frac;
                pts.push(point(x, y));
            }

            let mut area = PathBuilder::fill();
            area.move_to(point(pts[0].x, bottom));
            for pt in &pts {
                area.line_to(*pt);
            }
            area.line_to(point(pts[count - 1].x, bottom));
            area.close();
            if let Ok(path) = area.build() {
                window.paint_path(
                    path,
                    linear_gradient(
                        180.0,
                        linear_color_stop(fill_top, 0.0),
                        linear_color_stop(fill_bot, 1.0),
                    ),
                );
            }

            let mut stroke = PathBuilder::stroke(px(2.2));
            stroke.move_to(pts[0]);
            for pt in pts.iter().skip(1) {
                stroke.line_to(*pt);
            }
            if let Ok(path) = stroke.build() {
                window.paint_path(path, line_col);
            }

            if is_active && let Some(last) = pts.last() {
                let r = px(3.5);
                let mut dot = PathBuilder::fill();
                dot.move_to(point(last.x - r, last.y));
                dot.line_to(point(last.x, last.y - r));
                dot.line_to(point(last.x + r, last.y));
                dot.line_to(point(last.x, last.y + r));
                dot.close();
                if let Ok(path) = dot.build() {
                    window.paint_path(path, line_col);
                }
            }
        },
    )
    .size_full();

    div()
        .w_full()
        .h(px(height_px))
        .bg(theme.bg_panel)
        .border_1()
        .border_color(theme.border)
        .rounded_md()
        .child(chart_canvas)
        .into_any_element()
}
