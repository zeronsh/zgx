//! anime.js v4 easings, ported formula for formula: power (`in(p)`,
//! `out(p)`…), Quad to Quint, Sine, Circ, Expo, Bounce, Back(overshoot),
//! Elastic(amplitude, period) in `in`, `out`, `inOut` and `outIn` forms,
//! plus `steps`, `cubicBezier`, piecewise `linear`, `irregular` and springs.
//! v3 names (`easeInOutQuad`) and snake case (`in_out_quad`) also parse,
//! and CSS's timing functions as CSS has them: `ease`, `ease-in`,
//! `ease-out`, `ease-in-out`, `step-start`, `step-end`, `steps(n, jump-*)`
//! and `linear()` stops at two positions.
use std::{f64::consts::PI, rc::Rc};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Mode {
    In,
    Out,
    InOut,
    OutIn,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Base {
    Power(f64),
    Sine,
    Circ,
    Expo,
    Bounce,
    Back(f64),
    /// Amplitude and period, clamped as anime.js does.
    Elastic(f64, f64),
}
impl Base {
    fn ease_in(self, t: f64) -> f64 {
        match self {
            Base::Power(p) => t.powf(p),
            Base::Sine => 1. - (t * PI / 2.).cos(),
            Base::Circ => 1. - (1. - t * t).max(0.).sqrt(),
            Base::Expo => {
                if t == 0. {
                    0.
                } else {
                    2f64.powf(10. * t - 10.)
                }
            }
            Base::Bounce => {
                let mut b = 4.;
                let mut pow2;
                loop {
                    b -= 1.;
                    pow2 = 2f64.powf(b);
                    if t >= (pow2 - 1.) / 11. || b <= -10. {
                        break;
                    }
                }
                1. / 4f64.powf(3. - b) - 7.5625 * ((pow2 * 3. - 2.) / 22. - t).powi(2)
            }
            Base::Back(overshoot) => (overshoot + 1.) * t * t * t - overshoot * t * t,
            Base::Elastic(amplitude, period) => {
                if t == 0. || t == 1. {
                    return t;
                }
                let a = amplitude.clamp(1., 10.);
                let p = period.clamp(1e-9, 2.);
                let s = (p / (2. * PI)) * (1. / a).asin();
                let e = 2. * PI / p;
                -a * 2f64.powf(-10. * (1. - t)) * (((1. - t) - s) * e).sin()
            }
        }
    }
    fn apply(self, mode: Mode, t: f64) -> f64 {
        match mode {
            Mode::In => self.ease_in(t),
            Mode::Out => 1. - self.ease_in(1. - t),
            Mode::InOut if t < 0.5 => self.ease_in(t * 2.) / 2.,
            Mode::InOut => 1. - self.ease_in(t * -2. + 2.) / 2.,
            Mode::OutIn if t < 0.5 => (1. - self.ease_in(1. - t * 2.)) / 2.,
            Mode::OutIn => (self.ease_in(t * 2. - 1.) + 1.) / 2.,
        }
    }
}

/// A damped spring, solved in closed form (anime.js `createSpring`). Its
/// settling time becomes the duration of tweens using it.
#[derive(Debug)]
pub struct Spring {
    zeta: f64,
    w0: f64,
    wd: f64,
    b: f64,
    /// Seconds until it settles.
    pub settle: f64,
    /// The last time it was solved at (its bits) and the value then. The
    /// tracks of one tween share its spring and its timing: a list's rows
    /// moving together ask for the same time in turn, a thousand of them a
    /// frame.
    last: std::cell::Cell<Option<(u64, f64)>>,
}
impl PartialEq for Spring {
    fn eq(&self, other: &Self) -> bool {
        (self.zeta, self.w0, self.wd, self.b, self.settle)
            == (other.zeta, other.w0, other.wd, other.b, other.settle)
    }
}
impl Spring {
    pub fn new(mass: f64, stiffness: f64, damping: f64, velocity: f64) -> Self {
        let mass = mass.clamp(1e-3, 1e4);
        let stiffness = stiffness.clamp(1e-3, 1e5);
        let damping = damping.clamp(1e-3, 1e4);
        let w0 = (stiffness / mass).sqrt();
        let zeta = damping / (2. * (stiffness * mass).sqrt());
        let wd = if zeta < 1. {
            w0 * (1. - zeta * zeta).sqrt()
        } else {
            0.
        };
        let b = if zeta < 1. {
            (zeta * w0 - velocity) / wd
        } else {
            -velocity + w0
        };
        let mut spring = Self {
            zeta,
            w0,
            wd,
            b,
            settle: 0.,
            last: std::cell::Cell::new(None),
        };
        // Settled once it stays within a thousandth of rest for a sixth of a
        // second, sampled at 120 Hz (the fastest displays animate at).
        let (step, hold) = (1. / 120., 20);
        let (mut time, mut still) = (0., 0);
        while still < hold && time < 60. {
            time += step;
            if (1. - spring.solve(time)).abs() < 1e-3 {
                still += 1;
            } else {
                still = 0;
            }
        }
        spring.settle = (time - step * hold as f64).max(step);
        spring
    }
    /// From perceived `bounce` (-1..1, 0 = critically damped) and duration
    /// in seconds, as anime.js `spring()` and SwiftUI define it.
    pub fn perceptual(bounce: f64, duration: f64) -> Self {
        let [mass, stiffness, damping, velocity] = Self::perceived(bounce, duration);
        Self::new(mass, stiffness, damping, velocity)
    }
    /// The mass, stiffness, damping and velocity of [`Spring::perceptual`]'s.
    pub fn perceived(bounce: f64, duration: f64) -> [f64; 4] {
        let duration = duration.max(1e-3);
        let stiffness = (2. * PI / duration).powi(2);
        let ratio = (1. - bounce.clamp(-1., 0.99)).max(0.01);
        [1., stiffness, 2. * ratio * stiffness.sqrt(), 0.]
    }
    /// `solve`, remembering the last answer.
    fn at(&self, time: f64) -> f64 {
        if let Some((bits, value)) = self.last.get()
            && bits == time.to_bits()
        {
            return value;
        }
        let value = self.solve(time);
        self.last.set(Some((time.to_bits(), value)));
        value
    }
    fn solve(&self, time: f64) -> f64 {
        let t = if self.zeta < 1. {
            (-time * self.zeta * self.w0).exp()
                * ((self.wd * time).cos() + self.b * (self.wd * time).sin())
        } else {
            (1. + self.b * time) * (-time * self.w0).exp()
        };
        1. - t
    }
}

/// Where `steps` jumps: CSS's `jump-start`, `jump-end`, `jump-none` and
/// `jump-both`, and anime.js's `fromStart` (each step's value from its
/// start, by ceiling: none at 0, unlike CSS's `jump-start`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Jump {
    Start,
    End,
    None,
    Both,
    Ceil,
}

