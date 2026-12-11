//! Motion: a style bound to a state's tween, spring or loop (`ui.tween`,
//! `ui.spring`, `ui.loop`), run in Rust as a script's are (`crate::anim`):
//! no app code a frame, and nothing asked of the display at rest.
//!
//! A binding is an `extra::ANIM` property: the style it sets (`word`, a
//! `Prop`'s number), the state it follows (`a`, its tag the state's;
//! none for a loop) and its curve (`b`, a [`Spec`] made once for its
//! parameters and kept for the thread: an app has a few).
//!
//! Kinds `9 * kind::AREA..`, properties `0xF000 + 9 * 0x100..`: this
//! area's own, so it grows without touching another's.
use super::{Area, Made, first_extra};
use crate::native::{RawNode, RawProp, Tree, held, lit, tag};
use crate::node::{Curve, Lit, Prop};
use std::{cell::RefCell, collections::HashMap, rc::Rc};
use zgx::{
    compose::{View, component},
    style::Styles,
};

#[doc(hidden)]
pub mod anime;
pub(crate) mod layout;

/// This area's number.
pub const AREA_NUMBER: u16 = 9;

pub(super) const AREA: Area = Area {
    name: "anim",
    number: AREA_NUMBER,
    kinds: &[],
    extras: &[
        ("ANIM", extra::ANIM),
        ("HIT", extra::HIT),
        ("LAYOUT", extra::LAYOUT),
        ("LAYOUT_DURATION", extra::LAYOUT_DURATION),
        ("LAYOUT_EASE", extra::LAYOUT_EASE),
        ("LAYOUT_ENTER", extra::LAYOUT_ENTER),
        ("LAYOUT_CLIP", extra::LAYOUT_CLIP),
        ("LAYOUT_ID", extra::LAYOUT_ID),
    ],
};

/// This area's kinds.
pub mod kind {}
/// This area's properties.
pub mod extra {
    use super::{AREA_NUMBER, first_extra};
    const AT: u16 = first_extra(AREA_NUMBER);
    /// A style (`word`, its `Prop`'s number) following a
    /// state's tween, spring or loop: the state in `a` (its tag
    /// `STATE_INT`, `STATE_NUM`, `STATE_BOOL` or `STATE_F32`; none for a
    /// loop), the curve in `b` (a [`super::Spec`] from [`super::spec`]).
    pub const ANIM: u16 = AT;
    /// Takes hits where its bound styles are going, not where they show
    /// (a boolean in `word`; Luau's `hit = "target"`): a loop has no goal,
    /// so hits where it shows.
    pub const HIT: u16 = AT + 1;
    /// Layout changes animate (Luau's `layout`): its size's (`word` 1 its
    /// height, 2 its width, 3 both) or its moves (4, `"position"`).
    pub const LAYOUT: u16 = AT + 0x40;
    /// How long they take, in ms (a number): a spring's own settling time
    /// without.
    pub const LAYOUT_DURATION: u16 = AT + 0x41;
    /// Their ease, by name (`"outQuint"`, `"spring(1, 80, 10, 0)"`).
    pub const LAYOUT_EASE: u16 = AT + 0x42;
    /// Its size grows from nothing as it first shows (a boolean).
    pub const LAYOUT_ENTER: u16 = AT + 0x43;
    /// Its content is clipped to its easing size (a boolean).
    pub const LAYOUT_CLIP: u16 = AT + 0x44;
    /// An element showing as another with the same id goes away moves and
    /// scales from where that one showed (a shared element: a text).
    pub const LAYOUT_ID: u16 = AT + 0x45;
}

/// A binding's curve and what its 0 to 1 maps to: with neither `from` nor
/// `to`, the state's own number.
pub struct Spec {
    curve: Curve,
    from: Option<Lit>,
    to: Option<Lit>,
}

