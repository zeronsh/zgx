//! zgx-aaa's masks against Chrome's raster of the same SVG paths (made by
//! corpus/make.py: inline SVG, Chrome's GPU raster as the parity harness
//! draws it), with tiny-skia's (zgx-resvg's fills and strokes today) beside
//! them. zgx-aaa's analytic fill takes a stroke as tiny-skia's stroker
//! outlines it, filled nonzero; its multisampled one strokes the path itself.
use tiny_skia::{
    FillRule as TsRule, LineCap, LineJoin, Paint, Path, PathBuilder, PathSegment, Pixmap, Stroke,
    Transform,
};
use zgx_aaa::{Cap, FillRule, Join, Mask, Msaa4, Verb, fill, fill_msaa4, stroke_msaa4};

// Kept in step with corpus/make.py.
const CELL: f32 = 80.;
const COLUMNS: usize = 6;
const OFFSETS: [(f32, f32); 3] = [(0., 0.), (0.25, 0.5), (0.5, 0.25)];
const SCALES: [&str; 4] = ["1", "1.25", "1.5", "2"];

struct Shape {
    name: String,
    d: String,
    rule: FillRule,
    stroke: Option<Stroke>,
}

fn shapes() -> Vec<Shape> {
    let json: serde_json::Value = serde_json::from_str(include_str!("corpus/shapes.json")).unwrap();
    json.as_array()
        .unwrap()
        .iter()
        .map(|s| Shape {
            name: s["name"].as_str().unwrap().into(),
            d: s["d"].as_str().unwrap().into(),
            rule: match s["rule"].as_str() {
                Some("evenodd") => FillRule::EvenOdd,
                _ => FillRule::NonZero,
            },
            stroke: s["stroke"].as_f64().map(|width| Stroke {
                width: width as f32,
                line_cap: match s["cap"].as_str() {
                    Some("round") => LineCap::Round,
                    Some("square") => LineCap::Square,
                    _ => LineCap::Butt,
                },
                line_join: match s["join"].as_str() {
                    Some("round") => LineJoin::Round,
                    Some("bevel") => LineJoin::Bevel,
                    _ => LineJoin::Miter,
                },
                miter_limit: 4.,
                dash: None,
            }),
        })
        .collect()
}

/// SVG path data as tiny-skia's path (arcs as cubics, svgtypes'), in user units.
fn path(d: &str) -> Path {
    use svgtypes::SimplePathSegment as S;
    let mut b = PathBuilder::new();
    for segment in svgtypes::SimplifyingPathParser::from(d) {
        match segment.unwrap() {
            S::MoveTo { x, y } => b.move_to(x as f32, y as f32),
            S::LineTo { x, y } => b.line_to(x as f32, y as f32),
            S::Quadratic { x1, y1, x, y } => b.quad_to(x1 as f32, y1 as f32, x as f32, y as f32),
            S::CurveTo {
                x1,
                y1,
                x2,
                y2,
                x,
                y,
            } => b.cubic_to(
                x1 as f32, y1 as f32, x2 as f32, y2 as f32, x as f32, y as f32,
            ),
            S::ClosePath => b.close(),
        }
    }
    b.finish().unwrap()
}

/// Where cell `k` draws at `scale`: user units to device pixels.
fn cell(k: usize, (ox, oy): (f32, f32), scale: f32) -> Transform {
    let x = (k % COLUMNS) as f32 * CELL + 8. + ox;
    let y = (k / COLUMNS) as f32 * CELL + 8. + oy;
    Transform::from_row(scale, 0., 0., scale, x * scale, y * scale)
}

/// `path` (device pixels) as zgx-aaa takes it.
fn points_and_verbs(path: &Path) -> (Vec<[f32; 2]>, Vec<Verb>) {
    let (mut points, mut verbs) = (Vec::new(), Vec::new());
    for segment in path.segments() {
        match segment {
            PathSegment::MoveTo(p) => {
                points.push([p.x, p.y]);
                verbs.push(Verb::Move);
            }
            PathSegment::LineTo(p) => {
                points.push([p.x, p.y]);
                verbs.push(Verb::Line);
            }
            PathSegment::QuadTo(a, p) => {
                points.extend([[a.x, a.y], [p.x, p.y]]);
                verbs.push(Verb::Quad);
            }
            PathSegment::CubicTo(a, b, p) => {
                points.extend([[a.x, a.y], [b.x, b.y], [p.x, p.y]]);
                verbs.push(Verb::Cubic);
            }
            PathSegment::Close => verbs.push(Verb::Close),
        }
    }
    (points, verbs)
}

/// `mask` onto `sheet` (`width` × `height`), the larger coverage kept.
fn onto(sheet: &mut [u8], width: u32, height: u32, mask: &Mask) {
    for y in 0..mask.height as i32 {
        for x in 0..mask.width as i32 {
            let (px, py) = (mask.left + x, mask.top + y);
            if px < 0 || py < 0 || px >= width as i32 || py >= height as i32 {
                continue;
            }
            let at = (py as u32 * width + px as u32) as usize;
            let v = mask.data[(y as u32 * mask.width + x as u32) as usize];
            sheet[at] = sheet[at].max(v);
        }
    }
}

