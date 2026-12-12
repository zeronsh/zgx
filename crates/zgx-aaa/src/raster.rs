// SPDX-License-Identifier: BSD-3-Clause
//
// zgx-aaa: a path's coverage as Skia fills it anti-aliased into an A8 mask
// (`skcpu::Draw::drawPath` -> `SkScan::AntiFillPath` ->
// `SkScan::AAAFillPath`, analytic anti-aliasing), nonzero or even-odd. Taken
// from zgx-cosmic-text's glyph fill (vendor/cosmic-text/src/aaa.rs). A port of Skia's src/core/SkScan_AAAPath.cpp, SkAnalyticEdge.{h,cpp},
// SkEdgeBuilder.cpp (the analytic builder), SkGeometry.cpp (chopping at y
// extrema), SkPathPriv.cpp (convexity, rect contours), SkAlphaRuns.h,
// SkBlitter.cpp (`blitFatAntiRect`), SkBlitter_A8.cpp and SkTSort.h, with
// their integer and fixed-point arithmetic kept exactly, so a mask is
// Skia's byte for byte.
//
// Skia's licence:
//
// Copyright (c) 2011 Google Inc. All rights reserved.
// Copyright 2006 The Android Open Source Project
// Copyright 2016 The Android Open Source Project
//
// Redistribution and use in source and binary forms, with or without
// modification, are permitted provided that the following conditions are
// met:
//
//   * Redistributions of source code must retain the above copyright
//     notice, this list of conditions and the following disclaimer.
//
//   * Redistributions in binary form must reproduce the above copyright
//     notice, this list of conditions and the following disclaimer in
//     the documentation and/or other materials provided with the
//     distribution.
//
//   * Neither the name of the copyright holder nor the names of its
//     contributors may be used to endorse or promote products derived
//     from this software without specific prior written permission.
//
// THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS
// "AS IS" AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT
// LIMITED TO, THE IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR
// A PARTICULAR PURPOSE ARE DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT
// OWNER OR CONTRIBUTORS BE LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL,
// SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES (INCLUDING, BUT NOT
// LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES; LOSS OF USE,
// DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER CAUSED AND ON ANY
// THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY, OR TORT
// (INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE
// OF THIS SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.

use alloc::{vec, vec::Vec};
#[allow(unused_imports)]
use core_maths::CoreFloat;

use core::cmp::Ordering;

use crate::{FillRule, Mask, Verb};

/// `points` and `verbs` filled by `rule` into a mask over their bounds,
/// rounded out and cut to `clip` (see `crate::fill`).
pub(crate) fn fill(
    points: &[[f32; 2]],
    verbs: &[Verb],
    rule: FillRule,
    clip: Option<[i32; 4]>,
) -> Mask {
    with_scratch(|scratch| {
        // The path in the scratch's vectors, given back after.
        let mut path = Path {
            pts: core::mem::take(&mut scratch.pts),
            verbs: core::mem::take(&mut scratch.verbs),
        };
        path.pts.clear();
        path.verbs.clear();
        path.pts.reserve(points.len() + 1);
        path.verbs.reserve(verbs.len() + 1);
        any_path(&mut path, points, verbs);
        let mask = path_mask(&mut path, scratch, rule == FillRule::EvenOdd, clip);
        (scratch.pts, scratch.verbs) = (path.pts, path.verbs);
        scratch.trim();
        mask
    })
}

/// `path` filled into a mask over its bounds (`GenerateImageFromPath`'s),
/// cut to `clip`: the mask is the device's window there, the scan's own
/// clip (`SkScan`'s), its edges clamped to it and their winding kept.
fn path_mask(
    path: &mut Path,
    scratch: &mut Scratch,
    even_odd: bool,
    clip: Option<[i32; 4]>,
) -> Mask {
    let Some(bounds) = Rect::bounds(&path.pts) else {
        return Mask::default();
    };
    let ir = bounds.round_out();
    if let Some(clip) = clip {
        return clipped_mask(path, scratch, (bounds, ir), even_odd, clip);
    }
    let (width, height) = (ir.r - ir.l, ir.b - ir.t);
    if width <= 0 || height <= 0 || width > u16::MAX as i32 || height > u16::MAX as i32 {
        return Mask::default();
    }
    // Drawn at the mask's origin.
    let (tx, ty) = (-(ir.l as f32), -(ir.t as f32));
    for p in &mut path.pts {
        p.x += tx;
        p.y += ty;
    }
    let bounds = Rect {
        l: bounds.l + tx,
        t: bounds.t + ty,
        r: bounds.r + tx,
        b: bounds.b + ty,
    };
    let raw = Raw::new(path, bounds, even_odd);
    let data = anti_fill_path(&raw, scratch, width, height);
    Mask {
        left: ir.l,
        top: ir.t,
        width: width as u32,
        height: height as u32,
        data,
    }
}

/// `path_mask` cut to `clip`, byte for byte its window: the scan runs as
/// unclipped (its clip the path's own bounds, `ir`, rounded out), only the
/// rows it fills landing on a device the window's size. Paths the mask
/// blitter takes (small ones) are filled whole and cropped.
fn clipped_mask(
    path: &mut Path,
    scratch: &mut Scratch,
    (bounds, ir): (Rect, IRect),
    even_odd: bool,
    [l, t, r, b]: [i32; 4],
) -> Mask {
    let window = IRect {
        l: ir.l.max(l),
        t: ir.t.max(t),
        r: ir.r.min(r),
        b: ir.b.min(b),
    };
    let (width, height) = (window.r - window.l, window.b - window.t);
    if width <= 0 || height <= 0 {
        return Mask::default();
    }
    let whole_size = (ir.r - ir.l, ir.b - ir.t);
    let at_origin = IRect {
        l: 0,
        t: 0,
        r: whole_size.0,
        b: whole_size.1,
    };
    if window == ir
        || (MaskRows::can_handle(&at_origin)
            && whole_size.0 <= u16::MAX as i32
            && whole_size.1 <= u16::MAX as i32)
    {
        let whole = path_mask(path, scratch, even_odd, None);
        return crop(&whole, window);
    }
    if width > u16::MAX as i32 || height > u16::MAX as i32 {
        return Mask::default();
    }
    // Drawn at the path's own origin, as unclipped; the device its window.
    let (tx, ty) = (-(ir.l as f32), -(ir.t as f32));
    for p in &mut path.pts {
        p.x += tx;
        p.y += ty;
    }
    let bounds = Rect {
        l: bounds.l + tx,
        t: bounds.t + ty,
        r: bounds.r + tx,
        b: bounds.b + ty,
    };
    let device = IRect {
        l: window.l - ir.l,
        t: window.t - ir.t,
        r: window.r - ir.l,
        b: window.b - ir.t,
    };
    let raw = Raw::new(path, bounds, even_odd);
    let mut data = vec![0; (width * height) as usize];
    runs_fill(&raw, scratch, &at_origin, &mut data, &device);
    Mask {
        left: window.l,
        top: window.t,
        width: width as u32,
        height: height as u32,
        data,
    }
}

/// `mask`'s pixels within `window`, as a mask of its own.
fn crop(mask: &Mask, window: IRect) -> Mask {
    let (width, height) = (window.r - window.l, window.b - window.t);
    let mut data = vec![0; (width * height) as usize];
    for y in 0..height {
        for x in 0..width {
            let (mx, my) = (window.l + x - mask.left, window.t + y - mask.top);
            if mx >= 0 && my >= 0 && mx < mask.width as i32 && my < mask.height as i32 {
                data[(y * width + x) as usize] =
                    mask.data[(my as u32 * mask.width + mx as u32) as usize];
            }
        }
    }
    Mask {
        left: window.l,
        top: window.t,
        width: width as u32,
        height: height as u32,
        data,
    }
}

/// Whether Skia finds `points` and `verbs` convex (`SkPath::isConvex`).
pub(crate) fn is_convex_path(points: &[[f32; 2]], verbs: &[Verb]) -> bool {
    let mut path = Path {
        pts: Vec::with_capacity(points.len() + 1),
        verbs: Vec::with_capacity(verbs.len() + 1),
    };
    any_path(&mut path, points, verbs);
    is_convex(&path.pts, &path.verbs)
}

/// `points` and `verbs` into `path` as `SkPathBuilder` takes them, as far as
/// there are points: a close with nothing open dropped, a verb after a close
/// opening again where that contour began.
fn any_path(path: &mut Path, points: &[[f32; 2]], verbs: &[Verb]) {
    let point = |p: &[f32; 2]| P { x: p[0], y: p[1] };
    let (mut at, mut open) = (0, false);
    let mut last_move = 0;
    for verb in verbs {
        match verb {
            Verb::Move => {
                if at >= points.len() {
                    break;
                }
                last_move = path.pts.len();
                path.pts.push(point(&points[at]));
                path.verbs.push(PVerb::Move);
                at += 1;
                open = true;
            }
            Verb::Close => {
                if open {
                    path.verbs.push(PVerb::Close);
                    open = false;
                }
            }
            verb => {
                let (n, v) = match verb {
                    Verb::Line => (1, PVerb::Line),
                    Verb::Quad => (2, PVerb::Quad),
                    _ => (3, PVerb::Cubic),
                };
                if at + n > points.len() {
                    break;
                }
                if !open {
                    if path.pts.is_empty() {
                        break;
                    }
                    let p = path.pts[last_move];
                    last_move = path.pts.len();
                    path.pts.push(p);
                    path.verbs.push(PVerb::Move);
                    open = true;
                }
                path.pts.extend(points[at..at + n].iter().map(point));
                at += n;
                path.verbs.push(v);
            }
        }
    }
}

/// What a fill needs beside its mask, kept from fill to fill on a
/// thread (`with_scratch`): its path, its edges, the order they were sorted
/// in and a row of runs.
#[derive(Default)]
struct Scratch {
    pts: Vec<P>,
    verbs: Vec<PVerb>,
    edges: Vec<Edge>,
    list: Vec<u32>,
    row: Vec<u8>,
}

impl Scratch {
    /// Bytes kept past a glyph that needed more (a huge one's), let go.
    const KEPT: usize = 64 << 10;

