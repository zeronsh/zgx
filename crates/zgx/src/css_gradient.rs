//! CSS's gradient functions read into a `CssGradient`: `linear-gradient`,
//! `radial-gradient` and `conic-gradient`, and their `repeating-` forms.

use crate::decoration::{CssGradient, CssGradientKind, CssLength, CssStop, RadialSize};
use crate::scene::Color;

impl CssGradient {
    /// `text` as one of CSS's gradient functions, its colours read by
    /// zgx's (`theme::parse_color`): `None` if it isn't one, or holds what
    /// zgx doesn't read (a colour hint, a four-value position, a radial's
    /// size in percentages).
    pub fn parse(text: &str) -> Option<Self> {
        Self::parse_with(text, &crate::theme::parse_color)
    }
    /// `parse`, its colours read by `color`.
    pub fn parse_with(text: &str, color: &dyn Fn(&str) -> Option<Color>) -> Option<Self> {
        let text = text.trim();
        let open = text.find('(')?;
        let name = text[..open].trim().to_ascii_lowercase();
        let inner = text[open + 1..].strip_suffix(')')?;
        let (repeating, name) = match name.strip_prefix("repeating-") {
            Some(name) => (true, name.to_string()),
            None => (false, name),
        };
        let mut args = split_top(inner, ',');
        if args.iter().any(|a| a.trim().is_empty()) {
            return None;
        }
        let first: Vec<&str> = split_top(args[0], ' ');
        let conic = name == "conic-gradient";
        let (kind, head) = match name.as_str() {
            "linear-gradient" => match linear_head(&first) {
                Some(kind) => (kind, true),
                None => (
                    CssGradientKind::Linear {
                        angle: angle_of(180.),
                    },
                    false,
                ),
            },
            "radial-gradient" => match radial_head(&first) {
                Some(kind) => (kind, true),
                None => (radial_default(), false),
            },
            "conic-gradient" => match conic_head(&first) {
                Some(kind) => (kind, true),
                None => (conic_default(), false),
            },
            _ => return None,
        };
        if head {
            args.remove(0);
        }
        let mut stops = Vec::with_capacity(args.len());
        for arg in args {
            let words = split_top(arg, ' ');
            let (&first, rest) = words.split_first()?;
            let c = color(first)?;
            if rest.len() > 2 {
                return None;
            }
            if rest.is_empty() {
                stops.push(CssStop { color: c, at: None });
            }
            for word in rest {
                let at = stop_length(word, conic)?;
                stops.push(CssStop {
                    color: c,
                    at: Some(at),
                });
            }
        }
        (stops.len() >= 2).then(|| Self {
            kind,
            stops: stops.into(),
            repeating,
        })
    }
}
impl CssGradient {
    /// It as CSS writes it: `linear-gradient(…)`, `radial-gradient(…)`,
    /// `conic-gradient(…)` or their `repeating-` forms (what the DOM
    /// draws; `parse` reads it back).
    pub fn css(&self) -> String {
        let gradient = self;
        let length = |l: CssLength| match l {
            CssLength::Fraction(f) => format!("{}%", num(f * 100.)),
            CssLength::Points(p) => format!("{}px", num(p)),
        };
        let percent = |(x, y): (CssLength, CssLength)| format!("{} {}", length(x), length(y));
        let (name, head) = match gradient.kind {
            CssGradientKind::Linear { angle } => (
                "linear-gradient",
                format!("{}deg", num(angle.to_degrees() + 90.)),
            ),
            CssGradientKind::LinearToCorner { right, bottom } => (
                "linear-gradient",
                format!(
                    "to {} {}",
                    if bottom { "bottom" } else { "top" },
                    if right { "right" } else { "left" }
                ),
            ),
            CssGradientKind::Radial {
                center,
                circle,
                size,
            } => {
                let shape = if circle { "circle" } else { "ellipse" };
                let size = match size {
                    RadialSize::ClosestSide => "closest-side".to_string(),
                    RadialSize::FarthestSide => "farthest-side".to_string(),
                    RadialSize::ClosestCorner => "closest-corner".to_string(),
                    RadialSize::FarthestCorner => "farthest-corner".to_string(),
                    RadialSize::Radii(r, _) if circle => format!("{}px", num(r)),
                    RadialSize::Radii(x, y) => format!("{}px {}px", num(x), num(y)),
                };
                (
                    "radial-gradient",
                    format!("{shape} {size} at {}", percent(center)),
                )
            }
            CssGradientKind::Conic { center, from } => (
                "conic-gradient",
                format!("from {}deg at {}", num(from.to_degrees()), percent(center)),
            ),
        };
        let conic = matches!(gradient.kind, CssGradientKind::Conic { .. });
        let stops: Vec<String> = gradient
            .stops
            .iter()
            .map(|stop| {
                let color = color_value(stop.color);
                match stop.at {
                    None => color,
                    Some(CssLength::Fraction(f)) if conic => {
                        format!("{color} {}deg", num(f * 360.))
                    }
                    Some(at) => format!("{color} {}", length(at)),
                }
            })
            .collect();
        let repeating = if gradient.repeating { "repeating-" } else { "" };
        format!("{repeating}{name}({head},{})", stops.join(","))
    }
}
/// A number as CSS takes it: whole, or to three places without trailing
/// zeros.
fn num(value: f32) -> String {
    if value.fract() == 0. && value.abs() < 1e9 {
        format!("{}", value as i64)
    } else {
        format!("{:.3}", value)
            .trim_end_matches('0')
            .trim_end_matches('.')
            .to_owned()
    }
}
/// A colour as CSS takes it: `#rrggbb`, or `rgba()` with its alpha.
fn color_value(Color(r, g, b, a): Color) -> String {
    if a == 255 {
        format!("#{r:02x}{g:02x}{b:02x}")
    } else {
        format!("rgba({r},{g},{b},{})", num(a as f32 / 255.))
    }
}
/// `text` split at `on` outside parentheses, each part trimmed (runs of
/// spaces, for `' '`, one break).
pub(crate) fn split_top(text: &str, on: char) -> Vec<&str> {
    let mut parts = Vec::new();
    let (mut depth, mut start) = (0usize, 0);
    for (i, ch) in text.char_indices() {
        match ch {
            '(' => depth += 1,
            ')' => depth = depth.saturating_sub(1),
            c if depth == 0 && (c == on || on == ' ' && c.is_whitespace()) => {
                parts.push(text[start..i].trim());
                start = i + ch.len_utf8();
            }
            _ => {}
        }
    }
    parts.push(text[start..].trim());
    if on == ' ' {
        parts.retain(|p| !p.is_empty());
    }
    parts
}
/// CSS's `degrees` (0 up, clockwise) as zgx's linear angle (radians
/// clockwise from left to right).
fn angle_of(degrees: f32) -> f32 {
    (degrees - 90.).to_radians()
}
/// An `<angle>` in degrees: `deg`, `rad`, `grad`, `turn`, or a bare 0.
fn degrees(word: &str) -> Option<f32> {
    let word = word.to_ascii_lowercase();
    let (number, scale) = if let Some(n) = word.strip_suffix("deg") {
        (n, 1.)
    } else if let Some(n) = word.strip_suffix("grad") {
        (n, 0.9)
    } else if let Some(n) = word.strip_suffix("rad") {
        (n, 180. / std::f32::consts::PI)
    } else if let Some(n) = word.strip_suffix("turn") {
        (n, 360.)
    } else if word == "0" {
        ("0", 1.)
    } else {
        return None;
    };
    let value = number.parse::<f32>().ok()? * scale;
    value.is_finite().then_some(value)
}
/// A length: `N%` (a fraction), `Npx` or a bare 0 (points).
fn length(word: &str) -> Option<CssLength> {
    let word = word.to_ascii_lowercase();
    let value = if let Some(n) = word.strip_suffix('%') {
        CssLength::Fraction(n.parse::<f32>().ok()? / 100.)
    } else if let Some(n) = word.strip_suffix("px") {
        CssLength::Points(n.parse::<f32>().ok()?)
    } else if word == "0" {
        CssLength::Points(0.)
    } else {
        return None;
    };
    match value {
        CssLength::Fraction(v) | CssLength::Points(v) if v.is_finite() => Some(value),
        _ => None,
    }
}
/// A stop's position: a length, or along a conic an angle or a percentage
/// (both a fraction of the turn).
fn stop_length(word: &str, conic: bool) -> Option<CssLength> {
    if !conic {
        return length(word);
    }
    match degrees(word) {
        Some(d) => Some(CssLength::Fraction(d / 360.)),
        None => match length(word)? {
            fraction @ CssLength::Fraction(_) => Some(fraction),
            CssLength::Points(_) => None,
        },
    }
}
/// A linear gradient's first argument: `<angle>` or `to <side> [<side>]`.
fn linear_head(words: &[&str]) -> Option<CssGradientKind> {
    match words {
        [word] => Some(CssGradientKind::Linear {
            angle: angle_of(degrees(word)?),
        }),
        ["to", rest @ ..] if (1..=2).contains(&rest.len()) => {
            let (mut x, mut y) = (None, None);
            for side in rest {
                match side.to_ascii_lowercase().as_str() {
                    "left" if x.is_none() => x = Some(false),
                    "right" if x.is_none() => x = Some(true),
                    "top" if y.is_none() => y = Some(false),
                    "bottom" if y.is_none() => y = Some(true),
                    _ => return None,
                }
            }
            Some(match (x, y) {
                (Some(right), Some(bottom)) => CssGradientKind::LinearToCorner { right, bottom },
                (Some(true), None) => CssGradientKind::Linear {
                    angle: angle_of(90.),
                },
                (Some(false), None) => CssGradientKind::Linear {
                    angle: angle_of(270.),
                },
                (None, Some(true)) => CssGradientKind::Linear {
                    angle: angle_of(180.),
                },
                (None, Some(false)) => CssGradientKind::Linear {
                    angle: angle_of(0.),
                },
                (None, None) => return None,
            })
        }
        _ => None,
    }
}
/// CSS's default radial: an ellipse to the farthest corner from the middle.
fn radial_default() -> CssGradientKind {
    CssGradientKind::Radial {
        center: middle(),
        circle: false,
        size: RadialSize::FarthestCorner,
    }
}
/// CSS's default conic: from up, round the middle.
fn conic_default() -> CssGradientKind {
    CssGradientKind::Conic {
        center: middle(),
        from: 0.,
    }
}
fn middle() -> (CssLength, CssLength) {
    (CssLength::Fraction(0.5), CssLength::Fraction(0.5))
}
/// `words` up to `at`, and the position after it (the middle, without).
fn split_at_position<'a, 'b>(
    words: &'a [&'b str],
) -> Option<(&'a [&'b str], (CssLength, CssLength))> {
    match words.iter().position(|w| w.eq_ignore_ascii_case("at")) {
        Some(i) => Some((&words[..i], position(&words[i + 1..])?)),
        None => Some((words, middle())),
    }
}
/// A `<position>` of one or two values: keywords, percentages or points.
fn position(words: &[&str]) -> Option<(CssLength, CssLength)> {
    let keyword = |word: &str| match word.to_ascii_lowercase().as_str() {
        "left" | "top" => Some(CssLength::Fraction(0.)),
        "center" => Some(CssLength::Fraction(0.5)),
        "right" | "bottom" => Some(CssLength::Fraction(1.)),
        _ => None,
    };
    let vertical = |word: &str| matches!(word.to_ascii_lowercase().as_str(), "top" | "bottom");
    let horizontal = |word: &str| matches!(word.to_ascii_lowercase().as_str(), "left" | "right");
    let value = |word: &str| keyword(word).or_else(|| length(word));
    match words {
        [one] if vertical(one) => Some((CssLength::Fraction(0.5), keyword(one)?)),
        [one] => Some((value(one)?, CssLength::Fraction(0.5))),
        // Keywords either way round (`top left`).
        [a, b] if vertical(a) || horizontal(b) => Some((value(b)?, value(a)?)),
        [a, b] => Some((value(a)?, value(b)?)),
        _ => None,
    }
}
/// A radial gradient's first argument: `[<shape> || <size>] [at <position>]`.
fn radial_head(words: &[&str]) -> Option<CssGradientKind> {
    let (shape, center) = split_at_position(words)?;
    if shape.is_empty() && words.is_empty() {
        return None;
    }
    let (mut circle, mut size, mut lengths) = (None, None, Vec::new());
    for word in shape {
        match word.to_ascii_lowercase().as_str() {
            "circle" if circle.is_none() => circle = Some(true),
            "ellipse" if circle.is_none() => circle = Some(false),
            "closest-side" if size.is_none() => size = Some(RadialSize::ClosestSide),
            "farthest-side" if size.is_none() => size = Some(RadialSize::FarthestSide),
            "closest-corner" if size.is_none() => size = Some(RadialSize::ClosestCorner),
            "farthest-corner" if size.is_none() => size = Some(RadialSize::FarthestCorner),
            _ => match length(word)? {
                CssLength::Points(p) if p >= 0. && size.is_none() => lengths.push(p),
                _ => return None,
            },
        }
    }
    let (circle, size) = match (circle, size, lengths.as_slice()) {
        (_, Some(_), [_, ..]) => return None,
        (circle, Some(size), []) => (circle.unwrap_or(false), size),
        (None | Some(true), None, [r]) => (true, RadialSize::Radii(*r, *r)),
        (None | Some(false), None, [x, y]) => (false, RadialSize::Radii(*x, *y)),
        (Some(circle), None, []) => (circle, RadialSize::FarthestCorner),
        (None, None, []) => (false, RadialSize::FarthestCorner),
        _ => return None,
    };
    Some(CssGradientKind::Radial {
        center,
        circle,
        size,
    })
}
/// A conic gradient's first argument: `[from <angle>] [at <position>]`.
fn conic_head(words: &[&str]) -> Option<CssGradientKind> {
    let (from, center) = split_at_position(words)?;
    let from = match from {
        [] if words.is_empty() => return None,
        [] => 0.,
        [word, angle] if word.eq_ignore_ascii_case("from") => degrees(angle)?.to_radians(),
        _ => return None,
    };
    Some(CssGradientKind::Conic { center, from })
}
