//! Runs script-declared animations in Rust. Each animation is one task that
//! awaits display frames only while it moves; at rest it waits on its source
//! state and requests nothing.
use crate::time::Instant;
use crate::{
    node::{Anim, Curve},
    value::Value,
};
use std::{
    cell::{Cell, RefCell},
    future::poll_fn,
    rc::Rc,
    task::{Poll, Waker},
};
use zgx::{compose::Context, reactive::Signal};

/// Wakes a task when the source state changes.
#[derive(Default)]
struct Notify {
    pending: Cell<bool>,
    waker: RefCell<Option<Waker>>,
}
impl Notify {
    fn notify(&self) {
        self.pending.set(true);
        if let Some(waker) = self.waker.borrow_mut().take() {
            waker.wake();
        }
    }
    async fn wait(&self) {
        poll_fn(|cx| {
            if self.pending.replace(false) {
                Poll::Ready(())
            } else {
                *self.waker.borrow_mut() = Some(cx.waker().clone());
                Poll::Pending
            }
        })
        .await
    }
}

fn scalar(value: &Value) -> f32 {
    value.as_f64().unwrap_or(0.) as f32
}

/// `out` named for traces by where the script made `anim`.
fn named(out: &Signal<f32>, anim: &Anim) {
    #[cfg(feature = "inspect")]
    if let Some(site) = &anim.site {
        zgx::trace::name_signal(out.addr(), site.clone());
    }
    #[cfg(not(feature = "inspect"))]
    let _ = (out, anim);
}

/// The animated scalar for `anim`, owned by the component in `cx`. Its own
/// body, not `drive_from`'s: it is inlined into every style's lowering
/// (`lower::styled`), whose code it shapes even where nothing animates.
pub(crate) fn drive(cx: &mut Context, anim: &Anim) -> Signal<f32> {
    let frames = cx.frames();
    let curve = anim.curve.clone();
    let Some(source) = anim.source.clone() else {
        let out = cx.state(0_f32);
        named(&out, anim);
        let value = out.clone();
        let Curve::Loop {
            ms,
            ease,
            yoyo,
            fps,
        } = curve.clone()
        else {
            unreachable!("only loops have no source")
        };
        cx.tasks().spawn(async move {
            let start = frames.next().await.time;
            loop {
                let frame = match fps {
                    Some(hz) => frames.next().max_rate(hz).await,
                    None => frames.next().await,
                };
                let cycles = (frame.time - start).as_secs_f32() * 1000. / ms;
                let phase = if yoyo {
                    let p = cycles % 2.;
                    if p > 1. { 2. - p } else { p }
                } else {
                    cycles.fract()
                };
                value.set(ease.at_native(phase as f64) as f32);
            }
        });
        return out;
    };
    let out = cx.state(source.with_untracked(scalar));
    named(&out, anim);
    let target = Rc::new(Cell::new(out.with_untracked(|v| *v)));
    let notify = Rc::new(Notify::default());
    let effect = {
        let (target, notify) = (target.clone(), notify.clone());
        cx.runtime().effect(move || {
            let next = scalar(&source.get());
            if next != target.replace(next) {
                notify.notify();
            }
        })
    };
    cx.retain(effect);
    let value = out.clone();
    cx.tasks().spawn(async move {
        loop {
            notify.wait().await;
            // In f64: a spring between ±1e36 accelerates past f32's range.
            let mut velocity = 0_f64;
            // A tween's start: when, from, to, the share of its duration it
            // takes and where the one it reversed began (CSS's reversing
            // shortening factor and reversing-adjusted start value).
            let mut start: Option<(Instant, f32, f32, f32, f32)> = None;
            // When it last stepped: a spring steps by the time that passed, not by
            // a refresh interval a display reports (iOS's can be shorter than its
            // frames, and a frame can be late).
            let mut stepped: Option<Instant> = None;
            loop {
                let goal = target.get();
                let current = value.with_untracked(|v| *v);
                if current == goal {
                    break;
                }
                let frame = frames.next().await;
                match &curve {
                    Curve::Tween { ms, ease } => {
                        // A retarget mid-flight starts from where it is; back
                        // to where the running one began, it takes only the
                        // share of its duration that one had come, as CSS's
                        // transitions do.
                        let goal = target.get();
                        let (t0, from, to, share, _) = match start {
                            Some(s) if s.2 == goal => s,
                            running => {
                                let (share, began) = match running {
                                    Some((_, from, to, share, began))
                                        if goal == began && to != from =>
                                    {
                                        let came = (current - from) / (to - from);
                                        ((came * share + 1. - share).abs().min(1.), to)
                                    }
                                    _ => (1., current),
                                };
                                *start.insert((frame.time, current, goal, share, began))
                            }
                        };
                        // Reversed where it began: at once, as CSS's duration of 0.
                        let t = if share > 0. {
                            (frame.time - t0).as_secs_f32() * 1000. / (*ms * share)
                        } else {
                            1.
                        };
                        value.set(if t >= 1. {
                            to
                        } else {
                            // In f64: `to - from` may pass f32's range.
                            let at = f64::from(from)
                                + (f64::from(to) - f64::from(from)) * ease.at_native(t as f64);
                            at as f32
                        });
                    }
                    Curve::Spring { stiffness, damping } => {
                        // The time since its last frame, at most a quarter second (a
                        // window back after a while catches up that much, not all of
                        // it at once); past a frame and a half, in steps no longer than
                        // a 120 Hz frame's: the same curve at 24 Hz as at 120, and
                        // stable whatever the gap.
                        let elapsed = stepped
                            .map_or(frame.interval, |last| {
                                frame.time.saturating_duration_since(last)
                            })
                            .as_secs_f64()
                            .min(0.25);
                        stepped = Some(frame.time);
                        let goal = target.get();
                        let (mut x, to) =
                            (f64::from(value.with_untracked(|v| *v)), f64::from(goal));
                        // A frame on time at 40 Hz or faster is one step: only a late
                        // frame or a slower display's is cut up.
                        let on_time =
                            elapsed <= frame.interval.as_secs_f64() * 1.5 && elapsed <= 0.025;
                        let steps = if on_time {
                            1.
                        } else {
                            (elapsed * 120.).ceil().max(1.)
                        };
                        let dt = elapsed / steps;
                        for _ in 0..steps as usize {
                            velocity += (-f64::from(*stiffness) * (x - to)
                                - f64::from(*damping) * velocity)
                                * dt;
                            x += velocity * dt;
                        }
                        let settle = 1e-3 * to.abs().max(1.);
                        // A value past f32's range (or none) lands on its
                        // goal: it can't be shown, and would never settle.
                        let settled = !((x as f32).is_finite() && velocity.is_finite())
                            || (x - to).abs() < settle && velocity.abs() < settle * 10.;
                        value.set(if settled { goal } else { x as f32 });
                        if settled {
                            velocity = 0.;
                        }
                    }
                    Curve::Loop { .. } => unreachable!("loops have no source"),
                }
            }
        }
    });
    out
}

