//! Interactive ZSNES-inspired retro About showcase:
//! - Genuine 2D wave-equation Water Ripple simulation (mouse wake + click splashes + raindrops)
//! - Classic ZSNES Snow particle drift
//! - Severance Lumon MDR interactive macrodata wave overlay
//! - Demoscene horizontal marquee ticker & live hue-shifting neon accent bar

use gpui::{
    AnyElement, Bounds, FontWeight, Hsla, Pixels, SharedString, canvas, div, fill, hsla,
    linear_color_stop, linear_gradient, point, prelude::*, px, rgba, size,
};
use std::cell::Cell;
use std::rc::Rc;

pub const WATER_W: usize = 88;
pub const WATER_H: usize = 36;
const WATER_LEN: usize = WATER_W * WATER_H;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AboutEffectMode {
    Water,
    Snow,
    Mdr,
}

impl AboutEffectMode {
    pub fn all() -> &'static [Self] {
        &[Self::Water, Self::Snow, Self::Mdr]
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Water => "ZSNES Water",
            Self::Snow => "ZSNES Snow",
            Self::Mdr => "Lumon MDR",
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct Snowflake {
    x: f32,
    y: f32,
    speed: f32,
    size: f32,
    phase: f32,
    alpha: f32,
}

/// Persistent animation state for the About dialog's interactive retro effects.
pub struct AboutDemoState {
    pub mode: AboutEffectMode,
    pub paused: bool,
    pub tick_count: u64,
    pub marquee_px: f32,
    pub last_bounds: Rc<Cell<Option<Bounds<Pixels>>>>,
    pub mouse_uv: Option<(f32, f32)>,
    water_curr: Vec<f32>,
    water_prev: Vec<f32>,
    snowflakes: Vec<Snowflake>,
    rng_state: u64,
}

impl Default for AboutDemoState {
    fn default() -> Self {
        Self::new()
    }
}

impl AboutDemoState {
    pub fn new() -> Self {
        let mut s = Self {
            mode: AboutEffectMode::Water,
            paused: false,
            tick_count: 0,
            marquee_px: 0.0,
            last_bounds: Rc::new(Cell::new(None)),
            mouse_uv: None,
            water_curr: vec![0.0; WATER_LEN],
            water_prev: vec![0.0; WATER_LEN],
            snowflakes: Vec::with_capacity(72),
            rng_state: 0x5E5E_A110_4271_8819,
        };
        for _ in 0..72 {
            let x = s.next_f32();
            let y = s.next_f32();
            let depth = 0.35 + s.next_f32() * 0.65;
            let phase = s.next_f32() * std::f32::consts::TAU;
            s.snowflakes.push(Snowflake {
                x,
                y,
                speed: 0.004 + depth * 0.011,
                size: 1.8 + depth * 2.8,
                phase,
                alpha: 0.32 + depth * 0.60,
            });
        }
        s.splash_uv(0.50, 0.50, 4.2, 3);
        s.splash_uv(0.74, 0.44, 3.0, 2);
        s
    }

    fn next_u32(&mut self) -> u32 {
        // Fast xorshift64* PRNG (zero dependencies)
        let mut x = self.rng_state;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.rng_state = x;
        ((x.wrapping_mul(0x2545_F491_4F6C_DD1D)) >> 32) as u32
    }

    fn next_f32(&mut self) -> f32 {
        (self.next_u32() as f32) / (u32::MAX as f32)
    }

    /// Drops a classic ZSNES circular water disturbance at normalized coordinates `(u, v)`.
    pub fn splash_uv(&mut self, u: f32, v: f32, strength: f32, radius: i32) {
        let cx = ((u.clamp(0.03, 0.97)) * (WATER_W as f32)) as i32;
        let cy = ((v.clamp(0.06, 0.94)) * (WATER_H as f32)) as i32;
        let r2 = (radius * radius) as f32;
        for dy in -radius..=radius {
            for dx in -radius..=radius {
                let d2 = (dx * dx + dy * dy) as f32;
                if d2 <= r2 {
                    let nx = cx + dx;
                    let ny = cy + dy;
                    if nx > 1 && nx < (WATER_W as i32 - 2) && ny > 1 && ny < (WATER_H as i32 - 2) {
                        let falloff = 1.0 - (d2 / (r2 + 0.5));
                        let idx = (ny as usize) * WATER_W + (nx as usize);
                        self.water_prev[idx] =
                            (self.water_prev[idx] + strength * falloff).clamp(-8.0, 8.0);
                    }
                }
            }
        }
    }

    pub fn splash_random(&mut self) {
        let u = 0.10 + self.next_f32() * 0.80;
        let v = 0.14 + self.next_f32() * 0.72;
        let strength = 2.6 + self.next_f32() * 2.4;
        self.splash_uv(u, v, strength, 2);
    }

