// Copyright 2026 the zgx Authors
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! zgx: gradients dithered as Chrome draws an SVG's: each device pixel's
//! colour worked out at its centre, Skia's 8×8 ordered dither added to it
//! (in phase with the page's pixels) before it rounds. tiny-skia's gradient
//! shaders round each pixel undithered, a level off Chrome's at every other
//! pixel of a gradient.

use std::cell::Cell;

use wide::{f32x8, i32x8};

thread_local! {
    /// The page's device pixel the pixmap drawn into starts at, while one
    /// is drawn dithered (`render_dithered`); `None`: tiny-skia's shaders.
    static ORIGIN: Cell<Option<(i32, i32)>> = const { Cell::new(None) };
}

/// `draw` with gradients dithered in phase with `origin` (the page's pixel
/// the pixmap's first lies on), or `None` undithered.
pub(crate) fn with_origin<T>(origin: Option<(i32, i32)>, draw: impl FnOnce() -> T) -> T {
    let before = ORIGIN.with(|at| at.replace(origin));
    let drawn = draw();
    ORIGIN.with(|at| at.set(before));
    drawn
}

/// The origin gradients dither from now, if they do.
pub(crate) fn origin() -> Option<(i32, i32)> {
    ORIGIN.with(Cell::get)
}

/// Skia's gradient dither at device pixel (`x`, `y`): in levels, added to a
/// premultiplied colour before it rounds. Its table holds bytes,
/// (m/64 - 63/128 + 1/2) of 255 rounded, less half.
fn dither(x: i32, y: i32) -> f32 {
    let (x, y) = (x as u32 & 7, y as u32 & 7);
    let m = (y & 1) << 5 | (x & 1) << 4 | (y & 2) << 2 | (x & 2) << 1 | (y & 4) >> 1 | (x & 4) >> 2;
    let byte = ((m as f32 / 64. + 1. / 128.) * 255. + 0.5).floor();
    byte / 255. - 0.5
}

/// Where along a gradient a point in its own space lies.
pub(crate) enum Geometry {
    /// Along the line from (x1, y1) to (x2, y2).
    Linear { x1: f32, y1: f32, x2: f32, y2: f32 },
    /// Out from the focal circle (`fx`, `fy`, `fr`) to the circle (`cx`,
    /// `cy`, `r`): Skia's two-point conical gradient.
    Radial {
        fx: f32,
        fy: f32,
        fr: f32,
        cx: f32,
        cy: f32,
        r: f32,
    },
}

/// Pixels worked out at once (`Place::paint`): a row of the dither's.
const LANES: usize = 8;

/// A stretch of a gradient between two stops: its colour (unpremultiplied,
/// red, green and blue from 0 to 255, alpha from 0 to 1) at offset `from`,
/// and how much it changes from there each unit of offset.
#[derive(Clone, Copy)]
struct Stretch {
    from: f32,
    at: [f32; 4],
    slope: [f32; 4],
}

