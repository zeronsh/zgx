//! CSS's `clip-path`: a basic shape (`inset()`, `circle()`, `ellipse()`,
//! `polygon()`, `path()`) in a reference box, read, written back, and drawn
//! into an image mask of its coverage, one texel to a device pixel.

use crate::decoration::Corners;
use crate::layout::Length;
use crate::scene::Insets;

/// CSS's `clip-path`, as `CssClipPath::parse` reads it. See
/// `Styled::css_clip_path`.
#[doc(hidden)]
#[derive(Clone, Debug, PartialEq)]
pub struct CssClipPath {
    /// The shape; `None` for a box alone, its own rounded corners.
    pub shape: Option<ClipShape>,
    /// The box the shape's lengths are of (`border-box` unless given).
    pub reference: ShapeBox,
}
/// Which of the node's boxes a clip path is in.
#[doc(hidden)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ShapeBox {
    #[default]
    BorderBox,
    PaddingBox,
    ContentBox,
}
/// A radius of `circle()` or `ellipse()`.
#[doc(hidden)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ShapeRadius {
    Length(Length),
    ClosestSide,
    FarthestSide,
}
/// One of CSS's basic shapes, its lengths of the reference box.
#[doc(hidden)]
#[derive(Clone, Debug, PartialEq)]
pub enum ClipShape {
    /// The box less these (top, right, bottom, left), its corners rounded by
    /// these (horizontal, vertical) radii (top-left, top-right,
    /// bottom-right, bottom-left).
    Inset {
        sides: [Length; 4],
        radii: [(Length, Length); 4],
    },
    Circle {
        radius: ShapeRadius,
        at: (Length, Length),
    },
    Ellipse {
        radii: (ShapeRadius, ShapeRadius),
        at: (Length, Length),
    },
    Polygon {
        even_odd: bool,
        points: Vec<(Length, Length)>,
    },
    /// An SVG path, in points from the reference box's corner: its
    /// subpaths, flattened when drawn.
    Path {
        even_odd: bool,
        d: std::sync::Arc<str>,
    },
}

/// The largest side of a clip path's mask, in texels: past it, drawn
/// coarser.
const MOST: f32 = 4096.;