    fn trim(&mut self) {
        let bytes = self.pts.capacity() * core::mem::size_of::<P>()
            + self.verbs.capacity()
            + self.edges.capacity() * core::mem::size_of::<Edge>()
            + self.list.capacity() * 4
            + self.row.capacity();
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

// ---------------------------------------------------------------------------
// Paths.

#[derive(Clone, Copy, PartialEq, Debug)]
struct P {
    x: f32,
    y: f32,
}

impl P {
    fn sub(self, o: P) -> P {
        P {
            x: self.x - o.x,
            y: self.y - o.y,
        }
    }
    fn cross(self, o: P) -> f32 {
        self.x * o.y - self.y * o.x
    }
    fn dot(self, o: P) -> f32 {
        self.x * o.x + self.y * o.y
    }
    fn is_finite(self) -> bool {
        self.x.is_finite() && self.y.is_finite()
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum PVerb {
    Move,
    Line,
    Quad,
    Cubic,
    Close,
}

struct Path {
    pts: Vec<P>,
    verbs: Vec<PVerb>,
}

#[derive(Clone, Copy, Debug)]
struct Rect {
    l: f32,
    t: f32,
    r: f32,
    b: f32,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct IRect {
    l: i32,
    t: i32,
    r: i32,
    b: i32,
}

impl IRect {
    fn width(&self) -> i32 {
        self.r - self.l
    }
    fn height(&self) -> i32 {
        self.b - self.t
    }
    fn is_empty(&self) -> bool {
        self.l >= self.r || self.t >= self.b
    }
}

/// `v.floor() as i32` without libm's `floorf` (baseline x86-64 has no
/// instruction for it): the truncation, one less if that's above `v`.
#[inline]
fn floor_to_i32(v: f32) -> i32 {
    let t = v as i32;
    if t as f32 > v { t.saturating_sub(1) } else { t }
}

/// `v.ceil() as i32`, as `floor_to_i32`.
#[inline]
fn ceil_to_i32(v: f32) -> i32 {
    let t = v as i32;
    if (t as f32) < v {
        t.saturating_add(1)
    } else {
        t
    }
}

impl Rect {
    /// `SkRect::Bounds`: none for no points or a point not finite. As
    /// Skia finds it: a product of zero and every coordinate, a NaN once
    /// one isn't finite, and the least and most by comparison (a zero's
    /// sign aside, as `min` and `max` give them; only `round_out` reads
    /// them).
    fn bounds(pts: &[P]) -> Option<Rect> {
        let first = *pts.first()?;
        let mut r = Rect {
            l: first.x,
            t: first.y,
            r: first.x,
            b: first.y,
        };
        let mut accum = 0.0_f32;
        for p in pts {
            accum *= p.x;
            accum *= p.y;
            r.l = if p.x < r.l { p.x } else { r.l };
            r.t = if p.y < r.t { p.y } else { r.t };
            r.r = if p.x > r.r { p.x } else { r.r };
            r.b = if p.y > r.b { p.y } else { r.b };
        }
        if accum.is_nan() {
            return None;
        }
        Some(r)
    }

    fn round_out(&self) -> IRect {
        IRect {
            l: floor_to_i32(self.l),
            t: floor_to_i32(self.t),
            r: ceil_to_i32(self.r),
            b: ceil_to_i32(self.b),
        }
    }

    /// `SkRect::intersect`.
    fn intersect(&mut self, o: &Rect) -> bool {
        let l = self.l.max(o.l);
        let r = self.r.min(o.r);
        let t = self.t.max(o.t);
        let b = self.b.min(o.b);
        if !(l < r && t < b) {
            return false;
        }
        *self = Rect { l, t, r, b };
        true
    }
}

const SEG_LINE: u8 = 1;
const SEG_QUAD: u8 = 2;
const SEG_CUBIC: u8 = 8;

/// `SkPathRaw` of the path as drawn: its convexity resolved.
struct Raw<'a> {
    pts: &'a [P],
    verbs: &'a [PVerb],
    bounds: Rect,
    convex: bool,
    segments: u8,
    /// Filled even-odd (else nonzero).
    even_odd: bool,
}

impl<'a> Raw<'a> {
    fn new(path: &'a Path, bounds: Rect, even_odd: bool) -> Self {
        let mut segments = 0;
        for v in &path.verbs {
            segments |= match v {
                PVerb::Line => SEG_LINE,
                PVerb::Quad => SEG_QUAD,
                PVerb::Cubic => SEG_CUBIC,
                _ => 0,
            };
        }
        Raw {
            pts: &path.pts,
            verbs: &path.verbs,
            bounds,
            convex: is_convex(&path.pts, &path.verbs),
            segments,
            even_odd,
        }
    }
}

/// `SkPathPriv::ComputeConvexity`, as `SkPathConvexity_IsConvex` reads it.
fn is_convex(points: &[P], verbs: &[PVerb]) -> bool {
    let mut n_verbs = verbs.len();
    let mut n_pts = points.len();
    while n_verbs > 0 && verbs[n_verbs - 1] == PVerb::Move {
        n_verbs -= 1;
        n_pts -= 1;
    }
    let (points, verbs) = (&points[..n_pts], &verbs[..n_verbs]);
    if verbs.is_empty() {
        return true;
    }
    if has_second_contour(verbs) {
        return false;
    }
    if is_concave_by_sign(points) {
        return false;
    }
    let mut contours = 0;
    let mut needs_close = false;
    let mut state = Convexicator::default();
    let mut at = 0usize;
    for &verb in verbs {
        let count = match verb {
            PVerb::Move | PVerb::Close => 0,
            PVerb::Line => 1,
            PVerb::Quad => 2,
            PVerb::Cubic => 3,
        };
        if contours == 0 {
            if verb == PVerb::Move {
                state.set_move_pt(points[at]);
            } else {
                contours += 1;
                needs_close = true;
            }
        }
        if contours == 1 {
            if verb == PVerb::Close || verb == PVerb::Move {
                if !state.close() {
                    return false;
                }
                needs_close = false;
                contours += 1;
            } else {
                for i in 0..count {
                    if !state.add_pt(points[at + i]) {
                        return false;
                    }
                }
            }
        } else if verb != PVerb::Move {
            return false;
        }
        at += match verb {
            PVerb::Move => 1,
            _ => count,
        };
    }
    if needs_close && !state.close() {
        return false;
    }
    !(state.first_dir == FirstDir::Unknown && state.reversals >= 3)
}

/// Whether a verb draws after the first contour ends: the loop of
/// `is_convex` gives up there (a path of two contours isn't convex), sooner
/// found by the verbs alone.
fn has_second_contour(verbs: &[PVerb]) -> bool {
    let mut drawn = false;
    for (i, &verb) in verbs.iter().enumerate() {
        let ends = match verb {
            PVerb::Move => drawn,
            PVerb::Close => true,
            _ => false,
        };
        if ends {
            return verbs[i + 1..].iter().any(|&v| v != PVerb::Move);
        }
        drawn |= verb != PVerb::Move;
    }
    false
}

fn is_concave_by_sign(points: &[P]) -> bool {
    if points.len() <= 3 {
        return false;
    }
    let first = points[0];
    let mut curr = first;
    let (mut dxes, mut dyes) = (0, 0);
    let (mut last_sx, mut last_sy) = (2, 2);
    let mut step = |p: P, curr: &mut P| -> bool {
        let v = p.sub(*curr);
        if !(v.x == 0. && v.y == 0.) {
            if !v.is_finite() {
                return true;
            }
            let sx = (v.x < 0.) as i32;
            let sy = (v.y < 0.) as i32;
            dxes += (sx != last_sx) as i32;
            dyes += (sy != last_sy) as i32;
            if dxes > 3 || dyes > 3 {
                return true;
            }
            last_sx = sx;
            last_sy = sy;
        }
        *curr = p;
        false
    };
    for &p in &points[1..] {
        if step(p, &mut curr) {
            return true;
        }
    }
    step(first, &mut curr)
}

#[derive(Clone, Copy, PartialEq, Eq, Default)]
enum FirstDir {
    #[default]
    Unknown,
    Cw,
    Ccw,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum DirChange {
    Unknown,
    Left,
    Right,
    Straight,
    Backwards,
    Invalid,
}

struct Convexicator {
    first_pt: P,
    first_vec: P,
    last_pt: P,
    last_vec: P,
    expected: DirChange,
    first_dir: FirstDir,
    reversals: i32,
}

impl Default for Convexicator {
    fn default() -> Self {
        let zero = P { x: 0., y: 0. };
        Convexicator {
            first_pt: zero,
            first_vec: zero,
            last_pt: zero,
            last_vec: zero,
            expected: DirChange::Invalid,
            first_dir: FirstDir::Unknown,
            reversals: 0,
        }
    }
}

impl Convexicator {
    fn set_move_pt(&mut self, p: P) {
        self.first_pt = p;
        self.last_pt = p;
        self.expected = DirChange::Invalid;
    }

    fn add_pt(&mut self, p: P) -> bool {
        if self.last_pt == p {
            return true;
        }
        if self.first_pt == self.last_pt
            && self.expected == DirChange::Invalid
            && self.last_vec.x == 0.
            && self.last_vec.y == 0.
        {
            self.last_vec = p.sub(self.last_pt);
            self.first_vec = self.last_vec;
        } else if !self.add_vec(p.sub(self.last_pt)) {
            return false;
        }
        self.last_pt = p;
        true
    }

    fn close(&mut self) -> bool {
        self.add_pt(self.first_pt) && self.add_vec(self.first_vec)
    }

    fn direction_change(&self, v: P) -> DirChange {
        let cross = self.last_vec.cross(v);
        if !cross.is_finite() {
            return DirChange::Unknown;
        }
        if cross == 0. {
            return if self.last_vec.dot(v) < 0. {
                DirChange::Backwards
            } else {
                DirChange::Straight
            };
        }
        if cross > 0. {
            DirChange::Right
        } else {
            DirChange::Left
        }
    }

    fn add_vec(&mut self, v: P) -> bool {
        let dir = self.direction_change(v);
        match dir {
            DirChange::Left | DirChange::Right => {
                if self.expected == DirChange::Invalid {
                    self.expected = dir;
                    self.first_dir = if dir == DirChange::Right {
                        FirstDir::Cw
                    } else {
                        FirstDir::Ccw
                    };
                } else if dir != self.expected {
                    self.first_dir = FirstDir::Unknown;
                    return false;
                }
                self.last_vec = v;
            }
            DirChange::Straight => {}
            DirChange::Backwards => {
                self.last_vec = v;
                self.reversals += 1;
                return self.reversals < 3;
            }
            DirChange::Unknown | DirChange::Invalid => return false,
        }
        true
    }
}

/// `SkPathRaw::isRect` (`SkPathPriv::IsRectContour`, not partial).
fn is_rect(raw: &Raw) -> Option<Rect> {
    let (pts, vbs) = (raw.pts, raw.verbs);
    if raw.segments != SEG_LINE || pts.len() < 4 || vbs.len() < 4 {
        return None;
    }
    // The trivial rect.
    if pts.len() == 4
        && vbs
            == [
                PVerb::Move,
                PVerb::Line,
                PVerb::Line,
                PVerb::Line,
                PVerb::Close,
            ]
    {
        let v0 = pts[1].sub(pts[0]);
        let v1 = pts[2].sub(pts[1]);
        let v2 = pts[3].sub(pts[2]);
        let v3 = pts[0].sub(pts[3]);
        let ortho = |a: P, b: P| ((a.x == 0.) ^ (b.x == 0.)) & ((a.y == 0.) ^ (b.y == 0.));
        if ((v0.x == 0.) ^ (v0.y == 0.)) & ortho(v0, v1) & ortho(v1, v2) & ortho(v2, v3) {
            let (a, b) = (pts[0], pts[2]);
            return Some(Rect {
                l: a.x.min(b.x),
                t: a.y.min(b.y),
                r: a.x.max(b.x),
                b: a.y.max(b.y),
            });
        }
        return None;
    }
    let make_dir =
        |dx: f32, dy: f32| -> i32 { ((dx != 0.) as i32) | (((dx > 0. || dy > 0.) as i32) << 1) };
    let mut corners = 0;
    let mut line_start = P { x: 0., y: 0. };
    let mut first_pt: Option<usize> = None;
    let mut last_pt: Option<usize> = None;
    let mut first_corner = P { x: 0., y: 0. };
    let mut third_corner = P { x: 0., y: 0. };
    let mut at = 0usize;
    let mut directions = [-1i32; 5];
    let mut closed_or_moved = false;
    let mut auto_close = false;
    for &verb in vbs {
        match verb {
            PVerb::Close | PVerb::Line => {
                if verb == PVerb::Close {
                    auto_close = true;
                } else {
                    last_pt = Some(at);
                }
                let line_end = if verb == PVerb::Close {
                    pts[first_pt?]
                } else {
                    at += 1;
                    pts[at - 1]
                };
                let delta = line_end.sub(line_start);
                if delta.x != 0. && delta.y != 0. {
                    return None;
                }
                if !delta.is_finite() {
                    return None;
                }
                if line_start == line_end {
                    continue;
                }
                let next = make_dir(delta.x, delta.y);
                if corners == 0 {
                    directions[0] = next;
                    corners = 1;
                    closed_or_moved = false;
                    line_start = line_end;
                    continue;
                }
                if closed_or_moved {
                    return None;
                }
                if auto_close && next == directions[0] {
                    continue;
                }
                closed_or_moved = auto_close;
                if directions[corners - 1] == next {
                    if corners == 3 && verb == PVerb::Line {
                        third_corner = line_end;
                    }
                    line_start = line_end;
                    continue;
                }
                directions[corners] = next;
                corners += 1;
                match corners {
                    2 => first_corner = line_start,
                    3 => {
                        if (directions[0] ^ directions[2]) != 2 {
                            return None;
                        }
                        third_corner = line_end;
                    }
                    4 => {
                        if (directions[1] ^ directions[3]) != 2 {
                            return None;
                        }
                    }
                    _ => return None,
                }
                line_start = line_end;
            }
            PVerb::Quad | PVerb::Cubic => return None,
            PVerb::Move => {
                if corners == 0 {
                    first_pt = Some(at);
                } else {
                    let close = pts[first_pt?].sub(pts[last_pt?]);
                    if close.x != 0. && close.y != 0. {
                        return None;
                    }
                }
                line_start = pts[at];
                at += 1;
                closed_or_moved = true;
            }
        }
    }
    if !(3..=4).contains(&corners) {
        return None;
    }
    let close = pts[first_pt?].sub(pts[last_pt?]);
    if close.x != 0. && close.y != 0. {
        return None;
    }
    let (a, b) = (first_corner, third_corner);
    Some(Rect {
        l: a.x.min(b.x),
        t: a.y.min(b.y),
        r: a.x.max(b.x),
        b: a.y.max(b.y),
    })
}

// ---------------------------------------------------------------------------
// Fixed point (SkFixed 16.16, SkFDot6 26.6).

type Fixed = i32;
const FIXED1: Fixed = 1 << 16;
const FIXED_HALF: Fixed = 1 << 15;
const MAX_S32: i32 = i32::MAX;
const MIN_S32: i32 = -i32::MAX;
const ACCURACY: i32 = 2;

#[inline]
fn pin_s32(x: i64) -> i32 {
    if x < MIN_S32 as i64 {
        MIN_S32
    } else if x > MAX_S32 as i64 {
        MAX_S32
    } else {
        x as i32
    }
}
#[inline]
fn sat_add(a: i32, b: i32) -> i32 {
    pin_s32(a as i64 + b as i64)
}
#[inline]
fn sat_sub(a: i32, b: i32) -> i32 {
    pin_s32(a as i64 - b as i64)
}
#[inline]
fn shl(v: i32, s: i32) -> i32 {
    ((v as u32) << s) as i32
}
#[inline]
fn fixed_mul(a: Fixed, b: Fixed) -> Fixed {
    ((a as i64 * b as i64) >> 16) as i32
}
#[inline]
fn floor_to_int(x: Fixed) -> i32 {
    x >> 16
}
#[inline]
fn ceil_to_int(x: Fixed) -> i32 {
    x.wrapping_add(FIXED1 - 1) >> 16
}
#[inline]
fn round_to_int(x: Fixed) -> i32 {
    x.wrapping_add(FIXED_HALF) >> 16
}
#[inline]
fn round_to_fixed(x: Fixed) -> Fixed {
    ((x as u32).wrapping_add(FIXED_HALF as u32) & 0xFFFF_0000) as i32
}
#[inline]
fn ceil_to_fixed(x: Fixed) -> Fixed {
    ((x as u32).wrapping_add(FIXED1 as u32 - 1) & 0xFFFF_0000) as i32
}
#[inline]
fn floor_to_fixed(x: Fixed) -> Fixed {
    ((x as u32) & 0xFFFF_0000) as i32
}
#[inline]
fn int_to_fixed(n: i32) -> Fixed {
    ((n as u32) << 16) as i32
}
#[inline]
fn fdot6_to_fixed(x: i32) -> Fixed {
    shl(x, 10)
}
#[inline]
fn fixed_to_fdot6(x: Fixed) -> i32 {
    x >> 10
}
#[inline]
fn fdot6_round(x: i32) -> i32 {
    x.wrapping_add(32) >> 6
}
#[inline]
fn fixed_div(n: i32, d: i32) -> Fixed {
    let q = ((n as i64) << 16) / d as i64;
    q.clamp(MIN_S32 as i64, MAX_S32 as i64) as i32
}
#[inline]
fn fdot6_div(a: i32, b: i32) -> Fixed {
    if a as i16 as i32 == a {
        shl(a, 16).wrapping_div(b)
    } else {
        fixed_div(a, b)
    }
}
#[inline]
fn snap_y(y: Fixed) -> Fixed {
    (((y as u32).wrapping_add((FIXED1 >> (ACCURACY + 1)) as u32) >> (16 - ACCURACY))
        << (16 - ACCURACY)) as i32
}
/// `std::clamp` as compiled: no check that `lo <= hi`.
#[inline]
fn clamp_c(v: i32, lo: i32, hi: i32) -> i32 {
    if v < lo {
        lo
    } else if hi < v {
        hi
    } else {
        v
    }
}

const INVERSE_TABLE_SIZE: i32 = 1024;

/// `SkAnalyticEdge`'s table of 1/x for x in `FDot6`: `2^22 / x`, truncated,
/// for x in `-1024..=1024`.
static INVERSE: [Fixed; 2 * INVERSE_TABLE_SIZE as usize + 1] = {
    let mut table = [0; 2 * INVERSE_TABLE_SIZE as usize + 1];
    let mut i = 0;
    while i < table.len() {
        let x = i as i32 - INVERSE_TABLE_SIZE;
        if x != 0 {
            table[i] = 4_194_304 / x;
        }
        i += 1;
    }
    table
};

#[inline]
fn quick_inverse(x: i32) -> Fixed {
    INVERSE[(x + INVERSE_TABLE_SIZE) as usize]
}

fn quick_div(a: i32, b: i32) -> Fixed {
    const MIN_BITS: i32 = 3;
    const MAX_ABS_A: i32 = 1 << (31 - (22 - MIN_BITS));
    let (abs_a, abs_b) = (a.wrapping_abs(), b.wrapping_abs());
    if ((1 << MIN_BITS)..INVERSE_TABLE_SIZE).contains(&abs_b) && abs_a < MAX_ABS_A {
        return a.wrapping_mul(quick_inverse(b)) >> 6;
    }
    fdot6_div(a, b)
}

// ---------------------------------------------------------------------------
// Analytic edges.

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Line,
    Quad,
    Cubic,
}

const NONE: u32 = u32::MAX;

#[derive(Clone, Copy)]
struct Edge {
    next: u32,
    prev: u32,
    x: Fixed,
    dx: Fixed,
    upper_x: Fixed,
    y: Fixed,
    upper_y: Fixed,
    lower_y: Fixed,
    dy: Fixed,
    kind: Kind,
    curve_count: i8,
    curve_shift: u8,
    winding: i8,
    snapped_y: Fixed,
    // A curve's, cubic or quad (an edge is one or the other, so they share):
    // a quad's fQx..fQLastY in the fields of the same names, its fSnappedX
    // in `cdddx`.
    cx: Fixed,
    cy: Fixed,
    cdx: Fixed,
    cdy: Fixed,
    cddx: Fixed,
    cddy: Fixed,
    cdddx: Fixed,
    cdddy: Fixed,
    clast_x: Fixed,
    clast_y: Fixed,
    to_fixed_shift: u8,
}

impl Edge {
    const ZERO: Edge = Edge {
        next: NONE,
        prev: NONE,
        x: 0,
        dx: 0,
        upper_x: 0,
        y: 0,
        upper_y: 0,
        lower_y: 0,
        dy: 0,
        kind: Kind::Line,
        curve_count: 0,
        curve_shift: 0,
        winding: 1,
        snapped_y: 0,
        cx: 0,
        cy: 0,
        cdx: 0,
        cdy: 0,
        cddx: 0,
        cddy: 0,
        cdddx: 0,
        cdddy: 0,
        clast_x: 0,
        clast_y: 0,
        to_fixed_shift: 0,
    };

    #[inline]
    fn go_y(&mut self, y: Fixed) {
        if y == self.y.wrapping_add(FIXED1) {
            self.x = sat_add(self.x, self.dx);
            self.y = y;
        } else if y != self.y {
            self.x = pin_s32(
                self.upper_x as i64
                    + ((self.dx as i64 * y.wrapping_sub(self.upper_y) as i64) >> 16),
            );
            self.y = y;
        }
    }

    #[inline]
    fn go_y_shift(&mut self, y: Fixed, y_shift: i32) {
        self.y = y;
        self.x = sat_add(self.x, self.dx >> y_shift);
    }

    fn set_line(&mut self, p0: P, p1: P) -> bool {
        let to = |v: f32| fdot6_to_fixed(((v * 4.) * 64.) as i32) >> ACCURACY;
        let mut x0 = to(p0.x);
        let mut y0 = snap_y(to(p0.y));
        let mut x1 = to(p1.x);
        let mut y1 = snap_y(to(p1.y));
        let mut winding = 1;
        if y0 > y1 {
            core::mem::swap(&mut x0, &mut x1);
            core::mem::swap(&mut y0, &mut y1);
            winding = -1;
        }
        let dy = fixed_to_fdot6(y1.wrapping_sub(y0));
        if dy == 0 {
            return false;
        }
        let dx = fixed_to_fdot6(x1.wrapping_sub(x0));
        let slope = quick_div(dx, dy);
        let abs_slope = slope.wrapping_abs();
        self.x = x0;
        self.dx = slope;
        self.upper_x = x0;
        self.y = y0;
        self.upper_y = y0;
        self.lower_y = y1;
        self.dy = if dx == 0 || slope == 0 {
            MAX_S32
        } else if abs_slope < INVERSE_TABLE_SIZE {
            quick_inverse(abs_slope)
        } else {
            quick_div(dy, dx).wrapping_abs()
        };
        self.kind = Kind::Line;
        self.curve_count = 0;
        self.winding = winding;
        self.curve_shift = 0;
        true
    }

    #[inline(always)]
    fn update_line(
        &mut self,
        mut x0: Fixed,
        mut y0: Fixed,
        mut x1: Fixed,
        mut y1: Fixed,
        slope: Fixed,
    ) -> bool {
        if y0 > y1 {
            core::mem::swap(&mut x0, &mut x1);
            core::mem::swap(&mut y0, &mut y1);
            self.winding = -self.winding;
        }
        let dx = fixed_to_fdot6(x1.wrapping_sub(x0));
        let dy = fixed_to_fdot6(y1.wrapping_sub(y0));
        if dy == 0 {
            return false;
        }
        let abs_slope = fixed_to_fdot6(slope).wrapping_abs();
        self.x = x0;
        self.dx = slope;
        self.upper_x = x0;
        self.y = y0;
        self.upper_y = y0;
        self.lower_y = y1;
        self.dy = if dx == 0 || slope == 0 {
            MAX_S32
        } else if abs_slope < INVERSE_TABLE_SIZE {
            quick_inverse(abs_slope)
        } else {
            quick_div(dy, dx).wrapping_abs()
        };
        true
    }

    /// True if the edge isn't done.
    fn update(&mut self) -> bool {
        if self.curve_count < 0 {
            self.update_cubic()
        } else if self.curve_count > 0 {
            self.update_quadratic()
        } else {
            false
        }
    }

    fn set_quadratic(&mut self, pts: &[P]) -> bool {
        let scale = (1 << (ACCURACY + 6)) as f32;
        let mut x0 = (pts[0].x * scale) as i32;
        let mut y0 = (pts[0].y * scale) as i32;
        let x1 = (pts[1].x * scale) as i32;
        let y1 = (pts[1].y * scale) as i32;
        let mut x2 = (pts[2].x * scale) as i32;
        let mut y2 = (pts[2].y * scale) as i32;
        let mut winding = 1;
        if y0 > y2 {
            core::mem::swap(&mut x0, &mut x2);
            core::mem::swap(&mut y0, &mut y2);
            winding = -1;
        }
        if fdot6_round(y0) == fdot6_round(y2) {
            return false;
        }
        let mut shift = {
            let dx = shl(x1, 1).wrapping_sub(x0).wrapping_sub(x2) >> 2;
            let dy = shl(y1, 1).wrapping_sub(y0).wrapping_sub(y2) >> 2;
            diff_to_shift(dx, dy, ACCURACY)
        };
        if shift == 0 {
            shift = 1;
        } else if shift > MAX_COEFF_SHIFT {
            shift = MAX_COEFF_SHIFT;
        }
        self.winding = winding;
        self.kind = Kind::Quad;
        self.curve_count = (1i32 << shift) as i8;
        self.curve_shift = (shift - 1) as u8;

        let a = shl(x0.wrapping_sub(x1).wrapping_sub(x1).wrapping_add(x2), 9);
        let b = fdot6_to_fixed(x1.wrapping_sub(x0));
        self.cx = fdot6_to_fixed(x0);
        self.cdx = b.wrapping_add(a >> shift);
        self.cddx = a >> (shift - 1);

        let a = shl(y0.wrapping_sub(y1).wrapping_sub(y1).wrapping_add(y2), 9);
        let b = fdot6_to_fixed(y1.wrapping_sub(y0));
        self.cy = fdot6_to_fixed(y0);
        self.cdy = b.wrapping_add(a >> shift);
        self.cddy = a >> (shift - 1);

        self.clast_x = fdot6_to_fixed(x2);
        self.clast_y = fdot6_to_fixed(y2);

        self.cx >>= ACCURACY;
        self.cy >>= ACCURACY;
        self.cdx >>= ACCURACY;
        self.cdy >>= ACCURACY;
        self.cddx >>= ACCURACY;
        self.cddy >>= ACCURACY;
        self.clast_x >>= ACCURACY;
        self.clast_y >>= ACCURACY;
        self.cy = snap_y(self.cy);
        self.clast_y = snap_y(self.clast_y);
        // The snapped x (`cdddx`, a quad's).
        self.cdddx = self.cx;
        self.snapped_y = self.cy;
        self.update_quadratic()
    }

    fn update_quadratic(&mut self) -> bool {
        let mut success = false;
        let mut count = self.curve_count as i32;
        let mut oldx = self.cx;
        let mut oldy = self.cy;
        let mut dx = self.cdx;
        let mut dy = self.cdy;
        let (mut newx, mut newy, mut new_snapped_x, mut new_snapped_y);
        let shift = self.curve_shift as i32;
        loop {
            let slope;
            count -= 1;
            if count > 0 {
                newx = oldx.wrapping_add(dx >> shift);
                newy = oldy.wrapping_add(dy >> shift);
                if (dy >> shift).wrapping_abs() >= FIXED1 * 2
                    && ((dy.wrapping_abs() as i64) << 6) > dx.wrapping_abs() as i64
                {
                    let diff_y = fixed_to_fdot6(newy.wrapping_sub(self.snapped_y));
                    slope = if diff_y != 0 {
                        quick_div(fixed_to_fdot6(newx.wrapping_sub(self.cdddx)), diff_y)
                    } else {
                        MAX_S32
                    };
                    new_snapped_y = self.clast_y.min(round_to_fixed(newy));
                    new_snapped_x =
                        newx.wrapping_sub(fixed_mul(slope, newy.wrapping_sub(new_snapped_y)));
                } else {
                    new_snapped_y = self.clast_y.min(snap_y(newy));
                    new_snapped_x = newx;
                    let diff_y = fixed_to_fdot6(new_snapped_y.wrapping_sub(self.snapped_y));
                    slope = if diff_y != 0 {
                        quick_div(fixed_to_fdot6(newx.wrapping_sub(self.cdddx)), diff_y)
                    } else {
                        MAX_S32
                    };
                }
                dx = dx.wrapping_add(self.cddx);
                dy = dy.wrapping_add(self.cddy);
            } else {
                newx = self.clast_x;
                newy = self.clast_y;
                new_snapped_y = newy;
                new_snapped_x = newx;
                let diff_y = fixed_to_fdot6(newy.wrapping_sub(self.snapped_y));
                slope = if diff_y != 0 {
                    quick_div(fixed_to_fdot6(newx.wrapping_sub(self.cdddx)), diff_y)
                } else {
                    MAX_S32
                };
            }
            if slope < MAX_S32 {
                success = self.update_line(
                    self.cdddx,
                    self.snapped_y,
                    new_snapped_x,
                    new_snapped_y,
                    slope,
                );
            }
            oldx = newx;
            oldy = newy;
            if count <= 0 || success {
                break;
            }
        }
        self.cx = newx;
        self.cy = newy;
        self.cdx = dx;
        self.cdy = dy;
        self.cdddx = new_snapped_x;
        self.snapped_y = new_snapped_y;
        self.curve_count = count as i8;
        success
    }

    fn set_cubic(&mut self, pts: &[P]) -> bool {
        let scale = (1 << (ACCURACY + 6)) as f32;
        let mut x0 = (pts[0].x * scale) as i32;
        let mut y0 = (pts[0].y * scale) as i32;
        let mut x1 = (pts[1].x * scale) as i32;
        let mut y1 = (pts[1].y * scale) as i32;
        let mut x2 = (pts[2].x * scale) as i32;
        let mut y2 = (pts[2].y * scale) as i32;
        let mut x3 = (pts[3].x * scale) as i32;
        let mut y3 = (pts[3].y * scale) as i32;
        let mut winding = 1;
        if y0 > y3 {
            core::mem::swap(&mut x0, &mut x3);
            core::mem::swap(&mut x1, &mut x2);
            core::mem::swap(&mut y0, &mut y3);
            core::mem::swap(&mut y1, &mut y2);
            winding = -1;
        }
        if fdot6_round(y0) == fdot6_round(y3) {
            return false;
        }
        let mut shift = {
            let dx = cubic_delta_from_line(x0, x1, x2, x3);
            let dy = cubic_delta_from_line(y0, y1, y2, y3);
            diff_to_shift(dx, dy, 2) + 1
        };
        if shift > MAX_COEFF_SHIFT {
            shift = MAX_COEFF_SHIFT;
        }
        let mut up_shift = 6;
        let mut down_shift = shift + up_shift - 10;
        if down_shift < 0 {
            down_shift = 0;
            up_shift = 10 - shift;
        }
        self.winding = winding;
        self.kind = Kind::Cubic;
        self.curve_count = shl(-1, shift) as i8;
        self.curve_shift = shift as u8;
        self.to_fixed_shift = down_shift as u8;

        let b = shl(3i32.wrapping_mul(x1.wrapping_sub(x0)), up_shift);
        let c = shl(
            3i32.wrapping_mul(x0.wrapping_sub(x1).wrapping_sub(x1).wrapping_add(x2)),
            up_shift,
        );
        let d = shl(
            x3.wrapping_add(3i32.wrapping_mul(x1.wrapping_sub(x2)))
                .wrapping_sub(x0),
            up_shift,
        );
        self.cx = fdot6_to_fixed(x0);
        self.cdx = b.wrapping_add(c >> shift).wrapping_add(d >> (2 * shift));
        self.cddx = (2i64 * c as i64 + ((3i64 * d as i64) >> (shift - 1))) as i32;
        self.cdddx = ((3i64 * d as i64) >> (shift - 1)) as i32;

        let b = shl(3i32.wrapping_mul(y1.wrapping_sub(y0)), up_shift);
        let c = shl(
            3i32.wrapping_mul(y0.wrapping_sub(y1).wrapping_sub(y1).wrapping_add(y2)),
            up_shift,
        );
        let d = shl(
            y3.wrapping_add(3i32.wrapping_mul(y1.wrapping_sub(y2)))
                .wrapping_sub(y0),
            up_shift,
        );
        self.cy = fdot6_to_fixed(y0);
        self.cdy = b.wrapping_add(c >> shift).wrapping_add(d >> (2 * shift));
        self.cddy = (2i64 * c as i64 + ((3i64 * d as i64) >> (shift - 1))) as i32;
        self.cdddy = ((3i64 * d as i64) >> (shift - 1)) as i32;

        self.clast_x = fdot6_to_fixed(x3);
        self.clast_y = fdot6_to_fixed(y3);

        self.cx >>= ACCURACY;
        self.cy >>= ACCURACY;
        self.cdx >>= ACCURACY;
        self.cdy >>= ACCURACY;
        self.cddx >>= ACCURACY;
        self.cddy >>= ACCURACY;
        self.cdddx >>= ACCURACY;
        self.cdddy >>= ACCURACY;
        self.clast_x >>= ACCURACY;
        self.clast_y >>= ACCURACY;
        self.cy = snap_y(self.cy);
        self.snapped_y = self.cy;
        self.clast_y = snap_y(self.clast_y);
        self.update_cubic()
    }

    fn update_cubic(&mut self) -> bool {
        let mut success;
        let mut count = self.curve_count as i32;
        let mut oldx = self.cx;
        let mut oldy = self.cy;
        let (mut newx, mut newy);
        let ddshift = self.curve_shift as i32;
        let dshift = self.to_fixed_shift as i32;
        loop {
            count += 1;
            if count < 0 {
                newx = oldx.wrapping_add(self.cdx >> dshift);
                self.cdx = self.cdx.wrapping_add(self.cddx >> ddshift);
                self.cddx = self.cddx.wrapping_add(self.cdddx);
                newy = oldy.wrapping_add(self.cdy >> dshift);
                self.cdy = self.cdy.wrapping_add(self.cddy >> ddshift);
                self.cddy = self.cddy.wrapping_add(self.cdddy);
            } else {
                newx = self.clast_x;
                newy = self.clast_y;
            }
            if newy < oldy {
                newy = oldy;
            }
            let mut new_snapped_y = snap_y(newy);
            if self.clast_y < new_snapped_y {
                new_snapped_y = self.clast_y;
                count = 0;
            }
            let slope = if fixed_to_fdot6(new_snapped_y.wrapping_sub(self.snapped_y)) == 0 {
                MAX_S32
            } else {
                fdot6_div(
                    fixed_to_fdot6(newx.wrapping_sub(oldx)),
                    fixed_to_fdot6(new_snapped_y.wrapping_sub(self.snapped_y)),
                )
            };
            success = self.update_line(oldx, self.snapped_y, newx, new_snapped_y, slope);
            oldx = newx;
            oldy = newy;
            self.snapped_y = new_snapped_y;
            if count >= 0 || success {
                break;
            }
        }
        self.cx = newx;
        self.cy = newy;
        self.curve_count = count as i8;
        success
    }
}

const MAX_COEFF_SHIFT: i32 = 6;

#[inline]
fn cheap_distance(dx: i32, dy: i32) -> i32 {
    let (dx, dy) = (dx.wrapping_abs(), dy.wrapping_abs());
    if dx > dy {
        dx.wrapping_add(dy >> 1)
    } else {
        dy.wrapping_add(dx >> 1)
    }
}

#[inline]
fn diff_to_shift(dx: i32, dy: i32, shift_aa: i32) -> i32 {
    let mut dist = cheap_distance(dx, dy);
    dist = dist.wrapping_add(1 << (2 + shift_aa)) >> (3 + shift_aa);
    (32 - (dist as u32).leading_zeros() as i32) >> 1
}

fn cubic_delta_from_line(a: i32, b: i32, c: i32, d: i32) -> i32 {
    let one_third = (a
        .wrapping_mul(8)
        .wrapping_sub(b.wrapping_mul(15))
        .wrapping_add(c.wrapping_mul(6))
        .wrapping_add(d))
    .wrapping_mul(19)
        >> 9;
    let two_third = (a
        .wrapping_add(b.wrapping_mul(6))
        .wrapping_sub(c.wrapping_mul(15))
        .wrapping_add(d.wrapping_mul(8)))
    .wrapping_mul(19)
        >> 9;
    one_third.wrapping_abs().max(two_third.wrapping_abs())
}

// ---------------------------------------------------------------------------
// Chopping curves at y extrema (SkGeometry).

fn valid_unit_divide_f32(mut numer: f32, mut denom: f32) -> Option<f32> {
    if numer < 0. {
        numer = -numer;
        denom = -denom;
    }
    if denom == 0. || numer == 0. || numer >= denom {
        return None;
    }
    let r = numer / denom;
    if r.is_nan() || r == 0. || r >= 1. {
        return None;
    }
    Some(r)
}

fn valid_unit_divide_f64(mut numer: f64, mut denom: f64) -> Option<f32> {
    if numer < 0. {
        numer = -numer;
        denom = -denom;
    }
    if denom == 0. || numer == 0. || numer >= denom {
        return None;
    }
    let r = (numer / denom) as f32;
    if r.is_nan() || r == 0. || r >= 1. {
        return None;
    }
    Some(r)
}

fn is_not_monotonic(a: f32, b: f32, c: f32) -> bool {
    let ab = a - b;
    let mut bc = b - c;
    if ab < 0. {
        bc = -bc;
    }
    ab == 0. || bc < 0.
}

#[inline]
fn interp(a: P, b: P, t: f32) -> P {
    P {
        x: a.x + (b.x - a.x) * t,
        y: a.y + (b.y - a.y) * t,
    }
}

/// `SkChopQuadAtYExtrema`: the quads in `dst`, returns how many.
fn chop_quad_at_y_extrema(src: &[P], dst: &mut [P; 5]) -> usize {
    let (a, mut b, c) = (src[0].y, src[1].y, src[2].y);
    if is_not_monotonic(a, b, c) {
        if let Some(t) = valid_unit_divide_f32(a - b, a - b - b + c) {
            let p01 = interp(src[0], src[1], t);
            let p12 = interp(src[1], src[2], t);
            dst[0] = src[0];
            dst[1] = p01;
            dst[2] = interp(p01, p12, t);
            dst[3] = p12;
            dst[4] = src[2];
            dst[1].y = dst[2].y;
            dst[3].y = dst[2].y;
            return 2;
        }
        b = if (a - b).abs() < (b - c).abs() { a } else { c };
    }
    dst[0] = P { x: src[0].x, y: a };
    dst[1] = P { x: src[1].x, y: b };
    dst[2] = P { x: src[2].x, y: c };
    1
}

fn find_unit_quad_roots(a: f32, b: f32, c: f32, roots: &mut [f32; 2]) -> usize {
    if !(a.is_finite() && b.is_finite() && c.is_finite()) {
        return 0;
    }
    if a == 0. {
        return match valid_unit_divide_f32(-c, b) {
            Some(r) => {
                roots[0] = r;
                1
            }
            None => 0,
        };
    }
    let mut n = 0;
    let mut dr = b as f64 * b as f64 - 4. * a as f64 * c as f64;
    if dr < 0. {
        return 0;
    }
    dr = dr.sqrt();
    let dq = if b < 0. {
        -(b as f64 - dr) * 0.5
    } else {
        -(b as f64 + dr) * 0.5
    };
    if let Some(r) = valid_unit_divide_f64(dq, a as f64) {
        roots[n] = r;
        n += 1;
    }
    if let Some(r) = valid_unit_divide_f64(c as f64, dq) {
        roots[n] = r;
        n += 1;
    }
    if n == 2 {
        if roots[0] > roots[1] {
            roots.swap(0, 1);
        } else if roots[0] == roots[1] {
            n = 1;
        }
    }
    n
}

#[inline]
fn mix(a: P, b: P, t: f32) -> P {
    P {
        x: (b.x - a.x) * t + a.x,
        y: (b.y - a.y) * t + a.y,
    }
}

fn chop_cubic_at(src: &[P; 4], dst: &mut [P], t: f32) {
    if t == 1. {
        dst[..4].copy_from_slice(src);
        dst[4] = src[3];
        dst[5] = src[3];
        dst[6] = src[3];
        return;
    }
    let ab = mix(src[0], src[1], t);
    let bc = mix(src[1], src[2], t);
    let cd = mix(src[2], src[3], t);
    let abc = mix(ab, bc, t);
    let bcd = mix(bc, cd, t);
    let abcd = mix(abc, bcd, t);
    dst[0] = src[0];
    dst[1] = ab;
    dst[2] = abc;
    dst[3] = abcd;
    dst[4] = bcd;
    dst[5] = cd;
    dst[6] = src[3];
}

fn chop_cubic_at2(src: &[P; 4], dst: &mut [P; 10], t0: f32, t1: f32) {
    if t1 == 1. {
        chop_cubic_at(src, &mut dst[..], t0);
        dst[7] = src[3];
        dst[8] = src[3];
        dst[9] = src[3];
        return;
    }
    let ab = [mix(src[0], src[1], t0), mix(src[0], src[1], t1)];
    let bc = [mix(src[1], src[2], t0), mix(src[1], src[2], t1)];
    let cd = [mix(src[2], src[3], t0), mix(src[2], src[3], t1)];
    let abc = [mix(ab[0], bc[0], t0), mix(ab[1], bc[1], t1)];
    let bcd = [mix(bc[0], cd[0], t0), mix(bc[1], cd[1], t1)];
    let abcd = [mix(abc[0], bcd[0], t0), mix(abc[1], bcd[1], t1)];
    dst[0] = src[0];
    dst[1] = ab[0];
    dst[2] = abc[0];
    dst[3] = abcd[0];
    dst[4] = mix(abc[0], bcd[0], t1);
    dst[5] = mix(abc[1], bcd[1], t0);
    dst[6] = abcd[1];
    dst[7] = bcd[1];
    dst[8] = cd[1];
    dst[9] = src[3];
}

/// `SkChopCubicAtYExtrema`: the cubics in `dst`, returns how many.
fn chop_cubic_at_y_extrema(src: &[P], dst: &mut [P; 10]) -> usize {
    let src: [P; 4] = [src[0], src[1], src[2], src[3]];
    let (a, b, c, d) = (src[0].y, src[1].y, src[2].y, src[3].y);
    let qa = d - a + 3. * (b - c);
    let qb = 2. * (a - b - b + c);
    let qc = b - a;
    let mut t = [0f32; 2];
    let roots = find_unit_quad_roots(qa, qb, qc, &mut t);
    match roots {
        0 => dst[..4].copy_from_slice(&src),
        1 => chop_cubic_at(&src, &mut dst[..], t[0]),
        _ => chop_cubic_at2(&src, dst, t[0], t[1]),
    }
    if roots > 0 {
        dst[2].y = dst[3].y;
        dst[4].y = dst[3].y;
        if roots == 2 {
            dst[5].y = dst[6].y;
            dst[7].y = dst[6].y;
        }
    }
    roots + 1
}

// ---------------------------------------------------------------------------
// The edge list (SkAnalyticEdgeBuilder), sorted (SkTQSort) and linked.

/// The edges as built: `e[..n]`, the head and tail first, and `list` the
/// indices of those kept.
struct Builder {
    e: Vec<Edge>,
    n: usize,
    list: Vec<u32>,
    can_cull_to_the_right: bool,
}

const HEAD: u32 = 0;
const TAIL: u32 = 1;

impl Builder {
    /// `raw`'s edges, in `e` and `list` (a scratch's, overwritten: `e` is
    /// kept at least `SMALL` long, so that a glyph's edges fill an array).
    fn build(raw: &Raw, mut e: Vec<Edge>, mut list: Vec<u32>) -> Self {
        if e.len() < SMALL {
            e.resize(SMALL, Edge::ZERO);
        }
        e.reserve((raw.pts.len() + 2).saturating_sub(e.len()));
        list.clear();
        list.reserve(raw.pts.len());
        e[HEAD as usize] = Edge::ZERO;
        e[TAIL as usize] = Edge::ZERO;
        let mut edges = Builder {
            e,
            n: 2,
            list,
            can_cull_to_the_right: !raw.convex,
        };
        // SkPathEdgeIter: every contour closed by a line.
        let pts = raw.pts;
        let mut at = 0usize;
        let mut move_at = 0usize;
        let mut needs_close = false;
        for &verb in raw.verbs {
            match verb {
                PVerb::Move => {
                    if needs_close {
                        edges.add_line(pts[at - 1], pts[move_at]);
                        needs_close = false;
                    }
                    move_at = at;
                    at += 1;
                }
                PVerb::Close => {
                    if needs_close {
                        edges.add_line(pts[at - 1], pts[move_at]);
                        needs_close = false;
                    }
                }
                PVerb::Line => {
                    edges.add_line(pts[at - 1], pts[at]);
                    at += 1;
                    needs_close = true;
                }
                PVerb::Quad => {
                    let mut mono = [P { x: 0., y: 0. }; 5];
                    let n = chop_quad_at_y_extrema(&pts[at - 1..at + 2], &mut mono);
                    for i in 0..n {
                        edges.add_quad(&mono[i * 2..i * 2 + 3]);
                    }
                    at += 2;
                    needs_close = true;
                }
                PVerb::Cubic => {
                    let mut mono = [P { x: 0., y: 0. }; 10];
                    let n = chop_cubic_at_y_extrema(&pts[at - 1..at + 3], &mut mono);
                    for i in 0..n {
                        edges.add_cubic(&mono[i * 3..i * 3 + 4]);
                    }
                    at += 3;
                    needs_close = true;
                }
            }
        }
        if needs_close {
            edges.add_line(pts[at - 1], pts[move_at]);
        }
        edges
    }

    fn push(&mut self, edge: Edge) {
        self.list.push(self.n as u32);
        match self.e.get_mut(self.n) {
            Some(slot) => *slot = edge,
            None => self.e.push(edge),
        }
        self.n += 1;
    }

    fn add_line(&mut self, p0: P, p1: P) {
        let mut edge = Edge::ZERO;
        if !edge.set_line(p0, p1) {
            return;
        }
        let vertical = edge.dx == 0 && edge.kind == Kind::Line;
        let combine = match self.list.last() {
            Some(&last) if vertical => self.combine_vertical(&edge, last as usize),
            _ => Combine::No,
        };
        match combine {
            Combine::Total => {
                self.list.pop();
            }
            Combine::Partial => {}
            Combine::No => self.push(edge),
        }
    }

    fn add_quad(&mut self, pts: &[P]) {
        let mut edge = Edge::ZERO;
        if edge.set_quadratic(pts) {
            self.push(edge);
        }
    }

    fn add_cubic(&mut self, pts: &[P]) {
        let mut edge = Edge::ZERO;
        if edge.set_cubic(pts) {
            self.push(edge);
        }
    }

    fn combine_vertical(&mut self, edge: &Edge, last: usize) -> Combine {
        let near = |a: Fixed, b: Fixed| a.wrapping_sub(b).wrapping_abs() < 0x100;
        let cull = self.can_cull_to_the_right;
        let last = &mut self.e[last];
        if last.kind != Kind::Line || last.dx != 0 || edge.x != last.x {
            return Combine::No;
        }
        if edge.winding == last.winding {
            if edge.lower_y == last.upper_y {
                last.upper_y = edge.upper_y;
                last.y = last.upper_y;
                return Combine::Partial;
            }
            if near(edge.upper_y, last.lower_y) {
                last.lower_y = edge.lower_y;
                return Combine::Partial;
            }
            return Combine::No;
        }
        if !cull {
            return Combine::No;
        }
        if near(edge.upper_y, last.upper_y) {
            if near(edge.lower_y, last.lower_y) {
                return Combine::Total;
            }
            if edge.lower_y < last.lower_y {
                last.upper_y = edge.lower_y;
                last.y = last.upper_y;
                return Combine::Partial;
            }
            last.upper_y = last.lower_y;
            last.y = last.upper_y;
            last.lower_y = edge.lower_y;
            last.winding = edge.winding;
            return Combine::Partial;
        }
        if near(edge.lower_y, last.lower_y) {
            if edge.upper_y > last.upper_y {
                last.lower_y = edge.upper_y;
                return Combine::Partial;
            }
            last.lower_y = last.upper_y;
            last.upper_y = edge.upper_y;
            last.y = last.upper_y;
            last.winding = edge.winding;
            return Combine::Partial;
        }
        Combine::No
    }
}

/// The most edges kept in an array (`Small`), more than a glyph's nearly
/// always.
const SMALL: usize = 256;

/// The edges, sorted and linked, as the walk takes them.
struct Edges<S> {
    e: S,
    list: Vec<u32>,
}

/// A glyph's edges, `SMALL` at most: indexed by a byte, with no bounds check.
struct Small<'a>(&'a mut [Edge; SMALL]);

/// More edges.
struct Big<'a>(&'a mut [Edge]);

impl core::ops::Index<u32> for Small<'_> {
    type Output = Edge;
    #[inline(always)]
    fn index(&self, i: u32) -> &Edge {
        &self.0[i as u8 as usize]
    }
}

impl core::ops::IndexMut<u32> for Small<'_> {
    #[inline(always)]
    fn index_mut(&mut self, i: u32) -> &mut Edge {
        &mut self.0[i as u8 as usize]
    }
}

