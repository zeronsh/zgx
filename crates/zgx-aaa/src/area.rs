//! A path's exact covered area per pixel (`crate::fill_area`): its curves
//! flattened to within `FLAT` of a pixel, each line's signed area and cover
//! added to the cells it crosses, and each row summed left to right (as
//! font-rs accumulates). A pixel's coverage is the area inside the path
//! over it, as Chrome's GPU raster covers a rounded box or a circle
//! analytically, where Skia's CPU fill (`crate::fill`) puts edges on
//! quarter pixels.

use alloc::vec;
use alloc::vec::Vec;
#[allow(unused_imports)]
use core_maths::CoreFloat;

use crate::{FillRule, Mask, Verb};

/// How far a flattened curve may lie from the curve, in device pixels: its
/// chords cut inside a convex curve, and along a near-flat edge a pixel
/// loses that height of cover (0.02 cost 3 levels on a circle's top row).
const FLAT: f32 = 0.0025;
/// The most lines a curve is flattened into.
const MOST_STEPS: f32 = 512.;

/// `points` and `verbs` (device pixels, y down) filled by `rule`, each
/// pixel's coverage the area of the path over it, over the path's bounds
/// rounded out and cut to `clip` (left, top, right, bottom) if given.
pub(crate) fn fill_area(
    points: &[[f32; 2]],
    verbs: &[Verb],
    rule: FillRule,
    clip: Option<[i32; 4]>,
) -> Mask {
    with_scratch(|scratch| fill_in(points, verbs, rule, clip, scratch))
}

fn fill_in(
    points: &[[f32; 2]],
    verbs: &[Verb],
    rule: FillRule,
    clip: Option<[i32; 4]>,
    scratch: &mut Scratch,
) -> Mask {
    let mask = fill_kept(points, verbs, rule, clip, scratch);
    scratch.trim();
    mask
}

fn fill_kept(
    points: &[[f32; 2]],
    verbs: &[Verb],
    rule: FillRule,
    clip: Option<[i32; 4]>,
    scratch: &mut Scratch,
) -> Mask {
    let lines = &mut scratch.lines;
    flattened(points, verbs, lines);
    let Some([l, t, r, b]) = bounds(lines) else {
        return Mask::default();
    };
    // Worked out from the path's own corner, whatever the clip: a window of
    // it is the whole mask's pixels there, byte for byte (so tiles of a
    // raster meet without a seam).
    let (ox, oy) = (l.floor(), t.floor());
    let (mut left, mut top) = (ox as i64, oy as i64);
    let (mut right, mut bottom) = (r.ceil() as i64, b.ceil() as i64);
    if let Some([cl, ct, cr, cb]) = clip {
        left = left.max(cl.into());
        top = top.max(ct.into());
        right = right.min(cr.into());
        bottom = bottom.min(cb.into());
    }
    let (width, height) = (right - left, bottom - top);
    if width <= 0 || height <= 0 || width > u16::MAX.into() || height > u16::MAX.into() {
        return Mask::default();
    }
    // (The cells are left at 0 by the fill before, each cleared as read.)
    let n = (width * height) as usize;
    if scratch.acc.len() < n {
        scratch.acc.resize(n, 0);
    }
    scratch.spans.clear();
    scratch.spans.resize(height as usize, [u32::MAX, 0]);
    let mut cells = Cells {
        acc: &mut scratch.acc[..n],
        spans: &mut scratch.spans,
        from: [left - ox as i64, top - oy as i64],
        width,
        height,
    };
    for &[a, b] in scratch.lines.iter() {
        cells.line([a[0] - ox, a[1] - oy], [b[0] - ox, b[1] - oy]);
    }
    Mask {
        left: left as i32,
        top: top as i32,
        width: width as u32,
        height: height as u32,
        data: cells.coverage(rule),
    }
}

