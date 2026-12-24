//! Reusable GPU-accelerated UI/UX & Severance-inspired animation curves and helpers.

use gpui::{Animation, AnimationExt as _, ElementId, IntoElement, Styled, bounce, ease_in_out, px};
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

/// Gentle Severance-inspired floating bob for hero empty-state icons.
pub fn animate_gentle_float<E: IntoElement + Styled + 'static>(
    el: E,
    name: &'static str,
) -> impl IntoElement {
    el.with_animation(
        name,
        Animation::new(Duration::from_millis(2400))
            .repeat()
            .with_easing(bounce(ease_in_out)),
        |div, delta| div.mt(px((delta - 0.5) * 6.0)),
    )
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