impl CssClipPath {
    /// `text` as CSS's `clip-path` (`"circle(40% at 30% 50%)"`,
    /// `"inset(8px round 12px) padding-box"`): `None` for `none`, or what
    /// zgx doesn't read (`url()`, `margin-box`, a four-value position).
    pub fn parse(text: &str) -> Option<Self> {
        let text = text.trim();
        let mut shape = None;
        let mut reference = None;
        let mut rest = text;
        while !rest.is_empty() {
            if let Some(open) = rest.find('(').filter(|open| !rest[..*open].contains(' ')) {
                let close = closing(rest, open)?;
                if shape.is_some() {
                    return None;
                }
                let name = rest[..open].trim().to_ascii_lowercase();
                shape = Some(basic_shape(&name, rest[open + 1..close].trim())?);
                rest = rest[close + 1..].trim_start();
            } else {
                let end = rest.find(char::is_whitespace).unwrap_or(rest.len());
                if reference.is_some() {
                    return None;
                }
                reference = Some(match rest[..end].to_ascii_lowercase().as_str() {
                    "border-box" | "fill-box" | "stroke-box" | "view-box" => ShapeBox::BorderBox,
                    "padding-box" => ShapeBox::PaddingBox,
                    "content-box" => ShapeBox::ContentBox,
                    _ => return None,
                });
                rest = rest[end..].trim_start();
            }
        }
        (shape.is_some() || reference.is_some()).then(|| Self {
            shape,
            reference: reference.unwrap_or_default(),
        })
    }
    /// It as CSS writes it (what the DOM draws; `parse` reads it back).
    pub fn css(&self) -> String {
        let shape = self.shape.as_ref().map(|shape| match shape {
            ClipShape::Inset { sides, radii } => {
                let mut s = format!("inset({}", lengths(sides));
                if radii.iter().any(|(x, y)| !zero(*x) || !zero(*y)) {
                    let xs: Vec<Length> = radii.iter().map(|r| r.0).collect();
                    let ys: Vec<Length> = radii.iter().map(|r| r.1).collect();
                    s.push_str(&format!(" round {} / {}", lengths(&xs), lengths(&ys)));
                }
                s + ")"
            }
            ClipShape::Circle { radius, at } => {
                format!("circle({} at {})", radius_css(*radius), pair(*at))
            }
            ClipShape::Ellipse { radii, at } => format!(
                "ellipse({} {} at {})",
                radius_css(radii.0),
                radius_css(radii.1),
                pair(*at)
            ),
            ClipShape::Polygon { even_odd, points } => {
                let points: Vec<String> = points.iter().map(|p| pair(*p)).collect();
                let rule = if *even_odd { "evenodd, " } else { "" };
                format!("polygon({rule}{})", points.join(", "))
            }
            ClipShape::Path { even_odd, d } => {
                let rule = if *even_odd { "evenodd, " } else { "" };
                format!("path({rule}\"{d}\")")
            }
        });
        let reference = match self.reference {
            ShapeBox::BorderBox if shape.is_some() => None,
            ShapeBox::BorderBox => Some("border-box"),
            ShapeBox::PaddingBox => Some("padding-box"),
            ShapeBox::ContentBox => Some("content-box"),
        };
        [shape, reference.map(str::to_string)]
            .into_iter()
            .flatten()
            .collect::<Vec<_>>()
            .join(" ")
    }
    /// The mask showing what it keeps of a node `size` large, its border
    /// `borders` and padding `padding` wide and its corners `corners`, a
    /// texel to a device pixel at `scale`: where the shape lies, its edges'
    /// coverage exact (as Chrome's are antialiased). `None` where it keeps
    /// nothing. Its offset is from the box as painted, `snapped_by` past
    /// the box as laid out (onto device pixels), the shape still on the
    /// box as laid out, as Chrome's: its texels stay on the device's.
    pub(crate) fn mask(
        &self,
        size: (f32, f32),
        borders: Insets,
        padding: Insets,
        corners: Corners,
        scale: f32,
        snapped_by: (f32, f32),
    ) -> Option<crate::scene::ImageMask> {
        let (mut rings, even_odd) = self.rings(size, borders, padding, corners, scale)?;
        if snapped_by != (0., 0.) {
            for (x, y) in rings.iter_mut().flatten() {
                (*x, *y) = (*x - snapped_by.0, *y - snapped_by.1);
            }
        }
        // Its texels: where the rings lie, on the device's pixels, no
        // further than a box's size past the node's.
        let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
        for (x, y) in rings.iter().flatten() {
            (x0, y0, x1, y1) = (x0.min(*x), y0.min(*y), x1.max(*x), y1.max(*y));
        }
        x0 = x0.max(-size.0);
        y0 = y0.max(-size.1);
        x1 = x1.min(2. * size.0);
        y1 = y1.min(2. * size.1);
        if !(x1 > x0 && y1 > y0) {
            return None;
        }
        let scale = scale.min(MOST / (x1 - x0).max(y1 - y0));
        let (x0, y0) = ((x0 * scale).floor() / scale, (y0 * scale).floor() / scale);
        let w = ((x1 - x0) * scale).ceil().max(1.) as usize;
        let h = ((y1 - y0) * scale).ceil().max(1.) as usize;
        let rings: Rings = rings
            .iter()
            .map(|ring| {
                ring.iter()
                    .map(|(x, y)| ((x - x0) * scale, (y - y0) * scale))
                    .collect()
            })
            .collect();
        let alpha = coverage(&rings, w, h, even_odd);
        let mut rgba = Vec::with_capacity(w * h * 4);
        for a in alpha {
            rgba.extend_from_slice(&[255, 255, 255, a]);
        }
        let image = crate::image::ImageData::new(w as u32, h as u32, rgba).ok()?;
        Some(crate::scene::ImageMask {
            image: std::sync::Arc::new(image),
            offset: (x0, y0),
            size: (w as f32 / scale, h as f32 / scale),
        })
    }
    /// Its outline as closed rings of points in the node's space, flattened
    /// to within a twentieth of a device pixel, and whether they fill even-odd.
    pub(crate) fn rings(
        &self,
        (w, h): (f32, f32),
        borders: Insets,
        padding: Insets,
        corners: Corners,
        scale: f32,
    ) -> Option<(Rings, bool)> {
        if !(w > 0. && h > 0.) {
            return None;
        }
        let scale = if scale > 0. { scale } else { 1. };
        // The reference box, and its corners' radii (CSS's for the padding
        // and content boxes: the border's less its width, not below 0).
        let inner = |by: Insets| Insets {
            top: borders.top + by.top,
            right: borders.right + by.right,
            bottom: borders.bottom + by.bottom,
            left: borders.left + by.left,
        };
        let less = match self.reference {
            ShapeBox::BorderBox => Insets::default(),
            ShapeBox::PaddingBox => borders,
            ShapeBox::ContentBox => inner(padding),
        };
        let (bx, by) = (less.left, less.top);
        let (bw, bh) = (
            (w - less.left - less.right).max(0.),
            (h - less.top - less.bottom).max(0.),
        );
        let resolve = |l: Length, whole: f32| match l {
            Length::Px(p) => p,
            Length::Percent(f) => f * whole,
            _ => 0.,
        };
        let tolerance = 0.05 / scale;
        let mut rings = Vec::new();
        let mut even_odd = false;
        match &self.shape {
            None => {
                let radius = |r: f32, a: f32, b: f32| ((r - a).max(0.), (r - b).max(0.));
                let radii = [
                    radius(corners.top_left, less.left, less.top),
                    radius(corners.top_right, less.right, less.top),
                    radius(corners.bottom_right, less.right, less.bottom),
                    radius(corners.bottom_left, less.left, less.bottom),
                ];
                rings.push(rounded((bx, by, bw, bh), radii, tolerance));
            }
            Some(ClipShape::Inset { sides, radii }) => {
                let [t, r, b, l] = [
                    resolve(sides[0], bh),
                    resolve(sides[1], bw),
                    resolve(sides[2], bh),
                    resolve(sides[3], bw),
                ];
                // Insets past each other meet in the middle: nothing.
                let (iw, ih) = (bw - l - r, bh - t - b);
                if iw <= 0. || ih <= 0. {
                    return None;
                }
                let radii = radii.map(|(x, y)| (resolve(x, iw), resolve(y, ih)));
                rings.push(rounded((bx + l, by + t, iw, ih), radii, tolerance));
            }
            Some(ClipShape::Circle { radius, at }) => {
                let (cx, cy) = (resolve(at.0, bw), resolve(at.1, bh));
                let sides = [cx, bw - cx, cy, bh - cy].map(f32::abs);
                let r = match radius {
                    ShapeRadius::Length(l) => {
                        resolve(*l, (bw * bw + bh * bh).sqrt() / std::f32::consts::SQRT_2)
                    }
                    ShapeRadius::ClosestSide => sides.into_iter().fold(f32::MAX, f32::min),
                    ShapeRadius::FarthestSide => sides.into_iter().fold(0., f32::max),
                };
                rings.push(ellipse((bx + cx, by + cy), (r, r), tolerance));
            }
            Some(ClipShape::Ellipse { radii, at }) => {
                let (cx, cy) = (resolve(at.0, bw), resolve(at.1, bh));
                let side = |r: ShapeRadius, c: f32, whole: f32| match r {
                    ShapeRadius::Length(l) => resolve(l, whole),
                    ShapeRadius::ClosestSide => c.abs().min((whole - c).abs()),
                    ShapeRadius::FarthestSide => c.abs().max((whole - c).abs()),
                };
                let r = (side(radii.0, cx, bw), side(radii.1, cy, bh));
                rings.push(ellipse((bx + cx, by + cy), r, tolerance));
            }
            Some(ClipShape::Polygon {
                even_odd: eo,
                points,
            }) => {
                even_odd = *eo;
                rings.push(
                    points
                        .iter()
                        .map(|(x, y)| (bx + resolve(*x, bw), by + resolve(*y, bh)))
                        .collect(),
                );
            }
            Some(ClipShape::Path { even_odd: eo, d }) => {
                even_odd = *eo;
                for ring in svg_rings(d, tolerance)? {
                    rings.push(ring.into_iter().map(|(x, y)| (bx + x, by + y)).collect());
                }
            }
        }
        rings.retain(|ring| ring.len() >= 3);
        (!rings.is_empty()).then_some((rings, even_odd))
    }
}