/// What a binding is made of, as `zgx_anim` takes it.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct RawAnim {
    /// 0 a tween, 1 a spring, 2 a loop.
    pub curve: u32,
    /// A tween's or a loop's milliseconds (0: 250, a loop's 1000).
    pub ms: f32,
    /// A spring's (0: 260 and 24).
    pub stiffness: f32,
    pub damping: f32,
    /// A loop back and forth (1) or from its start each cycle (0).
    pub yoyo: u32,
    /// A loop's frames a second at most (0: every frame).
    pub fps: f64,
    /// An ease's name (`"out(3)"`, `"inOutQuad"`), `ease_len` bytes; none,
    /// a tween's `out(3)`, a loop's `inOut(2)`.
    pub ease: *const u8,
    pub ease_len: usize,
    /// What 0 and 1 map to: a number, a colour or a theme's token (both or
    /// neither; tag 0 for none).
    pub from: RawProp,
    pub to: RawProp,
}

/// The key a spec is kept by: its parameters.
#[derive(PartialEq, Eq, Hash)]
struct Key {
    words: [u64; 5],
    ease: Box<str>,
    ends: [(u8, u32, u64); 2],
}

thread_local! {
    /// Each spec made, for the thread: bindings name them by address.
    static SPECS: RefCell<HashMap<Key, Rc<Spec>>> = RefCell::default();
}

/// The spec `raw` describes, made the first time it is asked for and the
/// same one after: kept for the thread, so no app lets go of one. Or why
/// it can't be (an ease that isn't one, a curve that isn't).
///
/// # Safety
/// `raw.ease` is `raw.ease_len` bytes, live for the call.
pub unsafe fn spec(raw: &RawAnim) -> Result<*const Spec, String> {
    use crate::anime::ease::{Base, Ease, Mode};
    let ease = match raw.ease_len {
        0 => "",
        // SAFETY: the caller's.
        len => std::str::from_utf8(unsafe { std::slice::from_raw_parts(raw.ease, len) })
            .map_err(|_| "an ease is UTF-8".to_string())?,
    };
    let key = Key {
        words: [
            u64::from(raw.curve),
            u64::from(raw.ms.to_bits()),
            u64::from(raw.stiffness.to_bits()) | u64::from(raw.damping.to_bits()) << 32,
            u64::from(raw.yoyo),
            raw.fps.to_bits(),
        ],
        ease: ease.into(),
        ends: [
            (raw.from.tag, raw.from.word, raw.from.a),
            (raw.to.tag, raw.to.word, raw.to.a),
        ],
    };
    if let Some(made) = SPECS.with_borrow(|specs| specs.get(&key).cloned()) {
        return Ok(Rc::as_ptr(&made));
    }
    let parsed = match ease {
        "" => None,
        name => Some(Ease::parse(name)?),
    };
    let positive = |ms: f32, default: f32| match ms {
        0. => Ok(default),
        ms if ms.is_finite() && ms > 0. => Ok(ms),
        _ => Err("a duration is a positive number of milliseconds".to_string()),
    };
    let curve = match raw.curve {
        0 => Curve::Tween {
            ms: positive(raw.ms, 250.)?,
            ease: parsed.unwrap_or(Ease::Curve(Mode::Out, Base::Power(3.))),
        },
        1 => Curve::Spring {
            stiffness: if raw.stiffness > 0. {
                raw.stiffness
            } else {
                260.
            },
            damping: if raw.damping > 0. { raw.damping } else { 24. },
        },
        2 => Curve::Loop {
            ms: positive(raw.ms, 1000.)?,
            ease: parsed.unwrap_or(Ease::Curve(Mode::InOut, Base::Power(2.))),
            yoyo: raw.yoyo != 0,
            fps: (raw.fps > 0.).then_some(raw.fps),
        },
        _ => return Err("a curve is a tween, a spring or a loop".into()),
    };
    let end = |p: &RawProp| (p.tag != 0).then(|| lit(p)).flatten();
    let (from, to) = (end(&raw.from), end(&raw.to));
    if from.is_some() != to.is_some() {
        return Err("give both `from` and `to`, or neither".into());
    }
    let made = Rc::new(Spec { curve, from, to });
    let at = Rc::as_ptr(&made);
    SPECS.with_borrow_mut(|specs| specs.insert(key, made));
    Ok(at)
}