/// Draws a gradient over pixels `x0`, `y0` on of `dst`, as much of each as
/// `coverage` covers it (its alpha: the shape drawn opaque into a pixmap
/// whose first pixel is that one): each covered pixel's colour at its
/// centre (`to_gradient` maps `dst`'s pixels to the gradient's space),
/// `stops` (offset, unpremultiplied RGBA from 0 to 1) mixed unpremultiplied
/// and spread by `spread`, premultiplied, dithered in phase with `origin`
/// (the page's pixel `dst`'s first lies on) and rounded; then drawn over
/// what is there as tiny-skia draws a shader's colour (source over, scaled
/// by coverage). Worked out a row of eight pixels at a time, none where
/// nothing is covered. `None` (nothing drawn) for a gradient with no
/// stretch between stops, or a line of no length.
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw(
    geometry: &Geometry,
    stops: &[(f32, [f32; 4])],
    spread: tiny_skia::SpreadMode,
    to_gradient: tiny_skia::Transform,
    (x0, y0): (i32, i32),
    coverage: &tiny_skia::Pixmap,
    origin: (i32, i32),
    dst: &mut tiny_skia::PixmapMut,
) -> Option<()> {
    let (first, last) = (stops.first()?, stops.last()?);
    let scaled = |c: [f32; 4]| [c[0] * 255., c[1] * 255., c[2] * 255., c[3]];
    // Each pair's, offsets clamped to the first stop's and the last's.
    let stretches: Vec<Stretch> = stops
        .windows(2)
        .filter(|pair| pair[1].0 > pair[0].0)
        .map(|pair| {
            let ((a, from), (b, to)) = (
                (pair[0].0, scaled(pair[0].1)),
                (pair[1].0, scaled(pair[1].1)),
            );
            Stretch {
                from: a,
                at: from,
                slope: std::array::from_fn(|k| (to[k] - from[k]) / (b - a)),
            }
        })
        .collect();
    if stretches.is_empty() {
        return None;
    }
    let pattern: [f32; 64] = std::array::from_fn(|i| dither(i as i32 & 7, i as i32 >> 3));
    let tiny_skia::Transform {
        sx,
        kx,
        ky,
        sy,
        tx,
        ty,
    } = to_gradient;
    // Pixel (x, y)'s centre, counted from (x0, y0), in the gradient's space.
    let (gx, gy) = {
        let (x, y) = (x0 as f32 + 0.5, y0 as f32 + 0.5);
        (sx * x + kx * y + tx, ky * x + sy * y + ty)
    };
    let place = Place {
        stretches: &stretches,
        range: (first.0, last.0),
        pattern: &pattern,
        at: (x0, y0),
        phase: (origin.0 + x0, origin.1 + y0),
        coverage,
    };
    match *geometry {
        Geometry::Linear {
            x1: ax,
            y1: ay,
            x2: bx,
            y2: by,
        } => {
            let (dx, dy) = (bx - ax, by - ay);
            let span = dx * dx + dy * dy;
            if span.is_nan() || span <= 0. {
                return None;
            }
            // The offset at a pixel: `start + across * x + down * y`.
            let start = ((gx - ax) * dx + (gy - ay) * dy) / span;
            let across = (sx * dx + ky * dy) / span;
            let down = (kx * dx + sy * dy) / span;
            let lanes = f32x8::new(std::array::from_fn(|i| i as f32));
            let offsets = move |x: usize, y: usize| {
                let row = start + down * y as f32 + across * x as f32;
                lanes.mul_add(f32x8::splat(across), f32x8::splat(row))
            };
            place.spread(spread, offsets, dst);
        }
        Geometry::Radial {
            fx,
            fy,
            fr,
            cx,
            cy,
            r,
        } => {
            // The largest t whose circle (centre f + t(c - f), radius
            // fr + t(r - fr), not negative) passes through the point: a
            // root of a t² - 2 b t + c, NaN where none is.
            let (cdx, cdy, dr) = (cx - fx, cy - fy, r - fr);
            let a = cdx * cdx + cdy * cdy - dr * dr;
            let flat = a.abs() < 1e-6 * (cdx * cdx + cdy * cdy + dr * dr).max(1e-12);
            let over_a = f32x8::splat(1. / a);
            let lanes = f32x8::new(std::array::from_fn(|i| i as f32));
            let (cdx, cdy, a) = (f32x8::splat(cdx), f32x8::splat(cdy), f32x8::splat(a));
            let (fr, dr) = (f32x8::splat(fr), f32x8::splat(dr));
            let zero = f32x8::ZERO;
            let offsets = move |x: usize, y: usize| {
                let (x, y) = (lanes + f32x8::splat(x as f32), f32x8::splat(y as f32));
                let px = f32x8::splat(gx - fx) + x * f32x8::splat(sx) + y * f32x8::splat(kx);
                let py = f32x8::splat(gy - fy) + x * f32x8::splat(ky) + y * f32x8::splat(sy);
                let b = px * cdx + py * cdy + fr * dr;
                let c = px * px + py * py - fr * fr;
                let valid = |t: f32x8| (fr + t * dr).simd_ge(zero);
                if flat {
                    let t = c / (b + b);
                    return valid(t).select(t, f32x8::splat(f32::NAN));
                }
                let disc = b * b - a * c;
                let root = disc.max(zero).sqrt();
                let (t1, t2) = ((b + root) * over_a, (b - root) * over_a);
                let (high, low) = (t1.max(t2), t1.min(t2));
                let t = valid(high).select(high, low);
                (disc.simd_ge(zero) & valid(t)).select(t, f32x8::splat(f32::NAN))
            };
            place.spread(spread, offsets, dst);
        }
    }
    Some(())
}

/// What `draw` draws with, wherever it draws.
struct Place<'a> {
    stretches: &'a [Stretch],
    /// The first stop's offset and the last's.
    range: (f32, f32),
    pattern: &'a [f32; 64],
    at: (i32, i32),
    phase: (i32, i32),
    coverage: &'a tiny_skia::Pixmap,
}