/// Closed outlines, each a list of points.
type Rings = Vec<Vec<(f32, f32)>>;

/// A rounded rectangle's outline, clockwise from its top-left corner's end,
/// its radii scaled down together where two would overlap (as CSS's are).
fn rounded(
    (x, y, w, h): (f32, f32, f32, f32),
    radii: [(f32, f32); 4],
    tolerance: f32,
) -> Vec<(f32, f32)> {
    let [tl, tr, br, bl] = radii.map(|(a, b)| (a.max(0.), b.max(0.)));
    let sums = [
        (w, tl.0 + tr.0),
        (w, bl.0 + br.0),
        (h, tl.1 + bl.1),
        (h, tr.1 + br.1),
    ];
    let f = sums
        .iter()
        .filter(|(_, sum)| *sum > 0.)
        .map(|(side, sum)| side / sum)
        .fold(1f32, f32::min);
    let [tl, tr, br, bl] = [tl, tr, br, bl].map(|(a, b)| (a * f, b * f));
    let mut ring = Vec::new();
    let mut corner = |c: (f32, f32), r: (f32, f32), from: f32| {
        // Unrounded: its corner, which its centre is.
        if r.0 <= 0. || r.1 <= 0. {
            ring.push(c);
            return;
        }
        let n = segments(r.0.max(r.1), tolerance, std::f32::consts::FRAC_PI_2);
        for i in 0..=n {
            let t = from + std::f32::consts::FRAC_PI_2 * i as f32 / n as f32;
            ring.push((c.0 + r.0 * t.cos(), c.1 + r.1 * t.sin()));
        }
    };
    use std::f32::consts::PI;
    // Corners' centres (their outer corner where unrounded); y grows down,
    // so angles turn clockwise on screen.
    corner((x + tl.0, y + tl.1), tl, PI);
    corner((x + w - tr.0, y + tr.1), tr, 1.5 * PI);
    corner((x + w - br.0, y + h - br.1), br, 0.);
    corner((x + bl.0, y + h - bl.1), bl, 0.5 * PI);
    ring
}
/// An ellipse's outline about `c`.
fn ellipse(c: (f32, f32), (rx, ry): (f32, f32), tolerance: f32) -> Vec<(f32, f32)> {
    if rx <= 0. || ry <= 0. {
        return Vec::new();
    }
    let n = segments(rx.max(ry), tolerance, std::f32::consts::TAU);
    (0..n)
        .map(|i| {
            let t = std::f32::consts::TAU * i as f32 / n as f32;
            (c.0 + rx * t.cos(), c.1 + ry * t.sin())
        })
        .collect()
}
/// How many chords an arc of `sweep` radians and radius `r` takes to lie
/// within `tolerance` of it.
fn segments(r: f32, tolerance: f32, sweep: f32) -> usize {
    let step = 2. * (1. - (tolerance / r).min(1.)).acos();
    ((sweep / step.max(1e-3)).ceil() as usize).clamp(2, 4096)
}

