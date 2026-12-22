//! An SVG's paths covered as Chrome's GPU raster covers them: 4×
//! multisampled, each curve flattened and each stroke tessellated as Skia's
//! GPU backends do, the samples where the path renderer Chrome picks puts
//! them (zgx-aaa). zgx-resvg paints and blends; this gives its coverage.
//! tiny-skia's 4×4 supersampling put edges up to half a pixel's coverage
//! off Chrome (its corpus: 0.24 to 0.59 levels a pixel, zgx-aaa's 0.01).
use std::sync::Once;
use std::sync::atomic::{AtomicU8, Ordering};

use zgx_aaa::Msaa4;

/// Whose GPU raster an SVG's paths follow.
#[doc(hidden)]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SvgRaster {
    /// Chrome on macOS: every path on the target (Metal).
    Metal,
    /// Chrome's Ganesh on a GPU (Windows, Linux): small fills that aren't
    /// convex go through its path atlas.
    Ganesh,
    /// Ganesh on Direct3D 11 (Chrome on Windows): onto a target that isn't
    /// multisampled, its paths and strokes through an 8-sample atlas, a
    /// stroke under a pixel as a hairline, a stroked rect and a dashed
    /// circle covered analytically.
    D3D11,
    /// Ganesh on SwiftShader, as Chrome draws headless without a GPU (the
    /// parity baselines on Linux): vertices on sixteenths of a pixel.
    SwiftShader,
}

static RASTER: AtomicU8 = AtomicU8::new(if cfg!(target_os = "macos") {
    SvgRaster::Metal as u8
} else if cfg!(windows) {
    SvgRaster::D3D11 as u8
} else {
    SvgRaster::Ganesh as u8
});

/// Follows `raster` for SVGs drawn after (Chrome on this platform's by
/// default).
#[doc(hidden)]
pub fn set_svg_raster(raster: SvgRaster) {
    RASTER.store(raster as u8, Ordering::Relaxed);
}

/// zgx-resvg draws its fills' and strokes' coverage here from now on.
pub(crate) fn install() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| resvg::set_rasterizer(Some(rasterize)));
}

