//! Turns `animate` and timeline parameters into tracks, resolving them as
//! anime.js does: per-target delays and durations (functions, `stagger`),
//! keyframes in all four forms, explicit and current `from` values,
//! relative values, units and spring durations. A script's parameters and
//! an app's (`param`) are read alike.
use super::{
    ease::Ease,
    engine::{Callbacks, Composition, Engine, Mark, Modifier, Seg, Span, Timing, Track},
    param::{AppFn, Func, P, Targets, Tbl},
    stagger::{From, Stagger},
    target::{Key, Target, Unit},
    value::{self, Op, Raw, RawKind, V},
};
use crate::{Vm, value::Value};
use mlua::Lua;
use std::rc::Rc;

pub(crate) struct Ctx {
    /// The script making it; none for an app's animation (Odin's, C's).
    pub script: Option<Rc<dyn super::script::ScriptVm>>,
    pub engine: Rc<Engine>,
}

/// Parameters with timeline defaults behind them.
pub(crate) struct Params<'a> {
    pub own: &'a Tbl,
    pub defaults: Option<&'a Tbl>,
    /// Set over both (a timeline's `set`: no duration, no ease).
    pub fixed: &'a [(&'a str, P)],
}
impl<'a> Params<'a> {
    pub fn new(own: &'a Tbl, defaults: Option<&'a Tbl>) -> Self {
        Self {
            own,
            defaults,
            fixed: &[],
        }
    }
    /// The first of `names` set here or in the defaults (camelCase and
    /// snake_case spellings are both accepted).
    pub fn get(&self, names: &[&str]) -> P {
        for (name, v) in self.fixed {
            if names.contains(name) {
                return v.clone();
            }
        }
        for table in [Some(self.own), self.defaults].into_iter().flatten() {
            for name in names {
                let v = table.get(name);
                if !v.is_nil() {
                    return v;
                }
            }
        }
        P::Nil
    }
}

/// Parameter names that are not animated properties.
const RESERVED: &[&str] = &[
    "targets",
    "duration",
    "delay",
    "ease",
    "easing",
    "composition",
    "modifier",
    "round",
    "loop",
    "loopDelay",
    "loop_delay",
    "alternate",
    "reversed",
    "autoplay",
    "frameRate",
    "frame_rate",
    "playbackRate",
    "playback_rate",
    "playbackEase",
    "playback_ease",
    "onBegin",
    "on_begin",
    "onComplete",
    "on_complete",
    "onBeforeUpdate",
    "on_before_update",
    "onUpdate",
    "on_update",
    "onRender",
    "on_render",
    "onLoop",
    "on_loop",
    "onPause",
    "on_pause",
    "keyframes",
    "id",
    "defaults",
    "direction",
];

/// An ease parameter: a name, a function or a spring.
pub(crate) fn ease(v: &P) -> Result<Option<Ease>, String> {
    Ok(match v {
        P::Nil => None,
        P::Str(s) => Some(Ease::parse(s)?),
        P::Func(f) => Some(Ease::Script(f.clone())),
        P::Ease(e) => Some(e.clone()),
        other => {
            return Err(format!(
                "an ease is a name, function or spring, not {}",
                other.type_name()
            ));
        }
    })
}
pub(crate) fn number(v: &P) -> Option<f64> {
    match v {
        P::Num(n) => Some(*n),
        P::Str(s) => value::parse_str(s).kind_num(),
        P::Bool(b) => Some(*b as u8 as f64),
        _ => None,
    }
}
impl Raw {
    fn kind_num(&self) -> Option<f64> {
        match &self.kind {
            RawKind::Num(n, _) => Some(*n),
            _ => None,
        }
    }
}