fn chrome(gpu: &str, scale: &str) -> (Vec<u8>, u32, u32) {
    let file = std::fs::File::open(format!(
        "{}/tests/corpus/{gpu}/chrome@{scale}x.png",
        env!("CARGO_MANIFEST_DIR")
    ))
    .unwrap();
    let mut reader = png::Decoder::new(std::io::BufReader::new(file))
        .read_info()
        .unwrap();
    let mut data = vec![0; reader.output_buffer_size().unwrap()];
    let info = reader.next_frame(&mut data).unwrap();
    assert_eq!(info.color_type, png::ColorType::Grayscale);
    data.truncate(info.buffer_size());
    (data, info.width, info.height)
}

/// Per shape: (mean difference in levels, largest) for zgx-aaa's analytic
/// fill, tiny-skia, and zgx-aaa's 4× multisampled fill.
type Row = (String, (f64, u8), (f64, u8), (f64, u8));

fn compare(gpu_name: &str, gpu: Msaa4, scale_name: &str) -> Vec<Row> {
    let scale: f32 = scale_name.parse().unwrap();
    let (want, width, height) = chrome(gpu_name, scale_name);
    let mut aaa = vec![0u8; want.len()];
    let mut msaa = vec![0u8; want.len()];
    let mut tiny = Pixmap::new(width, height).unwrap();
    let paint = Paint {
        anti_alias: true,
        ..Paint::default()
    };
    let shapes = shapes();
    for (i, shape) in shapes.iter().enumerate() {
        let user = path(&shape.d);
        for (j, offset) in OFFSETS.iter().enumerate() {
            let k = i * OFFSETS.len() + j;
            let to = cell(k, *offset, scale);
            // zgx-aaa: the fill, or the stroke's outline filled nonzero.
            let (device, rule) = match &shape.stroke {
                Some(stroke) => (
                    user.stroke(stroke, scale).unwrap().transform(to).unwrap(),
                    FillRule::NonZero,
                ),
                None => (user.clone().transform(to).unwrap(), shape.rule),
            };
            let (points, verbs) = points_and_verbs(&device);
            onto(&mut aaa, width, height, &fill(&points, &verbs, rule));
            let gpu = ours(shape, &user, to, gpu);
            onto(&mut msaa, width, height, &gpu);
            // tiny-skia, as zgx-resvg draws them.
            match &shape.stroke {
                Some(stroke) => tiny.stroke_path(&user, &paint, stroke, to, None),
                None => {
                    let rule = match shape.rule {
                        FillRule::EvenOdd => TsRule::EvenOdd,
                        FillRule::NonZero => TsRule::Winding,
                    };
                    tiny.fill_path(&user, &paint, rule, to, None)
                }
            }
        }
    }
    let tiny: Vec<u8> = tiny.pixels().iter().map(|p| p.alpha()).collect();
    // `ZGX_AAA_DUMP=dir`: both sheets there, as grey PNGs, beside Chrome's.
    if let Ok(dir) = std::env::var("ZGX_AAA_DUMP") {
        for (name, sheet) in [("aaa", &aaa), ("tiny", &tiny), ("msaa", &msaa)] {
            let file = format!("{dir}/{gpu_name}-{name}@{scale_name}x.png");
            let file = std::fs::File::create(file).unwrap();
            let mut encoder = png::Encoder::new(std::io::BufWriter::new(file), width, height);
            encoder.set_color(png::ColorType::Grayscale);
            encoder
                .write_header()
                .unwrap()
                .write_image_data(sheet)
                .unwrap();
        }
    }
    let side = (CELL * scale) as u32;
    shapes
        .iter()
        .enumerate()
        .map(|(i, shape)| {
            let diff = |got: &[u8]| {
                let (mut sum, mut n, mut max) = (0u64, 0u64, 0u8);
                for j in 0..OFFSETS.len() {
                    let k = (i * OFFSETS.len() + j) as u32;
                    let (cx, cy) = ((k % COLUMNS as u32) * side, (k / COLUMNS as u32) * side);
                    for y in cy..cy + side {
                        for x in cx..cx + side {
                            let at = (y * width + x) as usize;
                            let d = want[at].abs_diff(got[at]);
                            sum += d as u64;
                            n += 1;
                            max = max.max(d);
                        }
                    }
                }
                (sum as f64 / n as f64, max)
            };
            (shape.name.clone(), diff(&aaa), diff(&tiny), diff(&msaa))
        })
        .collect()
}