/// A function an ease (or a stagger) may hold: a script's or an app's, its
/// host's to call. [`Ease::at_plain`] calls it with no host.
pub trait Func: PartialEq {
    /// Its value at `t`, called with no host (a script's then gives `t`).
    fn plain(&self, t: f64) -> f64;
}
/// No function: eases that hold none (Rust's own).
#[derive(Clone, Debug, PartialEq)]
pub enum NoFunc {}
impl Func for NoFunc {
    fn plain(&self, _: f64) -> f64 {
        match *self {}
    }
}

#[derive(Clone, Debug)]
pub enum Ease<F = NoFunc> {
    Linear,
    Curve(Mode, Base),
    Steps {
        count: f64,
        jump: Jump,
    },
    Bezier([f64; 4]),
    /// Points (t, value) in increasing t.
    Piecewise(Rc<[(f64, f64)]>),
    Spring(Rc<Spring>),
    /// A script's or an app's function: called every frame, so it costs a
    /// call into its host.
    Script(F),
    /// Played backwards: a reversed or alternating iteration.
    Mirror(Rc<Ease<F>>),
}
impl<F: PartialEq> PartialEq for Ease<F> {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Ease::Linear, Ease::Linear) => true,
            (Ease::Curve(a, b), Ease::Curve(c, d)) => a == c && b == d,
            (Ease::Steps { count: a, jump: b }, Ease::Steps { count: c, jump: d }) => {
                a == c && b == d
            }
            (Ease::Bezier(a), Ease::Bezier(b)) => a == b,
            (Ease::Piecewise(a), Ease::Piecewise(b)) => a == b,
            (Ease::Spring(a), Ease::Spring(b)) => Rc::ptr_eq(a, b),
            (Ease::Script(a), Ease::Script(b)) => a == b,
            (Ease::Mirror(a), Ease::Mirror(b)) => a == b,
            _ => false,
        }
    }
}
impl<F> Ease<F> {
    /// anime.js v4's default: `out(2)`.
    pub const DEFAULT: Ease<F> = Ease::Curve(Mode::Out, Base::Power(2.));