impl Ctx {
    /// A script's context.
    pub fn of(vm: Rc<dyn super::script::ScriptVm>, engine: Rc<Engine>) -> Self {
        Self {
            script: Some(vm),
            engine,
        }
    }
    pub fn vm(&self) -> Option<&Vm> {
        self.script.as_ref().map(|s| s.vm())
    }
    pub fn lua(&self) -> Option<&Lua> {
        self.script.as_ref().map(|s| &s.vm().lua)
    }
    /// `f` for target `i` of `n`: a script's function or an app's.
    fn call_target(&self, f: &Func, target: &Target, i: usize, n: usize) -> Result<P, String> {
        match f {
            Func::Script(f) => f.per_target(self, target, i, n),
            Func::App(f) => match &**f {
                AppFn::Target(f) => Ok(f(target, i, n)),
                AppFn::Num(f) => Ok(P::Num(f(i as f64))),
                AppFn::Clip(_) | AppFn::Drag(_) => Err("a callback is no value".into()),
            },
        }
    }
    /// Resolves function and stagger values for target `i` of `n`.
    pub fn per_target(&self, v: P, target: &Target, i: usize, n: usize) -> Result<P, String> {
        match v {
            P::Func(f) => self.call_target(&f, target, i, n),
            P::Stagger(stagger) => {
                let custom = match &stagger.index {
                    Some(f) => number(&self.call_target(f, target, i, n)?),
                    None => None,
                };
                let mut out = stagger.resolve(i, n, custom);
                if let Some(m) = &stagger.modifier {
                    out = m.num(out, self.vm());
                }
                Ok(match &stagger.unit {
                    Some(unit) => P::Str(Rc::from(format!("{}{unit}", value::format_number(out)))),
                    None => P::Num(out),
                })
            }
            other => Ok(other),
        }
    }
    /// A time in ms (`engine.timeUnit` converts seconds).
    pub fn time(
        &self,
        v: P,
        target: &Target,
        i: usize,
        n: usize,
        default: f64,
    ) -> Result<f64, String> {
        let v = self.per_target(v, target, i, n)?;
        Ok(match number(&v) {
            Some(t) => self.ms("a time", t)?.max(0.),
            None if v.is_nil() => default,
            None => return Err(format!("expected a time, got {}", v.type_name())),
        })
    }
    /// A time the script gave (`what`), in milliseconds: an error for one
    /// that is no number of them (NaN, infinite), which the clock would
    /// carry into every frame's arithmetic (0 × ∞ is NaN).
    pub fn ms(&self, what: &str, value: f64) -> Result<f64, String> {
        let ms = self.engine.ms(value);
        if ms.is_finite() {
            Ok(ms)
        } else {
            Err(format!("{what} takes milliseconds, not {value}"))
        }
    }
    pub fn ease(&self, v: &P) -> Result<Option<Ease>, String> {
        ease(v)
    }
    fn modifier(&self, params: &Params) -> Result<Option<Modifier>, String> {
        Ok(match params.get(&["modifier"]) {
            P::Func(f) => Some(Modifier::Script(f)),
            P::Modifier(m) => Some(m),
            P::Nil => match number(&params.get(&["round"])) {
                // anime.js v3: `round: 10` keeps one decimal.
                Some(r) if r > 0. => Some(Modifier::Round(r.log10().max(0.).round())),
                _ => None,
            },
            other => {
                return Err(format!(
                    "modifier must be a function, not {}",
                    other.type_name()
                ));
            }
        })
    }
    fn composition(v: &P) -> Result<Option<Composition>, String> {
        Ok(match v {
            P::Nil => None,
            P::Str(s) => Some(match &**s {
                "replace" => Composition::Replace,
                "none" => Composition::None,
                "add" | "blend" => Composition::Add,
                other => return Err(format!("unknown composition `{other}`")),
            }),
            other => return Err(format!("composition is a name, not {}", other.type_name())),
        })
    }

    /// A written value in the key's canonical unit, relative to `from`.
    fn to_v(
        &self,
        v: &P,
        key: &Key,
        target: &Target,
        from: &V,
    ) -> Result<(V, Option<Rc<str>>), String> {
        let raw = match v {
            P::Num(n) => Raw {
                op: Op::Set,
                kind: RawKind::Num(*n, None),
            },
            P::Str(s) => value::parse_str(s),
            P::Bool(b) => Raw {
                op: Op::Set,
                kind: RawKind::Other(Value::Bool(*b)),
            },
            other => value::parse(&other.value(self.lua())?),
        };
        let base = from.num().unwrap_or(0.);
        let relative = |n: f64| match raw.op {
            Op::Set => n,
            Op::Add => base + n,
            Op::Sub => base - n,
            Op::Mul => base * n,
        };
        let unit_of = |u: &Option<Rc<str>>| u.clone();
        Ok(match (&raw.kind, key.unit()) {
            (RawKind::Num(n, unit), Unit::Length(basis)) => {
                let points = value::length(
                    *n,
                    unit.as_deref(),
                    if unit.as_deref() == Some("%") {
                        target.basis(basis)
                    } else {
                        0.
                    },
                );
                (V::Num(relative(points)), None)
            }
            (RawKind::Num(n, unit), Unit::Angle) => {
                (V::Num(relative(value::angle(*n, unit.as_deref()))), None)
            }
            (RawKind::Num(n, _), Unit::Factor) => (V::Num(relative(*n)), None),
            (RawKind::Num(n, _), Unit::Color) => {
                let n = *n as u32;
                (
                    V::Color([
                        (n >> 16 & 255) as f64,
                        (n >> 8 & 255) as f64,
                        (n & 255) as f64,
                        1.,
                    ]),
                    None,
                )
            }
            (RawKind::Num(n, unit), Unit::Free) => (V::Num(relative(*n)), unit_of(unit)),
            (RawKind::Color(c), _) => (V::Color(*c), None),
            (RawKind::Complex { pieces, numbers }, _) => (
                V::Complex {
                    pieces: pieces.clone(),
                    numbers: numbers.clone(),
                },
                None,
            ),
            (RawKind::Other(value), _) => (V::Discrete(value.clone()), None),
        })
    }
}

