//! GPU-accelerated real-time throughput area chart rendered with GPUI `canvas` + `PathBuilder`.
//!
//! Features:
//! - Fixed-capacity horizontal time window (progressively sweeps left-to-right as samples arrive,
//!   then scrolls smoothly without ever stretching early vertices across the full width)
//! - Fritsch-Carlson Monotone Cubic Hermite spline interpolation for silky-smooth curves with zero overshoot
//! - Subtle vertical & horizontal telemetry grid, soft glow pass, and glowing live leading beacon

use crate::theme::Theme;
use gpui::{
    AnyElement, Bounds, Hsla, PathBuilder, Pixels, Point, canvas, div, linear_color_stop,
    linear_gradient, point, prelude::*, px, rgba,
};
use macrocopy_core::telemetry::SpeedHistory;

/// Evaluates a smooth Fritsch-Carlson Monotone Cubic Hermite spline through `pts`
/// without overshooting local extrema (same class of curve as Windows Task Manager / D3 monotoneX).
fn sample_monotone_cubic(
    pts: &[(f32, f32)],
    min_y: f32,
    max_y: f32,
    substeps: usize,
) -> Vec<(f32, f32)> {
    let n = pts.len();
    if n <= 1 {
        return pts.to_vec();
    }
    if n == 2 {
        let mut out = Vec::with_capacity(substeps + 1);
        for s in 0..=substeps {
            let t = s as f32 / substeps as f32;
            let x = pts[0].0 + (pts[1].0 - pts[0].0) * t;
            let y = pts[0].1 + (pts[1].1 - pts[0].1) * t;
            out.push((x, y.clamp(min_y, max_y)));
        }
        return out;
    }

    // 1. Secant slopes between consecutive points
    let mut dx = vec![0.0f32; n - 1];
    let mut sec = vec![0.0f32; n - 1];
    for i in 0..n - 1 {
        dx[i] = (pts[i + 1].0 - pts[i].0).max(1e-4);
        sec[i] = (pts[i + 1].1 - pts[i].1) / dx[i];
    }

    // 2. Initial tangents at each knot
    let mut m = vec![0.0f32; n];
    m[0] = sec[0];
    m[n - 1] = sec[n - 2];
    for i in 1..n - 1 {
        if sec[i - 1] * sec[i] <= 0.0 {
            m[i] = 0.0;
        } else {
            m[i] = 0.5 * (sec[i - 1] + sec[i]);
        }
    }

    // 3. Fritsch-Carlson monotonicity constraint (prevents any spline overshoot)
    for i in 0..n - 1 {
        if sec[i].abs() < 1e-6 {
            m[i] = 0.0;
            m[i + 1] = 0.0;
        } else {
            let alpha = m[i] / sec[i];
            let beta = m[i + 1] / sec[i];
            let mag = alpha * alpha + beta * beta;
            if mag > 9.0 {
                let tau = 3.0 / mag.sqrt();
                m[i] = tau * alpha * sec[i];
                m[i + 1] = tau * beta * sec[i];
            }
        }
    }

    // 4. Evaluate smooth Hermite curve
    let mut out = Vec::with_capacity((n - 1) * substeps + 1);
    for i in 0..n - 1 {
        let h = dx[i];
        let x0 = pts[i].0;
        let y0 = pts[i].1;
        let y1 = pts[i + 1].1;
        let m0 = m[i];
        let m1 = m[i + 1];

        let steps = if i == n - 2 { substeps + 1 } else { substeps };
        for s in 0..steps {
            let t = s as f32 / substeps as f32;
            let t2 = t * t;
            let t3 = t2 * t;
            let h00 = 2.0 * t3 - 3.0 * t2 + 1.0;
            let h10 = t3 - 2.0 * t2 + t;
            let h01 = -2.0 * t3 + 3.0 * t2;
            let h11 = t3 - t2;

            let x = x0 + h * t;
            let y = (h00 * y0 + h10 * h * m0 + h01 * y1 + h11 * h * m1).clamp(min_y, max_y);
            out.push((x, y));
        }
    }
    out
}

/// Paints a smooth anti-aliased filled circle at `center` with radius `r`.
fn paint_circle(window: &mut gpui::Window, center: Point<Pixels>, radius: f32, color: Hsla) {
    const SEGS: usize = 20;
    let cx = f32::from(center.x);
    let cy = f32::from(center.y);
    let mut b = PathBuilder::fill();
    for i in 0..SEGS {
        let ang = (i as f32 / SEGS as f32) * std::f32::consts::TAU;
        let pt = point(px(cx + radius * ang.cos()), px(cy + radius * ang.sin()));
        if i == 0 {
            b.move_to(pt);
        } else {
            b.line_to(pt);
        }
    }
    b.close();
    if let Ok(path) = b.build() {
        window.paint_path(path, color);
    }
}