/// What a fill keeps between calls on a thread: its lines, its cells (all
/// 0 between fills) and each row's cells touched.
#[derive(Default)]
struct Scratch {
    lines: Vec<[[f32; 2]; 2]>,
    acc: Vec<i32>,
    spans: Vec<[u32; 2]>,
}

impl Scratch {
    /// Past this many bytes, dropped after the fill that grew it.
    const KEPT: usize = 256 << 10;

    fn trim(&mut self) {
        let bytes =
            self.lines.capacity() * 16 + self.acc.capacity() * 4 + self.spans.capacity() * 8;
        if bytes > Self::KEPT {
            *self = Scratch::default();
        }
    }
}

#[cfg(feature = "std")]
std::thread_local! {
    static SCRATCH: core::cell::RefCell<Scratch> = core::cell::RefCell::new(Scratch::default());
}

/// `f` with this thread's `Scratch` (a fresh one without `std`, or when
/// it's in use).
fn with_scratch<R>(f: impl FnOnce(&mut Scratch) -> R) -> R {
    #[cfg(feature = "std")]
    {
        SCRATCH.with(|scratch| match scratch.try_borrow_mut() {
            Ok(mut scratch) => f(&mut scratch),
            Err(_) => f(&mut Scratch::default()),
        })
    }
    #[cfg(not(feature = "std"))]
    {
        f(&mut Scratch::default())
    }
}

/// The path's contours as closed lists of lines into `lines`, its curves
/// flattened.
fn flattened(points: &[[f32; 2]], verbs: &[Verb], lines: &mut Vec<[[f32; 2]; 2]>) {
    lines.clear();
    let mut at = 0;
    let (mut start, mut last) = ([0f32; 2], [0f32; 2]);
    let mut open = false;
    let point = |at: &mut usize| {
        let p = points.get(*at).copied();
        *at += 1;
        p
    };
    for verb in verbs {
        match verb {
            Verb::Move => {
                if open && last != start {
                    lines.push([last, start]);
                }
                let Some(p) = point(&mut at) else { break };
                (start, last, open) = (p, p, true);
            }
            Verb::Line => {
                let Some(p) = point(&mut at) else { break };
                lines.push([last, p]);
                last = p;
            }
            Verb::Quad => {
                let (Some(c), Some(p)) = (point(&mut at), point(&mut at)) else {
                    break;
                };
                // Its deviation from its chord: a quarter of its control's
                // second difference.
                let dev = (last[0] - 2. * c[0] + p[0]).hypot(last[1] - 2. * c[1] + p[1]) / 4.;
                let n = steps(dev);
                let mut from = last;
                for i in 1..=n {
                    let t = i as f32 / n as f32;
                    let u = 1. - t;
                    let to = if i == n {
                        p
                    } else {
                        let at = |k: usize| u * u * last[k] + 2. * u * t * c[k] + t * t * p[k];
                        [at(0), at(1)]
                    };
                    lines.push([from, to]);
                    from = to;
                }
                last = p;
            }
            Verb::Cubic => {
                let (Some(c1), Some(c2), Some(p)) =
                    (point(&mut at), point(&mut at), point(&mut at))
                else {
                    break;
                };
                let second = |k: usize| {
                    (last[k] - 2. * c1[k] + c2[k])
                        .abs()
                        .max((c1[k] - 2. * c2[k] + p[k]).abs())
                };
                let dev = 0.75 * second(0).hypot(second(1));
                let n = steps(dev);
                let mut from = last;
                for i in 1..=n {
                    let t = i as f32 / n as f32;
                    let u = 1. - t;
                    let to = if i == n {
                        p
                    } else {
                        let at = |k: usize| {
                            u * u * u * last[k]
                                + 3. * u * u * t * c1[k]
                                + 3. * u * t * t * c2[k]
                                + t * t * t * p[k]
                        };
                        [at(0), at(1)]
                    };
                    lines.push([from, to]);
                    from = to;
                }
                last = p;
            }
            Verb::Close => {
                if open && last != start {
                    lines.push([last, start]);
                }
                last = start;
            }
        }
    }
    if open && last != start {
        lines.push([last, start]);
    }
    lines.retain(|[a, b]| a.iter().chain(b).all(|v| v.is_finite()));
}