/// One keyframe of one property.
struct Kf {
    to: P,
    from: Option<P>,
    duration: Option<f64>,
    delay: f64,
    ease: Option<Ease>,
    composition: Option<Composition>,
    modifier: Option<Modifier>,
}
impl Kf {
    fn to(to: P) -> Self {
        Self {
            to,
            from: None,
            duration: None,
            delay: 0.,
            ease: None,
            composition: None,
            modifier: None,
        }
    }
}

/// Reads a property's value into keyframes and whether they split the
/// duration evenly (value arrays and parameter arrays without durations).
fn keyframes(ctx: &Ctx, v: P, target: &Target, i: usize, n: usize) -> Result<Vec<Kf>, String> {
    let v = ctx.per_target(v, target, i, n)?;
    let P::Table(t) = &v else {
        return Ok(vec![Kf::to(v)]);
    };
    if t.len() == 0 {
        // A tween parameter object: { to, from, duration, delay, ease, … }.
        if t.has("to") || t.has("from") {
            return Ok(vec![object_kf(ctx, t, target, i, n)?]);
        }
        return Ok(vec![Kf::to(v)]);
    }
    let items = t.list()?;
    if items
        .iter()
        .all(|item| matches!(item, P::Table(t) if t.len() == 0))
    {
        return items
            .into_iter()
            .map(|item| match item {
                P::Table(t) => object_kf(ctx, &t, target, i, n),
                _ => unreachable!(),
            })
            .collect();
    }
    // A value array: the first value is where it starts.
    let mut items = items.into_iter();
    let first = items.next().unwrap_or(P::Nil);
    let rest: Vec<P> = items.collect();
    if rest.is_empty() {
        return Ok(vec![Kf::to(first)]);
    }
    let mut kfs: Vec<Kf> = rest.into_iter().map(Kf::to).collect();
    kfs[0].from = Some(first);
    Ok(kfs)
}
fn object_kf(ctx: &Ctx, t: &Tbl, target: &Target, i: usize, n: usize) -> Result<Kf, String> {
    let to = ctx.per_target(t.get("to"), target, i, n)?;
    let from = match t.get("from") {
        P::Nil => None,
        f => Some(ctx.per_target(f, target, i, n)?),
    };
    let duration = match t.get("duration") {
        P::Nil => None,
        d => Some(ctx.time(d, target, i, n, 0.)?),
    };
    let modifier = match t.get("modifier") {
        P::Func(f) => Some(Modifier::Script(f)),
        P::Modifier(m) => Some(m),
        _ => None,
    };
    Ok(Kf {
        to,
        from,
        duration,
        delay: ctx.time(t.get("delay"), target, i, n, 0.)?,
        ease: ctx.ease(&t.get("ease"))?,
        composition: Ctx::composition(&t.get("composition"))?,
        modifier,
    })
}

pub(crate) struct Compiled {
    pub tracks: Vec<Track>,
    pub iteration: f64,
}

/// What a property is before a tween: the timeline's own value at that
/// time if an earlier child animated it, else the target's current value.
pub(crate) type Current<'a> = &'a dyn Fn(&Target, &Key, f64) -> Option<V>;