/// zgx-aaa's multisampled draw of `shape` (`user`, mapped by `to`).
fn ours(shape: &Shape, user: &Path, to: Transform, gpu: Msaa4) -> Mask {
    let Some(stroke) = &shape.stroke else {
        let (points, verbs) = points_and_verbs(&user.clone().transform(to).unwrap());
        return fill_msaa4(&points, &verbs, shape.rule, gpu, None);
    };
    let (points, verbs) = points_and_verbs(user);
    let stroke = zgx_aaa::Stroke {
        width: stroke.width,
        cap: match stroke.line_cap {
            LineCap::Butt => Cap::Butt,
            LineCap::Round => Cap::Round,
            LineCap::Square => Cap::Square,
        },
        join: match stroke.line_join {
            LineJoin::Round => Join::Round,
            LineJoin::Bevel => Join::Bevel,
            _ => Join::Miter,
        },
        miter_limit: stroke.miter_limit,
    };
    let transform = [to.sx, to.ky, to.kx, to.sy, to.tx, to.ty];
    stroke_msaa4(&points, &verbs, &stroke, None, transform, gpu, None)
}

/// zgx-aaa's masks against `gpu`'s references, each scale's means printed;
/// `fill_msaa4` must come nearer Chrome than tiny-skia, and within `floor`.
fn masks_fall_as(gpu_name: &str, gpu: Msaa4, floor: f64) {
    for scale in SCALES {
        let rows = compare(gpu_name, gpu, scale);
        println!("\n{gpu_name} {scale}x: shape, analytic, tiny-skia, msaa4: mean/max levels");
        for (name, (am, ax), (tm, tx), (mm, mx)) in &rows {
            println!("{name:18} {am:6.3} {ax:4}   {tm:6.3} {tx:4}   {mm:6.3} {mx:4}");
        }
        let n = rows.len() as f64;
        let mean = |f: fn(&Row) -> f64| rows.iter().map(f).sum::<f64>() / n;
        let (aaa, tiny, msaa) = (mean(|r| r.1.0), mean(|r| r.2.0), mean(|r| r.3.0));
        println!(
            "{:18} {aaa:6.3}        {tiny:6.3}        {msaa:6.3}",
            "mean"
        );
        assert!(
            msaa < tiny && msaa < floor,
            "{gpu_name} {scale}x: msaa4 {msaa:.3}, tiny-skia {tiny:.3}, floor {floor}"
        );
    }
}

// Chrome on Metal against Chrome on SwiftShader differs by 0.11 to 0.17
// levels a pixel on this corpus; zgx-aaa comes within 0.013 of each, and
// the floor keeps it there.

#[test]
fn masks_fall_as_chrome_on_metal() {
    masks_fall_as("metal", Msaa4::METAL, 0.03);
}

#[test]
fn masks_fall_as_chrome_on_swiftshader() {
    masks_fall_as("swiftshader", Msaa4::SWIFTSHADER, 0.03);
}

/// `cargo test -p zgx-aaa --release --test corpus -- --ignored --nocapture`:
/// each shape's draw timed, zgx-aaa's against tiny-skia's (as resvg draws:
/// into a pixmap, and into an A8 mask), at 1.25x.
#[test]
#[ignore]
fn time_against_tiny_skia() {
    use std::time::Instant;
    let scale = 1.25;
    let side = (CELL * scale) as u32;
    let paint = Paint {
        anti_alias: true,
        ..Paint::default()
    };
    let mut pixmap = Pixmap::new(side, side).unwrap();
    let mut mask = tiny_skia::Mask::new(side, side).unwrap();
    let to = Transform::from_row(scale, 0., 0., scale, 8. * scale + 0.3, 8. * scale + 0.6);
    let rounds = 2000;
    let time = |f: &mut dyn FnMut()| {
        let mut best = f64::MAX;
        for _ in 0..5 {
            let start = Instant::now();
            for _ in 0..rounds {
                f();
            }
            best = best.min(start.elapsed().as_secs_f64() * 1e6 / rounds as f64);
        }
        best
    };
    let mut totals = [0f64; 3];
    println!(
        "{:18} {:>8} {:>8} {:>8}  (µs a draw)",
        "shape", "msaa4", "pixmap", "mask"
    );
    for shape in shapes() {
        let user = path(&shape.d);
        let ours = time(&mut || {
            std::hint::black_box(ours(&shape, &user, to, Msaa4::METAL));
        });
        let rule = match shape.rule {
            FillRule::EvenOdd => TsRule::EvenOdd,
            FillRule::NonZero => TsRule::Winding,
        };
        let tiny = time(&mut || match &shape.stroke {
            Some(stroke) => pixmap.stroke_path(&user, &paint, stroke, to, None),
            None => pixmap.fill_path(&user, &paint, rule, to, None),
        });
        let tiny_mask = time(&mut || match &shape.stroke {
            Some(stroke) => {
                let outline = user.stroke(stroke, scale).unwrap();
                mask.fill_path(&outline, TsRule::Winding, true, to)
            }
            None => mask.fill_path(&user, rule, true, to),
        });
        println!("{:18} {ours:8.2} {tiny:8.2} {tiny_mask:8.2}", shape.name);
        for (total, t) in totals.iter_mut().zip([ours, tiny, tiny_mask]) {
            *total += t;
        }
    }
    let [ours, tiny, tiny_mask] = totals;
    println!("{:18} {ours:8.2} {tiny:8.2} {tiny_mask:8.2}", "total");
}
