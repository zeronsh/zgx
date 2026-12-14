//! Numbers worked out in Rust from states, for a style to follow with no
//! script running as they change: arithmetic on `ui.map` values and on what
//! it gives (`f:map(…) * 2 + b`, a state on either side), and the curves
//! `@video` gives its frames (`f:map`, `f:spring`). (Not on a state alone:
//! its type's metatable is made in every VM, and each metamethod costs that.) Each is a `ui.map` value (`MapUd`), read where a
//! style reads one ([`crate::node::MapSpec`]).
//!
//! Each works out what the script it stands for would, operation for
//! operation in doubles as Luau runs it (its `^ 3` a product, others `pow`),
//! for a video's frames to be the same to the bit either way.
use crate::{
    node::{MapSpec, MapUd},
    value::Value,
};
use mlua::{Lua, Table};
use std::rc::Rc;
use zgx::reactive::Signal;

/// A number a native value is made of.
pub(crate) enum Operand {
    Num(f64),
    State(Signal<Value>),
    Map(Rc<MapSpec>),
}
impl Operand {
    /// Its value now, followed by the reading effect: a state's number (NaN
    /// if it holds none).
    fn get(&self) -> f64 {
        match self {
            Operand::Num(n) => *n,
            Operand::State(state) => state.with(|v| v.as_f64()).unwrap_or(f64::NAN),
            Operand::Map(spec) => spec.value_f64(),
        }
    }
    /// `value` as an operand: a number, a state or a native value.
    fn of(value: &mlua::Value) -> Option<Operand> {
        match value {
            mlua::Value::Integer(n) => Some(Operand::Num(*n as f64)),
            mlua::Value::Number(n) => Some(Operand::Num(*n)),
            mlua::Value::UserData(ud) if ud.is::<MapUd>() => {
                Some(Operand::Map(ud.borrow::<MapUd>().ok()?.0.clone()))
            }
            other => crate::node::state_of(other).map(Operand::State),
        }
    }
}

#[derive(Clone, Copy)]
pub(crate) enum Op {
    Add,
    Sub,
    Mul,
    Div,
}

/// A number made in Rust from states.
pub(crate) enum Expr {
    Op(Op, Operand, Operand),
    Neg(Operand),
    /// A state's number, as one of these (`ui._number`).
    Read(Operand),
    Interpolate(Box<Interpolate>),
    Spring(Box<Spring>),
}
impl Expr {
    pub(crate) fn value(&self) -> f64 {
        match self {
            Expr::Op(op, a, b) => {
                let (a, b) = (a.get(), b.get());
                match op {
                    Op::Add => a + b,
                    Op::Sub => a - b,
                    Op::Mul => a * b,
                    Op::Div => a / b,
                }
            }
            Expr::Neg(a) => -a.get(),
            Expr::Read(a) => a.get(),
            Expr::Interpolate(i) => i.value(),
            Expr::Spring(s) => s.value(),
        }
    }
}

/// `a op b` (`-a`, `b` nil), where either is a native value and the other
/// a number, state or native value: a native value. The metamethods of
/// `ui.map` values.
pub(crate) fn arithmetic(
    lua: &Lua,
    op: Option<Op>,
    a: mlua::Value,
    b: mlua::Value,
) -> mlua::Result<mlua::AnyUserData> {
    let operand = |value: &mlua::Value| {
        Operand::of(value).ok_or_else(|| {
            mlua::Error::runtime(format!(
                "arithmetic on a ui.map value takes numbers, states and ui.map values, not {}",
                value.type_name()
            ))
        })
    };
    let expr = match op {
        Some(op) => Expr::Op(op, operand(&a)?, operand(&b)?),
        None => Expr::Neg(operand(&a)?),
    };
    lua.create_userdata(MapUd(Rc::new(MapSpec::Expr(expr))))
}

/// `+`, `-`, `*`, `/` and unary `-` on a native value: a native value.
pub(crate) fn add_arithmetic<T, M: mlua::UserDataMethods<T>>(methods: &mut M) {
    use mlua::MetaMethod;
    for (method, op) in [
        (MetaMethod::Add, Op::Add),
        (MetaMethod::Sub, Op::Sub),
        (MetaMethod::Mul, Op::Mul),
        (MetaMethod::Div, Op::Div),
    ] {
        methods.add_meta_function(method, move |lua, (a, b): (mlua::Value, mlua::Value)| {
            arithmetic(lua, Some(op), a, b)
        });
    }
    methods.add_meta_function(MetaMethod::Unm, |lua, a: mlua::Value| {
        arithmetic(lua, None, a, mlua::Value::Nil)
    });
}