/// How many lines keep a curve `dev` from its chord within `FLAT`.
fn steps(dev: f32) -> usize {
    (dev / FLAT).sqrt().ceil().clamp(1., MOST_STEPS) as usize
}

fn bounds(lines: &[[[f32; 2]; 2]]) -> Option<[f32; 4]> {
    let mut it = lines.iter().flatten();
    let first = it.next()?;
    let mut b = [first[0], first[1], first[0], first[1]];
    for p in it {
        b = [
            b[0].min(p[0]),
            b[1].min(p[1]),
            b[2].max(p[0]),
            b[3].max(p[1]),
        ];
    }
    Some(b)
}

/// A whole pixel's cover, in the cells' fixed point: summed as integers,
/// cells add up alike in any order.
const ONE: i32 = 1 << 16;

fn fixed(v: f32) -> i32 {
    (v * ONE as f32).round() as i32
}

/// Each pixel's signed area and cover, over a `width` by `height` window
/// `from` the path's corner: what lies left of it adds to the row's first
/// cell, what lies right of it to nothing it shows.
struct Cells<'a> {
    acc: &'a mut [i32],
    /// Each row's cells added to, first to past the last.
    spans: &'a mut [[u32; 2]],
    from: [i64; 2],
    width: i64,
    height: i64,
}