/// The view of a node of one of this area's kinds: none yet.
///
/// # Safety
/// As [`crate::native::build`]'s.
pub(super) unsafe fn made<const COMPOSED: bool>(
    _tree: &Tree,
    _at: usize,
    _raw: &RawNode,
    _own: &[RawProp],
) -> Option<Made> {
    None
}

/// A bound style's state, read as a number (tracked).
type Source = Rc<dyn Fn() -> f32>;

/// The state of a binding's tag (`STATE_INT`, `STATE_NUM`, `STATE_BOOL`
/// or `STATE_F32`) at `a`, read as a number (tracked).
///
/// # Safety
/// `a` is a live state of `tag`'s type.
unsafe fn source_of(tag: u8, a: u64) -> Option<Source> {
    // SAFETY (each): the caller's.
    Some(match tag {
        tag::STATE_INT => {
            let s = unsafe { held::<i64>(a) };
            Rc::new(move || s.get() as f32)
        }
        tag::STATE_NUM => {
            let s = unsafe { held::<f64>(a) };
            Rc::new(move || s.get() as f32)
        }
        tag::STATE_BOOL => {
            let s = unsafe { held::<bool>(a) };
            Rc::new(move || f32::from(u8::from(s.get())))
        }
        tag::STATE_F32 => {
            let s = unsafe { held::<f32>(a) };
            Rc::new(move || s.get())
        }
        _ => return None,
    })
}

/// `view` given this area's properties among its node's (`own`).
///
/// # Safety
/// As [`crate::native::build`]'s.
pub(super) unsafe fn apply(mut view: View, own: &[RawProp]) -> View {
    if own.iter().any(|p| layout::is_layout(p.prop)) {
        // SAFETY: the caller's.
        view = unsafe { layout::apply(view, own) };
    }
    let mut bound: Vec<(Prop, Rc<Spec>, Option<Source>)> = Vec::new();
    for p in own.iter().filter(|p| p.prop == extra::ANIM && p.b != 0) {
        let Some(prop) = Prop::ALL.get(p.word as usize) else {
            continue;
        };
        let at = p.b as usize as *const Spec;
        // SAFETY: a spec `spec` made, kept for the thread: counted once
        // more for this binding.
        let spec = unsafe {
            Rc::increment_strong_count(at);
            Rc::from_raw(at)
        };
        let source: Option<Source> = match &spec.curve {
            Curve::Loop { .. } => None,
            // SAFETY: the caller's.
            _ => match unsafe { source_of(p.tag, p.a) } {
                Some(source) => Some(source),
                None => continue,
            },
        };
        bound.push((*prop, spec, source));
    }
    if bound.is_empty() {
        return view;
    }
    if own.iter().any(|p| p.prop == extra::HIT && p.word != 0) {
        view = hit_at_goals(view, &bound);
    }
    if bound.iter().any(|(p, ..)| matches!(p, Prop::X | Prop::Y)) {
        view = view.pixel_snap();
    }
    let mut view = Some(view);
    component(move |cx| {
        let view = view.take().unwrap_or_else(zgx::compose::div);
        let driven: Vec<_> = bound
            .iter()
            .map(|(prop, spec, source)| {
                let source = source.clone().map(|s| move || s());
                let scalar = crate::anim::drive_from(cx, spec.curve.clone(), source);
                (*prop, spec.clone(), scalar)
            })
            .collect();
        view.reactive_style(move || {
            let mut styles = Styles::new();
            for (prop, spec, scalar) in &driven {
                let t = scalar.get();
                let lit = match (&spec.from, &spec.to) {
                    (Some(a), Some(b)) => crate::lower::mixed(a, b, t),
                    _ => Some(Lit::Num(t)),
                };
                if let Some(lit) = lit {
                    styles = crate::lower::apply(styles, *prop, &lit);
                }
            }
            styles
        })
    })
}