/// The easings of `@video` (`video.eases`), as it writes them.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Ease {
    Linear,
    In(Base),
    Out(Base),
    InOut(Base),
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Base {
    Quad,
    Cubic,
    Quart,
    Quint,
    Sine,
    Expo,
    Circ,
    Back,
    Elastic,
    Bounce,
}
const BASES: [(&str, Base); 10] = [
    ("Quad", Base::Quad),
    ("Cubic", Base::Cubic),
    ("Quart", Base::Quart),
    ("Quint", Base::Quint),
    ("Sine", Base::Sine),
    ("Expo", Base::Expo),
    ("Circ", Base::Circ),
    ("Back", Base::Back),
    ("Elastic", Base::Elastic),
    ("Bounce", Base::Bounce),
];
impl Ease {
    pub(crate) fn named(name: &str) -> Option<Ease> {
        if name == "linear" {
            return Some(Ease::Linear);
        }
        let (kind, rest): (fn(Base) -> Ease, &str) = if let Some(rest) = name.strip_prefix("inOut")
        {
            (Ease::InOut, rest)
        } else if let Some(rest) = name.strip_prefix("in") {
            (Ease::In, rest)
        } else {
            (Ease::Out, name.strip_prefix("out")?)
        };
        BASES
            .iter()
            .find(|(base, _)| *base == rest)
            .map(|&(_, base)| kind(base))
    }
    pub(crate) fn at(self, x: f64) -> f64 {
        match self {
            Ease::Linear => x,
            Ease::In(base) => base.at(x),
            Ease::Out(base) => 1. - base.at(1. - x),
            Ease::InOut(base) => {
                if x < 0.5 {
                    return base.at(2. * x) / 2.;
                }
                1. - base.at(2. - 2. * x) / 2.
            }
        }
    }
}
/// Luau's `a ^ b`, for an exponent other than 2, 0.5 or 3: C's `pow`, kept
/// from being rewritten as something else (`exp2` for a base of 2).
fn pow(a: f64, b: f64) -> f64 {
    std::hint::black_box(a).powf(std::hint::black_box(b))
}
const PI: f64 = std::f64::consts::PI;
fn out_bounce(x: f64) -> f64 {
    let (n, d) = (7.5625, 2.75);
    if x < 1. / d {
        return n * x * x;
    } else if x < 2. / d {
        let x = x - 1.5 / d;
        return n * x * x + 0.75;
    } else if x < 2.5 / d {
        let x = x - 2.25 / d;
        return n * x * x + 0.9375;
    }
    let x = x - 2.625 / d;
    n * x * x + 0.984375
}
impl Base {
    fn at(self, x: f64) -> f64 {
        match self {
            Base::Quad => x * x,
            Base::Cubic => x * x * x,
            Base::Quart => pow(x, 4.),
            Base::Quint => pow(x, 5.),
            Base::Sine => 1. - (x * PI / 2.).cos(),
            Base::Expo => {
                if x <= 0. {
                    0.
                } else {
                    pow(2., 10. * x - 10.)
                }
            }
            Base::Circ => 1. - (1. - x * x).sqrt(),
            // (Luau's `x ^ 3` is `x * x * x`.)
            Base::Back => 2.70158 * (x * x * x) - 1.70158 * x * x,
            Base::Elastic => {
                if x <= 0. || x >= 1. {
                    return x;
                }
                -pow(2., 10. * x - 10.) * ((x * 10. - 10.75) * 2. * PI / 3.).sin()
            }
            Base::Bounce => 1. - out_bounce(1. - x),
        }
    }
}