/// Exact coverage of each pixel of a `w` × `h` grid by `rings` (in pixels),
/// 0 to 255: the signed area each edge sweeps to its right, summed along
/// each row (nonzero, or even-odd folding it).
fn coverage(rings: &[Vec<(f32, f32)>], w: usize, h: usize, even_odd: bool) -> Vec<u8> {
    let stride = w + 2;
    let mut acc = vec![0f32; stride * h];
    for ring in rings {
        for (i, a) in ring.iter().enumerate() {
            let b = ring[(i + 1) % ring.len()];
            // Left of the grid: on its edge, the area to its right the same.
            let clamp = |p: (f32, f32)| (p.0.clamp(0., w as f32), p.1);
            line(&mut acc, stride, h, clamp(*a), clamp(b));
        }
    }
    let mut out = Vec::with_capacity(w * h);
    for row in acc.chunks(stride) {
        let mut sum = 0f32;
        for v in &row[..w] {
            sum += v;
            let a = if even_odd {
                let m = sum.abs() % 2.;
                1. - (1. - m).abs()
            } else {
                sum.abs().min(1.)
            };
            out.push((a * 255. + 0.5) as u8);
        }
    }
    out
}
/// The edge `p0` to `p1`'s signed area, accumulated (font-rs's).
fn line(acc: &mut [f32], stride: usize, h: usize, p0: (f32, f32), p1: (f32, f32)) {
    if p0.1 == p1.1
        || !(p0.0.is_finite() && p0.1.is_finite() && p1.0.is_finite() && p1.1.is_finite())
    {
        return;
    }
    let (dir, p0, p1) = if p0.1 < p1.1 {
        (1f32, p0, p1)
    } else {
        (-1f32, p1, p0)
    };
    let dxdy = (p1.0 - p0.0) / (p1.1 - p0.1);
    let mut x = p0.0;
    let top = p0.1.max(0.);
    if p0.1 < 0. {
        x -= p0.1 * dxdy;
    }
    let first = top as usize;
    let last = (p1.1.ceil().max(0.) as usize).min(h);
    for y in first..last {
        let row = y * stride;
        let dy = ((y + 1) as f32).min(p1.1) - (y as f32).max(p0.1);
        let next = x + dxdy * dy;
        let d = dy * dir;
        let (x0, x1) = if x < next { (x, next) } else { (next, x) };
        let x0floor = x0.floor();
        let x0i = x0floor as usize;
        let x1ceil = x1.ceil();
        let x1i = x1ceil as usize;
        if x1i <= x0i + 1 {
            let xmf = 0.5 * (x + next) - x0floor;
            acc[row + x0i] += d - d * xmf;
            acc[row + x0i + 1] += d * xmf;
        } else {
            let s = (x1 - x0).recip();
            let x0f = x0 - x0floor;
            let a0 = 0.5 * s * (1. - x0f) * (1. - x0f);
            let x1f = x1 - x1ceil + 1.;
            let am = 0.5 * s * x1f * x1f;
            acc[row + x0i] += d * a0;
            if x1i == x0i + 2 {
                acc[row + x0i + 1] += d * (1. - a0 - am);
            } else {
                let a1 = s * (1.5 - x0f);
                acc[row + x0i + 1] += d * (a1 - a0);
                for xi in x0i + 2..x1i - 1 {
                    acc[row + xi] += d * s;
                }
                let a2 = a1 + (x1i - x0i - 3) as f32 * s;
                acc[row + x1i - 1] += d * (1. - a2 - am);
            }
            acc[row + x1i] += d * am;
        }
        x = next;
    }
}

