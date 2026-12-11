//! CSS's `filter`: a list of filter functions, read, written back, and
//! planned onto what a node paints with (its colour effects, a layer shader,
//! its content blur and drop shadow).

use crate::scene::Color;
use std::sync::Arc;

/// CSS's `filter`, as `CssFilter::parse` reads it: its functions in order.
/// See `Styled::css_filter`.
#[doc(hidden)]
#[derive(Clone, Debug, PartialEq)]
pub struct CssFilter {
    /// The functions, in the order CSS applies them.
    pub functions: Arc<[FilterFunction]>,
}
/// One of CSS's filter functions. Amounts are fractions (`150%` is 1.5).
#[doc(hidden)]
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub enum FilterFunction {
    /// Colours scaled.
    Brightness(f32),
    /// Colours pushed from (or towards) mid grey.
    Contrast(f32),
    /// Towards grey, 0 to 1.
    Grayscale(f32),
    /// 0 is grey, past 1 more vivid.
    Saturate(f32),
    /// Turned round the hue circle, in degrees.
    HueRotate(f32),
    /// Towards the inverse, 0 to 1.
    Invert(f32),
    /// Towards sepia, 0 to 1.
    Sepia(f32),
    /// Alpha scaled, 0 to 1.
    Opacity(f32),
    /// A Gaussian blur, its standard deviation in points.
    Blur(f32),
    /// A shadow of the alpha: moved by `x`, `y`, blurred by `blur`, in
    /// `color`. Chrome blurs it by a deviation of `blur` (a box shadow's
    /// is half its blur).
    DropShadow {
        x: f32,
        y: f32,
        blur: f32,
        color: Color,
    },
}

/// How many colour steps the layer shader takes: two to a vec4 of its four.
const STEPS: usize = 8;