    /// Its value at `t` with no host: a function's ease is called as
    /// [`Func::plain`] (a script's gives `t`).
    #[inline]
    pub fn at_plain(&self, t: f64) -> f64
    where
        F: Func,
    {
        self.eval(t, &|f: &F, t| f.plain(t))
    }
    /// Its value at `t`, a function's ease as linear: it calls no host, so
    /// hosts without a script VM (zgx-c) link none.
    #[inline]
    pub fn at_native(&self, t: f64) -> f64 {
        self.eval(t, &|_: &F, t| t)
    }
    /// The one match both take: `script` runs a function's ease. Generic,
    /// not `&dyn Fn`: it recurses (`Mirror`), so it is not inlined, and each
    /// caller's copy calls its `script` inline.
    pub fn eval<C: Fn(&F, f64) -> f64>(&self, t: f64, script: &C) -> f64 {
        match self {
            Ease::Linear => t,
            Ease::Curve(mode, base) => base.apply(*mode, t),
            Ease::Steps { count, jump } => {
                let scaled = t.clamp(0., 1.) * count;
                if *jump == Jump::Ceil {
                    return scaled.ceil() / count;
                }
                // CSS's step function: its jumps, the step reached (one on
                // at the start where it jumps there), at most the last.
                let jumps = match jump {
                    Jump::None => count - 1.,
                    Jump::Both => count + 1.,
                    _ => *count,
                }
                .max(1.);
                let step = scaled.floor() + f64::from(matches!(jump, Jump::Start | Jump::Both));
                step.min(jumps) / jumps
            }
            Ease::Bezier([x1, y1, x2, y2]) => {
                if t == 0. || t == 1. {
                    return t;
                }
                bezier(solve_bezier_x(t, *x1, *x2), *y1, *y2)
            }
            Ease::Piecewise(points) => {
                let i = points.partition_point(|(x, _)| *x <= t);
                match (points.get(i.wrapping_sub(1)), points.get(i)) {
                    (Some(a), Some(b)) if b.0 > a.0 => a.1 + (b.1 - a.1) * (t - a.0) / (b.0 - a.0),
                    (Some(a), _) => a.1,
                    (None, Some(b)) => b.1,
                    (None, None) => t,
                }
            }
            Ease::Spring(spring) => {
                if t >= 1. {
                    1.
                } else {
                    spring.at(t * spring.settle)
                }
            }
            Ease::Script(f) => script(f, t),
            Ease::Mirror(inner) => 1. - inner.eval(1. - t, script),
        }
    }
    /// The duration a spring sets for tweens that do not give their own.
    pub fn spring_duration_ms(&self) -> Option<f64> {
        match self {
            Ease::Spring(spring) => Some(spring.settle * 1000.),
            _ => None,
        }
    }