impl core::ops::Index<u32> for Big<'_> {
    type Output = Edge;
    #[inline(always)]
    fn index(&self, i: u32) -> &Edge {
        &self.0[i as usize]
    }
}

impl core::ops::IndexMut<u32> for Big<'_> {
    #[inline(always)]
    fn index_mut(&mut self, i: u32) -> &mut Edge {
        &mut self.0[i as usize]
    }
}

/// `Small` or `Big`.
trait Store: core::ops::IndexMut<u32, Output = Edge> {}

impl<T: core::ops::IndexMut<u32, Output = Edge>> Store for T {}

impl<S: Store> Edges<S> {
    /// Sorted (`sort_edges`) and linked between the head and tail.
    fn link(&mut self) {
        let mut list = core::mem::take(&mut self.list);
        {
            let e = &self.e;
            tq_sort(&mut list, &|&a: &u32, &b: &u32| {
                let (a, b) = (&e[a], &e[b]);
                if a.upper_y != b.upper_y {
                    return a.upper_y.cmp(&b.upper_y);
                }
                if a.x != b.x {
                    return a.x.cmp(&b.x);
                }
                a.dx.cmp(&b.dx)
            });
        }
        for pair in list.windows(2) {
            self.e[pair[0]].next = pair[1];
            self.e[pair[1]].prev = pair[0];
        }
        let (first, last) = (list[0], list[list.len() - 1]);
        let head = &mut self.e[HEAD];
        head.prev = NONE;
        head.next = first;
        head.upper_y = MIN_S32;
        head.lower_y = MIN_S32;
        head.x = MIN_S32;
        head.dx = 0;
        head.dy = MAX_S32;
        head.upper_x = MIN_S32;
        self.e[first].prev = HEAD;
        self.list = list;
        let tail = &mut self.e[TAIL];
        tail.prev = last;
        tail.next = NONE;
        tail.upper_y = MAX_S32;
        tail.lower_y = MAX_S32;
        tail.x = MAX_S32;
        tail.dx = 0;
        tail.dy = MAX_S32;
        tail.upper_x = MAX_S32;
        self.e[last].next = TAIL;
    }