impl CssFilter {
    /// `text` as CSS's `filter` (`"sepia(1) hue-rotate(90deg)"`, `"none"`),
    /// its colours read by zgx's (`theme::parse_color`): `None` if it isn't
    /// one, or holds what zgx doesn't read (a `url()`, `currentcolor`).
    pub fn parse(text: &str) -> Option<Self> {
        Self::parse_with(text, &crate::theme::parse_color)
    }
    /// `parse`, its colours read by `color`.
    pub fn parse_with(text: &str, color: &dyn Fn(&str) -> Option<Color>) -> Option<Self> {
        let text = text.trim();
        let mut functions = Vec::new();
        if text.eq_ignore_ascii_case("none") {
            return Some(Self {
                functions: functions.into(),
            });
        }
        let mut rest = text;
        while !rest.is_empty() {
            let open = rest.find('(')?;
            let name = rest[..open].trim().to_ascii_lowercase();
            let close = closing(rest, open)?;
            let args = rest[open + 1..close].trim();
            functions.push(function(&name, args, color)?);
            rest = rest[close + 1..].trim_start();
        }
        (!functions.is_empty()).then(|| Self {
            functions: functions.into(),
        })
    }
    /// It as CSS writes it (what the DOM draws; `parse` reads it back).
    pub fn css(&self) -> String {
        if self.functions.is_empty() {
            return "none".into();
        }
        let words: Vec<String> = self
            .functions
            .iter()
            .map(|f| match *f {
                FilterFunction::Brightness(a) => format!("brightness({})", num(a)),
                FilterFunction::Contrast(a) => format!("contrast({})", num(a)),
                FilterFunction::Grayscale(a) => format!("grayscale({})", num(a)),
                FilterFunction::Saturate(a) => format!("saturate({})", num(a)),
                FilterFunction::HueRotate(d) => format!("hue-rotate({}deg)", num(d)),
                FilterFunction::Invert(a) => format!("invert({})", num(a)),
                FilterFunction::Sepia(a) => format!("sepia({})", num(a)),
                FilterFunction::Opacity(a) => format!("opacity({})", num(a)),
                FilterFunction::Blur(r) => format!("blur({}px)", num(r)),
                FilterFunction::DropShadow { x, y, blur, color } => format!(
                    "drop-shadow({}px {}px {}px rgba({}, {}, {}, {}))",
                    num(x),
                    num(y),
                    num(blur),
                    color.0,
                    color.1,
                    color.2,
                    num(f32::from(color.3) / 255.)
                ),
            })
            .collect();
        words.join(" ")
    }
    /// What a node paints with to look as CSS's filter does (see
    /// `FilterPlan`).
    pub(crate) fn plan(&self) -> FilterPlan {
        let mut blur = 0f32;
        let mut shadow = None;
        let mut opacity = 1f32;
        let mut steps: Vec<(u8, f32)> = Vec::new();
        // Colour steps after the drop shadow: CSS filters its shadow too.
        let mut after_shadow = 0;
        for f in self.functions.iter() {
            match *f {
                // Blurs before and after a shadow blur it alike: the two
                // deviations add as squares either way.
                FilterFunction::Blur(r) => blur = blur.hypot(r.max(0.)),
                FilterFunction::DropShadow { x, y, blur, color } => {
                    // One shadow: zgx draws one.
                    if shadow.is_none() {
                        shadow = Some((x, y, blur.max(0.), color));
                        after_shadow = steps.len();
                    }
                }
                FilterFunction::Opacity(a) => opacity *= a.clamp(0., 1.),
                f => {
                    if let Some(step) = step(f) {
                        steps.push(step);
                    }
                }
            }
        }
        // Its opacity, the last step: it scales alpha alone, so where it
        // stands among the colour steps changes nothing.
        steps.truncate(STEPS - usize::from(opacity < 1.));
        let shadow = shadow.map(|(x, y, sigma, color)| {
            let rgb = [color.0, color.1, color.2].map(|c| f32::from(c) / 255.);
            let rgb = steps[after_shadow.min(steps.len())..]
                .iter()
                .fold(rgb, |c, s| apply(*s, c));
            let channel = |v: f32| (v.clamp(0., 1.) * 255.).round() as u8;
            let alpha = f32::from(color.3) * opacity;
            crate::scene::DropShadow {
                offset: crate::scene::Transform { x, y },
                blur: sigma,
                color: Color(
                    channel(rgb[0]),
                    channel(rgb[1]),
                    channel(rgb[2]),
                    alpha.round().clamp(0., 255.) as u8,
                ),
            }
        });
        let colors = match effects(&steps) {
            _ if steps.is_empty() && opacity == 1. => FilterColors::None,
            // Without a shadow (whose quad they'd tint) or an opacity, the
            // colour effects with no layer, as CSS's when nothing between
            // its steps leaves 0 to 1.
            Some((brightness, contrast, saturate)) if shadow.is_none() && opacity == 1. => {
                FilterColors::Effects {
                    brightness,
                    contrast,
                    saturate,
                }
            }
            _ => {
                if opacity < 1. {
                    steps.push((8, opacity));
                }
                let mut params = [[0f32; 4]; 4];
                for (i, (kind, amount)) in steps.iter().enumerate() {
                    params[i / 2][(i % 2) * 2] = f32::from(*kind);
                    params[i / 2][(i % 2) * 2 + 1] = *amount;
                }
                FilterColors::Chain(params)
            }
        };
        FilterPlan {
            blur,
            shadow,
            colors,
        }
    }
}

/// What a node paints with to look as a `CssFilter` does as its
/// `backdrop-filter` (`Styled::css_backdrop_filter`): its backdrop blur's
/// deviation, and its colour steps and opacity as `backdrop_shader`'s
/// uniforms (`None` without any). A drop shadow draws nothing behind.
pub(crate) fn backdrop_plan(filter: &CssFilter) -> (f32, Option<[[f32; 4]; 4]>) {
    let mut blur = 0f32;
    let mut opacity = 1f32;
    let mut steps: Vec<(u8, f32)> = Vec::new();
    for f in filter.functions.iter() {
        match *f {
            FilterFunction::Blur(r) => blur = blur.hypot(r.max(0.)),
            FilterFunction::Opacity(a) => opacity *= a.clamp(0., 1.),
            f => steps.extend(step(f)),
        }
    }
    steps.truncate(STEPS - usize::from(opacity < 1.));
    if opacity < 1. {
        steps.push((8, opacity));
    }
    if steps.is_empty() {
        return (blur, None);
    }
    let mut params = [[0f32; 4]; 4];
    for (i, (kind, amount)) in steps.iter().enumerate() {
        params[i / 2][(i % 2) * 2] = f32::from(*kind);
        params[i / 2][(i % 2) * 2 + 1] = *amount;
    }
    (blur, Some(params))
}