    pub fn handle_pointer(&mut self, pos: gpui::Point<Pixels>, big_splash: bool) {
        let Some(bounds) = self.last_bounds.get() else {
            return;
        };
        let w = f32::from(bounds.size.width).max(1.0);
        let h = f32::from(bounds.size.height).max(1.0);
        let u = (f32::from(pos.x - bounds.origin.x) / w).clamp(0.0, 1.0);
        let v = (f32::from(pos.y - bounds.origin.y) / h).clamp(0.0, 1.0);
        self.mouse_uv = Some((u, v));
        if self.mode == AboutEffectMode::Water {
            if big_splash {
                self.splash_uv(u, v, 5.8, 3);
            } else {
                self.splash_uv(u, v, 1.75, 2);
            }
        }
    }

    /// Advances the ZSNES physics simulation, snow drift, and demoscene marquee by one frame.
    pub fn tick(&mut self) {
        if self.paused {
            return;
        }
        self.tick_count = self.tick_count.wrapping_add(1);

        // Smooth continuous horizontal marquee scroll (wraps cleanly every track cycle)
        self.marquee_px += 1.45;
        if self.marquee_px >= MARQUEE_TRACK_WIDTH {
            self.marquee_px -= MARQUEE_TRACK_WIDTH;
        }

        // Step ZSNES 2D height-field wave equation
        if self.mode == AboutEffectMode::Water {
            if self.tick_count.is_multiple_of(22) {
                self.splash_random();
            }
            for y in 1..(WATER_H - 1) {
                let row = y * WATER_W;
                for x in 1..(WATER_W - 1) {
                    let i = row + x;
                    let neighbors = self.water_prev[i - 1]
                        + self.water_prev[i + 1]
                        + self.water_prev[i - WATER_W]
                        + self.water_prev[i + WATER_W];
                    let val = (neighbors * 0.5 - self.water_curr[i]) * 0.968;
                    self.water_curr[i] = val.clamp(-6.0, 6.0);
                }
            }
            std::mem::swap(&mut self.water_curr, &mut self.water_prev);
        } else if self.mode == AboutEffectMode::Snow {
            let t = self.tick_count as f32 * 0.045;
            let wind_bias = self
                .mouse_uv
                .map(|(u, _)| (u - 0.5) * 0.008)
                .unwrap_or(0.0012);
            for flake in &mut self.snowflakes {
                flake.y += flake.speed;
                flake.x += (t + flake.phase).sin() * 0.0018 + wind_bias;
                if flake.y > 1.04 {
                    flake.y = -0.04;
                    flake.x = (flake.x + 0.37).fract();
                }
                if flake.x < -0.02 {
                    flake.x += 1.04;
                } else if flake.x > 1.02 {
                    flake.x -= 1.04;
                }
            }
        }
    }

    /// Returns a smoothly animated neon gradient pair for the retro divider bar.
    pub fn animated_neon_gradient(&self) -> (Hsla, Hsla) {
        let phase = (self.tick_count as f32 * 0.004) % 1.0;
        let h1 = 0.45 + 0.14 * (phase * std::f32::consts::TAU).sin();
        let h2 = 0.55 + 0.14 * ((phase + 0.35) * std::f32::consts::TAU).cos();
        (hsla(h1, 0.88, 0.56, 1.0), hsla(h2, 0.92, 0.62, 1.0))
    }