/// `view` taking hits where `bound`'s styles are going: each tween's or
/// spring's state is its goal, kept on the scene as it changes.
#[cold]
#[inline(never)]
fn hit_at_goals(view: View, bound: &[(Prop, Rc<Spec>, Option<Source>)]) -> View {
    let goals: Vec<(Prop, Rc<Spec>, Source)> = bound
        .iter()
        .filter_map(|(prop, spec, source)| Some((*prop, spec.clone(), source.clone()?)))
        .collect();
    component(move |cx| {
        let runtime = cx.runtime();
        view.on_mount(move |handle| {
            let (target, goals) = (handle.clone(), goals.clone());
            let effect = runtime.effect(move || {
                let lits: Vec<(Prop, Lit)> = goals
                    .iter()
                    .filter_map(|(prop, spec, source)| {
                        let t = source();
                        let lit = match (&spec.from, &spec.to) {
                            (Some(a), Some(b)) => crate::lower::mixed(a, b, t)?,
                            _ => Lit::Num(t),
                        };
                        Some((*prop, lit))
                    })
                    .collect();
                let goal = crate::lower::hit_goal(&lits);
                if let Some(scene) = target.scene() {
                    scene.borrow_mut().set_hit_target(target.node(), Some(goal));
                }
            });
            handle.retain(effect);
        })
    })
}

/// How `spring_to` runs, as `zgx_spring_to` takes it.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct RawSpringTo {
    /// A spring's stiffness and damping (0: 260 and 24), or, with
    /// `response` over 0, SwiftUI's: one undamped swing's milliseconds and
    /// `bounce` (0 settles without overshoot, more overshoots).
    pub stiffness: f32,
    pub damping: f32,
    pub response: f32,
    pub bounce: f32,
    /// Its speed as it starts, units a second.
    pub velocity: f64,
    /// Where the spring itself begins (NaN: where the state is), the state
    /// staying where it is until the spring passes it.
    pub from: f64,
    /// Milliseconds before it starts, and at most (0: 5000) before it
    /// lands whatever the spring says.
    pub delay: f32,
    pub most: f32,
}

/// A spring running a state (`spring_to`): stopped by `stop`.
#[derive(Default)]
pub struct SpringRun {
    velocity: std::cell::Cell<f64>,
    stopped: std::cell::Cell<bool>,
}
impl SpringRun {
    /// Stops it where it is, calling no `done`: its speed.
    pub fn stop(&self) -> f64 {
        self.stopped.set(true);
        self.velocity.get()
    }
}