    /// Parses an ease name with optional arguments: `outQuad`, `out(3)`,
    /// `inOutBack(1.2)`, `outElastic(1, .4)`, `steps(5)`,
    /// `cubicBezier(.2, 0, 0, 1)`, `linear(0, .5 30%, 1)`, `irregular(10, 1)`.
    pub fn parse(text: &str) -> Result<Ease<F>, String> {
        let text = text.trim();
        // CSS's keywords, as CSS has them (anime.js's `inOut` and v3's
        // `easeInOut` stay its powers).
        let css = |[x1, y1, x2, y2]: [f64; 4]| Ok(Ease::Bezier([x1, y1, x2, y2]));
        match text.to_ascii_lowercase().as_str() {
            "ease" => return css([0.25, 0.1, 0.25, 1.]),
            "ease-in" => return css([0.42, 0., 1., 1.]),
            "ease-out" => return css([0., 0., 0.58, 1.]),
            "ease-in-out" => return css([0.42, 0., 0.58, 1.]),
            "step-start" | "step-end" => {
                return Ok(Ease::Steps {
                    count: 1.,
                    jump: if text.eq_ignore_ascii_case("step-start") {
                        Jump::Start
                    } else {
                        Jump::End
                    },
                });
            }
            _ => {}
        }
        let (name, args) = match text.find('(') {
            Some(open) => {
                let close = text
                    .rfind(')')
                    .ok_or_else(|| format!("unclosed ease `{text}`"))?;
                (&text[..open], Some(&text[open + 1..close]))
            }
            None => (text, None),
        };
        let numbers = |args: Option<&str>| -> Result<Vec<f64>, String> {
            args.map_or(Ok(Vec::new()), |a| {
                a.split(',')
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(|s| {
                        s.parse::<f64>()
                            .map_err(|_| format!("bad ease argument `{s}` in `{text}`"))
                    })
                    .collect()
            })
        };
        let lower: String = name
            .chars()
            .filter(|c| *c != '_' && *c != '-')
            .collect::<String>()
            .to_ascii_lowercase();
        // v3 spelled every ease with an `ease` prefix.
        let lower = lower
            .strip_prefix("ease")
            .filter(|rest| !rest.is_empty())
            .unwrap_or(&lower)
            .to_owned();
        match lower.as_str() {
            "linear" if args.is_some_and(|a| !a.trim().is_empty()) => {
                return piecewise(args.unwrap());
            }
            "linear" | "none" => return Ok(Ease::Linear),
            "steps" => {
                let mut parts = args.unwrap_or("").split(',').map(str::trim);
                let count: f64 = parts
                    .next()
                    .filter(|s| !s.is_empty())
                    .map_or(Ok(10.), |s| s.parse())
                    .map_err(|_| format!("bad steps in `{text}`"))?;
                let jump = match parts.next().unwrap_or("") {
                    "true" => Jump::Ceil,
                    "start" | "jump-start" => Jump::Start,
                    "" | "false" | "end" | "jump-end" => Jump::End,
                    "jump-none" => Jump::None,
                    "jump-both" => Jump::Both,
                    other => return Err(format!("bad steps position `{other}` in `{text}`")),
                };
                return Ok(Ease::Steps {
                    count: count.max(1.),
                    jump,
                });
            }
            "cubicbezier" => {
                let n = numbers(args)?;
                let [x1, y1, x2, y2] = <[f64; 4]>::try_from(n.as_slice())
                    .map_err(|_| format!("cubicBezier takes four numbers: `{text}`"))?;
                if x1 == y1 && x2 == y2 {
                    return Ok(Ease::Linear);
                }
                return Ok(Ease::Bezier([x1.clamp(0., 1.), y1, x2.clamp(0., 1.), y2]));
            }
            "irregular" => {
                let n = numbers(args)?;
                return Ok(irregular(
                    n.first().copied().unwrap_or(10.),
                    n.get(1).copied().unwrap_or(1.),
                ));
            }
            "spring" => {
                let n = numbers(args)?;
                return Ok(Ease::Spring(Rc::new(Spring::new(
                    n.first().copied().unwrap_or(1.),
                    n.get(1).copied().unwrap_or(100.),
                    n.get(2).copied().unwrap_or(10.),
                    n.get(3).copied().unwrap_or(0.),
                ))));
            }
            _ => {}
        }
        let (mode, rest) = [
            ("inout", Mode::InOut),
            ("outin", Mode::OutIn),
            ("in", Mode::In),
            ("out", Mode::Out),
        ]
        .into_iter()
        .find_map(|(prefix, mode)| lower.strip_prefix(prefix).map(|rest| (mode, rest)))
        .ok_or_else(|| format!("unknown ease `{text}`"))?;
        let n = numbers(args)?;
        let base = match rest {
            "" => Base::Power(n.first().copied().unwrap_or(1.68)),
            "quad" => Base::Power(2.),
            "cubic" => Base::Power(3.),
            "quart" => Base::Power(4.),
            "quint" => Base::Power(5.),
            "sine" => Base::Sine,
            "circ" => Base::Circ,
            "expo" => Base::Expo,
            "bounce" => Base::Bounce,
            "back" => Base::Back(n.first().copied().unwrap_or(1.70158)),
            "elastic" => Base::Elastic(
                n.first().copied().unwrap_or(1.),
                n.get(1).copied().unwrap_or(0.3),
            ),
            _ => return Err(format!("unknown ease `{text}`")),
        };
        Ok(Ease::Curve(mode, base))
    }
}

