//! Reusable GPU-accelerated UI/UX & Severance-inspired animation curves and helpers.

use crate::assets::icon_img;
use gpui::{
    Animation, AnimationExt as _, AnyElement, Bounds, ElementId, Hsla, IntoElement, PathBuilder,
    Pixels, Styled, bounce, canvas, div, ease_in_out, point, prelude::*, px,
};
use std::time::Duration;

/// Smooth decelerating cubic curve for crisp modal, tab, and panel entrances.
#[inline]
pub fn ease_out_cubic(t: f32) -> f32 {
    let inv = 1.0 - t.clamp(0.0, 1.0);
    1.0 - inv * inv * inv
}

/// Crisp accelerating cubic curve for clean modal fade-out exits.
#[inline]
pub fn ease_in_cubic(t: f32) -> f32 {
    let x = t.clamp(0.0, 1.0);
    x * x * x
}

/// Applies a smooth fade-in (or reverse fade-out when `closing`) to any modal backdrop.
pub fn animate_modal_backdrop<E: IntoElement + Styled + 'static>(
    el: E,
    name: &'static str,
    seq: u64,
    closing: bool,
) -> impl IntoElement {
    let id =
        ElementId::Name(format!("{name}-bd-{seq}-{}", if closing { "out" } else { "in" }).into());
    let dur = if closing {
        Duration::from_millis(140)
    } else {
        Duration::from_millis(170)
    };
    el.with_animation(
        id,
        Animation::new(dur).with_easing(if closing {
            ease_in_cubic
        } else {
            ease_out_cubic
        }),
        move |div, delta| {
            let alpha = if closing { 1.0 - delta } else { delta };
            div.opacity(alpha.clamp(0.0, 1.0))
        },
    )
}

/// Applies a smooth fade + subtle vertical glide entrance/exit to any modal dialog card.
pub fn animate_modal_card<E: IntoElement + Styled + 'static>(
    el: E,
    name: &'static str,
    seq: u64,
    closing: bool,
) -> impl IntoElement {
    let id =
        ElementId::Name(format!("{name}-card-{seq}-{}", if closing { "out" } else { "in" }).into());
    let dur = if closing {
        Duration::from_millis(140)
    } else {
        Duration::from_millis(220)
    };
    el.with_animation(
        id,
        Animation::new(dur).with_easing(if closing {
            ease_in_cubic
        } else {
            ease_out_cubic
        }),
        move |div, delta| {
            if closing {
                div.opacity((1.0 - delta).clamp(0.0, 1.0))
                    .mt(px(delta * 16.0))
            } else {
                div.opacity(delta.clamp(0.0, 1.0))
                    .mt(px((1.0 - delta) * 20.0))
            }
        },
    )
}

/// Applies a snappy GPU fade + slight vertical glide when switching sections or tabs.
pub fn animate_view_enter<E: IntoElement + Styled + 'static>(
    el: E,
    name: &'static str,
    seq: u64,
) -> impl IntoElement {
    let id = ElementId::Name(format!("{name}-enter-{seq}").into());
    el.with_animation(
        id,
        Animation::new(Duration::from_millis(175)).with_easing(ease_out_cubic),
        |div, delta| {
            div.opacity((0.25 + delta * 0.75).clamp(0.0, 1.0))
                .pt(px((1.0 - delta) * 6.0))
        },
    )
}

/// Sub-pixel 60-144 FPS GPU vector drop-zone hero medallion with silky expanding sonar rings
/// and breathing luminescence (zero integer-pixel margin stepping, zero layout jitter).
pub fn render_dropzone_hero(
    icon_name: &'static str,
    accent: impl Into<Hsla>,
    fill_soft: impl Into<Hsla>,
    anim_id: &'static str,
) -> AnyElement {
    let accent = accent.into();
    let fill_soft = fill_soft.into();
    let paint_ring =
        |window: &mut gpui::Window, cx: f32, cy: f32, r: f32, stroke_w: f32, color: Hsla| {
            const SEGS: usize = 44;
            let mut b = PathBuilder::stroke(px(stroke_w));
            for i in 0..=SEGS {
                let ang = (i as f32 / SEGS as f32) * std::f32::consts::TAU;
                let pt = point(px(cx + r * ang.cos()), px(cy + r * ang.sin()));
                if i == 0 {
                    b.move_to(pt);
                } else {
                    b.line_to(pt);
                }
            }
            if let Ok(path) = b.build() {
                window.paint_path(path, color);
            }
        };

    let paint_disc = |window: &mut gpui::Window, cx: f32, cy: f32, r: f32, color: Hsla| {
        const SEGS: usize = 40;
        let mut b = PathBuilder::fill();
        for i in 0..SEGS {
            let ang = (i as f32 / SEGS as f32) * std::f32::consts::TAU;
            let pt = point(px(cx + r * ang.cos()), px(cy + r * ang.sin()));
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
    };

    div()
        .relative()
        .flex()
        .items_center()
        .justify_center()
        .w(px(116.0))
        .h(px(116.0))
        .flex_shrink_0()
        // Smooth sub-pixel GPU sonar rings + breathing aura (runs at full VSync framerate)
        .child(div().absolute().inset_0().with_animation(
            anim_id,
            Animation::new(Duration::from_millis(3200)).repeat(),
            move |layer, t| {
                layer.child(
                    canvas(
                        |_bounds, _window, _cx| (),
                        move |bounds: Bounds<Pixels>, (), window, _cx| {
                            let cx =
                                f32::from(bounds.origin.x) + f32::from(bounds.size.width) * 0.5;
                            let cy =
                                f32::from(bounds.origin.y) + f32::from(bounds.size.height) * 0.5;

                            // Smooth breathing inner halo behind medallion
                            let breathe = 0.5 + 0.5 * (t * std::f32::consts::TAU).sin();
                            paint_disc(
                                window,
                                cx,
                                cy,
                                38.0 + breathe * 4.5,
                                accent.opacity(0.08 + breathe * 0.07),
                            );

                            // Two phased expanding concentric Lumon sonar rings
                            for offset in [0.0f32, 0.5f32] {
                                let p = (t + offset).fract();
                                let eased = ease_out_cubic(p);
                                let radius = 35.0 + eased * 21.0;
                                let fade_in = (p / 0.12).min(1.0);
                                let fade_out = (1.0 - p).powf(1.4);
                                let alpha = fade_in * fade_out * 0.42;
                                if alpha > 0.01 {
                                    paint_ring(window, cx, cy, radius, 1.5, accent.opacity(alpha));
                                }
                            }
                        },
                    )
                    .size_full(),
                )
            },
        ))
        // Rock-steady crisp circular icon medallion (zero layout jitter!)
        .child(
            div()
                .flex()
                .items_center()
                .justify_center()
                .w(px(72.0))
                .h(px(72.0))
                .rounded_full()
                .bg(fill_soft)
                .border_1()
                .border_color(accent)
                .shadow_sm()
                .child(icon_img(icon_name, 42.0)),
        )
        .into_any_element()
}

/// Rhythmic breathing glow for armed destructive buttons and active beacons.
pub fn animate_pulse_glow<E: IntoElement + Styled + 'static>(
    el: E,
    name: &'static str,
    period_ms: u64,
    min_opacity: f32,
) -> impl IntoElement {
    el.with_animation(
        name,
        Animation::new(Duration::from_millis(period_ms))
            .repeat()
            .with_easing(bounce(ease_in_out)),
        move |div, delta| div.opacity(min_opacity + delta * (1.0 - min_opacity)),
    )
}