fn rasterize(
    path: &tiny_skia::Path,
    shape: resvg::Shape<'_>,
    outline: resvg::usvg::Outline,
    transform: tiny_skia::Transform,
    clip: tiny_skia::IntRect,
) -> Option<resvg::Coverage> {
    let raster = RASTER.load(Ordering::Relaxed);
    let gpu = match raster {
        r if r == SvgRaster::Metal as u8 => Msaa4::METAL,
        r if r == SvgRaster::SwiftShader as u8 => Msaa4::SWIFTSHADER,
        r if r == SvgRaster::D3D11 as u8 => Msaa4::D3D11,
        _ => Msaa4::GANESH,
    };
    let t = transform;
    let matrix = [t.sx, t.ky, t.kx, t.sy, t.tx, t.ty];
    let clip = Some([clip.left(), clip.top(), clip.right(), clip.bottom()]);
    let style = match shape {
        resvg::Shape::Fill(_) => None,
        // A hairline is tiny-skia's (Chrome's is a pixel wide).
        resvg::Shape::Stroke(stroke, _) if stroke.width.is_nan() || stroke.width <= 0. => {
            return None;
        }
        resvg::Shape::Stroke(stroke, _) => Some(zgx_aaa::Stroke {
            width: stroke.width,
            cap: match stroke.line_cap {
                tiny_skia::LineCap::Butt => zgx_aaa::Cap::Butt,
                tiny_skia::LineCap::Round => zgx_aaa::Cap::Round,
                tiny_skia::LineCap::Square => zgx_aaa::Cap::Square,
            },
            join: match stroke.line_join {
                tiny_skia::LineJoin::Round => zgx_aaa::Join::Round,
                tiny_skia::LineJoin::Bevel => zgx_aaa::Join::Bevel,
                tiny_skia::LineJoin::Miter | tiny_skia::LineJoin::MiterClip => zgx_aaa::Join::Miter,
            },
            miter_limit: stroke.miter_limit,
        }),
    };
    let metal = raster == SvgRaster::Metal as u8;
    if gpu.coverage_target
        && let Some(mask) = dashed_circle(path, shape, outline, matrix, clip)
    {
        return Some(coverage(mask));
    }
    if let Some(analytic) = analytic(path, shape, outline, transform, metal, gpu.coverage_target) {
        let drawn = match style {
            None => zgx_aaa::Style::Fill,
            Some(s) => zgx_aaa::Style::Stroke {
                width: s.width,
                join: s.join,
                cap: s.cap,
            },
        };
        if let Some(mask) = zgx_aaa::shape_coverage(analytic, drawn, matrix, gpu, clip) {
            return Some(coverage(mask));
        }
    }
    // Under a pixel wide, Ganesh draws an undashed stroke as a hairline on
    // a target that isn't multisampled.
    if gpu.coverage_target
        && let resvg::Shape::Stroke(stroke, None) = shape
        && let Some(c) = zgx_aaa::hairline_coverage_of(stroke.width, matrix)
    {
        let (points, verbs) = points_and_verbs(path);
        return Some(coverage(zgx_aaa::hairline(
            &points, &verbs, matrix, c, clip,
        )));
    }
    // There too, a convex path is covered analytically: filled, or stroked
    // closed (a similarity, a pixel to 20 wide, its corners not round).
    if gpu.coverage_target {
        let device = path.clone().transform(transform)?;
        let (points, verbs) = points_and_verbs(&device);
        let width = style.map_or(0., |s| s.width * max_scale(transform));
        let convex = match (shape, style) {
            (resvg::Shape::Fill(_), _) => zgx_aaa::convex_coverage(&points, &verbs, None, 4., clip),
            (resvg::Shape::Stroke(_, None), Some(s))
                if s.join != zgx_aaa::Join::Round
                    && is_similarity(matrix)
                    && (1. ..=20.).contains(&width) =>
            {
                zgx_aaa::convex_coverage(&points, &verbs, Some(0.5 * width), s.miter_limit, clip)
            }
            _ => None,
        };
        if let Some(mask) = convex {
            return Some(coverage(mask));
        }
    }
    let mask = match (shape, style) {
        (resvg::Shape::Fill(rule), _) => {
            let device = path.clone().transform(transform)?;
            let (points, verbs) = points_and_verbs(&device);
            let rule = match rule {
                tiny_skia::FillRule::Winding => zgx_aaa::FillRule::NonZero,
                tiny_skia::FillRule::EvenOdd => zgx_aaa::FillRule::EvenOdd,
            };
            zgx_aaa::fill_msaa4(&points, &verbs, rule, gpu, clip)
        }
        (resvg::Shape::Stroke(_, dash), Some(style)) => {
            let (points, verbs) = points_and_verbs(path);
            zgx_aaa::stroke_msaa4(&points, &verbs, &style, dash, matrix, gpu, clip)
        }
        (resvg::Shape::Stroke(..), None) => return None,
    };
    Some(coverage(mask))
}

fn coverage(mask: zgx_aaa::Mask) -> resvg::Coverage {
    resvg::Coverage {
        left: mask.left,
        top: mask.top,
        width: mask.width,
        height: mask.height,
        data: mask.data,
    }
}

