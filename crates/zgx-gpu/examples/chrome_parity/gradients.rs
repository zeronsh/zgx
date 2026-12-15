//! CSS's radial and conic gradients, and the repeating forms of all three,
//! with hard stops and stops in points, as Chrome draws them.

use super::{BLUE, INK, PAPER, Scene, css, el, placed, scene};
use std::sync::Arc;
use zgx::compose::prelude::*;
use zgx::decoration::{CssGradient, CssGradientKind, CssLength, CssStop, RadialSize};
use zgx::scene::Color;

const MIST: Color = Color(243, 244, 246, 255);
const RED: Color = Color(220, 38, 38, 255);
const AMBER: Color = Color(245, 158, 11, 255);
const GREEN: Color = Color(22, 163, 74, 255);
const CLEAR: Color = Color(37, 99, 235, 0);

/// A stop: its colour and where it lies, a number a fraction (a turn's, for
/// a conic) and `px` points.
#[derive(Clone, Copy)]
enum At {
    Auto,
    Frac(f32),
    Px(f32),
}
/// A box (`x`, `y`, `w`, `h`) filled with `kind` through `stops`, repeating
/// or not, written in CSS as `head` (the gradient's first argument).
fn painted(
    (x, y, w, h): (f32, f32, f32, f32),
    (kind, head): (CssGradientKind, &str),
    stops: &[(Color, At)],
    repeating: bool,
) -> (View, String) {
    let (v, s) = placed(x, y, w, h);
    let conic = matches!(kind, CssGradientKind::Conic { .. });
    let css_stops: Vec<String> = stops
        .iter()
        .map(|&(c, at)| match at {
            At::Auto => css(c),
            At::Frac(f) if conic => format!("{} {}deg", css(c), f * 360.),
            At::Frac(f) => format!("{} {}%", css(c), f * 100.),
            At::Px(p) => format!("{} {p}px", css(c)),
        })
        .collect();
    let name = match kind {
        CssGradientKind::Linear { .. } | CssGradientKind::LinearToCorner { .. } => {
            "linear-gradient"
        }
        CssGradientKind::Radial { .. } => "radial-gradient",
        CssGradientKind::Conic { .. } => "conic-gradient",
    };
    let stops: Arc<[CssStop]> = stops
        .iter()
        .map(|&(color, at)| CssStop {
            color,
            at: match at {
                At::Auto => None,
                At::Frac(f) => Some(CssLength::Fraction(f)),
                At::Px(p) => Some(CssLength::Points(p)),
            },
        })
        .collect();
    let gradient = CssGradient {
        kind,
        stops,
        repeating,
    };
    (
        v.bg_css_gradient(gradient),
        el(&format!(
            "{s}background:{}{name}({head},{})",
            if repeating { "repeating-" } else { "" },
            css_stops.join(",")
        )),
    )
}
/// Along CSS's `degrees` (90 runs left to right).
fn linear(degrees: f32) -> (CssGradientKind, String) {
    let angle = (degrees - 90.).to_radians();
    (CssGradientKind::Linear { angle }, format!("{degrees}deg"))
}
/// Out from `center` (fractions) to `size`, a circle or an ellipse.
fn radial(circle: bool, size: RadialSize, center: (f32, f32)) -> (CssGradientKind, String) {
    let shape = if circle { "circle" } else { "ellipse" };
    let extent = match size {
        RadialSize::ClosestSide => "closest-side".to_string(),
        RadialSize::FarthestSide => "farthest-side".to_string(),
        RadialSize::ClosestCorner => "closest-corner".to_string(),
        RadialSize::FarthestCorner => "farthest-corner".to_string(),
        RadialSize::Radii(r, _) if circle => format!("{r}px"),
        RadialSize::Radii(x, y) => format!("{x}px {y}px"),
    };
    (
        CssGradientKind::Radial {
            center: (CssLength::Fraction(center.0), CssLength::Fraction(center.1)),
            circle,
            size,
        },
        format!(
            "{shape} {extent} at {}% {}%",
            center.0 * 100.,
            center.1 * 100.
        ),
    )
}
/// Round `center` (fractions) from CSS's `degrees` (0 up, clockwise).
fn conic(degrees: f32, center: (f32, f32)) -> (CssGradientKind, String) {
    (
        CssGradientKind::Conic {
            center: (CssLength::Fraction(center.0), CssLength::Fraction(center.1)),
            from: degrees.to_radians(),
        },
        format!(
            "from {degrees}deg at {}% {}%",
            center.0 * 100.,
            center.1 * 100.
        ),
    )
}