/// An SVG path's subpaths, curves and arcs flattened to within `tolerance`.
fn svg_rings(d: &str, tolerance: f32) -> Option<Rings> {
    let mut tokens = Tokens {
        s: d.as_bytes(),
        i: 0,
    };
    let mut rings: Rings = Vec::new();
    let mut ring: Vec<(f32, f32)> = Vec::new();
    let (mut cur, mut start) = ((0f32, 0f32), (0f32, 0f32));
    // The last curve's second control point, for S and T.
    let mut last_control: Option<(char, (f32, f32))> = None;
    let mut command = None;
    loop {
        let c = match tokens.command() {
            Some(c) => c,
            None if tokens.done() => break,
            // Numbers after a command repeat it (an M's as L).
            None => match command? {
                'M' => 'L',
                'm' => 'l',
                c => c,
            },
        };
        command = Some(c);
        let rel = c.is_ascii_lowercase();
        let at = |p: (f32, f32), cur: (f32, f32)| if rel { (cur.0 + p.0, cur.1 + p.1) } else { p };
        let mut control = None;
        match c.to_ascii_uppercase() {
            'M' => {
                if ring.len() > 1 {
                    rings.push(std::mem::take(&mut ring));
                }
                ring.clear();
                cur = at(tokens.pair()?, cur);
                start = cur;
                ring.push(cur);
            }
            'L' => {
                cur = at(tokens.pair()?, cur);
                ring.push(cur);
            }
            'H' => {
                let x = tokens.number()?;
                cur.0 = if rel { cur.0 + x } else { x };
                ring.push(cur);
            }
            'V' => {
                let y = tokens.number()?;
                cur.1 = if rel { cur.1 + y } else { y };
                ring.push(cur);
            }
            'C' | 'S' => {
                let c1 = match c.to_ascii_uppercase() {
                    'C' => at(tokens.pair()?, cur),
                    _ => match last_control {
                        Some(('C', p)) => (2. * cur.0 - p.0, 2. * cur.1 - p.1),
                        _ => cur,
                    },
                };
                let c2 = at(tokens.pair()?, cur);
                let end = at(tokens.pair()?, cur);
                cubic(&mut ring, cur, c1, c2, end, tolerance);
                cur = end;
                control = Some(('C', c2));
            }
            'Q' | 'T' => {
                let c1 = match c.to_ascii_uppercase() {
                    'Q' => at(tokens.pair()?, cur),
                    _ => match last_control {
                        Some(('Q', p)) => (2. * cur.0 - p.0, 2. * cur.1 - p.1),
                        _ => cur,
                    },
                };
                let end = at(tokens.pair()?, cur);
                let c2 = (
                    cur.0 + 2. / 3. * (c1.0 - cur.0),
                    cur.1 + 2. / 3. * (c1.1 - cur.1),
                );
                let c3 = (
                    end.0 + 2. / 3. * (c1.0 - end.0),
                    end.1 + 2. / 3. * (c1.1 - end.1),
                );
                cubic(&mut ring, cur, c2, c3, end, tolerance);
                cur = end;
                control = Some(('Q', c1));
            }
            'A' => {
                let (rx, ry) = tokens.pair()?;
                let rotation = tokens.number()?;
                let large = tokens.flag()?;
                let sweep = tokens.flag()?;
                let end = at(tokens.pair()?, cur);
                arc(
                    &mut ring,
                    cur,
                    (rx, ry),
                    rotation,
                    large,
                    sweep,
                    end,
                    tolerance,
                );
                cur = end;
            }
            'Z' => {
                if ring.len() > 1 {
                    rings.push(std::mem::take(&mut ring));
                }
                cur = start;
                ring.push(cur);
            }
            _ => return None,
        }
        last_control = control;
    }
    if ring.len() > 1 {
        rings.push(ring);
    }
    Some(rings)
}
/// A cubic Bézier from `p0` (already in `ring`), its chords within
/// `tolerance`.
fn cubic(
    ring: &mut Vec<(f32, f32)>,
    p0: (f32, f32),
    p1: (f32, f32),
    p2: (f32, f32),
    p3: (f32, f32),
    tolerance: f32,
) {
    // Its second differences bound how far chords stray (Wang's formula).
    let dd = |a: (f32, f32), b: (f32, f32), c: (f32, f32)| {
        ((a.0 - 2. * b.0 + c.0).powi(2) + (a.1 - 2. * b.1 + c.1).powi(2)).sqrt()
    };
    let m = dd(p0, p1, p2).max(dd(p1, p2, p3));
    let n = ((0.75 * m / tolerance).sqrt().ceil() as usize).clamp(1, 1024);
    for i in 1..=n {
        let t = i as f32 / n as f32;
        let u = 1. - t;
        let (a, b, c, d) = (u * u * u, 3. * u * u * t, 3. * u * t * t, t * t * t);
        ring.push((
            a * p0.0 + b * p1.0 + c * p2.0 + d * p3.0,
            a * p0.1 + b * p1.1 + c * p2.1 + d * p3.1,
        ));
    }
}
/// An SVG arc from `p0` to `p1` (SVG's endpoint form, its radii grown
/// where too small to reach), its chords within `tolerance`.
#[allow(clippy::too_many_arguments)]
fn arc(
    ring: &mut Vec<(f32, f32)>,
    p0: (f32, f32),
    (rx, ry): (f32, f32),
    rotation: f32,
    large: bool,
    sweep: bool,
    p1: (f32, f32),
    tolerance: f32,
) {
    let (mut rx, mut ry) = (rx.abs(), ry.abs());
    if rx == 0. || ry == 0. || p0 == p1 {
        ring.push(p1);
        return;
    }
    let (s, c) = rotation.to_radians().sin_cos();
    let (dx, dy) = ((p0.0 - p1.0) / 2., (p0.1 - p1.1) / 2.);
    let (x1, y1) = (c * dx + s * dy, -s * dx + c * dy);
    let grow = (x1 * x1) / (rx * rx) + (y1 * y1) / (ry * ry);
    if grow > 1. {
        rx *= grow.sqrt();
        ry *= grow.sqrt();
    }
    let num = rx * rx * ry * ry - rx * rx * y1 * y1 - ry * ry * x1 * x1;
    let den = rx * rx * y1 * y1 + ry * ry * x1 * x1;
    let mut k = (num / den).max(0.).sqrt();
    if large == sweep {
        k = -k;
    }
    let (cx1, cy1) = (k * rx * y1 / ry, -k * ry * x1 / rx);
    let (cx, cy) = (
        c * cx1 - s * cy1 + (p0.0 + p1.0) / 2.,
        s * cx1 + c * cy1 + (p0.1 + p1.1) / 2.,
    );
    let angle = |ux: f32, uy: f32| uy.atan2(ux);
    let t0 = angle((x1 - cx1) / rx, (y1 - cy1) / ry);
    let mut dt = angle((-x1 - cx1) / rx, (-y1 - cy1) / ry) - t0;
    use std::f32::consts::TAU;
    if sweep && dt < 0. {
        dt += TAU;
    } else if !sweep && dt > 0. {
        dt -= TAU;
    }
    let n = segments(rx.max(ry), tolerance, dt.abs());
    for i in 1..=n {
        let t = t0 + dt * i as f32 / n as f32;
        let (ex, ey) = (rx * t.cos(), ry * t.sin());
        ring.push((cx + c * ex - s * ey, cy + s * ex + c * ey));
    }
}
/// An SVG path's commands and numbers, in turn.
struct Tokens<'a> {
    s: &'a [u8],
    i: usize,
}
impl Tokens<'_> {
    fn skip(&mut self) {
        while self.i < self.s.len()
            && (self.s[self.i].is_ascii_whitespace() || self.s[self.i] == b',')
        {
            self.i += 1;
        }
    }
    fn done(&mut self) -> bool {
        self.skip();
        self.i >= self.s.len()
    }
    fn command(&mut self) -> Option<char> {
        self.skip();
        let c = *self.s.get(self.i)? as char;
        (c.is_ascii_alphabetic() && !matches!(c, 'e' | 'E')).then(|| {
            self.i += 1;
            c
        })
    }
    fn number(&mut self) -> Option<f32> {
        self.skip();
        let start = self.i;
        let mut seen_dot = false;
        let mut seen_e = false;
        while let Some(&b) = self.s.get(self.i) {
            let ok = match b {
                b'0'..=b'9' => true,
                b'+' | b'-' => self.i == start || matches!(self.s[self.i - 1], b'e' | b'E'),
                b'.' if !seen_dot && !seen_e => {
                    seen_dot = true;
                    true
                }
                b'e' | b'E' if !seen_e && self.i > start => {
                    seen_e = true;
                    true
                }
                _ => false,
            };
            if !ok {
                break;
            }
            self.i += 1;
        }
        let v: f32 = std::str::from_utf8(&self.s[start..self.i])
            .ok()?
            .parse()
            .ok()?;
        v.is_finite().then_some(v)
    }
    fn pair(&mut self) -> Option<(f32, f32)> {
        Some((self.number()?, self.number()?))
    }
    fn flag(&mut self) -> Option<bool> {
        self.skip();
        let b = *self.s.get(self.i)?;
        self.i += 1;
        match b {
            b'0' => Some(false),
            b'1' => Some(true),
            _ => None,
        }
    }
}