/// The shape Chrome draws `path` as, where it takes it as one rather than a
/// path: Blink gives Skia a `circle` or `ellipse` as an oval and a rounded
/// `rect` as a rounded rect, Skia takes a path that is a rect as one, and
/// Ganesh strokes a lone line without round caps (at least a pixel wide) as a
/// rect. Those it covers analytically, by each pixel's distance to the edge,
/// under any transform (Chrome parity's `svg_view_box`: 0.78 mean at 1x
/// multisampled, 0.21 as tiny-skia covers them). A dashed stroke is a path.
fn analytic(
    path: &tiny_skia::Path,
    shape: resvg::Shape<'_>,
    outline: resvg::usvg::Outline,
    transform: tiny_skia::Transform,
    metal: bool,
    coverage_target: bool,
) -> Option<zgx_aaa::Shape> {
    use resvg::usvg::Outline;
    use tiny_skia::PathSegment as S;
    let bounds = path.bounds();
    let [l, t, r, b] = [bounds.left(), bounds.top(), bounds.right(), bounds.bottom()];
    let round = match outline {
        Outline::Ellipse => Some([(r - l) * 0.5, (b - t) * 0.5]),
        // usvg starts a rounded rect `rx` in along its top, and its first
        // corner's arc ends `ry` down its right side.
        Outline::RoundedRect => {
            let rx = path.points().first()?.x - l;
            let ry = path.segments().find_map(|s| match s {
                S::LineTo(p) | S::QuadTo(_, p) | S::CubicTo(_, _, p) if p.x == r => Some(p.y),
                _ => None,
            })? - t;
            Some([rx, ry])
        }
        Outline::Rect => Some([0.; 2]),
        Outline::Path => None,
    };
    let rect = zgx_aaa::Shape::RoundRect([l, t, r, b], [0.; 2]);
    let shaped = round.map(|radii| zgx_aaa::Shape::RoundRect([l, t, r, b], radii));
    match shape {
        resvg::Shape::Fill(_) => shaped.or(is_rect(path, false).then_some(rect)),
        resvg::Shape::Stroke(stroke, None) if stroke.dash.is_none() => {
            let mut segments = path.segments();
            let line = match (segments.next(), segments.next(), segments.next()) {
                (Some(S::MoveTo(a)), Some(S::LineTo(b)), None)
                    if stroke.line_cap != tiny_skia::LineCap::Round
                        && (metal || stroke.width * max_scale(transform) >= 1.) =>
                {
                    Some(zgx_aaa::Shape::Line([a.x, a.y], [b.x, b.y]))
                }
                _ => None,
            };
            // Ganesh's rect ops stroke a rect only where it stays one; on a
            // target that isn't multisampled it is a path otherwise.
            let t = transform;
            let boxed =
                !coverage_target || (t.kx == 0. && t.ky == 0.) || (t.sx == 0. && t.sy == 0.);
            let shaped = shaped.filter(|_| boxed || outline == Outline::Ellipse);
            shaped
                .or((boxed && is_rect(path, true)).then_some(rect))
                .or(line)
        }
        resvg::Shape::Stroke(..) => None,
    }
}

/// A `circle` (or an `ellipse` as round) stroked with butt caps and dashed
/// one interval on, one off, as Ganesh covers it: analytically, where Chrome
/// on macOS (Graphite) draws it as a path (Chrome parity's `svg_dashes` on
/// Windows: 1.56 mean at 1x multisampled).
fn dashed_circle(
    path: &tiny_skia::Path,
    shape: resvg::Shape<'_>,
    outline: resvg::usvg::Outline,
    matrix: [f32; 6],
    clip: Option<[i32; 4]>,
) -> Option<zgx_aaa::Mask> {
    let resvg::Shape::Stroke(stroke, Some((&[on, off], phase))) = shape else {
        return None;
    };
    if outline != resvg::usvg::Outline::Ellipse || stroke.line_cap != tiny_skia::LineCap::Butt {
        return None;
    }
    let b = path.bounds();
    let (w, h) = (b.width(), b.height());
    if (w - h).abs() > w.max(h) * 1e-5 {
        return None;
    }
    let centre = [(b.left() + b.right()) * 0.5, (b.top() + b.bottom()) * 0.5];
    zgx_aaa::dashed_circle_coverage(
        centre,
        w * 0.5,
        stroke.width,
        [on, off, phase],
        matrix,
        clip,
    )
}

/// Whether `path` is a rect, as Skia's `SkPath::isRect` finds one: four
/// sides, each along an axis, turning each corner (closed, for a stroke).
fn is_rect(path: &tiny_skia::Path, closed: bool) -> bool {
    use tiny_skia::PathSegment as S;
    let mut corners = [tiny_skia::Point::zero(); 5];
    let (mut count, mut close) = (0, false);
    for segment in path.segments() {
        let p = match segment {
            S::MoveTo(p) if count == 0 => p,
            S::LineTo(p) if !close && count > 0 => p,
            S::Close if count > 0 => {
                close = true;
                continue;
            }
            _ => return false,
        };
        if count > 0 && corners[count - 1] == p {
            continue;
        }
        if count == 5 {
            return false;
        }
        corners[count] = p;
        count += 1;
    }
    if count == 5 && corners[4] != corners[0] {
        return false;
    }
    if count < 4 || closed && !close {
        return false;
    }
    let [a, b, c, d, _] = corners;
    let along = |p: tiny_skia::Point, q: tiny_skia::Point| p.x == q.x || p.y == q.y;
    // Each side along an axis, sides turning (a to b across b to c).
    along(a, b)
        && along(b, c)
        && along(c, d)
        && along(d, a)
        && (a.x == b.x) != (b.x == c.x)
        && (b.x == c.x) != (c.x == d.x)
        && a != c
}

