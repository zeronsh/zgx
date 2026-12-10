//! CSS's gradients (`CssGradient`): read from CSS's text, laid over a box
//! and coloured as Chrome colours them.

use zgx::decoration::{CssGradient, CssGradientKind, CssLength, CssStop, RadialSize};
use zgx::scene::Color;

const RED: Color = Color(255, 0, 0, 255);
const BLUE: Color = Color(0, 0, 255, 255);

fn stop(color: Color, at: Option<CssLength>) -> CssStop {
    CssStop { color, at }
}
/// Its colour at (`x`, `y`) over a `w` by `h` box, in whole 255ths,
/// premultiplied.
fn at(gradient: &CssGradient, (w, h): (f32, f32), x: f32, y: f32) -> [u8; 4] {
    let resolved = gradient.resolve(w, h).expect("drawable");
    resolved
        .color(x, y)
        .map(|v| (v * 255.).round().clamp(0., 255.) as u8)
}

/// Whether `got` is `want` give or take a 255th each (a mix exactly
/// half-way rounds either way).
#[track_caller]
fn near(got: [u8; 4], want: [u8; 4]) {
    assert!(
        got.iter().zip(want).all(|(a, b)| a.abs_diff(b) <= 1),
        "{got:?}, not {want:?}"
    );
}

/// Each function's first argument and its stops read as CSS reads them:
/// angles in any unit, `to` a side or corner, a radial's shape, size and
/// position, a conic's start, stops with one or two positions or none.
#[test]
fn css_gradients_read_as_css_writes_them() {
    let px = |p| Some(CssLength::Points(p));
    let frac = |f| Some(CssLength::Fraction(f));
    let g = CssGradient::parse("repeating-linear-gradient(45deg, #f00 0 10px, #00f 10px 20px)")
        .unwrap();
    assert!(g.repeating);
    assert_eq!(
        g.kind,
        CssGradientKind::Linear {
            angle: (-45_f32).to_radians()
        }
    );
    let stops = [
        stop(RED, px(0.)),
        stop(RED, px(10.)),
        stop(BLUE, px(10.)),
        stop(BLUE, px(20.)),
    ];
    assert_eq!(*g.stops, stops);
    // No first argument: top to bottom; `to right` and a turn the same way.
    let down = CssGradient::parse("linear-gradient(#f00, #00f)").unwrap();
    assert_eq!(
        down.kind,
        CssGradientKind::Linear {
            angle: 90_f32.to_radians()
        }
    );
    assert_eq!(*down.stops, [stop(RED, None), stop(BLUE, None)]);
    for text in [
        "linear-gradient(to right, #f00, #00f)",
        "linear-gradient(0.25turn, #f00, #00f)",
    ] {
        let g = CssGradient::parse(text).unwrap();
        let CssGradientKind::Linear { angle } = g.kind else {
            panic!("{text}: {g:?}")
        };
        assert!(angle.abs() < 1e-6, "{text}: {angle}");
    }
    assert_eq!(
        CssGradient::parse("linear-gradient(to top left, #f00, #00f)")
            .unwrap()
            .kind,
        CssGradientKind::LinearToCorner {
            right: false,
            bottom: false
        }
    );
    // A circle 20 points across at the left top; an ellipse to its sides.
    let g = CssGradient::parse("radial-gradient(circle 20px at left top, #f00, #00f 50%)").unwrap();
    assert_eq!(
        g.kind,
        CssGradientKind::Radial {
            center: (CssLength::Fraction(0.), CssLength::Fraction(0.)),
            circle: true,
            size: RadialSize::Radii(20., 20.),
        }
    );
    assert_eq!(*g.stops, [stop(RED, None), stop(BLUE, frac(0.5))]);
    let g = CssGradient::parse("radial-gradient(closest-side at 30% 10px, #f00, #00f)").unwrap();
    assert_eq!(
        g.kind,
        CssGradientKind::Radial {
            center: (CssLength::Fraction(0.3), CssLength::Points(10.)),
            circle: false,
            size: RadialSize::ClosestSide,
        }
    );
    // A conic's stops in angles or percentages, both of the turn.
    let g = CssGradient::parse(
        "repeating-conic-gradient(from 90deg at 25% 75%, #f00 0 25%, #00f 90deg 180deg)",
    )
    .unwrap();
    assert!(g.repeating);
    let CssGradientKind::Conic { from, center } = g.kind else {
        panic!("{g:?}")
    };
    assert!((from - std::f32::consts::FRAC_PI_2).abs() < 1e-6);
    assert_eq!(
        center,
        (CssLength::Fraction(0.25), CssLength::Fraction(0.75))
    );
    assert_eq!(
        *g.stops,
        [
            stop(RED, frac(0.)),
            stop(RED, frac(0.25)),
            stop(BLUE, frac(0.25)),
            stop(BLUE, frac(0.5)),
        ]
    );
    // What isn't a gradient, or what zgx doesn't read, isn't one.
    for text in [
        "photo.png",
        "linear-gradient(#f00)",
        "linear-gradient(#f00, 50%, #00f)",
        "conic-gradient(#f00 10px, #00f)",
        "radial-gradient(circle 10px 20px, #f00, #00f)",
        "sideways-gradient(#f00, #00f)",
    ] {
        assert_eq!(CssGradient::parse(text), None, "{text}");
    }
}