    #[inline]
    fn remove(&mut self, i: u32) {
        let (p, n) = (self.e[i].prev, self.e[i].next);
        self.e[p].next = n;
        self.e[n].prev = p;
    }

    #[inline]
    fn insert_after(&mut self, i: u32, after: u32) {
        let n = self.e[after].next;
        self.e[i].prev = after;
        self.e[i].next = n;
        self.e[n].prev = i;
        self.e[after].next = i;
    }

    fn backward_insert_based_on_x(&mut self, i: u32) {
        let x = self.e[i].x;
        let mut prev = self.e[i].prev;
        while self.e[prev].prev != NONE && self.e[prev].x > x {
            prev = self.e[prev].prev;
        }
        if self.e[prev].next != i {
            self.remove(i);
            self.insert_after(i, prev);
        }
    }

    fn backward_insert_start(&self, mut prev: u32, x: Fixed) -> u32 {
        while self.e[prev].prev != NONE && self.e[prev].x > x {
            prev = self.e[prev].prev;
        }
        prev
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Combine {
    No,
    Partial,
    Total,
}

/// `SkTQSort`: Skia's introsort, so edges that compare equal keep its order
/// (`cmp` a total order).
fn tq_sort<T: Copy>(a: &mut [T], cmp: &impl Fn(&T, &T) -> Ordering) {
    let n = a.len();
    if n <= 1 {
        return;
    }
    let depth = 2 * (32 - ((n - 1) as u32 - 1).leading_zeros() as i32);
    intro_sort(depth, a, cmp);
}

fn intro_sort<T: Copy>(mut depth: i32, mut a: &mut [T], cmp: &impl Fn(&T, &T) -> Ordering) {
    loop {
        if a.len() <= 32 {
            insertion_sort(a, cmp);
            return;
        }
        if depth == 0 {
            heap_sort(a, cmp);
            return;
        }
        depth -= 1;
        let middle = (a.len() - 1) >> 1;
        let pivot = partition(a, middle, cmp);
        let (left, right) = core::mem::take(&mut a).split_at_mut(pivot);
        intro_sort(depth, left, cmp);
        a = &mut right[1..];
    }
}

/// `SkTInsertionSort`, which is stable: any stable sort's order.
fn insertion_sort<T: Copy>(a: &mut [T], cmp: &impl Fn(&T, &T) -> Ordering) {
    a.sort_by(cmp);
}

fn partition<T: Copy>(a: &mut [T], pivot: usize, cmp: &impl Fn(&T, &T) -> Ordering) -> usize {
    let right = a.len() - 1;
    let value = a[pivot];
    a.swap(pivot, right);
    let mut new_pivot = 0;
    for left in 0..right {
        if cmp(&a[left], &value).is_lt() {
            a.swap(left, new_pivot);
            new_pivot += 1;
        }
    }
    a.swap(new_pivot, right);
    new_pivot
}

fn heap_sort<T: Copy>(a: &mut [T], cmp: &impl Fn(&T, &T) -> Ordering) {
    let count = a.len();
    let mut i = count >> 1;
    while i > 0 {
        sift_down(a, i, count, cmp);
        i -= 1;
    }
    let mut i = count - 1;
    while i > 0 {
        a.swap(0, i);
        sift_up(a, 1, i, cmp);
        i -= 1;
    }
}

fn sift_down<T: Copy>(
    a: &mut [T],
    mut root: usize,
    bottom: usize,
    cmp: &impl Fn(&T, &T) -> Ordering,
) {
    let x = a[root - 1];
    let mut child = root << 1;
    while child <= bottom {
        if child < bottom && cmp(&a[child - 1], &a[child]).is_lt() {
            child += 1;
        }
        if cmp(&x, &a[child - 1]).is_lt() {
            a[root - 1] = a[child - 1];
            root = child;
            child = root << 1;
        } else {
            break;
        }
    }
    a[root - 1] = x;
}

fn sift_up<T: Copy>(
    a: &mut [T],
    mut root: usize,
    bottom: usize,
    cmp: &impl Fn(&T, &T) -> Ordering,
) {
    let x = a[root - 1];
    let start = root;
    let mut j = root << 1;
    while j <= bottom {
        if j < bottom && cmp(&a[j - 1], &a[j]).is_lt() {
            j += 1;
        }
        a[root - 1] = a[j - 1];
        root = j;
        j = root << 1;
    }
    j = root >> 1;
    while j >= start {
        if cmp(&a[j - 1], &x).is_lt() {
            a[root - 1] = a[j - 1];
            root = j;
            j = root >> 1;
        } else {
            break;
        }
    }
    a[root - 1] = x;
}

// ---------------------------------------------------------------------------
// Blitters: the additive ones AAA accumulates into (a mask for a small
// glyph, runs a row at a time otherwise) over Skia's A8 blitter (source over,
// full alpha) into the glyph's image.

#[inline]
fn div255(prod: u32) -> u8 {
    (((prod + 128) * 257) >> 16) as u8
}

#[inline]
fn catch_overflow(alpha: i32) -> u8 {
    (alpha - (alpha >> 8)) as u8
}

#[inline]
fn add_alpha(a: &mut u8, delta: u8) {
    *a = catch_overflow(*a as i32 + delta as i32);
}

#[inline]
fn safely_add_alpha(a: &mut u8, delta: u8) {
    *a = a.saturating_add(delta);
}

/// `aa`'s coverage over the pixel (`A8_row_aa`, `A8_row_bw`).
#[inline]
fn blend(d: &mut u8, aa: u8) {
    if aa == 0xFF {
        *d = 0xFF;
    } else if aa != 0 {
        let src = div255(255 * aa as u32);
        *d = src.wrapping_add(div255((255 - src as u32) * *d as u32));
    }
}

/// `blend` without branches, so that a row's vectorize: the same bytes
/// (`div255(255 * aa)` is `aa`, `aa` is 0xFF's, and `d` stays for 0).
#[inline]
fn blended(d: u8, aa: u8) -> u8 {
    aa.wrapping_add(div255((255 - aa as u32) * d as u32))
}

#[inline]
fn snap_alpha(a: u8) -> u8 {
    if a > 247 {
        0xFF
    } else if a < 8 {
        0
    } else {
        a
    }
}

/// The A8 image Skia's A8 blitter draws into, with source over at full
/// alpha.
struct Device<'a> {
    px: &'a mut [u8],
    w: i32,
    h: i32,
    /// Where its first pixel lies in the scan's (a clipped fill's window).
    origin: (i32, i32),
}

impl Device<'_> {
    #[inline]
    fn at(&mut self, x: i32, y: i32) -> Option<&mut u8> {
        let (x, y) = (x - self.origin.0, y - self.origin.1);
        if x < 0 || y < 0 || x >= self.w || y >= self.h {
            return None;
        }
        self.px.get_mut((y * self.w + x) as usize)
    }