/// The animated scalar for `curve` following `source` (read tracked; none
/// for a loop), owned by the component in `cx`. With no frame clock (a
/// headless interface) it lands on each value at once, and a loop rests.
#[cfg_attr(not(feature = "native"), allow(dead_code))]
pub(crate) fn drive_from<S: Fn() -> f32 + 'static>(
    cx: &mut Context,
    curve: Curve,
    source: Option<S>,
) -> Signal<f32> {
    let Some(frames) = cx.try_service::<zgx::frame::FrameClock>() else {
        return followed(cx, source);
    };
    let frames = (*frames).clone();
    let Some(source) = source else {
        let out = cx.state(0_f32);
        let value = out.clone();
        let Curve::Loop {
            ms,
            ease,
            yoyo,
            fps,
        } = curve.clone()
        else {
            unreachable!("only loops have no source")
        };
        cx.tasks().spawn(async move {
            let start = frames.next().await.time;
            loop {
                let frame = match fps {
                    Some(hz) => frames.next().max_rate(hz).await,
                    None => frames.next().await,
                };
                let cycles = (frame.time - start).as_secs_f32() * 1000. / ms;
                let phase = if yoyo {
                    let p = cycles % 2.;
                    if p > 1. { 2. - p } else { p }
                } else {
                    cycles.fract()
                };
                value.set(ease.at_native(phase as f64) as f32);
            }
        });
        return out;
    };
    let out = cx.state(cx.runtime().untracked(&source));
    let target = Rc::new(Cell::new(out.with_untracked(|v| *v)));
    let notify = Rc::new(Notify::default());
    let effect = {
        let (target, notify) = (target.clone(), notify.clone());
        cx.runtime().effect(move || {
            let next = source();
            if next != target.replace(next) {
                notify.notify();
            }
        })
    };
    cx.retain(effect);
    let value = out.clone();
    let read = move || Some(value.with_untracked(|v| *v));
    let value = out.clone();
    cx.tasks()
        .spawn(ease_on(curve, target, notify, frames, read, move |v| {
            value.set(v);
        }));
    out
}