/// Compiles one animation's properties for `targets`.
pub(crate) fn compile(
    ctx: &Ctx,
    targets: &[Target],
    params: &Params,
    current: Current,
) -> Result<Compiled, String> {
    let n = targets.len();
    let explicit_duration = !params.get(&["duration"]).is_nil();
    let base_ease = ctx
        .ease(&params.get(&["ease", "easing"]))?
        .unwrap_or(Ease::DEFAULT);
    let composition =
        Ctx::composition(&params.get(&["composition"]))?.unwrap_or(Composition::Replace);
    let modifier = ctx.modifier(params)?;
    let mut tracks: Vec<Track> = Vec::new();
    let names: Vec<(Rc<str>, P)> = params.own.named(RESERVED)?;
    for (i, target) in targets.iter().enumerate() {
        let delay = ctx.time(params.get(&["delay"]), target, i, n, 0.)?;
        let spring_duration = base_ease
            .spring_duration_ms()
            .filter(|_| !explicit_duration);
        let duration = ctx.time(
            params.get(&["duration"]),
            target,
            i,
            n,
            spring_duration.unwrap_or(1000.),
        )?;
        let mut add = |key: Key,
                       kfs: Vec<Kf>,
                       share: bool,
                       mut path: Option<(Rc<super::svg::Sampler>, super::svg::Axis)>|
         -> Result<(), String> {
            let segments = kfs.len().max(1) as f64;
            let mut cursor = delay;
            let mut previous: Option<V> = None;
            let mut segs = Vec::new();
            if path.is_some() {
                // Along a path, the tween runs progress 0 to 1.
                for kf in kfs {
                    let ease = kf.ease.clone().unwrap_or_else(|| base_ease.clone());
                    let start = cursor + kf.delay;
                    segs.push(Seg {
                        start,
                        end: start + kf.duration.unwrap_or(duration),
                        from: V::Num(0.),
                        to: V::Num(1.),
                        ease,
                    });
                }
                tracks.push(Track {
                    target: target.clone(),
                    key,
                    segs,
                    composition,
                    modifier: modifier.clone(),
                    unit: None,
                    original: None,
                    overridden: Rc::default(),
                    path: path.take(),
                    implicit_from: false,
                    deferred: Default::default(),
                    moving: Default::default(),
                });
                return Ok(());
            }
            let mut unit = None;
            let mut kf_composition = None;
            let mut kf_modifier = None;
            let implicit_from = kfs.first().is_some_and(|kf| kf.from.is_none());
            for kf in kfs {
                let ease = kf.ease.clone().unwrap_or_else(|| base_ease.clone());
                let length = kf.duration.unwrap_or_else(|| {
                    match ease.spring_duration_ms().filter(|_| !explicit_duration) {
                        Some(spring) => spring,
                        None if share => duration / segments,
                        None => duration,
                    }
                });
                let start = cursor + kf.delay;
                let before = match &previous {
                    Some(p) => p.clone(),
                    None => current(target, &key, start).unwrap_or_else(|| target.read(&key)),
                };
                let from = match &kf.from {
                    Some(f) => ctx.to_v(f, &key, target, &before)?.0,
                    None => before,
                };
                let (to, to_unit) = if kf.to.is_nil() {
                    (from.clone(), None)
                } else {
                    ctx.to_v(&kf.to, &key, target, &from)?
                };
                // No perspective yet: 0 is none, not a distance to come from,
                // and the way up from it passes through the eye.
                let from = match (&key, &from) {
                    (Key::Perspective, V::Num(0.)) if kf.from.is_none() => to.clone(),
                    _ => from,
                };
                unit = unit.or(to_unit);
                kf_composition = kf_composition.or(kf.composition);
                kf_modifier = kf_modifier.or(kf.modifier);
                segs.push(Seg {
                    start,
                    end: start + length,
                    from,
                    to: to.clone(),
                    ease,
                });
                previous = Some(to);
                cursor = start + length;
            }
            tracks.push(Track {
                target: target.clone(),
                key,
                segs,
                composition: kf_composition.unwrap_or(composition),
                modifier: kf_modifier.or_else(|| modifier.clone()),
                unit,
                original: None,
                overridden: Rc::default(),
                path: path.take(),
                implicit_from,
                deferred: Default::default(),
                moving: Default::default(),
            });
            Ok(())
        };
        for (name, v) in &names {
            #[cfg(feature = "native")]
            if !super::param::takes(target, name) {
                continue;
            }
            let key = target.key_for(name)?;
            if let P::Path(sampler, axis) = v {
                add(
                    key,
                    vec![Kf::to(P::Nil)],
                    false,
                    Some((sampler.clone(), *axis)),
                )?;
                continue;
            }
            let kfs = keyframes(ctx, v.clone(), target, i, n)?;
            let share = kfs.len() > 1;
            add(key, kfs, share, None)?;
        }
        // `keyframes`: a list of property sets, or percentages of the duration.
        if let P::Table(list) = params.get(&["keyframes"]) {
            for (key, kfs) in keyframe_param(ctx, &list, target, i, n, duration)? {
                add(key, kfs, false, None)?;
            }
        }
    }
    let iteration = tracks.iter().map(Track::end).fold(0., f64::max);
    let iteration = if tracks.is_empty() {
        let fallback = base_ease
            .spring_duration_ms()
            .filter(|_| !explicit_duration)
            .unwrap_or(1000.);
        match number(&params.get(&["duration"])) {
            Some(d) => ctx.ms("duration", d)?.max(0.),
            None => fallback,
        }
    } else {
        iteration
    };
    Ok(Compiled { tracks, iteration })
}