    #[inline]
    fn blend(&mut self, x: i32, y: i32, aa: u8) {
        if aa == 0 {
            return;
        }
        if let Some(d) = self.at(x, y) {
            blend(d, aa);
        }
    }

    /// The pixels of `x..x + len` in row `y` inside the image, and how many
    /// of the run's first are not.
    #[inline]
    fn span(&mut self, x: i32, y: i32, len: usize) -> (&mut [u8], usize) {
        let (x, y) = (x - self.origin.0, y - self.origin.1);
        let (start, end) = (x.max(0), (x as i64 + len as i64).min(self.w as i64) as i32);
        if y < 0 || y >= self.h || start >= end {
            return (&mut [], 0);
        }
        let row = (y * self.w) as usize;
        (
            &mut self.px[row + start as usize..row + end as usize],
            (start - x) as usize,
        )
    }

    fn blit_v(&mut self, x: i32, y: i32, height: i32, aa: u8) {
        for i in 0..height {
            self.blend(x, y + i, aa);
        }
    }

    fn blit_h(&mut self, x: i32, y: i32, width: i32) {
        self.span(x, y, width.max(0) as usize).0.fill(0xFF);
    }

    fn blit_rect(&mut self, x: i32, y: i32, width: i32, height: i32) {
        for j in 0..height {
            self.blit_h(x, y + j, width);
        }
    }

    /// `SkBlitter::blitAntiRect`.
    fn blit_anti_rect(&mut self, mut x: i32, y: i32, width: i32, height: i32, left: u8, right: u8) {
        if left > 0 {
            self.blit_v(x, y, height, left);
        }
        x += 1;
        if width > 0 {
            self.blit_rect(x, y, width, height);
            x += width;
        }
        if right > 0 {
            self.blit_v(x, y, height, right);
        }
    }

    /// `SkBlitter::blitFatAntiRect`.
    fn blit_fat_anti_rect(&mut self, rect: &Rect) {
        let bounds = rect.round_out();
        if bounds.height() == 0 {
            return;
        }
        let to_alpha = |a: f32| snap_alpha((a * 255.) as u8);
        let w = bounds.width();
        let partial_l = (bounds.l + 1) as f32 - rect.l;
        let partial_r = rect.r - (bounds.r - 1) as f32;
        let mut partial_t = (bounds.t + 1) as f32 - rect.t;
        let partial_b = rect.b - (bounds.b - 1) as f32;
        if bounds.height() == 1 {
            partial_t = rect.b - rect.t;
        }
        let row = |dev: &mut Self, y: i32, partial: f32| {
            dev.blend(bounds.l, y, to_alpha(partial_l * partial));
            let middle = to_alpha(partial);
            for x in 1..w - 1 {
                dev.blend(bounds.l + x, y, middle);
            }
            dev.blend(bounds.l + w - 1, y, to_alpha(partial_r * partial));
        };
        row(self, bounds.t, partial_t);
        if bounds.height() > 2 {
            self.blit_anti_rect(
                bounds.l,
                bounds.t + 1,
                w - 2,
                bounds.height() - 2,
                to_alpha(partial_l),
                to_alpha(partial_r),
            );
        }
        if bounds.height() > 1 {
            row(self, bounds.b - 1, partial_b);
        }
    }
}

/// `MaskAdditiveBlitter`'s mask: rows of the rectangle's width, one byte of
/// slack at either end (writes a pixel past a row land in the next).
struct MaskRows {
    storage: Vec<u8>,
    left: i32,
    top: i32,
    width: i32,
    height: i32,
    /// The index of (0, 0)'s byte: `1 - top * width - left`.
    origin: isize,
}

impl MaskRows {
    const MAX_WIDTH: i32 = 32;
    const MAX_STORAGE: i64 = 1024;

    fn can_handle(r: &IRect) -> bool {
        let width = r.width();
        width <= Self::MAX_WIDTH
            && ((width + 3) & !3) as i64 * r.height() as i64 <= Self::MAX_STORAGE
    }

    fn new(storage: Vec<u8>, r: &IRect) -> Self {
        MaskRows {
            storage,
            left: r.l,
            top: r.t,
            width: r.width(),
            height: r.height(),
            origin: 1 - r.t as isize * r.width() as isize - r.l as isize,
        }
    }

    /// The byte of pixel (`x`, `y`), if there's one (a negative index, as a
    /// `usize`, is past the end).
    #[inline]
    fn at(&mut self, x: i32, y: i32) -> Option<&mut u8> {
        let i = self.origin + y as isize * self.width as isize + x as isize;
        self.storage.get_mut(i as usize)
    }

    /// The bytes `at` gives for `x..x + len` in row `y`, and how many of the
    /// run's first it gives none for.
    #[inline]
    fn span(&mut self, x: i32, y: i32, len: usize) -> (&mut [u8], usize) {
        let i = self.origin + y as isize * self.width as isize + x as isize;
        let (start, end) = (
            i.max(0),
            (i + len as isize).min(self.storage.len() as isize),
        );
        if start >= end {
            return (&mut [], 0);
        }
        (
            &mut self.storage[start as usize..end as usize],
            (start - i) as usize,
        )
    }
}

/// `RunBasedAdditiveBlitter` (and the safe one, for paths not convex): a
/// row's alpha, flushed to the device when the row changes.
struct Runs<'a> {
    dev: Device<'a>,
    row: Vec<u8>,
    curr_y: i32,
    left: i32,
    width: i32,
    top: i32,
    safe: bool,
}

/// The additive blitter the fill draws with: the mask's (`MaskRows`) or the
/// runs' (`Runs`), each with its real blitter (`getRealBlitter`), the fill
/// compiled for each.
trait Additive {
    /// `MaskAdditiveBlitter`.
    const MASK: bool;

    /// Flushed if `y` and `next_y` are in different rows (runs only).
    fn flush_if_y_changed(&mut self, y: Fixed, next_y: Fixed);