/// Whether `matrix` (sx, ky, kx, sy, tx, ty) only turns, flips, scales
/// alike and moves (Skia's `isSimilarity`).
fn is_similarity([sx, ky, kx, sy, ..]: [f32; 6]) -> bool {
    let (a, b) = (sx.hypot(ky), kx.hypot(sy));
    a > 0. && (a - b).abs() <= a * 1e-5 && (sx * kx + ky * sy).abs() <= a * b * 1e-5
}

/// The most `transform` stretches a length (Skia's `getMaxScale`).
fn max_scale(t: tiny_skia::Transform) -> f32 {
    let (a, b) = (t.sx * t.sx + t.ky * t.ky, t.kx * t.kx + t.sy * t.sy);
    let c = t.sx * t.kx + t.ky * t.sy;
    let half = (a - b) / 2.;
    ((a + b) / 2. + (half * half + c * c).sqrt()).sqrt()
}

/// `path` as zgx-aaa takes it.
fn points_and_verbs(path: &tiny_skia::Path) -> (Vec<[f32; 2]>, Vec<zgx_aaa::Verb>) {
    use tiny_skia::PathSegment as S;
    use zgx_aaa::Verb;
    let mut points = Vec::with_capacity(path.points().len());
    let mut verbs = Vec::with_capacity(path.len());
    for segment in path.segments() {
        match segment {
            S::MoveTo(p) => {
                points.push([p.x, p.y]);
                verbs.push(Verb::Move);
            }
            S::LineTo(p) => {
                points.push([p.x, p.y]);
                verbs.push(Verb::Line);
            }
            S::QuadTo(a, p) => {
                points.extend([[a.x, a.y], [p.x, p.y]]);
                verbs.push(Verb::Quad);
            }
            S::CubicTo(a, b, p) => {
                points.extend([[a.x, a.y], [b.x, b.y], [p.x, p.y]]);
                verbs.push(Verb::Cubic);
            }
            S::Close => verbs.push(Verb::Close),
        }
    }
    (points, verbs)
}

#[cfg(test)]
mod tests {
    use crate::assets::decode_svg;

    const ICON: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#000" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M15 6l-6 6 6 6"/><rect x="3" y="3" width="18" height="18" rx="2"/><path d="M12 2v2M12 20v2"/><circle cx="18.5" cy="5.5" r="1.5"/></svg>"##;
    const FILLS: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><circle cx="12" cy="12" r="9.3"/><path d="M2 3h5l2 2h5v8H2z" fill-rule="evenodd"/></svg>"##;

    /// The coverage a multisampled path's pixel takes on this platform's
    /// raster: in quarters, or in eighths on Windows (Direct3D 11's atlas).
    const LEVELS: &[u8] = if cfg!(windows) {
        &[0, 32, 64, 96, 128, 159, 191, 223, 255]
    } else {
        &[0, 64, 128, 191, 255]
    };

    /// A circle as a path, convex: multisampled on macOS and Linux, covered
    /// analytically on Windows (Ganesh's convex path renderer).
    const CIRCLE_PATH: &str = r#"<path d="M2.7 12a9.3 9.3 0 1 0 18.6 0a9.3 9.3 0 1 0 -18.6 0"/>"#;