/// What a node paints with to look as a `CssFilter` does.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct FilterPlan {
    /// Its content blur's deviation (`Styled::filter_blur`).
    pub(crate) blur: f32,
    /// Its drop shadow, its blur a deviation, its colour through the steps
    /// after it and faded by the filter's opacity.
    pub(crate) shadow: Option<crate::scene::DropShadow>,
    pub(crate) colors: FilterColors,
}
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum FilterColors {
    /// None to apply.
    None,
    /// `Styled::brightness`, `contrast` and `saturate`: no layer.
    Effects {
        brightness: f32,
        contrast: f32,
        saturate: f32,
    },
    /// The layer shader's uniforms (`filter_shader`): its steps.
    Chain([[f32; 4]; 4]),
}

/// A colour function as the layer shader's (kind, amount).
fn step(f: FilterFunction) -> Option<(u8, f32)> {
    Some(match f {
        FilterFunction::Brightness(a) => (1, a.max(0.)),
        FilterFunction::Contrast(a) => (2, a.max(0.)),
        FilterFunction::Grayscale(a) => (3, a.clamp(0., 1.)),
        FilterFunction::Saturate(a) => (4, a.max(0.)),
        FilterFunction::HueRotate(d) => (5, d),
        FilterFunction::Invert(a) => (6, a.clamp(0., 1.)),
        FilterFunction::Sepia(a) => (7, a.clamp(0., 1.)),
        _ => return None,
    })
}

/// The steps as brightness, then contrast, then saturate, each once at most
/// (what `Effects::color_matrix` folds into one), when nothing between them
/// leaves 0 to 1: a brightness past 1 or contrast past 1 before another.
fn effects(steps: &[(u8, f32)]) -> Option<(f32, f32, f32)> {
    let (mut b, mut c, mut s) = (1., 1., 1.);
    let mut last = 0;
    for (i, (kind, amount)) in steps.iter().enumerate() {
        if !(1..=4).contains(kind) || *kind == 3 || *kind <= last {
            return None;
        }
        let more = i + 1 < steps.len();
        match kind {
            1 if more && *amount > 1. => return None,
            2 if more && *amount > 1. => return None,
            1 => b = *amount,
            2 => c = *amount,
            _ => s = *amount,
        }
        last = *kind;
    }
    Some((b, c, s))
}

/// One step on straight sRGB, clamped to 0 to 1 as CSS's are: what the
/// layer shader does, for a drop shadow's colour and for tests.
pub(crate) fn apply((kind, a): (u8, f32), [r, g, b]: [f32; 3]) -> [f32; 3] {
    let matrix = |m: [[f32; 3]; 3]| [0, 1, 2].map(|i| m[i][0] * r + m[i][1] * g + m[i][2] * b);
    let out = match kind {
        1 => [r * a, g * a, b * a],
        2 => [r, g, b].map(|c| (c - 0.5) * a + 0.5),
        3 => {
            let i = 1. - a;
            matrix([
                [
                    0.2126 + 0.7874 * i,
                    0.7152 - 0.7152 * i,
                    0.0722 - 0.0722 * i,
                ],
                [
                    0.2126 - 0.2126 * i,
                    0.7152 + 0.2848 * i,
                    0.0722 - 0.0722 * i,
                ],
                [
                    0.2126 - 0.2126 * i,
                    0.7152 - 0.7152 * i,
                    0.0722 + 0.9278 * i,
                ],
            ])
        }
        4 => matrix([
            [0.213 + 0.787 * a, 0.715 - 0.715 * a, 0.072 - 0.072 * a],
            [0.213 - 0.213 * a, 0.715 + 0.285 * a, 0.072 - 0.072 * a],
            [0.213 - 0.213 * a, 0.715 - 0.715 * a, 0.072 + 0.928 * a],
        ]),
        5 => {
            let m = crate::scene::hue_rotate_matrix(a);
            matrix(m.map(|row| [row[0], row[1], row[2]]))
        }
        6 => [r, g, b].map(|c| a + c * (1. - 2. * a)),
        7 => {
            let m = crate::scene::sepia_matrix(a);
            matrix(m.map(|row| [row[0], row[1], row[2]]))
        }
        _ => [r, g, b],
    };
    out.map(|c| c.clamp(0., 1.))
}