    /// `blitAntiH(x, y, alpha)`.
    fn add1(&mut self, x: i32, y: i32, alpha: u8);

    /// `blitAntiH(x, y, width, alpha)`.
    fn add_n(&mut self, x: i32, y: i32, width: i32, alpha: u8);

    /// `blitAntiH(x, y, antialias, len)` (runs only).
    fn add_row(&mut self, x: i32, y: i32, alphas: &[u8]);

    /// `getRealBlitter()->blitV`.
    fn real_blit_v(&mut self, x: i32, y: i32, height: i32, alpha: u8);

    /// `getRealBlitter()->blitAntiRect`.
    fn real_blit_anti_rect(&mut self, x: i32, y: i32, width: i32, height: i32, left: u8, right: u8);

    /// The mask row's pixel (`maskRow[x]`; the mask's only).
    fn mask_px(&mut self, x: i32, y: i32) -> Option<&mut u8>;

    /// The mask's bytes for `x..x + len` in row `y`, and how many of the
    /// run's first it has none for (the mask's only).
    fn mask_span(&mut self, x: i32, y: i32, len: usize) -> (&mut [u8], usize);

    /// The device's `blend` (the runs' only).
    fn dev_blend(&mut self, x: i32, y: i32, aa: u8);

    /// The device's `blit_h` (the runs' only).
    fn dev_blit_h(&mut self, x: i32, y: i32, width: i32);

    /// `alphas` blended over the device from `x` in row `y` (the runs' only).
    fn dev_blend_row(&mut self, x: i32, y: i32, alphas: &[u8]);
}

impl Additive for MaskRows {
    const MASK: bool = true;

    #[inline]
    fn flush_if_y_changed(&mut self, _: Fixed, _: Fixed) {}

    #[inline]
    fn add1(&mut self, x: i32, y: i32, alpha: u8) {
        if let Some(a) = self.at(x, y) {
            add_alpha(a, alpha);
        }
    }

    #[inline]
    fn add_n(&mut self, x: i32, y: i32, width: i32, alpha: u8) {
        for a in self.span(x, y, width.max(0) as usize).0 {
            add_alpha(a, alpha);
        }
    }

    fn add_row(&mut self, _: i32, _: i32, _: &[u8]) {}

    fn real_blit_v(&mut self, x: i32, y: i32, height: i32, alpha: u8) {
        mask_blit_v(self, x, y, height, alpha);
    }

    fn real_blit_anti_rect(
        &mut self,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
        left: u8,
        right: u8,
    ) {
        mask_blit_v(self, x, y, height, left);
        mask_blit_v(self, x + 1 + width, y, height, right);
        for j in 0..height {
            self.span(x + 1, y + j, width.max(0) as usize).0.fill(0xFF);
        }
    }

    #[inline]
    fn mask_px(&mut self, x: i32, y: i32) -> Option<&mut u8> {
        self.at(x, y)
    }

    #[inline]
    fn mask_span(&mut self, x: i32, y: i32, len: usize) -> (&mut [u8], usize) {
        self.span(x, y, len)
    }

    fn dev_blend(&mut self, _: i32, _: i32, _: u8) {}

    fn dev_blit_h(&mut self, _: i32, _: i32, _: i32) {}

    fn dev_blend_row(&mut self, _: i32, _: i32, _: &[u8]) {}
}

impl Runs<'_> {
    fn flush(&mut self) {
        if self.curr_y >= self.top {
            let (px, skip) = self.dev.span(self.left, self.curr_y, self.row.len());
            for (d, &a) in px.iter_mut().zip(&self.row[skip.min(self.row.len())..]) {
                *d = blended(*d, snap_alpha(a));
            }
            self.row.fill(0);
            self.curr_y = self.top - 1;
        }
    }

    #[inline]
    fn check_y(&mut self, y: i32) {
        if y != self.curr_y {
            self.flush();
            self.curr_y = y;
        }
    }
}

impl Additive for Runs<'_> {
    const MASK: bool = false;

    #[inline]
    fn flush_if_y_changed(&mut self, y: Fixed, next_y: Fixed) {
        if floor_to_int(y) != floor_to_int(next_y) {
            self.flush();
        }
    }

    fn add1(&mut self, x: i32, y: i32, alpha: u8) {
        self.check_y(y);
        let x = x - self.left;
        if x >= 0 && x < self.width {
            let a = &mut self.row[x as usize];
            if self.safe {
                safely_add_alpha(a, alpha);
            } else {
                add_alpha(a, alpha);
            }
        }
    }

    fn add_n(&mut self, x: i32, y: i32, width: i32, alpha: u8) {
        self.check_y(y);
        let (mut x, mut width) = (x - self.left, width);
        if x < 0 {
            width += x;
            x = 0;
        }
        width = width.min(self.width - x);
        if width <= 0 {
            return;
        }
        let row = &mut self.row[x as usize..(x + width) as usize];
        if self.safe {
            row.iter_mut().for_each(|a| safely_add_alpha(a, alpha));
        } else {
            row.iter_mut().for_each(|a| add_alpha(a, alpha));
        }
    }

    fn add_row(&mut self, x: i32, y: i32, alphas: &[u8]) {
        self.check_y(y);
        let (mut x, mut alphas) = (x - self.left, alphas);
        if x < 0 {
            alphas = alphas.get((-x) as usize..).unwrap_or(&[]);
            x = 0;
        }
        let len = (alphas.len() as i32).min(self.width - x);
        if len <= 0 {
            return;
        }
        let row = self.row[x as usize..(x + len) as usize]
            .iter_mut()
            .zip(alphas);
        if self.safe {
            row.for_each(|(a, &d)| safely_add_alpha(a, d));
        } else {
            row.for_each(|(a, &d)| add_alpha(a, d));
        }
    }

    fn real_blit_v(&mut self, x: i32, y: i32, height: i32, alpha: u8) {
        self.dev.blit_v(x, y, height, alpha);
    }

    fn real_blit_anti_rect(
        &mut self,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
        left: u8,
        right: u8,
    ) {
        self.dev.blit_anti_rect(x, y, width, height, left, right);
    }

    #[inline]
    fn mask_px(&mut self, _: i32, _: i32) -> Option<&mut u8> {
        None
    }

    #[inline]
    fn mask_span(&mut self, _: i32, _: i32, _: usize) -> (&mut [u8], usize) {
        (&mut [], 0)
    }

    #[inline]
    fn dev_blend(&mut self, x: i32, y: i32, aa: u8) {
        self.dev.blend(x, y, aa);
    }

    #[inline]
    fn dev_blit_h(&mut self, x: i32, y: i32, width: i32) {
        self.dev.blit_h(x, y, width);
    }

    fn dev_blend_row(&mut self, x: i32, y: i32, alphas: &[u8]) {
        let (px, skip) = self.dev.span(x, y, alphas.len());
        for (d, &aa) in px.iter_mut().zip(&alphas[skip..]) {
            *d = blended(*d, aa);
        }
    }
}

/// `blitMask` of the mask over the device, still clear when a mask is used:
/// `div255(0 * (255 - a) + a * 255)` is `a`.
fn mask_onto(m: &mut MaskRows, dev: &mut Device) {
    for y in m.top..m.top + m.height {
        let (px, skip) = dev.span(m.left, y, m.width as usize);
        let (row, _) = m.span(m.left + skip as i32, y, px.len());
        px[..row.len()].copy_from_slice(row);
    }
}

fn mask_blit_v(m: &mut MaskRows, x: i32, y: i32, height: i32, alpha: u8) {
    if alpha == 0 {
        return;
    }
    for i in 0..height {
        if let Some(a) = m.at(x, y + i) {
            *a = alpha;
        }
    }
}

// ---------------------------------------------------------------------------
// The fill (SkScan_AAAPath).

/// The glyph's mask, `w` by `h`, `raw` filled into it.
fn anti_fill_path(raw: &Raw, scratch: &mut Scratch, w: i32, h: i32) -> Vec<u8> {
    let ir = raw.bounds.round_out();
    let clip = IRect {
        l: 0,
        t: 0,
        r: w,
        b: h,
    };
    let n = (w * h) as usize;
    if ir.is_empty() {
        return vec![0; n];
    }
    if MaskRows::can_handle(&ir) {
        // The mask additive blitter's rows over the image's own: the image
        // with a byte of slack at either end, which `finish` would copy
        // row by row onto the clear image, moved down one instead.
        let mut data = vec![0; n + 2];
        if try_blit_fat_anti_rect(
            &mut Device {
                px: &mut data[..n],
                w,
                h,
                origin: (0, 0),
            },
            raw,
            &clip,
        ) {
            data.truncate(n);
            return data;
        }
        let whole = ir == clip;
        let storage = match whole {
            true => data,
            false => vec![0; (ir.width() * ir.height() + 2) as usize],
        };
        let mut rows = MaskRows::new(storage, &ir);
        aaa_fill_path(raw, scratch, &clip, &mut rows, ir.t, ir.b);
        if whole {
            let mut data = rows.storage;
            data.copy_within(1..n + 1, 0);
            data.truncate(n);
            return data;
        }
        let mut data = vec![0; n];
        mask_onto(
            &mut rows,
            &mut Device {
                px: &mut data,
                w,
                h,
                origin: (0, 0),
            },
        );
        data
    } else {
        let mut data = vec![0; n];
        let device = IRect {
            l: 0,
            t: 0,
            r: w,
            b: h,
        };
        runs_fill(raw, scratch, &clip, &mut data, &device);
        data
    }
}

/// `raw` filled by the run blitter, scanned within `clip`, onto `data`: the
/// pixels of `device` (in the scan's pixels; what lies past it lands
/// nowhere).
fn runs_fill(raw: &Raw, scratch: &mut Scratch, clip: &IRect, data: &mut [u8], device: &IRect) {
    let ir = raw.bounds.round_out();
    let sect = IRect {
        l: ir.l.max(clip.l).max(device.l),
        t: ir.t.max(clip.t),
        r: ir.r.min(clip.r).min(device.r),
        b: ir.b.min(clip.b),
    };
    let (w, h) = (device.r - device.l, device.b - device.t);
    let mut row = core::mem::take(&mut scratch.row);
    row.clear();
    row.resize(sect.width().max(0) as usize, 0);
    let mut runs = Runs {
        dev: Device {
            px: data,
            w,
            h,
            origin: (device.l, device.t),
        },
        row,
        curr_y: sect.t - 1,
        left: sect.l,
        width: sect.width(),
        top: sect.t,
        safe: !raw.convex,
    };
    aaa_fill_path(raw, scratch, clip, &mut runs, ir.t, ir.b);
    runs.flush();
    scratch.row = runs.row;
}

fn try_blit_fat_anti_rect(dev: &mut Device, raw: &Raw, clip: &IRect) -> bool {
    let Some(mut rect) = is_rect(raw) else {
        return false;
    };
    let clip = Rect {
        l: clip.l as f32,
        t: clip.t as f32,
        r: clip.r as f32,
        b: clip.b as f32,
    };
    if !rect.intersect(&clip) {
        return true;
    }
    if rect.round_out().width() < 3 {
        return false;
    }
    dev.blit_fat_anti_rect(&rect);
    true
}

fn aaa_fill_path<B: Additive>(
    raw: &Raw,
    scratch: &mut Scratch,
    clip: &IRect,
    blitter: &mut B,
    start_y: i32,
    stop_y: i32,
) {
    let e = core::mem::take(&mut scratch.edges);
    let list = core::mem::take(&mut scratch.list);
    let mut built = Builder::build(raw, e, list);
    let (n, list) = (built.n, core::mem::take(&mut built.list));
    let list = match built.e.first_chunk_mut::<SMALL>() {
        Some(small) if n <= SMALL => {
            let mut edges = Edges {
                e: Small(small),
                list,
            };
            fill_edges(raw, &mut edges, clip, blitter, start_y, stop_y);
            edges.list
        }
        _ => {
            let mut edges = Edges {
                e: Big(&mut built.e[..n]),
                list,
            };
            fill_edges(raw, &mut edges, clip, blitter, start_y, stop_y);
            edges.list
        }
    };
    (scratch.edges, scratch.list) = (built.e, list);
}

fn fill_edges<S: Store, B: Additive>(
    raw: &Raw,
    edges: &mut Edges<S>,
    clip: &IRect,
    blitter: &mut B,
    start_y: i32,
    stop_y: i32,
) {
    let count = edges.list.len();
    if count == 0 {
        return;
    }
    edges.link();
    let mut left_bound = int_to_fixed(clip.l);
    let mut right_bound = int_to_fixed(clip.r);
    if B::MASK {
        let ir = raw.bounds.round_out();
        left_bound = left_bound.max(int_to_fixed(ir.l));
        right_bound = right_bound.min(int_to_fixed(ir.r));
    }
    if raw.convex && count >= 2 {
        walk_convex_edges(edges, blitter, stop_y, left_bound, right_bound);
    } else {
        let skip_intersect = raw.pts.len() > ((stop_y - start_y) * 2) as usize;
        match raw.even_odd {
            true => walk_edges::<true, _, _>(
                edges,
                blitter,
                start_y,
                stop_y,
                left_bound,
                right_bound,
                skip_intersect,
            ),
            false => walk_edges::<false, _, _>(
                edges,
                blitter,
                start_y,
                stop_y,
                left_bound,
                right_bound,
                skip_intersect,
            ),
        }
    }
}

#[inline]
fn trapezoid_to_alpha(l1: Fixed, l2: Fixed) -> u8 {
    let area = (l1 + l2) / 2;
    (area >> 8) as u8
}

#[inline]
fn partial_triangle_to_alpha(a: Fixed, b: Fixed) -> u8 {
    let area = (a >> 11).wrapping_mul(a >> 11).wrapping_mul(b >> 11);
    ((area >> 8) & 0xFF) as u8
}

#[inline]
fn partial_alpha_fixed(alpha: u8, partial_height: Fixed) -> u8 {
    round_to_int((alpha as i32).wrapping_mul(partial_height)) as u8
}

#[inline]
fn partial_alpha(alpha: u8, full: u8) -> u8 {
    ((alpha as i32 * full as i32) >> 8) as u8
}

#[inline]
fn fixed_to_alpha(f: Fixed) -> u8 {
    partial_alpha_fixed(0xFF, f)
}

fn approximate_intersection(mut l1: Fixed, mut r1: Fixed, mut l2: Fixed, mut r2: Fixed) -> Fixed {
    if l1 > r1 {
        core::mem::swap(&mut l1, &mut r1);
    }
    if l2 > r2 {
        core::mem::swap(&mut l2, &mut r2);
    }
    (l1.max(l2) + r1.min(r2)) / 2
}