/// A box (`x`, `y`, `w`, `h`) filled with the CSS gradient `text`, read
/// by zgx (`CssGradient::parse`) and by Chrome.
fn written((x, y, w, h): (f32, f32, f32, f32), text: &str) -> (View, String) {
    let (v, s) = placed(x, y, w, h);
    let gradient = CssGradient::parse(text).expect("a gradient zgx reads");
    (
        v.bg_css_gradient(gradient),
        el(&format!("{s}background:{text}")),
    )
}

pub(super) fn scenes() -> Vec<Scene> {
    let paint = |rect, (k, h): (CssGradientKind, String), stops: &[(Color, At)], repeating| {
        painted(rect, (k, &h), stops, repeating)
    };
    vec![
        scene(
            "gradients_repeating_linear",
            "gradients",
            (240., 150.),
            MIST,
            vec![
                // Hard stripes 10 points each, at 45 degrees.
                paint(
                    (10., 10., 100., 60.),
                    linear(45.),
                    &[
                        (RED, At::Px(0.)),
                        (RED, At::Px(10.)),
                        (BLUE, At::Px(10.)),
                        (BLUE, At::Px(20.)),
                    ],
                    true,
                ),
                // A soft ramp repeating every 24 points, left to right.
                paint(
                    (130., 10., 100., 60.),
                    linear(90.),
                    &[(PAPER, At::Px(0.)), (INK, At::Px(24.))],
                    true,
                ),
                // A fraction-long period not from 0, down the box.
                paint(
                    (10., 80., 100., 60.),
                    linear(180.),
                    &[
                        (AMBER, At::Frac(0.1)),
                        (GREEN, At::Frac(0.25)),
                        (AMBER, At::Frac(0.4)),
                    ],
                    true,
                ),
                // Fading to transparent and back, at 120 degrees.
                paint(
                    (130., 80., 100., 60.),
                    linear(120.),
                    &[
                        (BLUE, At::Px(4.)),
                        (CLEAR, At::Px(14.)),
                        (BLUE, At::Px(24.)),
                    ],
                    true,
                ),
            ],
        ),
        scene(
            "gradients_radial",
            "gradients",
            (240., 150.),
            MIST,
            vec![
                // CSS's default ellipse through four stops.
                paint(
                    (10., 10., 100., 60.),
                    radial(false, RadialSize::FarthestCorner, (0.5, 0.5)),
                    &[
                        (PAPER, At::Auto),
                        (AMBER, At::Auto),
                        (RED, At::Auto),
                        (INK, At::Auto),
                    ],
                    false,
                ),
                // A circle to its nearest side, off the middle, a hard edge.
                paint(
                    (130., 10., 100., 60.),
                    radial(true, RadialSize::ClosestSide, (0.3, 0.4)),
                    &[
                        (BLUE, At::Frac(0.)),
                        (BLUE, At::Frac(0.5)),
                        (PAPER, At::Frac(0.5)),
                        (GREEN, At::Frac(1.)),
                    ],
                    false,
                ),
                // An ellipse to its farthest sides, from a corner.
                paint(
                    (10., 80., 100., 60.),
                    radial(false, RadialSize::FarthestSide, (0., 0.)),
                    &[(RED, At::Auto), (PAPER, At::Auto), (BLUE, At::Auto)],
                    false,
                ),
                // Given radii in points, stops past its end.
                paint(
                    (130., 80., 100., 60.),
                    radial(false, RadialSize::Radii(40., 20.), (0.5, 0.5)),
                    &[
                        (INK, At::Px(5.)),
                        (AMBER, At::Px(30.)),
                        (CLEAR, At::Px(60.)),
                    ],
                    false,
                ),
            ],
        ),
        scene(
            "gradients_repeating_radial",
            "gradients",
            (240., 150.),
            MIST,
            vec![
                // Hard rings 6 points apart.
                paint(
                    (10., 10., 100., 60.),
                    radial(true, RadialSize::FarthestCorner, (0.5, 0.5)),
                    &[
                        (INK, At::Px(0.)),
                        (INK, At::Px(3.)),
                        (PAPER, At::Px(3.)),
                        (PAPER, At::Px(6.)),
                    ],
                    true,
                ),
                // Soft elliptical bands, a fifth of the ray each.
                paint(
                    (130., 10., 100., 60.),
                    radial(false, RadialSize::FarthestCorner, (0.5, 0.5)),
                    &[
                        (BLUE, At::Frac(0.)),
                        (PAPER, At::Frac(0.1)),
                        (BLUE, At::Frac(0.2)),
                    ],
                    true,
                ),
                // From a corner, its period starting past the middle.
                paint(
                    (10., 80., 100., 60.),
                    radial(true, RadialSize::ClosestCorner, (0.2, 0.3)),
                    &[
                        (GREEN, At::Px(8.)),
                        (AMBER, At::Px(14.)),
                        (GREEN, At::Px(20.)),
                    ],
                    true,
                ),
                // Rings fading to transparent.
                paint(
                    (130., 80., 100., 60.),
                    radial(true, RadialSize::Radii(30., 30.), (0.5, 0.5)),
                    &[(RED, At::Px(0.)), (CLEAR, At::Px(10.))],
                    true,
                ),
            ],
        ),
        scene(
            "gradients_conic",
            "gradients",
            (240., 150.),
            MIST,
            vec![
                // A colour wheel.
                paint(
                    (10., 10., 100., 60.),
                    conic(0., (0.5, 0.5)),
                    &[
                        (RED, At::Auto),
                        (AMBER, At::Auto),
                        (GREEN, At::Auto),
                        (BLUE, At::Auto),
                        (RED, At::Auto),
                    ],
                    false,
                ),
                // A pie chart: hard stops, turned 45 degrees.
                paint(
                    (130., 10., 100., 60.),
                    conic(45., (0.5, 0.5)),
                    &[
                        (BLUE, At::Frac(0.)),
                        (BLUE, At::Frac(0.35)),
                        (AMBER, At::Frac(0.35)),
                        (AMBER, At::Frac(0.6)),
                        (GREEN, At::Frac(0.6)),
                    ],
                    false,
                ),
                // Off the middle, stops within part of the turn.
                paint(
                    (10., 80., 100., 60.),
                    conic(-30., (0.25, 0.75)),
                    &[
                        (INK, At::Frac(0.1)),
                        (PAPER, At::Frac(0.5)),
                        (RED, At::Frac(0.8)),
                    ],
                    false,
                ),
                // To transparent.
                paint(
                    (130., 80., 100., 60.),
                    conic(90., (0.5, 0.5)),
                    &[(BLUE, At::Auto), (CLEAR, At::Auto)],
                    false,
                ),
            ],
        ),
        scene(
            "gradients_repeating_conic",
            "gradients",
            (240., 150.),
            MIST,
            vec![
                // Quarters: a checker round the middle.
                paint(
                    (10., 10., 100., 60.),
                    conic(0., (0.5, 0.5)),
                    &[
                        (INK, At::Frac(0.)),
                        (INK, At::Frac(0.25)),
                        (PAPER, At::Frac(0.25)),
                        (PAPER, At::Frac(0.5)),
                    ],
                    true,
                ),
                // Rays every 30 degrees.
                paint(
                    (130., 10., 100., 60.),
                    conic(10., (0.5, 0.5)),
                    &[
                        (AMBER, At::Frac(0.)),
                        (AMBER, At::Frac(1. / 24.)),
                        (BLUE, At::Frac(1. / 24.)),
                        (BLUE, At::Frac(1. / 12.)),
                    ],
                    true,
                ),
                // Soft, off the middle.
                paint(
                    (10., 80., 100., 60.),
                    conic(0., (0.3, 0.6)),
                    &[
                        (GREEN, At::Frac(0.)),
                        (PAPER, At::Frac(0.1)),
                        (GREEN, At::Frac(0.2)),
                    ],
                    true,
                ),
                // A period not from 0.
                paint(
                    (130., 80., 100., 60.),
                    conic(0., (0.5, 0.5)),
                    &[(RED, At::Frac(0.05)), (CLEAR, At::Frac(0.15))],
                    true,
                ),
            ],
        ),
        scene(
            "gradients_css_syntax",
            "gradients",
            (240., 150.),
            MIST,
            vec![
                written(
                    (10., 10., 100., 60.),
                    "repeating-linear-gradient(to top right, #dc2626 0 8px, #fff 8px 16px)",
                ),
                written(
                    (130., 10., 100., 60.),
                    "radial-gradient(circle at left top, #2563eb, rgba(37, 99, 235, 0) 70%)",
                ),
                written(
                    (10., 80., 100., 60.),
                    "conic-gradient(from 0.25turn at 30% 60%, #16a34a, #f59e0b 120deg, #2563eb 0.75turn, #16a34a)",
                ),
                written(
                    (130., 80., 100., 60.),
                    "repeating-radial-gradient(ellipse 30px 15px at center, rgb(24 24 27) 0 4px, rgba(255,255,255,0.5) 4px 8px)",
                ),
            ],
        ),
    ]
}