/// The `keyframes` parameter, per property: a list advances one cursor
/// through every property; percentages place each at a share of `duration`.
fn keyframe_param(
    ctx: &Ctx,
    list: &Tbl,
    target: &Target,
    i: usize,
    n: usize,
    duration: f64,
) -> Result<Vec<(Key, Vec<Kf>)>, String> {
    let mut per_key: Vec<(Key, Vec<Kf>, f64)> = Vec::new();
    let mut push = |key: Key, kf: Kf, at: f64| match per_key.iter_mut().find(|(k, _, _)| *k == key)
    {
        Some((_, kfs, end)) => {
            let mut kf = kf;
            kf.delay += at - *end;
            *end = at + kf.duration.unwrap_or(0.);
            kfs.push(kf);
        }
        None => {
            let mut kf = kf;
            let end = at + kf.duration.unwrap_or(0.);
            kf.delay += at;
            per_key.push((key, vec![kf], end));
        }
    };
    let props = |t: &Tbl| t.named(RESERVED);
    let table = |p: P| match p {
        P::Table(t) => Ok(t),
        other => Err(format!("a keyframe is a table, not {}", other.type_name())),
    };
    if list.len() > 0 {
        let frames: Vec<Tbl> = list
            .list()?
            .into_iter()
            .map(table)
            .collect::<Result<_, String>>()?;
        let share = duration / frames.len().max(1) as f64;
        let mut cursor = 0.;
        for frame in &frames {
            let length = ctx.time(frame.get("duration"), target, i, n, share)?;
            let delay = ctx.time(frame.get("delay"), target, i, n, 0.)?;
            let ease = ctx.ease(&frame.get("ease"))?;
            let at = cursor + delay;
            for (name, v) in props(frame)? {
                #[cfg(feature = "native")]
                if !super::param::takes(target, &name) {
                    continue;
                }
                let key = target.key_for(&name)?;
                let mut kf = Kf::to(ctx.per_target(v, target, i, n)?);
                kf.duration = Some(length);
                kf.ease = ease.clone();
                push(key, kf, at);
            }
            cursor = at + length;
        }
    } else {
        let mut stops: Vec<(f64, Tbl)> = list
            .named(&[])?
            .into_iter()
            .map(|(k, t)| {
                let pct: f64 = k
                    .trim()
                    .trim_end_matches('%')
                    .parse()
                    .map_err(|_| format!("bad keyframe `{k}`"))?;
                Ok((pct / 100., table(t)?))
            })
            .collect::<Result<_, String>>()?;
        stops.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut last_at: Vec<(Key, f64)> = Vec::new();
        for (pct, frame) in &stops {
            let at = pct * duration;
            let ease = ctx.ease(&frame.get("ease"))?;
            for (name, v) in props(frame)? {
                #[cfg(feature = "native")]
                if !super::param::takes(target, &name) {
                    continue;
                }
                let key = target.key_for(&name)?;
                let previous = last_at.iter().find(|(k, _)| *k == key).map(|(_, t)| *t);
                let mut kf = Kf::to(ctx.per_target(v, target, i, n)?);
                match previous {
                    Some(start) => {
                        kf.duration = Some(at - start);
                        kf.ease = ease.clone();
                        push(key.clone(), kf, start);
                    }
                    // The first stop is where the property starts.
                    None if at == 0. => {
                        kf.from = Some(kf.to.clone());
                        kf.duration = Some(0.);
                        push(key.clone(), kf, 0.);
                    }
                    None => {
                        kf.duration = Some(at);
                        kf.ease = ease.clone();
                        push(key.clone(), kf, 0.);
                    }
                }
                match last_at.iter_mut().find(|(k, _)| *k == key) {
                    Some((_, t)) => *t = at,
                    None => last_at.push((key, at)),
                }
            }
        }
    }
    Ok(per_key.into_iter().map(|(k, kfs, _)| (k, kfs)).collect())
}

/// Clip timing from playback parameters.
pub(crate) fn timing(ctx: &Ctx, params: &Params) -> Result<Timing, String> {
    let loops = match params.get(&["loop"]) {
        P::Bool(true) => f64::INFINITY,
        P::Nil | P::Bool(false) => 0.,
        v => number(&v)
            .filter(|count| !count.is_nan())
            .ok_or("loop is a count or true")?
            .max(0.),
    };
    // A rate or frame rate that is no number would carry NaN into the clock.
    let finite = |names: &[&str], what: &str| -> Result<Option<f64>, String> {
        match number(&params.get(names)) {
            Some(v) if !v.is_finite() => Err(format!("{what} is a number, not {v}")),
            v => Ok(v),
        }
    };
    let flag = |names: &[&str]| matches!(params.get(names), P::Bool(true));
    let direction = params.get(&["direction"]);
    let direction = match &direction {
        P::Str(s) => &**s,
        _ => "",
    };
    Ok(Timing {
        delay: 0.,
        iteration: 0.,
        loops,
        loop_delay: match number(&params.get(&["loopDelay", "loop_delay"])) {
            Some(v) => ctx.ms("loopDelay", v)?.max(0.),
            None => 0.,
        },
        alternate: flag(&["alternate"]) || direction == "alternate",
        reversed: flag(&["reversed"]) || direction == "reverse",
        speed: finite(&["playbackRate", "playback_rate"], "playbackRate")?.unwrap_or(1.),
        playback_ease: ctx.ease(&params.get(&["playbackEase", "playback_ease"]))?,
        frame_rate: finite(&["frameRate", "frame_rate"], "frameRate")?,
        // `autoplay = onScroll(…)` hands playback to the scroll.
        autoplay: match params.get(&["autoplay"]) {
            P::Bool(false) | P::Scroll(_) => false,
            P::Other(v) => !v.is_userdata(),
            _ => true,
        },
    })
}