/// The layer shader `Styled::css_filter` composites through: up to eight
/// steps from its uniforms, `(kind, amount)` two to a vec4 (kind 0 ends
/// them): colour steps clamped to 0 to 1 as CSS's are, and kind 8 the
/// filter's opacity. One for a thread: its pipeline is made once.
pub(crate) fn filter_shader() -> Arc<crate::decoration::FillShader> {
    thread_local! {
        static SHADER: Arc<crate::decoration::FillShader> = crate::decoration::FillShader::new(
            [STEP_WGSL, FILTER_LAYER_WGSL, STEPS_WGSL].concat(),
            None,
        );
    }
    SHADER.with(Arc::clone)
}
/// The layer shader `Styled::css_backdrop_filter` composites through: what
/// lies behind the node (`zgx_backdrop`) through `filter_shader`'s steps,
/// cut to the box's rounded corners, under the node's own paint. One for a
/// thread: its pipeline is made once.
pub(crate) fn backdrop_shader() -> Arc<crate::decoration::FillShader> {
    thread_local! {
        static SHADER: Arc<crate::decoration::FillShader> = crate::decoration::FillShader::new(
            [STEP_WGSL, BACKDROP_LAYER_WGSL, STEPS_WGSL].concat(),
            None,
        );
    }
    SHADER.with(Arc::clone)
}
/// One colour step (`filter_shader`), clamped to 0 to 1 as CSS's are.
const STEP_WGSL: &str = r#"fn zgx_filter_step(kind: f32, a: f32, c: vec3<f32>) -> vec3<f32> {
    let k = i32(kind + 0.5);
    var o = c;
    let luma = vec3(0.2126, 0.7152, 0.0722);
    let s709 = vec3(0.213, 0.715, 0.072);
    if k == 1 {
        o = c * a;
    } else if k == 2 {
        o = (c - vec3(0.5)) * a + vec3(0.5);
    } else if k == 3 {
        o = mix(c, vec3(dot(luma, c)), a);
    } else if k == 4 {
        o = mix(vec3(dot(s709, c)), c, a);
    } else if k == 5 {
        let t = radians(a);
        let cs = cos(t);
        let sn = sin(t);
        o = vec3(
            dot(vec3(0.213 + cs * 0.787 - sn * 0.213, 0.715 - cs * 0.715 - sn * 0.715, 0.072 - cs * 0.072 + sn * 0.928), c),
            dot(vec3(0.213 - cs * 0.213 + sn * 0.143, 0.715 + cs * 0.285 + sn * 0.140, 0.072 - cs * 0.072 - sn * 0.283), c),
            dot(vec3(0.213 - cs * 0.213 - sn * 0.787, 0.715 - cs * 0.715 + sn * 0.715, 0.072 + cs * 0.928 + sn * 0.072), c),
        );
    } else if k == 6 {
        o = vec3(a) + c * (1.0 - 2.0 * a);
    } else if k == 7 {
        let i = 1.0 - a;
        o = vec3(
            dot(vec3(0.393 + 0.607 * i, 0.769 - 0.769 * i, 0.189 - 0.189 * i), c),
            dot(vec3(0.349 - 0.349 * i, 0.686 + 0.314 * i, 0.168 - 0.168 * i), c),
            dot(vec3(0.272 - 0.272 * i, 0.534 - 0.534 * i, 0.131 + 0.869 * i), c),
        );
    }
    return clamp(o, vec3(0.0), vec3(1.0));
}
"#;
/// `filter_shader`'s `layer`: the layer's pixel through the steps.
const FILTER_LAYER_WGSL: &str = r#"fn layer(input: LayerInput) -> vec4<f32> {
    var c = input.color;
    for (var i = 0; i < 4; i++) {
        let p = input.params[i];
        if p.x < 0.5 {
            break;
        }
        c = zgx_filter_steps(p.xy, c);
        if p.z < 0.5 {
            break;
        }
        c = zgx_filter_steps(p.zw, c);
    }
    return c;
}
"#;
/// `backdrop_shader`'s `layer`: the backdrop through the steps, its
/// coverage of the box's rounded corners antialiased over a pixel, and the
/// layer's pixel over it (straight alpha).
const BACKDROP_LAYER_WGSL: &str = r#"fn layer(input: LayerInput) -> vec4<f32> {
    var c = zgx_backdrop(input.p);
    for (var i = 0; i < 4; i++) {
        let p = input.params[i];
        if p.x < 0.5 {
            break;
        }
        c = zgx_filter_steps(p.xy, c);
        if p.z < 0.5 {
            break;
        }
        c = zgx_filter_steps(p.zw, c);
    }
    let half = input.size * 0.5;
    let q = input.p - half;
    let r = select(select(input.radii.w, input.radii.z, q.x > 0.0), select(input.radii.x, input.radii.y, q.x > 0.0), q.y < 0.0);
    let d = abs(q) - half + vec2(r);
    let sdf = length(max(d, vec2(0.0))) + min(max(d.x, d.y), 0.0) - r;
    let under = c.a * clamp(0.5 - sdf * input.scale, 0.0, 1.0);
    let top = input.color;
    let a = top.a + under * (1.0 - top.a);
    let rgb = (top.rgb * top.a + c.rgb * under * (1.0 - top.a)) / max(a, 0.00001);
    return vec4(rgb, a);
}
"#;
/// The steps `filter_shader` and `backdrop_shader` take from their uniforms.
const STEPS_WGSL: &str = r#"fn zgx_filter_steps(step: vec2<f32>, c: vec4<f32>) -> vec4<f32> {
    if step.x > 7.5 {
        return vec4(c.rgb, c.a * step.y);
    }
    return vec4(zgx_filter_step(step.x, step.y, c.rgb), c.a);
}"#;