impl Cells<'_> {
    /// The line from `a` to `b`, from the path's corner: each row of the
    /// window it crosses worked out from its ends alone, as any window
    /// works it out.
    fn line(&mut self, a: [f32; 2], b: [f32; 2]) {
        if a[1] == b[1] {
            return;
        }
        let (d, p0, p1) = match a[1] < b[1] {
            true => (1f32, a, b),
            false => (-1f32, b, a),
        };
        let dxdy = (p1[0] - p0[0]) / (p1[1] - p0[1]);
        let (low, high) = (p0[0].min(p1[0]), p0[0].max(p1[0]));
        let x_at = |y: f32| (p0[0] + (y - p0[1]) * dxdy).clamp(low, high);
        let first = (p0[1].floor() as i64).max(self.from[1]);
        let last = (p1[1].ceil() as i64).min(self.from[1] + self.height);
        for y in first..last {
            let (top, bottom) = (y as f32, (y + 1) as f32);
            let (x, y0) = match p0[1] >= top {
                true => (p0[0], p0[1]),
                false => (x_at(top), top),
            };
            let (xnext, y1) = match p1[1] <= bottom {
                true => (p1[0], p1[1]),
                false => (x_at(bottom), bottom),
            };
            if y1 > y0 {
                self.row((y - self.from[1]) as usize, x, xnext, (y1 - y0) * d);
            }
        }
    }

    /// font-rs's `draw_line` over one row: `x` to `xnext` across it, `d` of
    /// it down. Its cells' share of `d` but the last are rounded, the last
    /// takes the rest: the row past the line sums to `d` exactly.
    fn row(&mut self, row: usize, x: f32, xnext: f32, d: f32) {
        let total = fixed(d);
        let (x0, x1) = match x < xnext {
            true => (x, xnext),
            false => (xnext, x),
        };
        let x0floor = x0.floor();
        let x0i = x0floor as i64;
        let x1ceil = x1.ceil();
        let x1i = x1ceil as i64;
        if x1i <= x0i + 1 {
            let xmf = 0.5 * (x + xnext) - x0floor;
            let first = fixed(d - d * xmf);
            self.add(row, x0i, first);
            self.add(row, x0i + 1, total - first);
            return;
        }
        let s = (x1 - x0).recip();
        let x0f = x0 - x0floor;
        let a0 = 0.5 * s * (1. - x0f) * (1. - x0f);
        let x1f = x1 - x1ceil + 1.;
        let am = 0.5 * s * x1f * x1f;
        let q0 = fixed(d * a0);
        self.add(row, x0i, q0);
        if x1i == x0i + 2 {
            let q1 = fixed(d * (1. - a0 - am));
            self.add(row, x0i + 1, q1);
            self.add(row, x1i, total - q0 - q1);
            return;
        }
        let a1 = s * (1.5 - x0f);
        let q1 = fixed(d * (a1 - a0));
        self.add(row, x0i + 1, q1);
        let n = x1i - x0i - 3;
        let qs = fixed(d * s);
        self.add_run(row, x0i + 2, n, qs);
        let a2 = a1 + n as f32 * s;
        let ql = fixed(d * (1. - a2 - am));
        self.add(row, x1i - 1, ql);
        let rest = i64::from(total) - i64::from(q0) - i64::from(q1) - n * i64::from(qs);
        self.add(row, x1i, (rest - i64::from(ql)) as i32);
    }

    fn add(&mut self, row: usize, column: i64, v: i32) {
        let at = (column - self.from[0]).max(0);
        if at < self.width {
            let cell = &mut self.acc[row * self.width as usize + at as usize];
            *cell = cell.wrapping_add(v);
            self.touch(row, at as u32, at as u32 + 1);
        }
    }

    fn touch(&mut self, row: usize, from: u32, to: u32) {
        let span = &mut self.spans[row];
        *span = [span[0].min(from), span[1].max(to)];
    }

    /// `v` to each of `n` cells from `column`: those left of the window as
    /// one.
    fn add_run(&mut self, row: usize, column: i64, n: i64, v: i32) {
        let left = (self.from[0] - column).clamp(0, n);
        if left > 0 {
            self.add(row, self.from[0], (left * i64::from(v)) as i32);
        }
        let (start, end) = (
            (column + left - self.from[0]),
            (column + n - self.from[0]).min(self.width),
        );
        let (start, end) = (start.max(0), end.max(0));
        if start >= end {
            return;
        }
        let base = row * self.width as usize;
        for cell in &mut self.acc[base + start as usize..base + end as usize] {
            *cell = cell.wrapping_add(v);
        }
        self.touch(row, start as u32, end as u32);
    }

    /// Each row summed left to right, its winding folded by `rule`, each
    /// cell left 0 for the next fill. Only the cells a line added to are
    /// read: where none did (inside, or out), the pixels are the last one's,
    /// filled as a run.
    fn coverage(&mut self, rule: FillRule) -> Vec<u8> {
        let byte = |sum: i32| {
            let winding = sum.unsigned_abs();
            let cover = match rule {
                FillRule::NonZero => winding.min(ONE as u32),
                FillRule::EvenOdd => {
                    let folded = winding % (2 * ONE as u32);
                    folded.min(2 * ONE as u32 - folded)
                }
            };
            ((cover * 255 + ONE as u32 / 2) >> 16) as u8
        };
        let width = self.width as usize;
        let mut out = vec![0; self.acc.len()];
        let rows = self
            .acc
            .chunks_exact_mut(width)
            .zip(out.chunks_exact_mut(width));
        for ((row, out), &[from, to]) in rows.zip(self.spans.iter()) {
            let (from, to) = (from as usize, to as usize);
            if from >= to {
                continue;
            }
            let (mut sum, mut x) = (0i32, from);
            while x < to {
                if row[x] != 0 {
                    sum = sum.wrapping_add(row[x]);
                    row[x] = 0;
                    out[x] = byte(sum);
                    x += 1;
                    continue;
                }
                let mut end = x + 1;
                while end + 16 <= to && row[end..end + 16].iter().fold(0, |a, &c| a | c) == 0 {
                    end += 16;
                }
                while end < to && row[end] == 0 {
                    end += 1;
                }
                let last = byte(sum);
                if last != 0 {
                    out[x..end].fill(last);
                }
                x = end;
            }
            let last = byte(sum);
            if last != 0 {
                out[to..].fill(last);
            }
        }
        out
    }
}