pub(crate) fn callbacks(params: &Params) -> Callbacks {
    let f = |names: &[&str]| match params.get(names) {
        P::Func(f) => Some(f),
        _ => None,
    };
    Callbacks {
        begin: f(&["onBegin", "on_begin"]),
        before_update: f(&["onBeforeUpdate", "on_before_update"]),
        update: f(&["onUpdate", "on_update"]),
        render: f(&["onRender", "on_render"]),
        loop_: f(&["onLoop", "on_loop"]),
        pause: f(&["onPause", "on_pause"]),
        complete: f(&["onComplete", "on_complete"]),
        then: Vec::new(),
    }
}

/// Lays a child's iterations out end to end (loops, alternation and
/// reversal baked in), as a timeline plays them. Endless children play once.
pub(crate) fn unroll(tracks: Vec<Track>, timing: &Timing) -> (Vec<Track>, f64) {
    let iteration = timing.iteration;
    let iterations = if timing.loops.is_finite() {
        timing.iterations()
    } else {
        1.
    };
    let cycle = iteration + timing.loop_delay;
    let mut out = Vec::with_capacity(tracks.len());
    for mut track in tracks {
        let original = std::mem::take(&mut track.segs);
        for k in 0..iterations as usize {
            let offset = timing.delay + k as f64 * cycle;
            let backwards = (timing.alternate && k % 2 == 1) != timing.reversed;
            if backwards {
                for seg in original.iter().rev() {
                    track.segs.push(Seg {
                        start: offset + iteration - seg.end,
                        end: offset + iteration - seg.start,
                        from: seg.to.clone(),
                        to: seg.from.clone(),
                        ease: Ease::Mirror(Rc::new(seg.ease.clone())),
                    });
                }
            } else {
                for seg in &original {
                    track.segs.push(Seg {
                        start: seg.start + offset,
                        end: seg.end + offset,
                        ..seg.clone()
                    });
                }
            }
        }
        out.push(track);
    }
    let total =
        timing.delay + iterations * iteration + (iterations - 1.).max(0.) * timing.loop_delay;
    (out, total)
}

/// A timeline operation, replayed whenever the timeline builds.
pub(crate) enum TlOp {
    Add {
        targets: Targets,
        params: Tbl,
        position: P,
    },
    Timer {
        params: Tbl,
        position: P,
    },
    Set {
        targets: Targets,
        params: Tbl,
        position: P,
    },
    Call {
        f: Func,
        position: P,
    },
    Label {
        name: String,
        position: P,
    },
    Sync {
        clip: Rc<super::engine::Clip>,
        position: P,
    },
}

/// `stagger(value, params)`: a script's or an app's.
pub(crate) fn stagger(v: &P, params: &Tbl) -> Result<Stagger, String> {
    let parse = |v: &P| -> Result<(f64, Option<Rc<str>>), String> {
        Ok(match v {
            P::Num(n) => (*n, None),
            P::Str(s) => match value::parse_str(s).kind {
                RawKind::Num(n, unit) => (n, unit),
                _ => return Err("stagger takes a number, a number with a unit, or a range".into()),
            },
            other => return Err(format!("stagger cannot take {}", other.type_name())),
        })
    };
    let (value, range_end, unit) = match v {
        P::Table(t) => {
            let range = t.list()?;
            let (a, ua) = parse(range.first().unwrap_or(&P::Nil))?;
            let (b, ub) = parse(range.get(1).unwrap_or(&P::Nil))?;
            (a, Some(b), ub.or(ua))
        }
        other => {
            let (a, u) = parse(other)?;
            (a, None, u)
        }
    };
    let from = match params.get("from") {
        P::Nil => From::Index(0.),
        P::Str(s) => match &*s {
            "first" => From::Index(0.),
            "center" => From::Center,
            "last" => From::Last,
            "random" => From::Random,
            other => return Err(format!("unknown stagger from `{other}`")),
        },
        v => From::Index(number(&v).ok_or_else(|| {
            format!(
                "stagger's from is an index or a name, not {}",
                v.type_name()
            )
        })?),
    };
    let grid = match params.get("grid") {
        P::Table(g) => {
            let sizes = g.list()?;
            let size = |i: usize| {
                sizes
                    .get(i)
                    .and_then(number)
                    .map(|n| n as usize)
                    .ok_or("a stagger's grid is { columns, rows }")
            };
            Some((size(0)?, size(1)?))
        }
        _ => None,
    };
    let axis = match params.get("axis") {
        P::Str(a) => a.chars().next(),
        _ => None,
    };
    let func = |key: &str| match params.get(key) {
        P::Func(f) => Some(f),
        _ => None,
    };
    let num = |key: &str| number(&params.get(key));
    Ok(Stagger::new(
        value,
        range_end,
        unit,
        num("start"),
        from,
        matches!(params.get("reversed"), P::Bool(true)),
        ease(&params.get("ease"))?,
        grid,
        axis,
        num("total").map(|n| n as usize),
        func("use"),
        func("modifier"),
    ))
}