/// Eases a value (read and written through `read` and `write`) to
/// `target` along `curve` each time `notify` says it moved, a frame at a
/// time: [`drive_from`]'s, and [`eased`]'s. Ends once `read` finds the
/// value gone.
#[cfg_attr(not(feature = "native"), allow(dead_code))]
async fn ease_on(
    curve: Curve,
    target: Rc<Cell<f32>>,
    notify: Rc<Notify>,
    frames: zgx::frame::FrameClock,
    read: impl Fn() -> Option<f32>,
    write: impl Fn(f32),
) {
    loop {
        notify.wait().await;
        // In f64: a spring between ±1e36 accelerates past f32's range.
        let mut velocity = 0_f64;
        let mut start: Option<(Instant, f32, f32)> = None;
        // When it last stepped: a spring steps by the time that passed, not by
        // a refresh interval a display reports (iOS's can be shorter than its
        // frames, and a frame can be late).
        let mut stepped: Option<Instant> = None;
        loop {
            let goal = target.get();
            let Some(current) = read() else { return };
            if current == goal {
                break;
            }
            let frame = frames.next().await;
            match &curve {
                Curve::Tween { ms, ease } => {
                    // A retarget mid-flight restarts from where it is.
                    let (t0, from, to) = match start {
                        Some(s) if s.2 == target.get() => s,
                        _ => *start.insert((frame.time, current, target.get())),
                    };
                    let t = (frame.time - t0).as_secs_f32() * 1000. / *ms;
                    write(if t >= 1. {
                        to
                    } else {
                        // In f64: `to - from` may pass f32's range.
                        let at = f64::from(from)
                            + (f64::from(to) - f64::from(from)) * ease.at_native(t as f64);
                        at as f32
                    });
                }
                Curve::Spring { stiffness, damping } => {
                    // The time since its last frame, at most a quarter second (a
                    // window back after a while catches up that much, not all of
                    // it at once); past a frame and a half, in steps no longer than
                    // a 120 Hz frame's: the same curve at 24 Hz as at 120, and
                    // stable whatever the gap.
                    let elapsed = stepped
                        .map_or(frame.interval, |last| {
                            frame.time.saturating_duration_since(last)
                        })
                        .as_secs_f64()
                        .min(0.25);
                    stepped = Some(frame.time);
                    let goal = target.get();
                    let (mut x, to) = (f64::from(read().unwrap_or(goal)), f64::from(goal));
                    // A frame on time at 40 Hz or faster is one step: only a late
                    // frame or a slower display's is cut up.
                    let on_time = elapsed <= frame.interval.as_secs_f64() * 1.5 && elapsed <= 0.025;
                    let steps = if on_time {
                        1.
                    } else {
                        (elapsed * 120.).ceil().max(1.)
                    };
                    let dt = elapsed / steps;
                    for _ in 0..steps as usize {
                        velocity += (-f64::from(*stiffness) * (x - to)
                            - f64::from(*damping) * velocity)
                            * dt;
                        x += velocity * dt;
                    }
                    let settle = 1e-3 * to.abs().max(1.);
                    // A value past f32's range (or none) lands on its
                    // goal: it can't be shown, and would never settle.
                    let settled = !((x as f32).is_finite() && velocity.is_finite())
                        || (x - to).abs() < settle && velocity.abs() < settle * 10.;
                    write(if settled { goal } else { x as f32 });
                    if settled {
                        velocity = 0.;
                    }
                }
                Curve::Loop { .. } => unreachable!("loops have no source"),
            }
        }
    }
}

/// A number state following `source` along `curve` (a tween's or a
/// spring's), mapped by `map`, eased a frame at a time on `frames` (none:
/// landing at once) as [`drive_from`]'s scalar is, with no component: for
/// what follows a number and outlives any view (a sound's gain). It eases
/// while anything holds the state; the task ends at the next change after.
#[cfg(feature = "native")]
pub(crate) fn eased(
    runtime: &zgx::reactive::Runtime,
    frames: Option<zgx::frame::FrameClock>,
    curve: Curve,
    source: impl Fn() -> f32 + 'static,
    map: impl Fn(f32) -> f64 + 'static,
    spawn: impl FnOnce(std::pin::Pin<Box<dyn std::future::Future<Output = ()>>>),
) -> Signal<f64> {
    let now = runtime.untracked(&source);
    let out = runtime.signal(map(now));
    // Where it is along its curve, unmapped; and where it goes.
    let at = Rc::new(Cell::new(now));
    let target = Rc::new(Cell::new(now));
    let notify = Rc::new(Notify::default());
    let effect = {
        let (target, notify) = (target.clone(), notify.clone());
        runtime.untracked(|| {
            runtime.effect(move || {
                let next = source();
                if next != target.replace(next) {
                    notify.notify();
                }
            })
        })
    };
    let held = out.downgrade();
    let read = {
        let (held, at) = (held.clone(), at.clone());
        move || held.upgrade().map(|_| at.get())
    };
    let write = move |v: f32| {
        at.set(v);
        if let Some(out) = held.upgrade() {
            out.set(map(v));
        }
    };
    spawn(Box::pin(async move {
        // The source followed as long as the task runs.
        let _effect = effect;
        match frames {
            Some(frames) => ease_on(curve, target, notify, frames, read, write).await,
            None => loop {
                notify.wait().await;
                if read().is_none() {
                    return;
                }
                write(target.get());
            },
        }
    }));
    out
}

/// `source` followed as it is, with nothing to ease it by.
#[cfg_attr(not(feature = "native"), allow(dead_code))]
fn followed<S: Fn() -> f32 + 'static>(cx: &mut Context, source: Option<S>) -> Signal<f32> {
    let Some(source) = source else {
        return cx.state(0_f32);
    };
    let out = cx.state(cx.runtime().untracked(&source));
    let value = out.clone();
    let effect = cx.runtime().effect(move || {
        let next = source();
        if value.with_untracked(|v| *v) != next {
            value.set(next);
        }
    });
    cx.retain(effect);
    out
}