fn bezier(t: f64, a1: f64, a2: f64) -> f64 {
    (((1. - 3. * a2 + 3. * a1) * t + (3. * a2 - 6. * a1)) * t + 3. * a1) * t
}
/// Binary subdivision, as anime.js solves it.
fn solve_bezier_x(x: f64, x1: f64, x2: f64) -> f64 {
    let (mut a, mut b, mut t) = (0., 1., 0.5);
    for _ in 0..100 {
        t = a + (b - a) / 2.;
        let current = bezier(t, x1, x2) - x;
        if current.abs() <= 1e-7 {
            break;
        }
        if current > 0. {
            b = t;
        } else {
            a = t;
        }
    }
    t
}

/// CSS `linear()`: values with up to two percentage positions each (a
/// value held between two); as CSS resolves them, the first unplaced at 0
/// and the last at 1 (or the furthest before it), each before the
/// furthest so far moved to it, and the unplaced spread evenly between
/// placed ones.
fn piecewise<F>(args: &str) -> Result<Ease<F>, String> {
    let mut points: Vec<(Option<f64>, f64)> = Vec::new();
    for part in args.split(',').map(str::trim).filter(|s| !s.is_empty()) {
        let mut words = part.split_whitespace();
        let value: f64 = words
            .next()
            .unwrap_or("")
            .parse()
            .map_err(|_| format!("bad linear() value `{part}`"))?;
        let position = |word: &str| {
            word.trim_end_matches('%')
                .parse::<f64>()
                .map(|p| p / 100.)
                .map_err(|_| format!("bad linear() stop `{part}`"))
        };
        match (words.next(), words.next(), words.next()) {
            (None, ..) => points.push((None, value)),
            (Some(at), None, _) => points.push((Some(position(at)?), value)),
            (Some(from), Some(to), None) => {
                points.push((Some(position(from)?), value));
                points.push((Some(position(to)?), value));
            }
            _ => return Err(format!("bad linear() stop `{part}`")),
        }
    }
    if points.len() < 2 {
        return Ok(Ease::Linear);
    }
    points[0].0.get_or_insert(0.);
    let mut furthest = f64::NEG_INFINITY;
    for point in &mut points {
        if let Some(at) = &mut point.0 {
            *at = at.max(furthest);
            furthest = *at;
        }
    }
    let last = points.len() - 1;
    points[last].0.get_or_insert(furthest.max(1.));
    let mut i = 0;
    while i < points.len() {
        if points[i].0.is_some() {
            i += 1;
            continue;
        }
        let start = i - 1;
        let end = (i..points.len()).find(|&j| points[j].0.is_some()).unwrap();
        let (a, b) = (points[start].0.unwrap(), points[end].0.unwrap());
        for (k, j) in (i..end).enumerate() {
            points[j].0 = Some(a + (b - a) * (k + 1) as f64 / (end - start) as f64);
        }
        i = end;
    }
    let resolved: Vec<(f64, f64)> = points.into_iter().map(|(p, v)| (p.unwrap(), v)).collect();
    Ok(Ease::Piecewise(resolved.into()))
}

/// anime.js `irregular(length, randomness)`: a random walk between 0 and 1,
/// fixed per call. Seeded from the arguments so a script reload repeats it.
fn irregular<F>(length: f64, randomness: f64) -> Ease<F> {
    let n = length.clamp(1., 1000.) as usize;
    let mut seed = (length.to_bits() ^ randomness.to_bits().rotate_left(17)) | 1;
    let mut random = || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        (seed >> 11) as f64 / (1u64 << 53) as f64
    };
    let mut points = vec![(0., 0.)];
    for i in 1..n {
        let base = i as f64 / n as f64;
        let value = base + (random() - 0.5) * randomness / n as f64 * 2.;
        points.push((base, value.clamp(0., 1.)));
    }
    points.push((1., 1.));
    Ease::Piecewise(points.into())
}