/// The targets `targets` names now.
pub(crate) fn targets(ctx: &Ctx, targets: &Targets) -> Result<Vec<Target>, String> {
    match targets {
        Targets::Lua(v) => v.resolve(ctx),
        Targets::Selectors(s) => Ok(ctx
            .engine
            .elements
            .select(s)
            .into_iter()
            .map(Target::Element)
            .collect()),
        #[cfg(feature = "native")]
        Targets::Nums(nums) => Ok(nums.targets()),
    }
}

struct Cursor {
    end: f64,
    previous: (f64, f64),
}
/// anime.js timeline positions: ms, `+=`/`-=` from the end, `<` (previous
/// end), `<<` (previous start), either with `+=`/`-=`, or a label with them.
fn position(
    ctx: &Ctx,
    v: &P,
    cursor: &Cursor,
    labels: &std::collections::HashMap<String, f64>,
) -> Result<f64, String> {
    let text = match v {
        P::Nil => return Ok(cursor.end),
        P::Num(n) => return Ok(ctx.engine.ms(*n)),
        P::Str(s) => s.clone(),
        other => {
            return Err(format!(
                "a position is a time, label or relative string, not {}",
                other.type_name()
            ));
        }
    };
    let text = text.trim();
    let (base, rest) = if let Some(rest) = text.strip_prefix("<<") {
        (cursor.previous.0, rest)
    } else if let Some(rest) = text.strip_prefix('<') {
        (cursor.previous.1, rest)
    } else if text.starts_with("+=") || text.starts_with("-=") || text.starts_with("*=") {
        (cursor.end, text)
    } else {
        let split = text
            .find("+=")
            .or_else(|| text.find("-="))
            .unwrap_or(text.len());
        let (name, rest) = text.split_at(split);
        match labels.get(name.trim()) {
            Some(at) => (*at, rest),
            None => match name.trim().parse::<f64>() {
                Ok(n) if rest.is_empty() => return Ok(ctx.engine.ms(n)),
                _ => return Err(format!("unknown timeline position `{text}`")),
            },
        }
    };
    let offset = |s: &str| {
        s.trim()
            .parse::<f64>()
            .map(|n| ctx.engine.ms(n))
            .map_err(|_| format!("bad position offset in `{text}`"))
    };
    Ok(match rest.get(..2) {
        Some("+=") => base + offset(&rest[2..])?,
        Some("-=") => base - offset(&rest[2..])?,
        Some("*=") => {
            base * rest[2..]
                .trim()
                .parse::<f64>()
                .map_err(|_| format!("bad position in `{text}`"))?
        }
        _ if rest.trim().is_empty() => base,
        _ => return Err(format!("bad timeline position `{text}`")),
    }
    .max(0.))
}