impl Place<'_> {
    /// `paint`, its offsets spread by `spread`, from two stops or more.
    fn spread(
        &self,
        spread: tiny_skia::SpreadMode,
        offsets: impl Fn(usize, usize) -> f32x8,
        dst: &mut tiny_skia::PixmapMut,
    ) {
        let one = f32x8::ONE;
        let repeat = |t: f32x8| t - t.floor();
        // 0 to 1 and back each 2.
        let reflect = |t: f32x8| {
            let m = t - (t * f32x8::HALF).floor() * f32x8::splat(2.);
            one - (m - one).abs()
        };
        match (spread, self.stretches.len() == 1) {
            (tiny_skia::SpreadMode::Pad, true) => self.paint::<true>(&offsets, |t| t, dst),
            (tiny_skia::SpreadMode::Pad, false) => self.paint::<false>(&offsets, |t| t, dst),
            (tiny_skia::SpreadMode::Repeat, true) => self.paint::<true>(&offsets, repeat, dst),
            (tiny_skia::SpreadMode::Repeat, false) => self.paint::<false>(&offsets, repeat, dst),
            (tiny_skia::SpreadMode::Reflect, true) => self.paint::<true>(&offsets, reflect, dst),
            (tiny_skia::SpreadMode::Reflect, false) => self.paint::<false>(&offsets, reflect, dst),
        }
    }

    /// Each covered pixel: its offset (`offsets`, a row of eight at once,
    /// spread by `spread`), its colour there (`ONE`: from the one stretch),
    /// dithered, rounded and drawn over `dst`'s. Eight lanes at once, a
    /// pixel each.
    #[inline(always)]
    fn paint<const ONE: bool>(
        &self,
        offsets: &impl Fn(usize, usize) -> f32x8,
        spread: impl Fn(f32x8) -> f32x8,
        dst: &mut tiny_skia::PixmapMut,
    ) {
        let (width, height) = (
            self.coverage.width() as usize,
            self.coverage.height() as usize,
        );
        let stride = dst.width() as usize * 4;
        let (x0, y0) = (self.at.0 as usize, self.at.1 as usize);
        let cover = self.coverage.data();
        let out = dst.data_mut();
        let stretches = self.stretches;
        let (lo, hi) = (f32x8::splat(self.range.0), f32x8::splat(self.range.1));
        let (half, levels) = (f32x8::HALF, f32x8::splat(255.));
        // The one stretch's, or each lane's.
        let stretch = |at: f32x8| -> (f32x8, [f32x8; 4], [f32x8; 4]) {
            if ONE {
                let s = &stretches[0];
                return (
                    f32x8::splat(s.from),
                    s.at.map(f32x8::splat),
                    s.slope.map(f32x8::splat),
                );
            }
            let at = at.to_array();
            let each: [&Stretch; LANES] = std::array::from_fn(|i| {
                let mut k = 0;
                while k + 1 < stretches.len() && stretches[k + 1].from <= at[i] {
                    k += 1;
                }
                &stretches[k]
            });
            (
                f32x8::new(each.map(|s| s.from)),
                std::array::from_fn(|k| f32x8::new(each.map(|s| s.at[k]))),
                std::array::from_fn(|k| f32x8::new(each.map(|s| s.slope[k]))),
            )
        };
        for y in 0..height {
            let covered = &cover[y * width * 4..][..width * 4];
            let row = &mut out[(y0 + y) * stride + x0 * 4..][..width * 4];
            let dy = ((self.phase.1 + y as i32) & 7) as usize * 8;
            let dithers = f32x8::new(std::array::from_fn(|i| {
                self.pattern[dy + ((self.phase.0 + i as i32) & 7) as usize]
            })) + half;
            for x in (0..width).step_by(LANES) {
                let n = (width - x).min(LANES);
                let c: [u8; LANES] =
                    std::array::from_fn(|i| if i < n { covered[(x + i) * 4 + 3] } else { 0 });
                if u64::from_ne_bytes(c) == 0 {
                    continue;
                }
                let t = offsets(x, y);
                let at = spread(t).max(lo).min(hi);
                let (from, base, slope) = stretch(at);
                let f = at - from;
                let a = slope[3].mul_add(f, base[3]);
                let alpha = a.mul_add(levels, half).floor().max(f32x8::ZERO).min(levels);
                let level = |k: usize| {
                    (slope[k].mul_add(f, base[k]) * a + dithers)
                        .max(f32x8::ZERO)
                        .min(alpha)
                        .fast_trunc_int()
                };
                // RGBA, little-endian: each lane a pixel's bytes.
                let packed = level(0)
                    + level(1) * i32x8::splat(1 << 8)
                    + level(2) * i32x8::splat(1 << 16)
                    + alpha.fast_trunc_int() * i32x8::splat(1 << 24);
                let src: [[u8; 4]; LANES] = packed.to_array().map(i32::to_le_bytes);
                let nan = t.is_nan().to_bitmask();
                if n == LANES && c == [255; LANES] && src.iter().all(|p| p[3] == 255) {
                    row[x * 4..(x + LANES) * 4].copy_from_slice(src.as_flattened());
                    continue;
                }
                let pixels = &mut row[x * 4..(x + n) * 4];
                for (i, pixel) in pixels.chunks_exact_mut(4).enumerate() {
                    let (c, src) = (c[i], src[i]);
                    if c == 0 || nan >> i & 1 != 0 {
                        continue;
                    }
                    if c == 255 && src[3] == 255 {
                        pixel.copy_from_slice(&src);
                        continue;
                    }
                    // Source over, scaled by coverage, as tiny-skia's pipeline
                    // (its integer one, `lowp`) draws a shader's colour.
                    let div255 = |v: u16| ((v + 255) >> 8) as u8;
                    let src = match c {
                        255 => src,
                        c => src.map(|v| div255(v as u16 * c as u16)),
                    };
                    let keep = 255 - src[3] as u16;
                    for (to, from) in pixel.iter_mut().zip(src) {
                        *to = from + div255(*to as u16 * keep);
                    }
                }
            }
        }
    }
}