#[cfg(test)]
mod tests {
    use super::*;
    type Ease = super::Ease;
    fn at(name: &str, t: f64) -> f64 {
        Ease::parse(name).unwrap().at_native(t)
    }
    #[test]
    fn matches_anime_js_v4_formulas() {
        let close = |a: f64, b: f64| assert!((a - b).abs() < 1e-6, "{a} != {b}");
        close(at("linear", 0.3), 0.3);
        close(at("outQuad", 0.5), 0.75);
        close(at("inQuad", 0.5), 0.25);
        close(at("inOutCubic", 0.25), 0.0625);
        close(at("in", 0.5), 0.5f64.powf(1.68));
        close(at("out(3)", 0.5), 0.875);
        close(at("inOutQuad", 0.75), 0.875);
        close(at("outInQuad", 0.25), 0.375);
        close(at("inSine", 1.), 1.);
        close(at("inExpo", 0.), 0.);
        close(at("outBounce", 1.), 1.);
        close(at("outBounce", 0.5), 0.765625);
        close(at("inBounce", 0.5), 0.234375);
        close(at("outElastic", 0.), 0.);
        close(at("outElastic", 1.), 1.);
        close(at("inBack", 0.5), (1.70158 + 1.) * 0.125 - 1.70158 * 0.25);
        close(at("steps(4)", 0.3), 0.25);
        close(at("steps(4, true)", 0.3), 0.5);
        close(at("cubicBezier(0, 0, 1, 1)", 0.37), 0.37);
        close(at("cubicBezier(.25, .1, .25, 1)", 0.5), 0.8024033877399112);
        close(at("linear(0, 0.25 50%, 1)", 0.25), 0.125);
        close(at("linear(0, 0.25 50%, 1)", 0.75), 0.625);
        // v3 and snake-case spellings.
        close(at("easeInOutQuad", 0.75), 0.875);
        close(at("in_out_quad", 0.75), 0.875);
    }
    /// CSS's timing functions as Chrome plays them: a 1000 ms animation of
    /// each, sampled every 25 ms (Chrome 157, a paused Web Animation seeked
    /// to each time: scripts/parity/timing.html).
    #[test]
    fn css_timing_functions_are_chromes() {
        #[rustfmt::skip]
        let chrome: &[(&str, &[f64])] = &[
            ("ease", &[0., 0.0131215, 0.0329515, 0.0600786, 0.0947963, 0.136888, 0.185457, 0.238918, 0.295244, 0.352362, 0.408511, 0.46242, 0.513315, 0.560811, 0.604795, 0.645321, 0.682541, 0.716647, 0.747853, 0.776371, 0.802403, 0.826139, 0.847752, 0.867401, 0.885229, 0.901368, 0.915934, 0.929034, 0.940765, 0.951213, 0.960459, 0.968574, 0.975625, 0.981672, 0.98677, 0.990969, 0.994316, 0.996855, 0.998625, 0.999661, 1.]),
            ("ease-in", &[0., 0.0011487, 0.0044746, 0.0098148, 0.0170266, 0.0259846, 0.0365775, 0.0487061, 0.062282, 0.0772254, 0.0934647, 0.110935, 0.129577, 0.149337, 0.170167, 0.192022, 0.214861, 0.238647, 0.263345, 0.288925, 0.315357, 0.342615, 0.370676, 0.399517, 0.42912, 0.459465, 0.490538, 0.522325, 0.554814, 0.587995, 0.621862, 0.656409, 0.691634, 0.727539, 0.764131, 0.80142, 0.839428, 0.878188, 0.917758, 0.958248, 1.]),
            ("ease-out", &[0., 0.0417516, 0.0822422, 0.121812, 0.160572, 0.19858, 0.235869, 0.272461, 0.308366, 0.343591, 0.378138, 0.412005, 0.445186, 0.477675, 0.509462, 0.540535, 0.57088, 0.600483, 0.629324, 0.657385, 0.684643, 0.711075, 0.736655, 0.761353, 0.785139, 0.807978, 0.829833, 0.850663, 0.870423, 0.889065, 0.906535, 0.922775, 0.937718, 0.951294, 0.963423, 0.974015, 0.982973, 0.990185, 0.995525, 0.998851, 1.]),
            ("ease-in-out", &[0., 0.0011943, 0.0048297, 0.0109822, 0.0197225, 0.031114, 0.0452103, 0.0620512, 0.0816599, 0.104038, 0.129162, 0.156978, 0.187396, 0.220289, 0.255485, 0.292771, 0.331884, 0.372521, 0.41434, 0.456965, 0.5, 0.543035, 0.58566, 0.627479, 0.668116, 0.707229, 0.744515, 0.779711, 0.812604, 0.843022, 0.870838, 0.895962, 0.91834, 0.937949, 0.95479, 0.968886, 0.980278, 0.989018, 0.99517, 0.998806, 1.]),
            ("cubic-bezier(0.34, 1.56, 0.64, 1)", &[0., 0.111229, 0.215562, 0.313093, 0.403933, 0.488204, 0.566043, 0.6376, 0.70304, 0.76254, 0.816289, 0.864492, 0.907361, 0.945124, 0.978017, 1.00628, 1.03018, 1.04997, 1.06592, 1.0783, 1.0874, 1.09349, 1.09686, 1.0978, 1.09657, 1.09348, 1.0888, 1.08281, 1.07578, 1.06797, 1.05965, 1.05107, 1.04247, 1.03411, 1.0262, 1.01896, 1.01262, 1.00736, 1.00338, 1.00087, 1.]),
            ("cubic-bezier(0.2, 0., 0., 1)", &[0., 0.0060399, 0.0285326, 0.0764121, 0.15625, 0.255551, 0.350586, 0.431839, 0.5, 0.5577, 0.60722, 0.650262, 0.688067, 0.721553, 0.751414, 0.778185, 0.802284, 0.824048, 0.84375, 0.861616, 0.877834, 0.892562, 0.905936, 0.918072, 0.929072, 0.939023, 0.948004, 0.956082, 0.963318, 0.969768, 0.97548, 0.980498, 0.984862, 0.988609, 0.99177, 0.994378, 0.996459, 0.998039, 0.999142, 0.999789, 1.]),
            ("steps(4)", &[0., 0., 0., 0., 0., 0., 0., 0., 0., 0., 0.25, 0.25, 0.25, 0.25, 0.25, 0.25, 0.25, 0.25, 0.25, 0.25, 0.5, 0.5, 0.5, 0.5, 0.5, 0.5, 0.5, 0.5, 0.5, 0.5, 0.75, 0.75, 0.75, 0.75, 0.75, 0.75, 0.75, 0.75, 0.75, 0.75, 1.]),
            ("steps(4., jump-start)", &[0.25, 0.25, 0.25, 0.25, 0.25, 0.25, 0.25, 0.25, 0.25, 0.25, 0.5, 0.5, 0.5, 0.5, 0.5, 0.5, 0.5, 0.5, 0.5, 0.5, 0.75, 0.75, 0.75, 0.75, 0.75, 0.75, 0.75, 0.75, 0.75, 0.75, 1., 1., 1., 1., 1., 1., 1., 1., 1., 1., 1.]),
            ("steps(4., jump-none)", &[0., 0., 0., 0., 0., 0., 0., 0., 0., 0., 0.333333, 0.333333, 0.333333, 0.333333, 0.333333, 0.333333, 0.333333, 0.333333, 0.333333, 0.333333, 0.666667, 0.666667, 0.666667, 0.666667, 0.666667, 0.666667, 0.666667, 0.666667, 0.666667, 0.666667, 1., 1., 1., 1., 1., 1., 1., 1., 1., 1., 1.]),
            ("steps(4., jump-both)", &[0.2, 0.2, 0.2, 0.2, 0.2, 0.2, 0.2, 0.2, 0.2, 0.2, 0.4, 0.4, 0.4, 0.4, 0.4, 0.4, 0.4, 0.4, 0.4, 0.4, 0.6, 0.6, 0.6, 0.6, 0.6, 0.6, 0.6, 0.6, 0.6, 0.6, 0.8, 0.8, 0.8, 0.8, 0.8, 0.8, 0.8, 0.8, 0.8, 0.8, 1.]),
            ("step-start", &[1., 1., 1., 1., 1., 1., 1., 1., 1., 1., 1., 1., 1., 1., 1., 1., 1., 1., 1., 1., 1., 1., 1., 1., 1., 1., 1., 1., 1., 1., 1., 1., 1., 1., 1., 1., 1., 1., 1., 1., 1.]),
            ("step-end", &[0., 0., 0., 0., 0., 0., 0., 0., 0., 0., 0., 0., 0., 0., 0., 0., 0., 0., 0., 0., 0., 0., 0., 0., 0., 0., 0., 0., 0., 0., 0., 0., 0., 0., 0., 0., 0., 0., 0., 0., 1.]),
            ("linear(0., 0.25, 1)", &[0., 0.0125, 0.025, 0.0375, 0.05, 0.0625, 0.075, 0.0875, 0.1, 0.1125, 0.125, 0.1375, 0.15, 0.1625, 0.175, 0.1875, 0.2, 0.2125, 0.225, 0.2375, 0.25, 0.2875, 0.325, 0.3625, 0.4, 0.4375, 0.475, 0.5125, 0.55, 0.5875, 0.625, 0.6625, 0.7, 0.7375, 0.775, 0.8125, 0.85, 0.8875, 0.925, 0.9625, 1.]),
            ("linear(0., 0.6 20% 40%, 1)", &[0., 0.075, 0.15, 0.225, 0.3, 0.375, 0.45, 0.525, 0.6, 0.6, 0.6, 0.6, 0.6, 0.6, 0.6, 0.6, 0.6, 0.616667, 0.633333, 0.65, 0.666667, 0.683333, 0.7, 0.716667, 0.733333, 0.75, 0.766667, 0.783333, 0.8, 0.816667, 0.833333, 0.85, 0.866667, 0.883333, 0.9, 0.916667, 0.933333, 0.95, 0.966667, 0.983333, 1.]),
            ("linear(0., 0.009, 0.035 2.1%, 0.141, 0.281 6.7%, 0.723 12.9%, 0.938 16.7%, 1.017, 1.077, 1.121, 1.149 24.3%, 1.159, 1.163, 1.161, 1.154 29.9%, 1.129 32.8%, 1.051 39.6%, 1.017 43.1%, 0.991, 0.977 51%, 0.974 53.8%, 0.975 57.1%, 0.997 69.8%, 1.003 76.9%, 1.004 83.8%, 1)", &[0., 0.0534348, 0.177522, 0.338032, 0.516258, 0.694484, 0.841816, 0.971263, 1.06121, 1.12247, 1.154, 1.16243, 1.15314, 1.13159, 1.10376, 1.07509, 1.04711, 1.02283, 1.00449, 0.989405, 0.980544, 0.975393, 0.974364, 0.975693, 0.980024, 0.984354, 0.988685, 0.993016, 0.997169, 0.999282, 1.00139, 1.00309, 1.00345, 1.00381, 1.0037, 1.00309, 1.00247, 1.00185, 1.00123, 1.00062, 1.]),
        ];
        for (name, samples) in chrome {
            let ease = Ease::parse(name).unwrap();
            for (i, want) in samples.iter().enumerate() {
                let got = ease.at_native(i as f64 / 40.);
                assert!(
                    (got - want).abs() < 2e-5,
                    "{name} at {}: {got} != Chrome's {want}",
                    i as f64 / 40.
                );
            }
        }
    }
    /// Its last answer, kept for tracks asking for the same time in turn,
    /// is the one solving it again gives, bit for bit.
    #[test]
    fn a_spring_answers_a_time_asked_again_as_solved() {
        let spring = Spring::perceptual(0.1, 0.4);
        for time in [0.1, 0.1, 0.2, 0.1, -0., 0., f64::NAN, f64::NAN, 0.35, 0.35] {
            let (kept, solved) = (spring.at(time), spring.solve(time));
            assert_eq!(kept.to_bits(), solved.to_bits(), "{time}");
        }
    }
    #[test]
    fn springs_settle_and_end_at_one() {
        let spring = Spring::new(1., 100., 10., 0.);
        assert!(
            spring.settle > 0.3 && spring.settle < 3.,
            "{}",
            spring.settle
        );
        let ease = Ease::Spring(Rc::new(spring));
        assert_eq!(ease.at_native(1.), 1.);
        assert!(ease.at_native(0.2) > 0.5);
        let bouncy = Spring::perceptual(0.5, 0.5);
        let max = (0..100)
            .map(|i| Ease::Spring(Rc::new(Spring::perceptual(0.5, 0.5))).at_native(i as f64 / 100.))
            .fold(0., f64::max);
        assert!(max > 1.05, "a bouncy spring overshoots: {max}");
        assert!(bouncy.settle > 0.4);
    }
}