/// A basic shape's function, its arguments `args`.
fn basic_shape(name: &str, args: &str) -> Option<ClipShape> {
    Some(match name {
        "inset" => {
            let (sides, radii) = match split_word(args, "round") {
                Some((sides, radii)) => (sides, Some(radii)),
                None => (args, None),
            };
            let sides: Vec<Length> = sides
                .split_whitespace()
                .map(length)
                .collect::<Option<_>>()?;
            let sides = four(&sides)?;
            let radii = match radii {
                None => [(Length::Px(0.), Length::Px(0.)); 4],
                Some(text) => {
                    let (xs, ys) = match text.split_once('/') {
                        Some((xs, ys)) => (xs, Some(ys)),
                        None => (text, None),
                    };
                    let list = |t: &str| -> Option<[Length; 4]> {
                        let v: Vec<Length> =
                            t.split_whitespace().map(length).collect::<Option<_>>()?;
                        // Radii run top-left, top-right, bottom-right,
                        // bottom-left, as CSS's `border-radius` does.
                        match v.as_slice() {
                            [a] => Some([*a; 4]),
                            [a, b] => Some([*a, *b, *a, *b]),
                            [a, b, c] => Some([*a, *b, *c, *b]),
                            [a, b, c, d] => Some([*a, *b, *c, *d]),
                            _ => None,
                        }
                    };
                    let xs = list(xs)?;
                    let ys = match ys {
                        Some(ys) => list(ys)?,
                        None => xs,
                    };
                    std::array::from_fn(|i| (xs[i], ys[i]))
                }
            };
            ClipShape::Inset { sides, radii }
        }
        "circle" => {
            let (radius, at) = split_at(args);
            let radius = match radius.trim() {
                "" => ShapeRadius::ClosestSide,
                r => shape_radius(r)?,
            };
            ClipShape::Circle {
                radius,
                at: position(at)?,
            }
        }
        "ellipse" => {
            let (radii, at) = split_at(args);
            let radii: Vec<ShapeRadius> = radii
                .split_whitespace()
                .map(shape_radius)
                .collect::<Option<_>>()?;
            let radii = match radii.as_slice() {
                [] => (ShapeRadius::ClosestSide, ShapeRadius::ClosestSide),
                [x, y] => (*x, *y),
                _ => return None,
            };
            ClipShape::Ellipse {
                radii,
                at: position(at)?,
            }
        }
        "polygon" => {
            let mut parts: Vec<&str> = args.split(',').map(str::trim).collect();
            let even_odd = rule(&mut parts)?;
            let points: Vec<(Length, Length)> = parts
                .iter()
                .map(
                    |p| match p.split_whitespace().collect::<Vec<_>>().as_slice() {
                        [x, y] => Some((length(x)?, length(y)?)),
                        _ => None,
                    },
                )
                .collect::<Option<_>>()?;
            if points.len() < 3 {
                return None;
            }
            ClipShape::Polygon { even_odd, points }
        }
        "path" => {
            let (even_odd, d) = match args.split_once(',') {
                Some((r, d)) if !r.trim_start().starts_with(['"', '\'']) => {
                    let mut parts = vec![r.trim(), d.trim()];
                    let even_odd = rule(&mut parts)?;
                    (even_odd, parts.first().copied()?)
                }
                _ => (false, args),
            };
            let d = d.trim();
            let quote = d.chars().next()?;
            if !matches!(quote, '"' | '\'') || !d.ends_with(quote) || d.len() < 2 {
                return None;
            }
            let d = &d[1..d.len() - 1];
            svg_rings(d, 1.)?;
            ClipShape::Path {
                even_odd,
                d: d.into(),
            }
        }
        _ => return None,
    })
}
/// A fill rule leading `parts` taken off them: even-odd or not.
fn rule(parts: &mut Vec<&str>) -> Option<bool> {
    match parts.first().copied() {
        Some("evenodd") => {
            parts.remove(0);
            Some(true)
        }
        Some("nonzero") => {
            parts.remove(0);
            Some(false)
        }
        Some(_) => Some(false),
        None => None,
    }
}
/// `text` split about a word on its own (`round`, `at`).
fn split_word<'a>(text: &'a str, word: &str) -> Option<(&'a str, &'a str)> {
    let mut at = 0;
    for part in text.split_whitespace() {
        let start = text[at..].find(part)? + at;
        if part == word {
            return Some((&text[..start], &text[start + part.len()..]));
        }
        at = start + part.len();
    }
    None
}
/// A shape's radii and its position after `at`.
fn split_at(args: &str) -> (&str, &str) {
    match split_word(args, "at") {
        Some((radii, at)) => (radii, at),
        None => (args, ""),
    }
}
fn shape_radius(word: &str) -> Option<ShapeRadius> {
    Some(match word {
        "closest-side" => ShapeRadius::ClosestSide,
        "farthest-side" => ShapeRadius::FarthestSide,
        w => ShapeRadius::Length(length(w).filter(|l| match l {
            Length::Px(p) | Length::Percent(p) => *p >= 0.,
            _ => false,
        })?),
    })
}
/// CSS's `<position>` of one or two values, keywords or lengths: the
/// centre for none.
fn position(text: &str) -> Option<(Length, Length)> {
    let half = Length::Percent(0.5);
    let words: Vec<&str> = text.split_whitespace().collect();
    let keyword = |w: &str| match w {
        "left" | "top" => Some(Length::Percent(0.)),
        "right" | "bottom" => Some(Length::Percent(1.)),
        "center" => Some(half),
        _ => None,
    };
    Some(match words.as_slice() {
        [] => (half, half),
        [w] => match *w {
            "top" | "bottom" => (half, keyword(w)?),
            _ => (keyword(w).or_else(|| length(w))?, half),
        },
        [a, b] => {
            // Keywords say their axis: `top left` is `left top`.
            if matches!(*a, "top" | "bottom") || matches!(*b, "left" | "right") {
                (keyword(b)?, keyword(a)?)
            } else {
                (
                    keyword(a).or_else(|| length(a))?,
                    keyword(b).or_else(|| length(b))?,
                )
            }
        }
        _ => return None,
    })
}
/// A length: `px`, `%`, or a bare 0.
fn length(word: &str) -> Option<Length> {
    let word = word.trim();
    let v = if let Some(p) = word.strip_suffix('%') {
        Length::Percent(p.parse::<f32>().ok()? / 100.)
    } else if let Some(p) = word.strip_suffix("px") {
        Length::Px(p.parse().ok()?)
    } else if word.parse::<f32>().ok()? == 0. {
        Length::Px(0.)
    } else {
        return None;
    };
    match v {
        Length::Px(p) | Length::Percent(p) if p.is_finite() => Some(v),
        _ => None,
    }
}
/// One to four values as CSS's sides: top, right, bottom, left.
fn four(v: &[Length]) -> Option<[Length; 4]> {
    Some(match v {
        [a] => [*a; 4],
        [a, b] => [*a, *b, *a, *b],
        [a, b, c] => [*a, *b, *c, *b],
        [a, b, c, d] => [*a, *b, *c, *d],
        _ => return None,
    })
}
/// The index of the `)` closing the `(` at `open`.
fn closing(text: &str, open: usize) -> Option<usize> {
    let mut depth = 0;
    let mut quote = None;
    for (i, ch) in text[open..].char_indices() {
        match (quote, ch) {
            (Some(q), c) if c == q => quote = None,
            (Some(_), _) => {}
            (None, '"' | '\'') => quote = Some(ch),
            (None, '(') => depth += 1,
            (None, ')') => {
                depth -= 1;
                if depth == 0 {
                    return Some(open + i);
                }
            }
            _ => {}
        }
    }
    None
}
fn zero(l: Length) -> bool {
    matches!(l, Length::Px(v) | Length::Percent(v) if v == 0.)
}
fn length_css(l: Length) -> String {
    match l {
        Length::Px(p) => format!("{}px", num(p)),
        Length::Percent(f) => format!("{}%", num(f * 100.)),
        _ => "0px".into(),
    }
}
fn lengths(v: &[Length]) -> String {
    v.iter()
        .map(|l| length_css(*l))
        .collect::<Vec<_>>()
        .join(" ")
}
fn pair((x, y): (Length, Length)) -> String {
    format!("{} {}", length_css(x), length_css(y))
}
fn radius_css(r: ShapeRadius) -> String {
    match r {
        ShapeRadius::Length(l) => length_css(l),
        ShapeRadius::ClosestSide => "closest-side".into(),
        ShapeRadius::FarthestSide => "farthest-side".into(),
    }
}
/// A number as CSS writes one: no trailing zeros.
fn num(v: f32) -> String {
    let rounded = (v * 10_000.).round() / 10_000.;
    format!("{}", if rounded == 0. { 0. } else { rounded })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn px(v: f32) -> Length {
        Length::Px(v)
    }
    fn pct(v: f32) -> Length {
        Length::Percent(v)
    }

    /// Each shape read with its defaults and box, written back as CSS, and
    /// read again the same.
    #[test]
    fn clip_paths_read_as_css_writes_them() {
        let read = |css: &str| CssClipPath::parse(css).unwrap_or_else(|| panic!("{css}"));
        assert_eq!(
            read("circle()").shape,
            Some(ClipShape::Circle {
                radius: ShapeRadius::ClosestSide,
                at: (pct(0.5), pct(0.5))
            })
        );
        assert_eq!(
            read("ellipse(20px 50% at right top) content-box"),
            CssClipPath {
                shape: Some(ClipShape::Ellipse {
                    radii: (ShapeRadius::Length(px(20.)), ShapeRadius::Length(pct(0.5))),
                    at: (pct(1.), pct(0.))
                }),
                reference: ShapeBox::ContentBox,
            }
        );
        assert_eq!(
            read("padding-box inset(1px 2px round 3px 4px / 5px)").shape,
            Some(ClipShape::Inset {
                sides: [px(1.), px(2.), px(1.), px(2.)],
                radii: [
                    (px(3.), px(5.)),
                    (px(4.), px(5.)),
                    (px(3.), px(5.)),
                    (px(4.), px(5.))
                ],
            })
        );
        assert_eq!(read("padding-box").shape, None);
        for css in [
            "circle(40% at 30% 50%)",
            "ellipse(closest-side farthest-side at 0px 10px) padding-box",
            "inset(10px 20px round 12px 4px)",
            "polygon(evenodd, 50% 0, 100% 100%, 0 100%)",
            "path('M10 5 L70 10 Q80 40 50 55 C30 60 0 40 10 5 Z')",
            "content-box",
        ] {
            let clip = read(css);
            assert_eq!(CssClipPath::parse(&clip.css()), Some(clip), "{css}");
        }
        for wrong in [
            "",
            "none",
            "url(#c)",
            "margin-box",
            "circle(-1px)",
            "polygon(0 0, 1px 1px)",
            "path('M0 0 X')",
            "path(M0 0 L1 1)",
            "circle(1px) ellipse()",
            "inset(1px 2px 3px 4px 5px)",
        ] {
            assert_eq!(CssClipPath::parse(wrong), None, "{wrong}");
        }
    }

    /// Coverage is each pixel's area inside: a rectangle on half pixels
    /// covers its edge pixels by half and its corner by a quarter.
    #[test]
    fn coverage_is_area() {
        let square = vec![vec![(0.5, 0.5), (3.5, 0.5), (3.5, 3.5), (0.5, 3.5)]];
        let a = coverage(&square, 4, 4, false);
        assert_eq!(&a[..4], &[64, 128, 128, 64]);
        assert_eq!(&a[4..8], &[128, 255, 255, 128]);
        // A triangle's diagonal halves the pixels it crosses.
        let half = vec![vec![(0., 0.), (2., 0.), (0., 2.)]];
        let a = coverage(&half, 2, 2, false);
        assert_eq!(a, vec![255, 128, 128, 0]);
        // Even-odd: a ring's hole is clear; nonzero, the same winding fills it.
        let ring = vec![
            vec![(0., 0.), (6., 0.), (6., 6.), (0., 6.)],
            vec![(2., 2.), (4., 2.), (4., 4.), (2., 4.)],
        ];
        assert_eq!(coverage(&ring, 6, 6, true)[2 * 6 + 2], 0);
        assert_eq!(coverage(&ring, 6, 6, false)[2 * 6 + 2], 255);
    }

    /// A circle's mask covers its area, a texel to a device pixel, and lies
    /// over its bounds alone; a padding box takes the border's width off.
    #[test]
    fn masks_cover_their_shapes() {
        let mask = |css: &str, scale: f32| {
            CssClipPath::parse(css)
                .unwrap()
                .mask(
                    (100., 60.),
                    Insets::all(5.),
                    Insets::all(10.),
                    Corners::all(0.),
                    scale,
                    (0., 0.),
                )
                .unwrap()
        };
        let circle = mask("circle(20px at 50% 50%)", 2.);
        assert_eq!(circle.offset, (30., 10.));
        assert_eq!(circle.size, (40., 40.));
        assert_eq!(circle.image.width(), 80);
        let area: f32 = circle
            .image
            .pixels()
            .chunks(4)
            .map(|p| f32::from(p[3]) / 255.)
            .sum();
        let expected = std::f32::consts::PI * 40. * 40.;
        assert!(
            (area - expected).abs() < expected * 0.002,
            "{area} {expected}"
        );
        let padded = mask("padding-box", 1.);
        assert_eq!((padded.offset, padded.size), ((5., 5.), (90., 50.)));
        let content = mask("inset(0) content-box", 1.);
        assert_eq!((content.offset, content.size), ((15., 15.), (70., 30.)));
        // Insets that pass each other keep nothing.
        assert!(
            CssClipPath::parse("inset(60%)")
                .unwrap()
                .mask(
                    (10., 10.),
                    Insets::default(),
                    Insets::default(),
                    Corners::all(0.),
                    1.,
                    (0., 0.),
                )
                .is_none()
        );
    }

    /// SVG paths: relative commands, curves and arcs, subpaths apart.
    #[test]
    fn svg_paths_flatten() {
        let rings = svg_rings("M0 0 h10 v10 h-10 z M20 0 a5 5 0 1 1 0.01 0", 0.01).unwrap();
        assert_eq!(rings.len(), 2);
        assert_eq!(
            &rings[0][..4],
            &[(0., 0.), (10., 0.), (10., 10.), (0., 10.)]
        );
        // The large arc swept clockwise from the bottom of its circle (SVG's
        // centre for those flags lies above): it reaches 10 up.
        let high = rings[1].iter().map(|p| p.1).fold(f32::MAX, f32::min);
        assert!((high + 10.).abs() < 0.05, "{high}");
        assert!(svg_rings("M0 0 C 1 1", 0.1).is_none());
    }
}