fn compute_alpha_above_line(alphas: &mut [u8], l: Fixed, r: Fixed, dy: Fixed, full: u8) {
    let rr = ceil_to_int(r);
    if rr == 1 {
        alphas[0] = partial_alpha((((rr << 17) - l - r) >> 9) as u8, full);
    } else if rr != 0 {
        let first = FIXED1 - l;
        let last = r - ((rr - 1) << 16);
        let first_h = fixed_mul(first, dy);
        alphas[0] = (fixed_mul(first, first_h) >> 9) as u8;
        let mut alpha16 = sat_add(first_h, dy >> 1);
        for a in alphas.iter_mut().take((rr - 1) as usize).skip(1) {
            *a = (alpha16 >> 8) as u8;
            alpha16 = sat_add(alpha16, dy);
        }
        alphas[(rr - 1) as usize] =
            (full as i32 - partial_triangle_to_alpha(last, dy) as i32) as u8;
    }
}

fn compute_alpha_below_line(alphas: &mut [u8], l: Fixed, r: Fixed, dy: Fixed, full: u8) {
    let rr = ceil_to_int(r);
    if rr == 1 {
        alphas[0] = partial_alpha(trapezoid_to_alpha(l, r), full);
    } else if rr != 0 {
        let first = FIXED1 - l;
        let last = r - ((rr - 1) << 16);
        let last_h = fixed_mul(last, dy);
        alphas[(rr - 1) as usize] = (fixed_mul(last, last_h) >> 9) as u8;
        let mut alpha16 = sat_add(last_h, dy >> 1);
        let mut i = rr - 2;
        while i > 0 {
            alphas[i as usize] = ((alpha16 >> 8) & 0xFF) as u8;
            alpha16 = sat_add(alpha16, dy);
            i -= 1;
        }
        alphas[0] = (full as i32 - partial_triangle_to_alpha(first, dy) as i32) as u8;
    }
}

#[allow(clippy::too_many_arguments)]
fn blit_single_alpha<B: Additive>(b: &mut B, y: i32, x: i32, alpha: u8, full: u8, no_real: bool) {
    if B::MASK {
        if let Some(a) = b.mask_px(x, y) {
            if full == 0xFF && !no_real {
                *a = alpha;
            } else {
                safely_add_alpha(a, partial_alpha(alpha, full));
            }
        }
    } else if full == 0xFF && !no_real {
        b.real_blit_v(x, y, 1, alpha);
    } else {
        b.add1(x, y, partial_alpha(alpha, full));
    }
}

#[allow(clippy::too_many_arguments)]
fn blit_two_alphas<B: Additive>(
    b: &mut B,
    y: i32,
    x: i32,
    a1: u8,
    a2: u8,
    full: u8,
    no_real: bool,
) {
    if B::MASK {
        if let Some(a) = b.mask_px(x, y) {
            safely_add_alpha(a, a1);
        }
        if let Some(a) = b.mask_px(x + 1, y) {
            safely_add_alpha(a, a2);
        }
    } else if full == 0xFF && !no_real {
        b.dev_blend(x, y, a1);
        b.dev_blend(x + 1, y, a2);
    } else {
        b.add1(x, y, a1);
        b.add1(x + 1, y, a2);
    }
}

fn blit_full_alpha<B: Additive>(b: &mut B, y: i32, x: i32, len: i32, full: u8, no_real: bool) {
    if B::MASK {
        for a in b.mask_span(x, y, len.max(0) as usize).0 {
            safely_add_alpha(a, full);
        }
    } else if full == 0xFF && !no_real {
        b.dev_blit_h(x, y, len);
    } else {
        b.add_n(x, y, len, full);
    }
}

#[allow(clippy::too_many_arguments)]
fn blit_aaa_trapezoid_row<B: Additive>(
    b: &mut B,
    y: i32,
    ul: Fixed,
    ur: Fixed,
    ll: Fixed,
    lr: Fixed,
    l_dy: Fixed,
    r_dy: Fixed,
    full: u8,
    no_real: bool,
) {
    let l = floor_to_int(ul);
    let r = ceil_to_int(lr);
    let len = r - l;
    if len == 1 {
        let alpha = trapezoid_to_alpha(ur - ul, lr - ll);
        blit_single_alpha(b, y, l, alpha, full, no_real);
        return;
    }
    if len <= 0 {
        return;
    }
    let mut quick = [0u8; 64];
    let mut long = Vec::new();
    let buf: &mut [u8] = if len <= 31 {
        &mut quick[..2 * (len as usize + 1)]
    } else {
        long.resize(2 * (len as usize + 1), 0);
        &mut long
    };
    let (alphas, temp) = buf.split_at_mut(len as usize + 1);
    for a in &mut alphas[..len as usize] {
        *a = full;
    }

    let u_l = floor_to_int(ul);
    let l_l = ceil_to_int(ll);
    if u_l + 2 == l_l {
        let first = int_to_fixed(u_l) + FIXED1 - ul;
        let second = ll - ul - first;
        let a1 = (full as i32 - partial_triangle_to_alpha(first, l_dy) as i32) as u8;
        let a2 = partial_triangle_to_alpha(second, l_dy);
        alphas[0] = alphas[0].saturating_sub(a1);
        alphas[1] = alphas[1].saturating_sub(a2);
    } else {
        let at = (u_l - l) as usize;
        compute_alpha_below_line(
            &mut temp[at..],
            ul - int_to_fixed(u_l),
            ll - int_to_fixed(u_l),
            l_dy,
            full,
        );
        for i in u_l..l_l {
            let k = (i - l) as usize;
            alphas[k] = alphas[k].saturating_sub(temp[k]);
        }
    }

    let u_r = floor_to_int(ur);
    let l_r = ceil_to_int(lr);
    if u_r + 2 == l_r {
        let first = int_to_fixed(u_r) + FIXED1 - ur;
        let second = lr - ur - first;
        let a1 = partial_triangle_to_alpha(first, r_dy);
        let a2 = (full as i32 - partial_triangle_to_alpha(second, r_dy) as i32) as u8;
        let n = len as usize;
        alphas[n - 2] = alphas[n - 2].saturating_sub(a1);
        alphas[n - 1] = alphas[n - 1].saturating_sub(a2);
    } else {
        let at = (u_r - l) as usize;
        compute_alpha_above_line(
            &mut temp[at..],
            ur - int_to_fixed(u_r),
            lr - int_to_fixed(u_r),
            r_dy,
            full,
        );
        for i in u_r..l_r {
            let k = (i - l) as usize;
            alphas[k] = alphas[k].saturating_sub(temp[k]);
        }
    }

    let alphas = &alphas[..len as usize];
    if B::MASK {
        let (px, skip) = b.mask_span(l, y, alphas.len());
        for (a, &d) in px.iter_mut().zip(&alphas[skip..]) {
            safely_add_alpha(a, d);
        }
    } else if full == 0xFF && !no_real {
        b.dev_blend_row(l, y, alphas);
    } else {
        b.add_row(l, y, alphas);
    }
}

#[allow(clippy::too_many_arguments)]
#[inline(always)]
fn blit_trapezoid_row<B: Additive>(
    b: &mut B,
    y: i32,
    mut ul: Fixed,
    mut ur: Fixed,
    mut ll: Fixed,
    mut lr: Fixed,
    l_dy: Fixed,
    r_dy: Fixed,
    full: u8,
    no_real: bool,
) {
    if ul > ur {
        return;
    }
    if ll > lr {
        ll = approximate_intersection(ul, ll, ur, lr);
        lr = ll;
    }
    if ul == ur && ll == lr {
        return;
    }
    if ul > ll {
        core::mem::swap(&mut ul, &mut ll);
    }
    if ur > lr {
        core::mem::swap(&mut ur, &mut lr);
    }
    let join_left = ceil_to_fixed(ll);
    let join_rite = floor_to_fixed(ur);
    if join_left <= join_rite {
        if ul < join_left {
            let len = ceil_to_int(join_left - ul);
            if len == 1 {
                let alpha = trapezoid_to_alpha(join_left - ul, join_left - ll);
                blit_single_alpha(b, y, ul >> 16, alpha, full, no_real);
            } else if len == 2 {
                let first = join_left - FIXED1 - ul;
                let second = ll - ul - first;
                let a1 = partial_triangle_to_alpha(first, l_dy);
                let a2 = (full as i32 - partial_triangle_to_alpha(second, l_dy) as i32) as u8;
                blit_two_alphas(b, y, ul >> 16, a1, a2, full, no_real);
            } else {
                blit_aaa_trapezoid_row(
                    b, y, ul, join_left, ll, join_left, l_dy, MAX_S32, full, no_real,
                );
            }
        }
        if join_left < join_rite {
            blit_full_alpha(
                b,
                y,
                floor_to_int(join_left),
                floor_to_int(join_rite - join_left),
                full,
                no_real,
            );
        }
        if lr > join_rite {
            let len = ceil_to_int(lr - join_rite);
            if len == 1 {
                let alpha = trapezoid_to_alpha(ur - join_rite, lr - join_rite);
                blit_single_alpha(b, y, join_rite >> 16, alpha, full, no_real);
            } else if len == 2 {
                let first = join_rite + FIXED1 - ur;
                let second = lr - ur - first;
                let a1 = (full as i32 - partial_triangle_to_alpha(first, r_dy) as i32) as u8;
                let a2 = partial_triangle_to_alpha(second, r_dy);
                blit_two_alphas(b, y, join_rite >> 16, a1, a2, full, no_real);
            } else {
                blit_aaa_trapezoid_row(
                    b, y, join_rite, ur, join_rite, lr, MAX_S32, r_dy, full, no_real,
                );
            }
        }
    } else {
        blit_aaa_trapezoid_row(b, y, ul, ur, ll, lr, l_dy, r_dy, full, no_real);
    }
}

fn is_smooth_enough2<S: Store>(e: &Edges<S>, this: u32, next: u32) -> bool {
    let t = &e.e[this];
    if t.curve_count < 0 {
        let dd = t.curve_shift as i32;
        return (t.cdx.wrapping_abs() >> 1) >= (t.cddx.wrapping_abs() >> dd)
            && (t.cdy.wrapping_abs() >> 1) >= (t.cddy.wrapping_abs() >> dd)
            && (t.cdy.wrapping_sub(t.cddy >> dd) >> t.to_fixed_shift) >= FIXED1;
    } else if t.curve_count > 0 {
        return (t.cdx.wrapping_abs() >> 1) >= t.cddx.wrapping_abs()
            && (t.cdy.wrapping_abs() >> 1) >= t.cddy.wrapping_abs()
            && (t.cdy.wrapping_sub(t.cddy) >> t.curve_shift) >= FIXED1;
    }
    let n = &e.e[next];
    sat_sub(n.dx, t.dx).wrapping_abs() <= FIXED1 && n.lower_y.wrapping_sub(n.upper_y) >= FIXED1
}

fn is_smooth_enough<S: Store>(
    e: &Edges<S>,
    left: u32,
    rite: u32,
    mut curr: u32,
    stop_y: i32,
) -> bool {
    let stop = shl(stop_y, 16);
    if e.e[curr].upper_y >= stop {
        return false;
    }
    let (le, re) = (&e.e[left], &e.e[rite]);
    if le.lower_y.wrapping_add(FIXED1) < re.lower_y {
        return is_smooth_enough2(e, left, curr);
    } else if le.lower_y > re.lower_y.wrapping_add(FIXED1) {
        return is_smooth_enough2(e, rite, curr);
    }
    let mut next_curr = e.e[curr].next;
    if e.e[next_curr].upper_y >= stop_y << 16 {
        return false;
    }
    if e.e[next_curr].upper_x < e.e[curr].upper_x {
        core::mem::swap(&mut curr, &mut next_curr);
    }
    is_smooth_enough2(e, left, curr) && is_smooth_enough2(e, rite, next_curr)
}