pub fn render_throughput_chart(
    history: &SpeedHistory,
    height_px: f32,
    is_active: bool,
    theme: Theme,
) -> AnyElement {
    let samples: Vec<f32> = history.samples().iter().copied().collect();
    let total_slots = history.capacity().max(32);
    let max_mbps = history.scale_max_mbps();
    let line_col = theme.chart_line;
    let fill_top = theme.chart_fill_top;
    let fill_bot = theme.chart_fill_bot;
    let grid_col = theme.chart_grid;

    let chart_canvas = canvas(
        |_bounds, _window, _cx| (),
        move |bounds: Bounds<Pixels>, (), window, _cx| {
            let left_f = f32::from(bounds.origin.x) + 6.0;
            let top_f = f32::from(bounds.origin.y) + 8.0;
            let width_f = (f32::from(bounds.size.width) - 12.0).max(1.0);
            let height_f = (f32::from(bounds.size.height) - 14.0).max(1.0);
            let bottom_f = top_f + height_f;

            // Horizontal telemetry grid lines
            for i in 0..=3 {
                let frac = i as f32 / 3.0;
                let y = px(top_f + height_f * frac);
                let mut grid = PathBuilder::stroke(px(1.0));
                grid.move_to(point(px(left_f), y));
                grid.line_to(point(px(left_f + width_f), y));
                if let Ok(path) = grid.build() {
                    window.paint_path(path, grid_col);
                }
            }

            // Subtle vertical time-slot grid lines (gives clear spatial reference as graph sweeps)
            for i in 1..8 {
                let frac = i as f32 / 8.0;
                let x = px(left_f + width_f * frac);
                let mut vgrid = PathBuilder::stroke(px(1.0));
                vgrid.move_to(point(x, px(top_f)));
                vgrid.line_to(point(x, px(bottom_f)));
                if let Ok(path) = vgrid.build() {
                    window.paint_path(path, grid_col.opacity(0.45));
                }
            }

            if samples.is_empty() {
                let mut idle = PathBuilder::stroke(px(1.5));
                idle.move_to(point(px(left_f), px(bottom_f - 2.0)));
                idle.line_to(point(px(left_f + width_f), px(bottom_f - 2.0)));
                if let Ok(path) = idle.build() {
                    window.paint_path(path, line_col.opacity(0.32));
                }
                return;
            }

            // Fixed time-slot horizontal spacing:
            // Samples progressively traverse left -> right across `total_slots` without stretching!
            let denom = (total_slots.saturating_sub(1)).max(1) as f32;
            let mut raw_pts: Vec<(f32, f32)> = Vec::with_capacity(samples.len());
            for (idx, &mbps) in samples.iter().enumerate() {
                let x_frac = (idx as f32 / denom).min(1.0);
                let y_frac = (mbps / max_mbps).clamp(0.0, 1.0);
                let x = left_f + width_f * x_frac;
                let y = bottom_f - height_f * y_frac;
                raw_pts.push((x, y));
            }

            // If only 1 sample arrived so far, show a clean glowing starting marker
            if raw_pts.len() == 1 {
                let head = point(px(raw_pts[0].0), px(raw_pts[0].1));
                if is_active {
                    paint_circle(window, head, 7.0, line_col.opacity(0.24));
                    paint_circle(window, head, 3.5, line_col);
                    paint_circle(window, head, 1.5, Hsla::from(rgba(0xffffffff)));
                }
                return;
            }

            let smooth_pts = sample_monotone_cubic(&raw_pts, top_f, bottom_f, 8);
            let first = smooth_pts[0];
            let last = smooth_pts[smooth_pts.len() - 1];

            // Smooth area gradient fill under the spline
            let mut area = PathBuilder::fill();
            area.move_to(point(px(first.0), px(bottom_f)));
            for &(x, y) in &smooth_pts {
                area.line_to(point(px(x), px(y)));
            }
            area.line_to(point(px(last.0), px(bottom_f)));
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

            // Soft luminous halo pass beneath the primary curve
            let mut glow = PathBuilder::stroke(px(5.0));
            glow.move_to(point(px(first.0), px(first.1)));
            for &(x, y) in smooth_pts.iter().skip(1) {
                glow.line_to(point(px(x), px(y)));
            }
            if let Ok(path) = glow.build() {
                window.paint_path(path, line_col.opacity(0.18));
            }

            // Crisp primary monotone cubic curve
            let mut stroke = PathBuilder::stroke(px(2.2));
            stroke.move_to(point(px(first.0), px(first.1)));
            for &(x, y) in smooth_pts.iter().skip(1) {
                stroke.line_to(point(px(x), px(y)));
            }
            if let Ok(path) = stroke.build() {
                window.paint_path(path, line_col);
            }

            // Leading live vertical guide + smooth circular glowing beacon
            if is_active {
                let head = point(px(last.0), px(last.1));
                let mut guide = PathBuilder::stroke(px(1.0));
                guide.move_to(head);
                guide.line_to(point(px(last.0), px(bottom_f)));
                if let Ok(path) = guide.build() {
                    window.paint_path(path, line_col.opacity(0.32));
                }

                paint_circle(window, head, 7.5, line_col.opacity(0.22));
                paint_circle(window, head, 3.6, line_col);
                paint_circle(window, head, 1.5, Hsla::from(rgba(0xffffffff)));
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