/// `state` run to `target` on a spring, a frame at a time on the shown
/// interface's frame clock, in Rust (`ui.spring_to`): for a value
/// something else also writes (a page a drag lets go). `done` as it rests.
/// With no frame clock it lands at once.
pub fn spring_to(
    state: zgx::reactive::Signal<f64>,
    target: f64,
    p: &RawSpringTo,
    done: Option<Box<dyn FnOnce()>>,
) -> Rc<SpringRun> {
    let run = Rc::new(SpringRun::default());
    run.velocity.set(p.velocity);
    let Some(frames) = super::reactive::frames() else {
        state.set(target);
        run.velocity.set(0.);
        if let Some(done) = done {
            done();
        }
        return run;
    };
    let (mut stiffness, mut damping) = (
        if p.stiffness > 0. { p.stiffness } else { 260. },
        if p.damping > 0. { p.damping } else { 24. },
    );
    if p.response > 0. {
        let rate = std::f32::consts::TAU / (p.response.max(1.) / 1000.);
        let fraction = if p.bounce >= 0. {
            1. - p.bounce
        } else {
            1. / (1. + p.bounce)
        };
        stiffness = rate * rate;
        damping = 2. * fraction * rate;
    }
    let (stiffness, damping) = (f64::from(stiffness), f64::from(damping));
    let shown_from = state.with_untracked(|v| *v);
    let from = if p.from.is_nan() { shown_from } else { p.from };
    let (speed_from, delay) = (p.velocity, f64::from(p.delay.max(0.)) / 1000.);
    let most = f64::from(if p.most > 0. { p.most } else { 5000. }) / 1000.;
    // At rest within a thousandth of the way it goes, as a script's.
    let span = (from - target).abs().max(speed_from.abs() * 0.1);
    let rest = (span * 1e-3).clamp(1e-6, 0.5);
    let running = run.clone();
    super::reactive::spawn(async move {
        let began = zgx::clock::now();
        let mut done = done;
        loop {
            frames.next().await;
            if running.stopped.get() {
                return;
            }
            let elapsed = zgx::clock::now().duration_since(began).as_secs_f64();
            let (left, speed) = crate::node::spring_at(
                from - target,
                speed_from,
                stiffness,
                damping,
                (elapsed - delay).max(0.),
            );
            // Held where it is until the spring passes it.
            let at = if (target + left - shown_from) * (target - shown_from) < 0. {
                shown_from
            } else {
                target + left
            };
            running.velocity.set(speed);
            let settled = left.abs() < rest && speed.abs() < rest * 10. || elapsed > most;
            state.set(if settled { target } else { at });
            if settled {
                running.velocity.set(0.);
                if let Some(done) = done.take() {
                    done();
                }
                return;
            }
        }
    });
    run
}

/// A number easing after a state on a binding's curve (`ui.eased`): for
/// what takes a number state rather than a style (a sound's gain, a 3D
/// object's place). It moves a frame at a time in Rust while it lives,
/// asking nothing of the display at rest; dropped, it stops where it is.
#[doc(hidden)]
pub struct Eased {
    /// Where it is now: a number state to read or follow.
    pub value: zgx::reactive::Signal<f64>,
    _follows: Option<zgx::reactive::Effect>,
    live: Rc<std::cell::Cell<bool>>,
}
impl Drop for Eased {
    fn drop(&mut self) {
        self.live.set(false);
    }
}

/// Where an eased number goes, from where, and since when.
struct Leg {
    from: f64,
    goal: f64,
    /// Its speed as the leg began, and now (units a second).
    launch: f64,
    speed: f64,
    began: crate::time::Instant,
    running: bool,
}