/// Stops lie where CSS puts them, and the colour between two is their
/// premultiplied mix: hard where two share a place, the ends' past them;
/// a repeating one's stops over again from the first to the last.
#[test]
fn css_gradients_colour_as_chromes() {
    let read = |text: &str| CssGradient::parse(text).unwrap();
    // Left to right over 100 by 10: red to blue, half-way a mix.
    let g = read("linear-gradient(to right, #f00, #00f)");
    assert_eq!(at(&g, (100., 10.), 0.5, 5.), [254, 0, 1, 255]);
    near(at(&g, (100., 10.), 50., 5.), [128, 0, 128, 255]);
    // Hard stripes 10 points each, over again.
    let g = read("repeating-linear-gradient(to right, #f00 0 10px, #00f 10px 20px)");
    for (x, color) in [(5., RED), (15., BLUE), (25., RED), (95., BLUE)] {
        let c = at(&g, (100., 10.), x, 5.);
        assert_eq!(c, [color.0, color.1, color.2, 255], "at {x}");
    }
    // A stop before one ahead of it moves up to it; ones without a
    // position share the room evenly.
    let g = read("linear-gradient(to right, #f00 50%, #00f 20%)");
    assert_eq!(at(&g, (100., 10.), 49.5, 5.), [255, 0, 0, 255]);
    assert_eq!(at(&g, (100., 10.), 50.5, 5.), [0, 0, 255, 255]);
    let g = read("linear-gradient(to right, #f00, #f00, #00f, #00f)");
    assert_eq!(at(&g, (90., 10.), 30., 5.), [255, 0, 0, 255]);
    near(at(&g, (90., 10.), 45., 5.), [128, 0, 128, 255]);
    assert_eq!(at(&g, (90., 10.), 60., 5.), [0, 0, 255, 255]);
    // To transparent: the colour fades, premultiplied, not to grey.
    let g = read("linear-gradient(to right, #f00, rgba(0, 0, 255, 0))");
    near(at(&g, (100., 10.), 50., 5.), [128, 0, 0, 128]);
    // CSS's default ellipse reaches its farthest corner: on 200 by 100,
    // its radii 100√2 and 50√2.
    let g = read("radial-gradient(#f00, #00f)");
    let edge = 100. * std::f32::consts::SQRT_2;
    assert_eq!(
        at(&g, (200., 100.), 100. + edge + 0.5, 50.),
        [0, 0, 255, 255]
    );
    near(
        at(&g, (200., 100.), 100. + edge * 0.5, 50.),
        [128, 0, 128, 255],
    );
    // A circle to its nearest side, rings 10 apart.
    let g = read("repeating-radial-gradient(circle closest-side, #f00 0 5px, #00f 5px 10px)");
    assert_eq!(at(&g, (100., 100.), 52., 50.), [255, 0, 0, 255]);
    assert_eq!(at(&g, (100., 100.), 57., 50.), [0, 0, 255, 255]);
    assert_eq!(at(&g, (100., 100.), 62., 50.), [255, 0, 0, 255]);
    // A conic from up, clockwise: quarters.
    let g = read("repeating-conic-gradient(#f00 0 25%, #00f 25% 50%)");
    assert_eq!(
        at(&g, (100., 100.), 60., 40.),
        [255, 0, 0, 255],
        "top right"
    );
    assert_eq!(
        at(&g, (100., 100.), 60., 60.),
        [0, 0, 255, 255],
        "bottom right"
    );
    assert_eq!(
        at(&g, (100., 100.), 40., 60.),
        [255, 0, 0, 255],
        "bottom left"
    );
    assert_eq!(at(&g, (100., 100.), 40., 40.), [0, 0, 255, 255], "top left");
    // To a corner: the middle line runs through the other two corners.
    let g = read("linear-gradient(to bottom right, #f00, #00f)");
    near(at(&g, (200., 50.), 200., 0.), [128, 0, 128, 255]);
    near(at(&g, (200., 50.), 0., 50.), [128, 0, 128, 255]);
    // A repeating one of no length is its stops' average.
    let g = read("repeating-linear-gradient(#f00 10px, #00f 10px)");
    near(at(&g, (100., 100.), 50., 50.), [128, 0, 128, 255]);
}

/// A gradient is written as CSS writes it (`CssGradient::css`, what the
/// DOM draws): read back, it is the gradient it was.
#[test]
fn css_gradients_are_written_as_css() {
    for text in [
        "repeating-linear-gradient(45deg, #f00 0 10px, #00f 10px 20px)",
        "linear-gradient(to bottom right, #f00, #00f 75%)",
        "radial-gradient(circle closest-side at 30% 10px, #f00, #00f)",
        "repeating-radial-gradient(ellipse 30px 15px at center, #000 0 4px, #fff 4px 8px)",
        "conic-gradient(from 90deg at 25% 75%, #f00 0 25%, rgba(0, 0, 255, 0.5) 90deg 180deg)",
    ] {
        let gradient = CssGradient::parse(text).unwrap();
        let written = gradient.css();
        assert_eq!(
            CssGradient::parse(&written),
            Some(gradient),
            "{text} as {written}"
        );
    }
    let stripes =
        CssGradient::parse("repeating-linear-gradient(45deg, #f00 0 10px, #00f 10px 20px)")
            .unwrap();
    assert_eq!(
        stripes.css(),
        "repeating-linear-gradient(45deg,#ff0000 0px,#ff0000 10px,#0000ff 10px,#0000ff 20px)"
    );
}