fn walk_convex_edges<S: Store, B: Additive>(
    e: &mut Edges<S>,
    b: &mut B,
    stop_y: i32,
    left_bound: Fixed,
    rite_bound: Fixed,
) {
    let mut left_e = e.e[HEAD].next;
    let mut rite_e = e.e[left_e].next;
    let mut curr_e = e.e[rite_e].next;
    let mut y = e.e[left_e].upper_y.max(e.e[rite_e].upper_y);
    macro_rules! ed {
        ($i:expr) => {
            e.e[$i]
        };
    }
    'walk: loop {
        while ed!(left_e).lower_y <= y || ed!(rite_e).lower_y <= y {
            while ed!(left_e).lower_y <= y {
                if !ed!(left_e).update() {
                    if floor_to_int(ed!(curr_e).upper_y) >= stop_y {
                        break 'walk;
                    }
                    left_e = curr_e;
                    curr_e = ed!(curr_e).next;
                }
            }
            while ed!(rite_e).lower_y <= y {
                if !ed!(rite_e).update() {
                    if floor_to_int(ed!(curr_e).upper_y) >= stop_y {
                        break 'walk;
                    }
                    rite_e = curr_e;
                    curr_e = ed!(curr_e).next;
                }
            }
            let prev_y = y;
            y = y.max(ed!(left_e).upper_y).max(ed!(rite_e).upper_y);
            b.flush_if_y_changed(prev_y, y);
        }

        if floor_to_int(y) >= stop_y {
            break;
        }

        ed!(left_e).go_y(y);
        ed!(rite_e).go_y(y);

        if ed!(left_e).x > ed!(rite_e).x
            || (ed!(left_e).x == ed!(rite_e).x && ed!(left_e).dx > ed!(rite_e).dx)
        {
            core::mem::swap(&mut left_e, &mut rite_e);
        }

        let mut local_bot = ed!(left_e).lower_y.min(ed!(rite_e).lower_y);
        if is_smooth_enough(e, left_e, rite_e, curr_e, stop_y) {
            local_bot = ceil_to_fixed(local_bot);
        }
        local_bot = local_bot.min(int_to_fixed(stop_y));

        let mut left = clamp_c(ed!(left_e).x, left_bound, rite_bound);
        let d_left = ed!(left_e).dx;
        let mut rite = clamp_c(ed!(rite_e).x, left_bound, rite_bound);
        let d_rite = ed!(rite_e).dx;
        if (d_left | d_rite) == 0 {
            let full_left = ceil_to_int(left);
            let full_rite = floor_to_int(rite);
            let partial_left = int_to_fixed(full_left) - left;
            let partial_rite = rite - int_to_fixed(full_rite);
            let full_top = ceil_to_int(y);
            let full_bot = floor_to_int(local_bot);
            let mut partial_top = int_to_fixed(full_top) - y;
            let mut partial_bot = local_bot - int_to_fixed(full_bot);
            if full_top > full_bot {
                partial_top -= FIXED1 - partial_bot;
                partial_bot = 0;
            }
            if full_rite >= full_left {
                if partial_top > 0 {
                    if partial_left > 0 {
                        b.add1(
                            full_left - 1,
                            full_top - 1,
                            fixed_to_alpha(fixed_mul(partial_top, partial_left)),
                        );
                    }
                    b.add_n(
                        full_left,
                        full_top - 1,
                        full_rite - full_left,
                        fixed_to_alpha(partial_top),
                    );
                    if partial_rite > 0 {
                        b.add1(
                            full_rite,
                            full_top - 1,
                            fixed_to_alpha(fixed_mul(partial_top, partial_rite)),
                        );
                    }
                    b.flush_if_y_changed(y, y + partial_top);
                }
                if full_bot > full_top
                    && (full_rite > full_left
                        || fixed_to_alpha(partial_left) > 0
                        || fixed_to_alpha(partial_rite) > 0)
                {
                    b.real_blit_anti_rect(
                        full_left - 1,
                        full_top,
                        full_rite - full_left,
                        full_bot - full_top,
                        fixed_to_alpha(partial_left),
                        fixed_to_alpha(partial_rite),
                    );
                }
                if partial_bot > 0 {
                    if partial_left > 0 {
                        b.add1(
                            full_left - 1,
                            full_bot,
                            fixed_to_alpha(fixed_mul(partial_bot, partial_left)),
                        );
                    }
                    b.add_n(
                        full_left,
                        full_bot,
                        full_rite - full_left,
                        fixed_to_alpha(partial_bot),
                    );
                    if partial_rite > 0 {
                        b.add1(
                            full_rite,
                            full_bot,
                            fixed_to_alpha(fixed_mul(partial_bot, partial_rite)),
                        );
                    }
                }
            } else {
                let width = rite - left;
                if width > 0 {
                    if partial_top > 0 {
                        b.add_n(
                            full_left - 1,
                            full_top - 1,
                            1,
                            fixed_to_alpha(fixed_mul(partial_top, width)),
                        );
                        b.flush_if_y_changed(y, y + partial_top);
                    }
                    if full_bot > full_top {
                        b.real_blit_v(
                            full_left - 1,
                            full_top,
                            full_bot - full_top,
                            fixed_to_alpha(width),
                        );
                    }
                    if partial_bot > 0 {
                        b.add_n(
                            full_left - 1,
                            full_bot,
                            1,
                            fixed_to_alpha(fixed_mul(partial_bot, width)),
                        );
                    }
                }
            }
            y = local_bot;
        } else {
            const SNAP_DIGIT: Fixed = FIXED1 >> 4;
            const SNAP_HALF: Fixed = SNAP_DIGIT >> 1;
            const SNAP_MASK: Fixed = -1 ^ (SNAP_DIGIT - 1);
            left = left.wrapping_add(SNAP_HALF);
            rite = rite.wrapping_add(SNAP_HALF);
            let min_x = left_bound.wrapping_add(SNAP_HALF);
            let max_x = rite_bound.wrapping_add(SNAP_HALF);
            let mut count = ceil_to_int(local_bot) - floor_to_int(y);
            let (l_dy, r_dy) = (ed!(left_e).dy, ed!(rite_e).dy);
            if count > 1 {
                if (y as u32 & 0xFFFF_0000) as i32 != y {
                    count -= 1;
                    let next_y = ceil_to_fixed(y + 1);
                    let d_y = next_y - y;
                    let next_left = clamp_c(sat_add(left, fixed_mul(d_left, d_y)), min_x, max_x);
                    let next_rite = clamp_c(sat_add(rite, fixed_mul(d_rite, d_y)), min_x, max_x);
                    blit_trapezoid_row(
                        b,
                        y >> 16,
                        left & SNAP_MASK,
                        rite & SNAP_MASK,
                        next_left & SNAP_MASK,
                        next_rite & SNAP_MASK,
                        l_dy,
                        r_dy,
                        partial_alpha_fixed(0xFF, d_y),
                        false,
                    );
                    b.flush_if_y_changed(y, next_y);
                    left = next_left;
                    rite = next_rite;
                    y = next_y;
                }
                while count > 1 {
                    count -= 1;
                    let next_y = y + FIXED1;
                    let next_left = clamp_c(sat_add(left, d_left), min_x, max_x);
                    let next_rite = clamp_c(sat_add(rite, d_rite), min_x, max_x);
                    blit_trapezoid_row(
                        b,
                        y >> 16,
                        left & SNAP_MASK,
                        rite & SNAP_MASK,
                        next_left & SNAP_MASK,
                        next_rite & SNAP_MASK,
                        l_dy,
                        r_dy,
                        0xFF,
                        false,
                    );
                    b.flush_if_y_changed(y, next_y);
                    left = next_left;
                    rite = next_rite;
                    y = next_y;
                }
            }
            let d_y = local_bot - y;
            let next_left = clamp_c(sat_add(left, fixed_mul(d_left, d_y)), min_x, max_x);
            let next_rite = clamp_c(sat_add(rite, fixed_mul(d_rite, d_y)), min_x, max_x);
            blit_trapezoid_row(
                b,
                y >> 16,
                left & SNAP_MASK,
                rite & SNAP_MASK,
                next_left & SNAP_MASK,
                next_rite & SNAP_MASK,
                l_dy,
                r_dy,
                partial_alpha_fixed(0xFF, d_y),
                false,
            );
            b.flush_if_y_changed(y, local_bot);
            left = next_left;
            rite = next_rite;
            y = local_bot;
            left = left.wrapping_sub(SNAP_HALF);
            rite = rite.wrapping_sub(SNAP_HALF);
        }

        ed!(left_e).x = left;
        ed!(rite_e).x = rite;
        ed!(left_e).y = y;
        ed!(rite_e).y = y;
    }
}

#[inline]
fn update_next_next_y(y: Fixed, next_y: Fixed, next_next_y: &mut Fixed) {
    if y > next_y && y < *next_next_y {
        *next_next_y = y;
    }
}

fn check_intersection<S: Store>(e: &Edges<S>, i: u32, next_y: Fixed, next_next_y: &mut Fixed) {
    let edge = &e.e[i];
    let prev = &e.e[edge.prev];
    if prev.prev != NONE && prev.x.wrapping_add(prev.dx) > edge.x.wrapping_add(edge.dx) {
        *next_next_y = next_y + (FIXED1 >> ACCURACY);
    }
}

fn check_intersection_fwd<S: Store>(e: &Edges<S>, i: u32, next_y: Fixed, next_next_y: &mut Fixed) {
    let edge = &e.e[i];
    let next = &e.e[edge.next];
    if next.next != NONE && edge.x.wrapping_add(edge.dx) > next.x.wrapping_add(next.dx) {
        *next_next_y = next_y + (FIXED1 >> ACCURACY);
    }
}

/// `next_next_y` as the new edges leave it.
fn insert_new_edges<S: Store>(
    e: &mut Edges<S>,
    new_edge: u32,
    y: Fixed,
    mut next_next_y: Fixed,
) -> Fixed {
    insert_new_edges_into(e, new_edge, y, &mut next_next_y);
    next_next_y
}

#[inline(always)]
fn insert_new_edges_into<S: Store>(
    e: &mut Edges<S>,
    mut new_edge: u32,
    y: Fixed,
    next_next_y: &mut Fixed,
) {
    if e.e[new_edge].upper_y > y {
        update_next_next_y(e.e[new_edge].upper_y, y, next_next_y);
        return;
    }
    let prev = e.e[new_edge].prev;
    if e.e[prev].x <= e.e[new_edge].x {
        while e.e[new_edge].upper_y <= y {
            check_intersection(e, new_edge, y, next_next_y);
            update_next_next_y(e.e[new_edge].lower_y, y, next_next_y);
            new_edge = e.e[new_edge].next;
        }
        update_next_next_y(e.e[new_edge].upper_y, y, next_next_y);
        return;
    }
    let mut start = e.backward_insert_start(prev, e.e[new_edge].x);
    loop {
        let next = e.e[new_edge].next;
        let mut found = false;
        loop {
            if e.e[start].next == new_edge {
                found = true;
                break;
            }
            let after = e.e[start].next;
            if e.e[after].x >= e.e[new_edge].x {
                break;
            }
            start = after;
        }
        if !found {
            e.remove(new_edge);
            e.insert_after(new_edge, start);
        }
        check_intersection(e, new_edge, y, next_next_y);
        check_intersection_fwd(e, new_edge, y, next_next_y);
        update_next_next_y(e.e[new_edge].lower_y, y, next_next_y);
        start = new_edge;
        new_edge = next;
        if e.e[new_edge].upper_y > y {
            break;
        }
    }
    update_next_next_y(e.e[new_edge].upper_y, y, next_next_y);
}

fn edges_too_close<S: Store>(e: &Edges<S>, prev: u32, next: u32, lower_y: Fixed) -> bool {
    if prev == NONE || next == NONE {
        return false;
    }
    let (p, n) = (&e.e[prev], &e.e[next]);
    n.upper_y < lower_y && p.x.wrapping_add(FIXED1) >= n.x.wrapping_sub(n.dx.wrapping_abs())
}

#[inline]
fn edges_too_close_rite(prev_rite: i32, ul: Fixed, ll: Fixed) -> bool {
    prev_rite > floor_to_int(ul) || prev_rite > floor_to_int(ll)
}

/// `EVEN_ODD`: Skia's `windingMask` (1 for even-odd, -1 for nonzero),
/// with which the walk tests a winding.
fn walk_edges<const EVEN_ODD: bool, S: Store, B: Additive>(
    e: &mut Edges<S>,
    b: &mut B,
    start_y: i32,
    stop_y: i32,
    left_clip: Fixed,
    right_clip: Fixed,
    skip_intersect: bool,
) {
    macro_rules! ed {
        ($i:expr) => {
            e.e[$i]
        };
    }
    let mask: i32 = if EVEN_ODD { 1 } else { -1 };
    ed!(HEAD).x = left_clip;
    ed!(HEAD).upper_x = left_clip;
    ed!(TAIL).x = right_clip;
    ed!(TAIL).upper_x = right_clip;
    let mut y = ed!(ed!(HEAD).next).upper_y.max(int_to_fixed(start_y));
    let mut next_next_y = MAX_S32;
    {
        let mut edge = ed!(HEAD).next;
        while ed!(edge).upper_y <= y {
            ed!(edge).go_y(y);
            update_next_next_y(ed!(edge).lower_y, y, &mut next_next_y);
            edge = ed!(edge).next;
        }
        update_next_next_y(ed!(edge).upper_y, y, &mut next_next_y);
    }

    loop {
        let mut w = 0i32;
        let mut prev_x = ed!(HEAD).x;
        let mut next_y = next_next_y.min(ceil_to_fixed(y.wrapping_add(1)));
        let mut curr_e = ed!(HEAD).next;
        let mut left_e = HEAD;
        let mut left = left_clip;
        let mut left_dy = 0;
        let mut prev_rite = floor_to_int(left_clip);
        next_next_y = MAX_S32;

        let mut y_shift = 0;
        if (next_y - y) & (FIXED1 >> 2) != 0 {
            y_shift = 2;
            next_y = y + (FIXED1 >> 2);
        } else if (next_y - y) & (FIXED1 >> 1) != 0 {
            y_shift = 1;
        }
        let full = fixed_to_alpha(next_y - y);
        let no_real = false;

        while ed!(curr_e).upper_y <= y {
            let prev_in = w & mask != 0;
            w += ed!(curr_e).winding as i32;
            let in_interval = w & mask != 0;
            let is_left = in_interval && !prev_in;
            let is_rite = !in_interval && prev_in;
            if is_rite {
                let mut rite = ed!(curr_e).x;
                ed!(curr_e).go_y_shift(next_y, y_shift);
                let next_left = left_clip.max(ed!(left_e).x);
                rite = right_clip.min(rite);
                let next_rite = right_clip.min(ed!(curr_e).x);
                let too_close = full == 0xFF
                    && (edges_too_close_rite(prev_rite, left, ed!(left_e).x)
                        || edges_too_close(e, curr_e, ed!(curr_e).next, next_y));
                let r_dy = ed!(curr_e).dy;
                blit_trapezoid_row(
                    b,
                    y >> 16,
                    left,
                    rite,
                    next_left,
                    next_rite,
                    left_dy,
                    r_dy,
                    full,
                    no_real || too_close,
                );
                prev_rite = ceil_to_int(rite.max(ed!(curr_e).x));
            } else {
                if is_left {
                    left = ed!(curr_e).x.max(left_clip);
                    left_dy = ed!(curr_e).dy;
                    left_e = curr_e;
                }
                ed!(curr_e).go_y_shift(next_y, y_shift);
            }

            let next = ed!(curr_e).next;
            while ed!(curr_e).lower_y <= next_y {
                let c = &mut ed!(curr_e);
                if c.curve_count < 0 {
                    c.cx = c.x;
                    c.snapped_y = c.y;
                    if !c.update_cubic() {
                        break;
                    }
                } else if c.curve_count > 0 {
                    // The quad's snapped x.
                    c.cdddx = c.x;
                    c.snapped_y = c.y;
                    if !c.update_quadratic() {
                        break;
                    }
                } else {
                    break;
                }
            }

            if ed!(curr_e).lower_y <= next_y {
                e.remove(curr_e);
            } else {
                update_next_next_y(ed!(curr_e).lower_y, next_y, &mut next_next_y);
                let new_x = ed!(curr_e).x;
                if new_x < prev_x {
                    e.backward_insert_based_on_x(curr_e);
                } else {
                    prev_x = new_x;
                }
                if !skip_intersect {
                    check_intersection(e, curr_e, next_y, &mut next_next_y);
                }
            }
            curr_e = next;
        }

        if w & mask != 0 {
            let too_close = full == 0xFF && edges_too_close(e, ed!(left_e).prev, left_e, next_y);
            blit_trapezoid_row(
                b,
                y >> 16,
                left,
                right_clip,
                left_clip.max(ed!(left_e).x),
                right_clip,
                left_dy,
                0,
                full,
                no_real || too_close,
            );
        }

        y = next_y;
        if y >= int_to_fixed(stop_y) {
            break;
        }
        next_next_y = insert_new_edges(e, curr_e, y, next_next_y);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn floor_and_ceil_are_libms() {
        let mut v = [
            0.,
            -0.,
            0.5,
            -0.5,
            1.,
            -1.,
            2.5e9,
            -2.5e9,
            2_147_483_520.,
            -2_147_483_648.,
            -2_147_483_904.,
            f32::MAX,
            f32::MIN,
            f32::INFINITY,
            f32::NEG_INFINITY,
            f32::NAN,
            f32::EPSILON,
            -f32::EPSILON,
        ]
        .to_vec();
        v.extend((-4000..4000).map(|i| i as f32 * 0.37));
        for v in v {
            assert_eq!(floor_to_i32(v), v.floor() as i32, "floor {v}");
            assert_eq!(ceil_to_i32(v), v.ceil() as i32, "ceil {v}");
        }
    }

    #[test]
    fn quick_inverse_is_skias_table() {
        // Entries of SkAnalyticEdge.cpp's table, by FDot6 x.
        for (x, want) in [
            (-1024, -4096),
            (-1023, -4100),
            (-3, -1_398_101),
            (-1, -4_194_304),
            (0, 0),
        ] {
            assert_eq!(quick_inverse(x), want);
            assert_eq!(quick_inverse(-x), -want);
        }
    }
}