    /// A path in opaque black drawn multisampled covers each pixel by as
    /// many of its samples as fall inside (tiny-skia's supersampling gave
    /// sixteen levels): a fill, a stroke, a dashed one, and a clip's.
    #[test]
    fn paths_cover_pixels_by_their_samples() {
        let circle = (!cfg!(windows)).then_some(CIRCLE_PATH);
        let svgs = circle.into_iter().chain([
            r#"<path d="M2 3h5l2 2h5v8H2zM4 6h3v4H4z" fill-rule="evenodd"/>"#,
            r#"<path d="M3 21C3 9 9 3 21 3" fill="none" stroke="black" stroke-width="2.5" stroke-linecap="round"/>"#,
            r#"<path d="M3 12.3h17.6" fill="none" stroke="black" stroke-width="2" stroke-dasharray="3 2"/>"#,
            r#"<clipPath id="c"><path d="M12 2L15 22L2 8H22L9 22Z"/></clipPath><rect width="24" height="24" clip-path="url(#c)"/>"#,
        ]);
        for (svg, size) in svgs.flat_map(|svg| [(svg, 24), (svg, 37)]) {
            let svg = format!(
                r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24">{svg}</svg>"#
            );
            let image = decode_svg(svg.as_bytes(), size, size).unwrap();
            let alphas: Vec<u8> = image
                .pixels()
                .as_chunks::<4>()
                .0
                .iter()
                .map(|p| p[3])
                .collect();
            assert!(
                alphas.iter().any(|&a| a > 0 && a < 255),
                "{svg} at {size}: no edge"
            );
            for a in alphas {
                assert!(LEVELS.contains(&a), "{svg} at {size}: coverage {a}");
            }
        }
    }

    /// What Chrome draws as a shape of its own (an oval, a rounded rect, a
    /// rect, a lone line; on Windows, a circle dashed one on, one off and a
    /// convex path) keeps
    /// analytic coverage, levels between its samples': the same outline as
    /// a `path` takes the samples'.
    #[test]
    fn shapes_stay_analytic() {
        let alphas = |body: &str| -> Vec<u8> {
            let svg = format!(
                r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24">{body}</svg>"#
            );
            let image = decode_svg(svg.as_bytes(), 37, 37).unwrap();
            image
                .pixels()
                .as_chunks::<4>()
                .0
                .iter()
                .map(|p| p[3])
                .collect()
        };
        let sampled = |alphas: &[u8]| alphas.iter().all(|a| LEVELS.contains(a));
        let dashed_circle = r#"<circle cx="12" cy="12" r="8" fill="none" stroke="black" stroke-width="2" stroke-dasharray="4 2"/>"#;
        let (shapes, paths) = match cfg!(windows) {
            true => (vec![dashed_circle, CIRCLE_PATH], vec![]),
            false => (vec![], vec![dashed_circle, CIRCLE_PATH]),
        };
        for shape in shapes.into_iter().chain([
            r#"<circle cx="12" cy="12" r="9.3"/>"#,
            r#"<ellipse cx="12" cy="12" rx="9.3" ry="5.1" fill="none" stroke="black"/>"#,
            r#"<rect x="2.3" y="3.3" width="18" height="15" rx="2"/>"#,
            r#"<rect x="2.3" y="3.3" width="18" height="15" transform="rotate(20 12 12)"/>"#,
            r#"<path d="M2.3 3.3H20.3V18.3H2.3Z" fill="none" stroke="black"/>"#,
            r#"<line x1="2" y1="3" x2="21" y2="17" stroke="black" stroke-width="2"/>"#,
        ]) {
            assert!(!sampled(&alphas(shape)), "{shape}");
        }
        for path in paths.into_iter().chain([
            r#"<path d="M2.3 3.3H20.3V18.3H2.3Z" fill="none" stroke="black" stroke-dasharray="4 1"/>"#,
            r#"<line x1="2" y1="3" x2="21" y2="17" stroke="black" stroke-width="2" stroke-linecap="round"/>"#,
            r#"<path d="M2 3L21 17L2 17" fill="none" stroke="black" stroke-width="2"/>"#,
        ]) {
            assert!(sampled(&alphas(path)), "{path}");
        }
    }