/// `video.interpolate(x, input, output, opts)` of numbers.
pub(crate) struct Interpolate {
    x: Operand,
    input: Box<[f64]>,
    output: Box<[f64]>,
    ease: Ease,
    left_clamp: bool,
    right_clamp: bool,
}
impl Interpolate {
    fn value(&self) -> f64 {
        let (x, input, output) = (self.x.get(), &self.input, &self.output);
        let n = input.len();
        if x <= input[0] && self.left_clamp {
            return output[0];
        }
        if x >= input[n - 1] && self.right_clamp {
            return output[n - 1];
        }
        let mut i = 0;
        while i < n - 2 && x >= input[i + 1] {
            i += 1;
        }
        let mut t = (x - input[i]) / (input[i + 1] - input[i]);
        if (0. ..=1.).contains(&t) {
            t = self.ease.at(t);
        }
        output[i] + (output[i + 1] - output[i]) * t
    }
}

/// `@video`'s spring of a frame (`video.spring`), its frame read from `x`.
pub(crate) struct Spring {
    x: Operand,
    fps: f64,
    delay: f64,
    /// What a `duration` stretches its time by.
    scale: Option<f64>,
    stiffness: f64,
    damping: f64,
    mass: f64,
    velocity: f64,
    overshoot: bool,
    from: f64,
    to: f64,
}
/// `@video`'s `spring_at`: a damped spring's position at `t` seconds, from 0
/// going to 1.
fn spring_at(t: f64, stiffness: f64, damping: f64, mass: f64, velocity: f64) -> f64 {
    if t <= 0. {
        return 0.;
    }
    let w = (stiffness / mass).sqrt();
    let z = damping / (2. * (stiffness * mass).sqrt());
    let v = -velocity;
    if z < 1. {
        let d = w * (1. - z * z).sqrt();
        let e = (-z * w * t).exp();
        return 1. - e * ((d * t).cos() + ((z * w - v) / d) * (d * t).sin());
    } else if z == 1. {
        return 1. - (-w * t).exp() * (1. + (w - v) * t);
    }
    let d = w * (z * z - 1.).sqrt();
    let (r1, r2) = (-z * w + d, -z * w - d);
    let a = (v - r2) / (r1 - r2);
    1. - (a * (r1 * t).exp() + (1. - a) * (r2 * t).exp())
}
/// `@video`'s `spring_settles`: how long a spring takes to stay within 0.5%
/// of its end, in seconds.
fn spring_settles(stiffness: f64, damping: f64, mass: f64, velocity: f64) -> f64 {
    let mut t = 20.;
    let step = 1. / 120.;
    while t > 0. && (spring_at(t, stiffness, damping, mass, velocity) - 1.).abs() < 0.005 {
        t -= step;
    }
    t + step
}
impl Spring {
    fn value(&self) -> f64 {
        let mut t = (self.x.get() - self.delay) / self.fps;
        if let Some(scale) = self.scale {
            t *= scale;
        }
        let mut p = spring_at(t, self.stiffness, self.damping, self.mass, self.velocity);
        // (Luau's `math.min(p, 1)`.)
        if !self.overshoot && 1. < p {
            p = 1.;
        }
        self.from + (self.to - self.from) * p
    }
}

/// A number field of `opts`, or `default` when it's nil; `None` if it holds
/// something else (the script works that out).
fn number(opts: Option<&Table>, key: &str, default: f64) -> mlua::Result<Option<f64>> {
    let Some(opts) = opts else {
        return Ok(Some(default));
    };
    Ok(match opts.get::<mlua::Value>(key)? {
        mlua::Value::Nil => Some(default),
        mlua::Value::Integer(n) => Some(n as f64),
        mlua::Value::Number(n) => Some(n),
        _ => None,
    })
}
fn numbers(list: &Table) -> mlua::Result<Option<Box<[f64]>>> {
    let mut out = Vec::with_capacity(list.raw_len());
    for value in list.sequence_values::<mlua::Value>() {
        out.push(match value? {
            mlua::Value::Integer(n) => n as f64,
            mlua::Value::Number(n) => n,
            _ => return Ok(None),
        });
    }
    Ok(Some(out.into()))
}
fn native(lua: &Lua, expr: Expr) -> mlua::Result<mlua::Value> {
    lua.create_userdata(MapUd(Rc::new(MapSpec::Expr(expr))))
        .map(mlua::Value::UserData)
}