/// A number following state `state` (of `tag`'s type: `STATE_INT`,
/// `STATE_NUM`, `STATE_BOOL`, `STATE_F32`; none for a loop) on `spec`'s
/// curve, its 0 and 1 mapped to the spec's numbers if it has them. With
/// no frame clock it lands on each value at once, and a loop rests at its
/// start. Or why it can't be (a colour's ends, a state of no number).
///
/// # Safety
/// `state` is a live state of `tag`'s type (or none, a loop's); `spec`
/// came from [`spec`].
pub unsafe fn eased(
    runtime: &zgx::reactive::Runtime,
    tag: u8,
    state: u64,
    spec: *const Spec,
) -> Result<Eased, String> {
    // SAFETY: a spec `spec` made, kept for the thread.
    let spec = unsafe { &*spec };
    let (low, high) = match (&spec.from, &spec.to) {
        (Some(Lit::Num(a)), Some(Lit::Num(b))) => (f64::from(*a), f64::from(*b)),
        (None, None) => (0., 1.),
        _ => return Err("an eased number's `from` and `to` are numbers".into()),
    };
    let map = move |t: f64| low + (high - low) * t;
    let live = Rc::new(std::cell::Cell::new(true));
    let frames = super::reactive::frames();
    if let Curve::Loop {
        ms,
        ease,
        yoyo,
        fps,
    } = spec.curve.clone()
    {
        let value = runtime.signal(map(0.));
        if let Some(frames) = frames {
            let (out, live) = (value.clone(), live.clone());
            super::reactive::spawn(async move {
                let began = zgx::clock::now();
                while live.get() {
                    match fps {
                        Some(hz) => frames.next().max_rate(hz).await,
                        None => frames.next().await,
                    };
                    let cycles = zgx::clock::now().duration_since(began).as_secs_f64() * 1000.
                        / f64::from(ms);
                    let phase = if yoyo {
                        let p = cycles % 2.;
                        if p > 1. { 2. - p } else { p }
                    } else {
                        cycles.fract()
                    };
                    out.set(map(ease.at_native(phase)));
                }
            });
        }
        return Ok(Eased {
            value,
            _follows: None,
            live,
        });
    }
    // SAFETY: the caller's.
    let source = unsafe { source_of(tag, state) }.ok_or("an eased number follows a state")?;
    let value = runtime.signal(runtime.untracked(|| map(f64::from(source()))));
    let leg = Rc::new(RefCell::new(Leg {
        from: value.with_untracked(|v| *v),
        goal: value.with_untracked(|v| *v),
        launch: 0.,
        speed: 0.,
        began: zgx::clock::now(),
        running: false,
    }));
    let curve = spec.curve.clone();
    let (out, ran) = (value.clone(), live.clone());
    let follows = runtime.untracked(|| {
        runtime.effect(move || {
            let goal = map(f64::from(source()));
            let mut l = leg.borrow_mut();
            if goal == l.goal {
                return;
            }
            let Some(frames) = &frames else {
                l.goal = goal;
                drop(l);
                out.set(goal);
                return;
            };
            // A change mid-way goes on from where it is, at its speed.
            (l.from, l.goal, l.launch, l.began) =
                (out.with_untracked(|v| *v), goal, l.speed, zgx::clock::now());
            if l.running {
                return;
            }
            l.running = true;
            let (frames, out, leg, live, curve) = (
                frames.clone(),
                out.clone(),
                leg.clone(),
                ran.clone(),
                curve.clone(),
            );
            super::reactive::spawn(async move {
                while live.get() {
                    frames.next().await;
                    let mut l = leg.borrow_mut();
                    let elapsed = zgx::clock::now().duration_since(l.began).as_secs_f64();
                    let (at, speed, settled) = match &curve {
                        Curve::Tween { ms, ease } => {
                            let t = elapsed * 1000. / f64::from(*ms);
                            if t >= 1. {
                                (l.goal, 0., true)
                            } else {
                                (l.from + (l.goal - l.from) * ease.at_native(t), 0., false)
                            }
                        }
                        Curve::Spring { stiffness, damping } => {
                            let (left, speed) = crate::node::spring_at(
                                l.from - l.goal,
                                l.launch,
                                f64::from(*stiffness),
                                f64::from(*damping),
                                elapsed,
                            );
                            // At rest within a thousandth of the way it goes.
                            let rest = ((l.from - l.goal).abs() * 1e-3).clamp(1e-6, 0.5);
                            let settled =
                                !left.is_finite() || left.abs() < rest && speed.abs() < rest * 10.;
                            (l.goal + left, speed, settled)
                        }
                        Curve::Loop { .. } => unreachable!("a loop follows no state"),
                    };
                    // The speed a change mid-way starts the next leg with.
                    l.speed = if settled { 0. } else { speed };
                    let goal = l.goal;
                    if settled {
                        l.running = false;
                    }
                    drop(l);
                    out.set(if settled { goal } else { at });
                    if settled {
                        return;
                    }
                }
                leg.borrow_mut().running = false;
            });
        })
    });
    Ok(Eased {
        value,
        _follows: Some(follows),
        live,
    })
}