    /// Renders the GPU-accelerated interactive effect overlay (ZSNES Water / Snow / Lumon MDR).
    pub fn render_overlay_canvas(&self) -> AnyElement {
        let mode = self.mode;
        let bounds_slot = self.last_bounds.clone();
        let tick = self.tick_count;
        let mouse_uv = self.mouse_uv;
        let water_snapshot = if mode == AboutEffectMode::Water {
            self.water_prev.clone()
        } else {
            Vec::new()
        };
        let snow_snapshot = if mode == AboutEffectMode::Snow {
            self.snowflakes.clone()
        } else {
            Vec::new()
        };

        canvas(
            move |bounds, _window, _cx| {
                bounds_slot.set(Some(bounds));
            },
            move |bounds: Bounds<Pixels>, (), window, _cx| {
                let ox = f32::from(bounds.origin.x);
                let oy = f32::from(bounds.origin.y);
                let w = f32::from(bounds.size.width).max(1.0);
                let h = f32::from(bounds.size.height).max(1.0);

                match mode {
                    AboutEffectMode::Water => {
                        let cw = w / (WATER_W as f32);
                        let ch = h / (WATER_H as f32);

                        // Subtle deep-water tint along the bottom tank edge
                        window.paint_quad(fill(
                            Bounds::new(
                                point(px(ox), px(oy + h * 0.62)),
                                size(px(w), px(h * 0.38)),
                            ),
                            linear_gradient(
                                180.0,
                                linear_color_stop(hsla(0.52, 0.85, 0.25, 0.0), 0.0),
                                linear_color_stop(hsla(0.53, 0.85, 0.18, 0.30), 1.0),
                            ),
                        ));

                        // Paint shimmering ZSNES wave crests & refracted troughs
                        for y in 1..(WATER_H - 1) {
                            let row = y * WATER_W;
                            for x in 1..(WATER_W - 1) {
                                let i = row + x;
                                let dx = water_snapshot[i + 1] - water_snapshot[i - 1];
                                let dy = water_snapshot[i + WATER_W] - water_snapshot[i - WATER_W];
                                let slope = (dx + dy * 1.15) * 0.5;
                                let mag = slope.abs();
                                if mag < 0.03 {
                                    continue;
                                }
                                let cell_bounds = Bounds::new(
                                    point(px(ox + x as f32 * cw), px(oy + y as f32 * ch)),
                                    size(px(cw + 0.6), px(ch + 0.6)),
                                );
                                let color = if slope > 0.0 {
                                    // Specular cyan-white ZSNES caustic crest
                                    let a = (mag * 0.38).min(0.68);
                                    let light = (0.72 + mag * 0.18).min(0.97);
                                    hsla(0.50, 0.92, light, a)
                                } else {
                                    // Deep refracted ocean trough shadow
                                    let a = (mag * 0.34).min(0.55);
                                    hsla(0.57, 0.85, 0.10, a)
                                };
                                window.paint_quad(fill(cell_bounds, color));
                            }
                        }

                        // Subtle retro CRT horizontal scanline sheen
                        let scan_step = 4.0;
                        let mut sy = 0.0;
                        while sy < h {
                            window.paint_quad(fill(
                                Bounds::new(point(px(ox), px(oy + sy)), size(px(w), px(1.0))),
                                hsla(0.52, 0.50, 0.05, 0.10),
                            ));
                            sy += scan_step;
                        }
                    }
                    AboutEffectMode::Snow => {
                        let t = tick as f32 * 0.08;
                        for (idx, flake) in snow_snapshot.iter().enumerate() {
                            let fx = ox + flake.x * w;
                            let fy = oy + flake.y * h;
                            let twinkle = 0.72 + 0.28 * (t + idx as f32 * 0.9).sin();
                            let sz = flake.size;
                            // Soft icy outer glow
                            window.paint_quad(fill(
                                Bounds::new(
                                    point(px(fx - sz * 0.4), px(fy - sz * 0.4)),
                                    size(px(sz * 1.8), px(sz * 1.8)),
                                ),
                                hsla(0.53, 0.95, 0.82, flake.alpha * 0.28 * twinkle),
                            ));
                            // Crisp ZSNES pixel snow core
                            window.paint_quad(fill(
                                Bounds::new(point(px(fx), px(fy)), size(px(sz), px(sz))),
                                hsla(0.52, 0.40, 0.97, flake.alpha * twinkle),
                            ));
                        }
                    }
                    AboutEffectMode::Mdr => {
                        let t = tick as f32 * 0.06;
                        // Subtle dark-teal CRT glass vignette
                        window.paint_quad(fill(
                            Bounds::new(point(px(ox), px(oy)), size(px(w), px(h))),
                            hsla(0.50, 0.75, 0.08, 0.34),
                        ));
                        // Lumon MDR pulsing phosphor cells responding to cursor proximity
                        let cols = 22usize;
                        let rows = 9usize;
                        for r in 0..rows {
                            for c in 0..cols {
                                let u = (c as f32 + 0.5) / cols as f32;
                                let v = (r as f32 + 0.5) / rows as f32;
                                let wave = ((u * 8.0 + t).sin() + (v * 6.0 - t * 0.8).cos()) * 0.5;
                                let prox = mouse_uv
                                    .map(|(mu, mv)| {
                                        let d = ((u - mu).powi(2) + (v - mv).powi(2)).sqrt();
                                        (1.0 - d * 3.8).clamp(0.0, 1.0)
                                    })
                                    .unwrap_or(0.0);
                                let intensity = (0.18 + 0.22 * wave.abs() + prox * 0.65).min(0.95);
                                let box_sz = 3.0 + intensity * 6.0;
                                let cx_pos = ox + u * w + (t + r as f32).sin() * 2.5;
                                let cy_pos = oy + v * h + (t * 0.7 + c as f32).cos() * 2.0;
                                window.paint_quad(fill(
                                    Bounds::new(
                                        point(px(cx_pos - box_sz * 0.5), px(cy_pos - box_sz * 0.5)),
                                        size(px(box_sz), px(box_sz)),
                                    ),
                                    hsla(
                                        0.48 + prox * 0.06,
                                        0.92,
                                        0.58 + prox * 0.28,
                                        intensity * 0.55,
                                    ),
                                ));
                            }
                        }
                        // Sweeping CRT phosphor refresh beam
                        let beam_y = oy + ((tick as f32 * 2.4) % h);
                        window.paint_quad(fill(
                            Bounds::new(point(px(ox), px(beam_y)), size(px(w), px(18.0))),
                            linear_gradient(
                                180.0,
                                linear_color_stop(hsla(0.49, 0.95, 0.68, 0.0), 0.0),
                                linear_color_stop(hsla(0.49, 0.95, 0.68, 0.22), 1.0),
                            ),
                        ));
                    }
                }
            },
        )
        .size_full()
        .into_any_element()
    }
}

const MARQUEE_TRACK_WIDTH: f32 = 1980.0;

const MARQUEE_TEXT: &str = concat!(
    "★ MACROCOPY ",
    env!("CARGO_PKG_VERSION"),
    " — PRECISION FILE TRANSFER, REFINED ★   •••   ENGINEERED IN RUST + GPUI 0.3 GPU RENDERER   •••   DOUBLE-BUFFERED ENGINE • NTFS PRE-ALLOC • BLAKE3 / XXHASH3 / SHA-256 / MD5 / CRC32   •••   GUIFORMAT FAT32 (>32 GB UP TO 2 TB) • PHYSICAL FATSORTER • PARALLEL FASTDELETE • RAW IMAGE FLASHER • FAKE FLASH TESTER • DIRECT I/O BENCHMARK   •••   SHOUTOUTS TO ZSNES, TERACOPY, LUMON MDR & THE FREE SOFTWARE COMMUNITY   •••   PAPIRUS YELLOW ICONS (GPL-3.0)   •••   FREE & OPEN SOURCE FOREVER UNDER GNU GPL v3.0   •••   THE WORK IS MYSTERIOUS AND IMPORTANT   •••   "
);

/// Renders the classic demoscene / ZSNES-style continuous horizontal marquee ticker bar.
pub fn render_about_marquee(demo: &AboutDemoState) -> AnyElement {
    let offset = demo.marquee_px;
    let pulse = 0.55 + 0.45 * ((demo.tick_count as f32 * 0.14).sin());
    let (grad_a, grad_b) = demo.animated_neon_gradient();

    div()
        .flex()
        .flex_col()
        .w_full()
        .child(
            // Animated live hue-shifting neon hairline (demoscene copper-bar homage)
            div().w_full().h(px(3.0)).bg(linear_gradient(
                90.0,
                linear_color_stop(grad_a, 0.0),
                linear_color_stop(grad_b, 1.0),
            )),
        )
        .child(
            div()
                .relative()
                .flex()
                .items_center()
                .w_full()
                .h(px(30.0))
                .bg(rgba(0x040f17ff))
                .border_b_1()
                .border_color(rgba(0x1e5c6eff))
                .overflow_hidden()
                // Smoothly scrolling marquee copy #1
                .child(
                    div()
                        .absolute()
                        .top(px(6.0))
                        .left(px(-offset))
                        .w(px(MARQUEE_TRACK_WIDTH))
                        .whitespace_nowrap()
                        .text_xs()
                        .font_weight(FontWeight::BOLD)
                        .text_color(hsla(0.49, 0.92, 0.72, 0.98))
                        .child(SharedString::from(MARQUEE_TEXT)),
                )
                // Smoothly scrolling marquee copy #2 for seamless wrap
                .child(
                    div()
                        .absolute()
                        .top(px(6.0))
                        .left(px(MARQUEE_TRACK_WIDTH - offset))
                        .w(px(MARQUEE_TRACK_WIDTH))
                        .whitespace_nowrap()
                        .text_xs()
                        .font_weight(FontWeight::BOLD)
                        .text_color(hsla(0.49, 0.92, 0.72, 0.98))
                        .child(SharedString::from(MARQUEE_TEXT)),
                )
                // Left glowing retro LED edge mask
                .child(
                    div()
                        .absolute()
                        .left_0()
                        .top_0()
                        .h_full()
                        .px_2p5()
                        .flex()
                        .items_center()
                        .bg(rgba(0x040f17ee))
                        .child(
                            div()
                                .w(px(7.0))
                                .h(px(7.0))
                                .rounded_full()
                                .bg(hsla(0.48, 0.95, 0.64, pulse)),
                        ),
                )
                // Right glowing retro LED edge mask
                .child(
                    div()
                        .absolute()
                        .right_0()
                        .top_0()
                        .h_full()
                        .px_2p5()
                        .flex()
                        .items_center()
                        .bg(rgba(0x040f17ee))
                        .child(
                            div()
                                .w(px(7.0))
                                .h(px(7.0))
                                .rounded_full()
                                .bg(hsla(0.55, 0.95, 0.64, pulse)),
                        ),
                ),
        )
        .into_any_element()
}