    #[test]
    fn rects_are_found_as_skia_finds_them() {
        let path = |d: &str| {
            let mut b = tiny_skia::PathBuilder::new();
            let n: Vec<f32> = d.split(' ').map(|v| v.parse().unwrap()).collect();
            b.move_to(n[0], n[1]);
            for p in n[2..].chunks(2) {
                b.line_to(p[0], p[1]);
            }
            b
        };
        let closed = |d: &str| {
            let mut b = path(d);
            b.close();
            b.finish().unwrap()
        };
        let open = |d: &str| path(d).finish().unwrap();
        assert!(super::is_rect(&closed("0 0 10 0 10 5 0 5"), true));
        assert!(super::is_rect(&closed("0 0 10 0 10 5 0 5 0 0"), true));
        assert!(super::is_rect(&open("0 0 0 5 10 5 10 0"), false));
        assert!(!super::is_rect(&open("0 0 0 5 10 5 10 0"), true));
        assert!(!super::is_rect(&closed("0 0 10 0 10 5 1 5"), false));
        assert!(!super::is_rect(&closed("0 0 10 0 20 0 20 5 0 5"), false));
        assert!(!super::is_rect(&closed("0 0 10 1 10 5 0 5"), false));
        assert!(!super::is_rect(&closed("0 0 10 0 10 5 0 5 0 2"), false));
    }

    /// A shape clipped to a path covers what the path filled would: a clip
    /// is drawn clearing its mask through the same coverage.
    #[test]
    fn a_clip_covers_as_its_path() {
        let star = "M12 2L15 22L2 8H22L9 22Z";
        for rule in ["nonzero", "evenodd"] {
            let svg = |body: String| {
                let svg = format!(
                    r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24">{body}</svg>"#
                );
                decode_svg(svg.as_bytes(), 37, 37).unwrap()
            };
            let clipped = svg(format!(
                r#"<clipPath id="c"><path d="{star}" clip-rule="{rule}"/></clipPath><rect width="24" height="24" clip-path="url(#c)"/>"#
            ));
            let filled = svg(format!(r#"<path d="{star}" fill-rule="{rule}"/>"#));
            let alpha = |image: &zgx::image::ImageData| -> Vec<u8> {
                image
                    .pixels()
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .map(|p| p[3])
                    .collect()
            };
            assert_eq!(alpha(&clipped), alpha(&filled), "{rule}");
        }
    }

    #[test]
    fn a_pattern_tile_is_drawn_whole_pixels_up_and_sampled_as_chrome_samples_it() {
        // A 7.5 tile at 1.5x is 11.25 pixels: drawn at 12 (Skia's picture
        // shader rounds up) and sampled down, its square's edges fall as
        // headless Chrome's (Metal, GPU raster) do along the first row.
        let svg = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 30 30"><pattern id="p" patternUnits="userSpaceOnUse" width="7.5" height="7.5"><rect width="3.75" height="3.75"/></pattern><rect width="30" height="30" fill="url(#p)"/></svg>"#;
        let image = decode_svg(svg.as_bytes(), 45, 45).unwrap();
        let row: Vec<u8> = image.pixels().as_chunks::<4>().0[45..90]
            .iter()
            .map(|p| p[3])
            .collect();
        let chrome = [
            255, 255, 255, 255, 255, 161, 0, 0, 0, 0, 0, 195, 255, 255, 255, 255, 229, 0, 0, 0, 0,
            0, 127, 255, 255, 255, 255, 255, 26, 0, 0, 0, 0, 60, 255, 255, 255, 255, 255, 94, 0, 0,
            0, 0, 0,
        ];
        for (x, (&ours, chrome)) in row.iter().zip(chrome).enumerate() {
            assert!(ours.abs_diff(chrome) <= 2, "x {x}: {row:?}");
        }
    }

    /// The raster's time against tiny-skia's, an icon set at its sizes:
    /// `cargo test -p zgx-gpu --release --lib svg_raster::tests::time -- --ignored --nocapture`.
    /// Alone in its process: it swaps the rasterizer every test shares.
    #[test]
    #[ignore]
    fn time() {
        let sizes = [12, 14, 16, 18, 20, 24, 28, 32, 40, 48];
        let run = |svg: &str| {
            let start = std::time::Instant::now();
            for _ in 0..200 {
                for size in sizes {
                    std::hint::black_box(decode_svg(svg.as_bytes(), size, size).unwrap());
                }
            }
            start.elapsed().as_secs_f64() * 1e6 / 2000.
        };
        for (name, svg) in [("stroked icon", ICON), ("filled", FILLS)] {
            run(svg);
            let ours = run(svg);
            resvg::set_rasterizer(None);
            run(svg);
            let tiny = run(svg);
            resvg::set_rasterizer(Some(super::rasterize));
            println!("{name}: {ours:.1} µs a decode, tiny-skia {tiny:.1}");
        }
    }
}