/// Builds a timeline: every operation in order, children's tracks merged
/// into the timeline's own at their positions.
pub(crate) fn build_timeline(
    ctx: &Ctx,
    clip: &Rc<super::engine::Clip>,
    ops: &[TlOp],
    defaults: Option<&Tbl>,
) -> Result<(), String> {
    let mut tracks: Vec<Track> = Vec::new();
    let mut marks: Vec<(f64, Mark)> = Vec::new();
    let mut spans: Vec<Span> = Vec::new();
    let mut labels = std::collections::HashMap::new();
    let mut cursor = Cursor {
        end: 0.,
        previous: (0., 0.),
    };
    for op in ops {
        let (start, end) = match op {
            TlOp::Add {
                targets,
                params,
                position,
            }
            | TlOp::Set {
                targets,
                params,
                position,
            } => {
                let at = position_of(ctx, position, &cursor, &labels)?;
                let set = matches!(op, TlOp::Set { .. });
                let targets = self::targets(ctx, targets)?;
                // A `set` takes no time, eased by nothing.
                let set_fixed = [
                    ("duration", P::Num(0.)),
                    ("ease", P::Str(Rc::from("linear"))),
                ];
                let params_ref = Params {
                    own: params,
                    defaults: if set { None } else { defaults },
                    fixed: if set { &set_fixed[..] } else { &[] },
                };
                let current = |target: &Target, key: &Key, local: f64| -> Option<V> {
                    let time = at + local;
                    let track = tracks.iter().rev().find(|t| {
                        t.target.same(target)
                            && t.key == *key
                            && t.segs.first().is_some_and(|s| s.start <= time)
                    })?;
                    track.at(time, ctx.vm())
                };
                let compiled = compile(ctx, &targets, &params_ref, &current)?;
                let mut timing = timing(ctx, &params_ref)?;
                timing.iteration = compiled.iteration;
                let (child, length) = unroll(compiled.tracks, &timing);
                merge(&mut tracks, child, at);
                let callbacks = Rc::new(callbacks(&params_ref));
                if callbacks.begin.is_some() {
                    marks.push((
                        at,
                        Mark::Child(callbacks.clone(), super::engine::Event::Begin),
                    ));
                }
                if callbacks.complete.is_some() {
                    marks.push((
                        at + length,
                        Mark::Child(callbacks.clone(), super::engine::Event::Complete),
                    ));
                }
                if callbacks.update.is_some() {
                    spans.push(Span {
                        start: at,
                        end: at + length,
                        callbacks,
                    });
                }
                (at, at + length)
            }
            TlOp::Timer { params, position } => {
                let at = position_of(ctx, position, &cursor, &labels)?;
                let params_ref = Params::new(params, defaults);
                let mut timing = timing(ctx, &params_ref)?;
                timing.iteration = match number(&params_ref.get(&["duration"])) {
                    Some(d) => ctx.ms("duration", d)?.max(0.),
                    None => 1000.,
                };
                let length = if timing.total().is_finite() {
                    timing.total()
                } else {
                    timing.iteration
                };
                let callbacks = Rc::new(callbacks(&params_ref));
                if callbacks.begin.is_some() {
                    marks.push((
                        at,
                        Mark::Child(callbacks.clone(), super::engine::Event::Begin),
                    ));
                }
                if callbacks.complete.is_some() {
                    marks.push((
                        at + length,
                        Mark::Child(callbacks.clone(), super::engine::Event::Complete),
                    ));
                }
                if callbacks.update.is_some() {
                    spans.push(Span {
                        start: at,
                        end: at + length,
                        callbacks,
                    });
                }
                (at, at + length)
            }
            TlOp::Call { f, position } => {
                let at = position_of(ctx, position, &cursor, &labels)?;
                marks.push((at, Mark::Call(f.clone())));
                (at, at)
            }
            TlOp::Label { name, position } => {
                let at = position_of(ctx, position, &cursor, &labels)?;
                labels.insert(name.clone(), at);
                continue;
            }
            TlOp::Sync {
                clip: other,
                position,
            } => {
                let at = position_of(ctx, position, &cursor, &labels)?;
                other.ensure_built();
                other.cancel();
                let timing = other.timing.borrow().clone();
                let (child, length) = unroll(other.tracks.borrow().clone(), &timing);
                merge(&mut tracks, child, at);
                (at, at + length)
            }
        };
        cursor.previous = (start, end);
        cursor.end = cursor.end.max(end);
    }
    for track in &mut tracks {
        track.segs.sort_by(|a, b| a.start.total_cmp(&b.start));
    }
    marks.sort_by(|a, b| a.0.total_cmp(&b.0));
    *clip.tracks.borrow_mut() = tracks;
    *clip.marks.borrow_mut() = marks;
    *clip.spans.borrow_mut() = spans;
    *clip.labels.borrow_mut() = labels;
    clip.timing.borrow_mut().iteration = cursor.end;
    Ok(())
}
fn position_of(
    ctx: &Ctx,
    v: &P,
    cursor: &Cursor,
    labels: &std::collections::HashMap<String, f64>,
) -> Result<f64, String> {
    position(ctx, v, cursor, labels)
}
fn merge(tracks: &mut Vec<Track>, child: Vec<Track>, at: f64) {
    for mut track in child {
        for seg in &mut track.segs {
            seg.start += at;
            seg.end += at;
        }
        match tracks
            .iter_mut()
            .find(|t| t.target.same(&track.target) && t.key == track.key)
        {
            Some(existing) => {
                // A later child takes over from where it starts.
                let from = track.segs.first().map_or(f64::INFINITY, |s| s.start);
                existing.segs.retain(|s| s.start < from);
                existing.segs.extend(track.segs);
                existing.composition = track.composition;
                existing.modifier = existing.modifier.take().or(track.modifier);
            }
            None => tracks.push(track),
        }
    }
}
