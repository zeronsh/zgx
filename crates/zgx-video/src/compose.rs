//! Compositions in Rust: what `require("@video")` gives a script, for views.
//!
//! ```no_run
//! use zgx::compose::prelude::*;
//! use zgx_video::compose::{RustComposition, sequence};
//!
//! let composition = RustComposition { width: 1280., height: 720., fps: 30., duration: 90 };
//! let options = zgx_video::RenderOptions { output: "out.mp4".into(), ..Default::default() };
//! zgx_video::compose::render_view(&composition, &options, |_clock| {
//!     div().size(1280., 720.).child(sequence(10., None, |local| {
//!         text("Hello").reactive_style(move || {
//!             Styles::new().opacity(local.map(&[0., 20.], &[0., 1.], Default::default()) as f32)
//!         })
//!     }))
//! }, |_| true).unwrap();
//! ```
use crate::film::{Film, Player, Ticks};
use crate::render::{self, Progress, RenderOptions, Report};
use crate::stage::{Stage, StageOptions};
use std::rc::Rc;
use zgx::compose::{View, component, provide};
use zgx::reactive::Signal;
use zgx::scene::Color;

// Time as the frame drives it, here for compositions.
pub use crate::motion::{Ease, Interpolate, Spring, eases, interpolate, spring};

/// A video in Rust: its measure.
#[derive(Clone, Copy, Debug)]
pub struct RustComposition {
    /// Width, in points.
    pub width: f32,
    /// Height, in points.
    pub height: f32,
    /// Frames per second.
    pub fps: f64,
    /// How many frames it has.
    pub duration: u64,
}

/// The frame, from the start of a sequence: `get` read in a binding follows it.
#[derive(Clone)]
pub struct Clock {
    frame: Signal<f64>,
    /// Where its time starts, in the composition's frames.
    pub offset: f64,
    /// How long it lasts, in frames.
    pub duration: f64,
    /// Frames per second.
    pub fps: f64,
}
impl Clock {
    /// The frame, followed where it's read.
    pub fn get(&self) -> f64 {
        self.frame.get() - self.offset
    }
    /// The time since its start, in seconds, followed where it's read.
    pub fn seconds(&self) -> f64 {
        self.get() / self.fps
    }
    /// From 0 at its start to 1 at its end, followed where it's read.
    pub fn progress(&self) -> f64 {
        (self.get() / (self.duration - 1.).max(1.)).clamp(0., 1.)
    }
    /// [`interpolate`] of the frame, followed where it's read.
    pub fn map(&self, input: &[f64], output: &[f64], options: Interpolate) -> f64 {
        interpolate(self.get(), input, output, options)
    }
    /// [`spring`] at the frame, followed where it's read.
    pub fn spring(&self, config: &Spring) -> f64 {
        spring(self.get(), self.fps, config)
    }
    /// The composition's frame, as the state it is (less no offset): for
    /// bindings handing it to views built in another language.
    #[doc(hidden)]
    pub fn frame_signal(&self) -> &Signal<f64> {
        &self.frame
    }
}

/// The clock of the sequence `cx` is built in.
pub fn clock_of(cx: &zgx::compose::Context) -> Clock {
    (*cx.service::<Clock>()).clone()
}

/// Shows what `build` makes only from frame `from` for `duration` frames (on
/// to the end, if `None`), its time starting then. What starts as it mounts
/// starts then.
pub fn sequence(
    from: f64,
    duration: Option<f64>,
    build: impl FnMut(Clock) -> View + 'static,
) -> View {
    component(move |cx| {
        let parent = clock_of(cx);
        let clock = Clock {
            frame: parent.frame.clone(),
            offset: parent.offset + from,
            duration: duration.unwrap_or(f64::INFINITY),
            fps: parent.fps,
        };
        let shown = clock.clone();
        let mut build = build;
        zgx::compose::div().child_when(
            move || {
                let at = shown.get();
                (at >= 0. && at < shown.duration).then_some(())
            },
            move |(), _| provide(clock.clone(), build(clock.clone())),
        )
    })
}

/// `composition`'s stage with `build`'s view, as [`crate::render()`] plays it.
pub fn film(
    composition: &RustComposition,
    options: &RenderOptions,
    background: Color,
    build: impl FnOnce(Clock) -> View + 'static,
) -> Result<Film, String> {
    let ticks = Ticks::of(options.timing(), composition.fps);
    let mut setter = None;
    let fps = composition.fps;
    let duration = composition.duration;
    let stage = Stage::new(
        StageOptions {
            width: composition.width,
            height: composition.height,
            fps: ticks.stage_fps(),
            scale: options.scale,
            background,
            ..Default::default()
        },
        |setting| {
            let frame = setting.runtime.signal(0f64);
            setter = Some(frame.clone());
            let clock = Clock {
                frame,
                offset: 0.,
                duration: duration as f64,
                fps,
            };
            Ok(provide(clock.clone(), component(move |_| build(clock))))
        },
    )?;
    let frame: Rc<Signal<f64>> = Rc::new(setter.expect("built with the stage"));
    Film::new(
        stage,
        ticks,
        fps,
        duration,
        Player {
            set_frame: Box::new(move |at| {
                frame.set(at);
            }),
            check: Box::new(|| Ok(())),
            holds: Box::new(Vec::new),
            after_step: Box::new(|| Ok(false)),
        },
    )
}

/// Render `build`'s view to `options.output`, as [`crate::render()`] does a script.
pub fn render_view(
    composition: &RustComposition,
    options: &RenderOptions,
    build: impl FnOnce(Clock) -> View + 'static,
    progress: impl FnMut(Progress) -> bool,
) -> Result<Report, String> {
    render::render_film(options, progress, |background| {
        film(composition, options, background, build)
    })
    .map(|(report, _)| report)
}