/// The index of the `)` closing the `(` at `open`.
fn closing(text: &str, open: usize) -> Option<usize> {
    let mut depth = 0;
    for (i, ch) in text[open..].char_indices() {
        match ch {
            '(' => depth += 1,
            ')' => {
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
/// `text` split at whitespace outside parentheses.
fn words(text: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let (mut depth, mut start) = (0, None);
    for (i, ch) in text.char_indices() {
        match ch {
            '(' => depth += 1,
            ')' => depth -= 1,
            c if c.is_whitespace() && depth == 0 => {
                if let Some(s) = start.take() {
                    out.push(&text[s..i]);
                }
                continue;
            }
            _ => {}
        }
        start.get_or_insert(i);
    }
    if let Some(s) = start {
        out.push(&text[s..]);
    }
    out
}
/// A number or a percentage, not negative; `default` for none.
fn amount(args: &str, default: f32) -> Option<f32> {
    if args.is_empty() {
        return Some(default);
    }
    let v = match args.strip_suffix('%') {
        Some(p) => p.trim().parse::<f32>().ok()? / 100.,
        None => args.parse::<f32>().ok()?,
    };
    (v.is_finite() && v >= 0.).then_some(v)
}
/// A length in points: `px`, or a bare 0.
fn length(word: &str) -> Option<f32> {
    let v = match word.strip_suffix("px") {
        Some(n) => n.parse::<f32>().ok()?,
        None if word.parse::<f32>().ok()? == 0. => 0.,
        None => return None,
    };
    v.is_finite().then_some(v)
}
/// An angle in degrees: `deg`, `rad`, `grad`, `turn`, or a bare 0.
fn degrees(word: &str) -> Option<f32> {
    let units: [(&str, f32); 4] = [
        ("deg", 1.),
        ("grad", 0.9),
        ("rad", 180. / std::f32::consts::PI),
        ("turn", 360.),
    ];
    for (unit, scale) in units {
        if let Some(n) = word.strip_suffix(unit) {
            let v = n.trim().parse::<f32>().ok()? * scale;
            return v.is_finite().then_some(v);
        }
    }
    (word.parse::<f32>().ok()? == 0.).then_some(0.)
}
fn function(
    name: &str,
    args: &str,
    color: &dyn Fn(&str) -> Option<Color>,
) -> Option<FilterFunction> {
    // Grayscale, invert, sepia and opacity take no more than all of it.
    let most = |a: f32| a.min(1.);
    Some(match name {
        "brightness" => FilterFunction::Brightness(amount(args, 1.)?),
        "contrast" => FilterFunction::Contrast(amount(args, 1.)?),
        "saturate" => FilterFunction::Saturate(amount(args, 1.)?),
        "grayscale" => FilterFunction::Grayscale(most(amount(args, 1.)?)),
        "invert" => FilterFunction::Invert(most(amount(args, 1.)?)),
        "sepia" => FilterFunction::Sepia(most(amount(args, 1.)?)),
        "opacity" => FilterFunction::Opacity(most(amount(args, 1.)?)),
        "hue-rotate" if args.is_empty() => FilterFunction::HueRotate(0.),
        "hue-rotate" => FilterFunction::HueRotate(degrees(args)?),
        "blur" if args.is_empty() => FilterFunction::Blur(0.),
        "blur" => FilterFunction::Blur(length(args).filter(|r| *r >= 0.)?),
        "drop-shadow" => {
            let words = words(args);
            let lengths: Vec<f32> = words.iter().filter_map(|w| length(w)).collect();
            let colors: Vec<&&str> = words.iter().filter(|w| length(w).is_none()).collect();
            // A colour first or last, then two lengths or three; no
            // `currentcolor`: black, as an unset `color` is.
            let ok_place = match colors.as_slice() {
                [] => true,
                [c] => words.first() == Some(c) || words.last() == Some(c),
                _ => false,
            };
            if !ok_place || !(2..=3).contains(&lengths.len()) {
                return None;
            }
            let blur = lengths.get(2).copied().unwrap_or(0.);
            if blur < 0. {
                return None;
            }
            FilterFunction::DropShadow {
                x: lengths[0],
                y: lengths[1],
                blur,
                color: match colors.first() {
                    Some(c) => color(c)?,
                    None => Color(0, 0, 0, 255),
                },
            }
        }
        _ => return None,
    })
}
/// A number as CSS writes one: no trailing zeros.
fn num(v: f32) -> String {
    let rounded = (v * 10_000.).round() / 10_000.;
    format!("{}", if rounded == 0. { 0. } else { rounded })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every function read with its units and defaults, written back as
    /// CSS, and read again the same.
    #[test]
    fn filters_read_as_css_writes_them() {
        let f = CssFilter::parse(
            "brightness(150%) contrast(.8) grayscale() saturate(2) hue-rotate(0.25turn) \
             invert(200%) sepia(1) opacity(50%) blur(2px) drop-shadow(rgba(0, 0, 0, 0.5) 2px 4px 6px)",
        )
        .unwrap();
        assert_eq!(
            &*f.functions,
            &[
                FilterFunction::Brightness(1.5),
                FilterFunction::Contrast(0.8),
                FilterFunction::Grayscale(1.),
                FilterFunction::Saturate(2.),
                FilterFunction::HueRotate(90.),
                FilterFunction::Invert(1.),
                FilterFunction::Sepia(1.),
                FilterFunction::Opacity(0.5),
                FilterFunction::Blur(2.),
                FilterFunction::DropShadow {
                    x: 2.,
                    y: 4.,
                    blur: 6.,
                    color: Color(0, 0, 0, 128),
                },
            ]
        );
        assert_eq!(
            f.css(),
            "brightness(1.5) contrast(0.8) grayscale(1) saturate(2) hue-rotate(90deg) invert(1) \
             sepia(1) opacity(0.5) blur(2px) drop-shadow(2px 4px 6px rgba(0, 0, 0, 0.502))"
        );
        assert_eq!(CssFilter::parse(&f.css()), Some(f));
        let shadow = CssFilter::parse("drop-shadow(1px 2px #fff)").unwrap();
        assert!(matches!(
            shadow.functions[0],
            FilterFunction::DropShadow {
                blur: 0.,
                color: Color(255, 255, 255, 255),
                ..
            }
        ));
        assert_eq!(CssFilter::parse("none").unwrap().css(), "none");
        for wrong in [
            "",
            "url(#f)",
            "blur(-1px)",
            "blur(2)",
            "brightness(-1)",
            "drop-shadow(2px)",
            "drop-shadow(2px 2px 2px 2px 2px)",
            "hue-rotate(90)",
            "sepia(1",
        ] {
            assert_eq!(CssFilter::parse(wrong), None, "{wrong}");
        }
    }

    /// Brightness, contrast and saturate in CSS's order, nothing between them
    /// leaving 0 to 1, are the colour effects (no layer); anything else is
    /// the layer shader's steps, its opacity last.
    #[test]
    fn filters_plan_effects_or_steps() {
        let plan = |css: &str| CssFilter::parse(css).unwrap().plan();
        assert_eq!(
            plan("brightness(0.8) contrast(0.9) saturate(2)").colors,
            FilterColors::Effects {
                brightness: 0.8,
                contrast: 0.9,
                saturate: 2.
            }
        );
        assert_eq!(
            plan("brightness(1.2)").colors,
            FilterColors::Effects {
                brightness: 1.2,
                contrast: 1.,
                saturate: 1.
            }
        );
        for chained in [
            "brightness(1.2) contrast(0.9)",
            "contrast(1.1) saturate(0.5)",
            "saturate(2) brightness(0.5)",
            "grayscale(1)",
            "brightness(0.5) opacity(0.5)",
        ] {
            assert!(
                matches!(plan(chained).colors, FilterColors::Chain(_)),
                "{chained}"
            );
        }
        let FilterColors::Chain(params) = plan("opacity(0.5) sepia(1) hue-rotate(90deg)").colors
        else {
            panic!("steps");
        };
        assert_eq!(params[0], [7., 1., 5., 90.]);
        assert_eq!(params[1], [8., 0.5, 0., 0.]);
        assert_eq!(plan("blur(3px) blur(4px)").blur, 5.);
        assert_eq!(plan("blur(0px)").colors, FilterColors::None);
    }

    /// A drop shadow's blur is its deviation, as Chrome's is; the steps
    /// after it colour it, those before it don't, and the filter's opacity
    /// fades it.
    #[test]
    fn a_drop_shadow_takes_the_steps_after_it() {
        let shadow = |css: &str| CssFilter::parse(css).unwrap().plan().shadow.unwrap();
        let before = shadow("invert(1) drop-shadow(2px 3px 8px #ff0000)");
        assert_eq!(before.blur, 8.);
        assert_eq!((before.offset.x, before.offset.y), (2., 3.));
        assert_eq!(before.color, Color(255, 0, 0, 255));
        let after = shadow("drop-shadow(2px 3px 8px #ff0000) invert(1) opacity(0.5)");
        assert_eq!(after.color, Color(0, 255, 255, 128));
    }

    /// As a backdrop filter: its blur the backdrop blur, every colour step
    /// in the shader's uniforms (brightness alone too: there's no layer to
    /// spare), its opacity last, a drop shadow nothing.
    #[test]
    fn a_backdrop_filter_plans_its_blur_and_steps() {
        let plan = |css: &str| backdrop_plan(&CssFilter::parse(css).unwrap());
        assert_eq!(plan("blur(3px)"), (3., None));
        assert_eq!(plan("drop-shadow(2px 3px 8px #ff0000)"), (0., None));
        let (blur, params) = plan("opacity(0.5) blur(2px) brightness(0.5) invert(1)");
        assert_eq!(blur, 2.);
        assert_eq!(
            params,
            Some([[1., 0.5, 6., 1.], [8., 0.5, 0., 0.], [0.; 4], [0.; 4]])
        );
        // The shader's source reads what lies behind.
        assert!(backdrop_shader().reads_backdrop());
        assert!(!filter_shader().reads_backdrop());
    }

    /// Each step clamps before the next, as CSS's do.
    #[test]
    fn steps_clamp_between() {
        let white = [1., 1., 1.];
        let sepia = apply((7, 1.), white);
        assert_eq!(sepia[0], 1.);
        let turned = apply((5, 90.), sepia);
        assert!((turned[2] * 255. - 253.).abs() < 0.6, "{turned:?}");
        assert_eq!(apply((2, 0.5), apply((1, 2.), [0.8; 3])), [0.75; 3]);
    }
}