/// `ui._interpolate`, `ui._spring` and `ui._number` (hidden: `@video`'s), made the first
/// time a script names them. Each gives a native value, or nil where it
/// can't (anything but numbers, an easing that isn't a name of
/// `video.eases`, lists that don't match): the script's own function then.
pub(crate) fn install(lua: &Lua, ui: &Table) -> mlua::Result<()> {
    // A state's number as a native value, for arithmetic on it.
    ui.set(
        "_number",
        lua.create_function(
            |lua, state: mlua::Value| match crate::node::state_of(&state) {
                Some(state) => native(lua, Expr::Read(Operand::State(state))),
                None => Ok(mlua::Value::Nil),
            },
        )?,
    )?;
    ui.set(
        "_interpolate",
        lua.create_function(
            |lua, (x, input, output, opts): (mlua::Value, Table, Table, Option<Table>)| {
                let Some(x) = Operand::of(&x) else {
                    return Ok(mlua::Value::Nil);
                };
                let (Some(input), Some(output)) = (numbers(&input)?, numbers(&output)?) else {
                    return Ok(mlua::Value::Nil);
                };
                if input.len() != output.len() || input.len() < 2 {
                    return Ok(mlua::Value::Nil);
                }
                let (mut ease, mut left, mut right, mut clamp) =
                    (Ease::Linear, mlua::Value::Nil, mlua::Value::Nil, true);
                if let Some(opts) = &opts {
                    ease = match opts.get::<mlua::Value>("ease")? {
                        mlua::Value::Nil => Ease::Linear,
                        mlua::Value::String(name) => match Ease::named(&name.to_str()?) {
                            Some(ease) => ease,
                            None => return Ok(mlua::Value::Nil),
                        },
                        _ => return Ok(mlua::Value::Nil),
                    };
                    left = opts.get("left")?;
                    right = opts.get("right")?;
                    clamp = !matches!(opts.get("clamp")?, mlua::Value::Boolean(false));
                }
                // (`(o.left or default) == "clamp"`.)
                let clamps = |side: &mlua::Value| match side {
                    mlua::Value::Nil => clamp,
                    mlua::Value::Boolean(false) => clamp,
                    mlua::Value::String(s) => s.as_bytes() == b"clamp".as_slice(),
                    _ => false,
                };
                let expr = Interpolate {
                    x,
                    input,
                    output,
                    ease,
                    left_clamp: clamps(&left),
                    right_clamp: clamps(&right),
                };
                native(lua, Expr::Interpolate(Box::new(expr)))
            },
        )?,
    )?;
    ui.set(
        "_spring",
        lua.create_function(|lua, (x, opts): (mlua::Value, Table)| {
            let Some(x) = Operand::of(&x) else {
                return Ok(mlua::Value::Nil);
            };
            let opts = Some(&opts);
            let field = |key: &str, default: f64| number(opts, key, default);
            let (
                Some(fps),
                Some(stiffness),
                Some(damping),
                Some(mass),
                Some(velocity),
                Some(delay),
                Some(from),
                Some(to),
            ) = (
                field("fps", f64::NAN)?,
                field("stiffness", 100.)?,
                field("damping", 10.)?,
                field("mass", 1.)?,
                field("velocity", 0.)?,
                field("delay", 0.)?,
                field("from", 0.)?,
                field("to", 1.)?,
            )
            else {
                return Ok(mlua::Value::Nil);
            };
            // No fps given: the script's (`video.config()`).
            if fps.is_nan() {
                return Ok(mlua::Value::Nil);
            }
            let scale = match opts.and_then(|o| o.get::<mlua::Value>("duration").ok()) {
                None | Some(mlua::Value::Nil) | Some(mlua::Value::Boolean(false)) => None,
                Some(mlua::Value::Integer(n)) => {
                    Some(spring_settles(stiffness, damping, mass, velocity) / (n as f64 / fps))
                }
                Some(mlua::Value::Number(n)) => {
                    Some(spring_settles(stiffness, damping, mass, velocity) / (n / fps))
                }
                Some(_) => return Ok(mlua::Value::Nil),
            };
            let overshoot = !matches!(
                opts.and_then(|o| o.get::<mlua::Value>("overshoot").ok()),
                Some(mlua::Value::Boolean(false))
            );
            let expr = Spring {
                x,
                fps,
                delay,
                scale,
                stiffness,
                damping,
                mass,
                velocity,
                overshoot,
                from,
                to,
            };
            native(lua, Expr::Spring(Box::new(expr)))
        })?,
    )?;
    Ok(())
}
