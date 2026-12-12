//! What a render takes and says, on the desktop and (with `video-render`)
//! in a page: its options, its report and its progress, and a composition
//! the caller builds.
use super::*;
use crate::take_view;
use std::time::Duration;
use zgx::{
    compose::{View, component},
    reactive::{Runtime, Signal},
};
use zgx_video::{
    RenderOptions, Report,
    compose::{Clock, RustComposition},
};

/// How to render a composition (zgx-video's `RenderOptions`); a zero is its
/// default.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct RawRenderOptions {
    /// Where it goes: a file, or for PNGs a directory or a path with `%04d`.
    pub output: RawStr,
    /// A script's, or a directory holding it (`zgx_video_render`).
    pub script: RawStr,
    /// Which of its compositions (empty: the first).
    pub composition: RawStr,
    /// What its props take over their defaults, as JSON (empty: none).
    pub props: RawStr,
    /// As `format_of` numbers it.
    pub format: u32,
    /// Pixels per point (1).
    pub scale: f32,
    /// Frames per second of the file (the composition's).
    pub fps: f64,
    /// Keep only frames `first` to `last` of the file (inclusive).
    pub ranged: bool,
    pub first: u64,
    pub last: u64,
    pub transparent: bool,
    /// Constant quality, lower better (16).
    pub quality: u32,
    /// Frames blended into each, for motion blur (1), over `shutter` of a
    /// frame's time (0.5).
    pub samples: u32,
    pub shutter: f64,
    pub mute: bool,
    /// Seconds a frame waits for what holds it (60).
    pub hold_timeout: f64,
    /// Chunks of frames rendered at once (1).
    pub concurrency: u32,
    /// Keep one frame in this many (1).
    pub every_nth: u64,
}
/// # Safety
/// Its texts are live for the call.
pub(super) unsafe fn render_options(o: &RawRenderOptions) -> Result<RenderOptions, String> {
    // SAFETY: the caller's.
    let (output, script, composition, props) = unsafe {
        (
            string(o.output),
            string(o.script),
            string(o.composition),
            string(o.props),
        )
    };
    let defaults = RenderOptions::default();
    Ok(RenderOptions {
        script: PathBuf::from(script),
        composition: (!composition.is_empty()).then_some(composition),
        output: PathBuf::from(output),
        format: format_of(o.format),
        props: json(&props)?,
        scale: if o.scale > 0. {
            o.scale
        } else {
            defaults.scale
        },
        fps: (o.fps > 0.).then_some(o.fps),
        frames: o.ranged.then_some((o.first, o.last)),
        transparent: o.transparent,
        quality: (o.quality > 0).then_some(o.quality),
        samples: o.samples.max(1),
        shutter: if o.shutter > 0. {
            o.shutter.min(1.)
        } else {
            defaults.shutter
        },
        mute: o.mute,
        hold_timeout: if o.hold_timeout > 0. {
            Duration::from_secs_f64(o.hold_timeout)
        } else {
            defaults.hold_timeout
        },
        concurrency: (o.concurrency as usize).max(1),
        every_nth: o.every_nth.max(1),
    })
}
/// What a render did.
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct RawReport {
    pub frames: u64,
    pub width: u32,
    pub height: u32,
    /// Seconds it took, and the frames a second it made.
    pub elapsed: f64,
    pub rate: f64,
}
pub(super) fn report(r: &Report) -> RawReport {
    RawReport {
        frames: r.frames,
        width: r.size.0,
        height: r.size.1,
        elapsed: r.elapsed.as_secs_f64(),
        rate: r.rate,
    }
}
/// How far a render has come, after each frame: false stops it.
pub type ProgressFn =
    unsafe extern "C" fn(data: *mut c_void, user: *mut c_void, done: u64, total: u64) -> bool;
/// Hears a render's report, once it's written.
pub type RenderDoneFn =
    unsafe extern "C" fn(data: *mut c_void, user: *mut c_void, report: *const RawReport);

/// A composition built by the caller: its measure.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct RawComposition {
    pub width: f32,
    pub height: f32,
    pub fps: f64,
    /// How many frames it has.
    pub duration: u64,
}
pub(super) fn composition(c: &RawComposition) -> RustComposition {
    RustComposition {
        width: c.width,
        height: c.height,
        fps: c.fps,
        duration: c.duration.max(1),
    }
}
/// A sequence's time: `frame` a number state (the composition's frame,
/// followed where it's read), less `offset`, for `duration` frames, at
/// `fps`.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct RawClock {
    pub frame: *const c_void,
    pub offset: f64,
    pub duration: f64,
    pub fps: f64,
}
/// Builds a composition's view on its stage's `runtime` (live while the
/// stage is), at the time `clock` gives: a view `zgx_view_build` made.
pub type ViewFn = unsafe extern "C" fn(
    data: *mut c_void,
    user: *mut c_void,
    runtime: *const Runtime,
    clock: *const RawClock,
) -> *mut View;

/// A stage's runtime, boxed where a pointer to it stays put while the stage
/// lives (the stage itself moves).
pub(super) type Kept = Rc<RefCell<Option<Box<Runtime>>>>;
/// `build`'s view for `clock`, its runtime kept in `kept`.
pub(super) fn built(
    build: ViewFn,
    data: *mut c_void,
    user: *mut c_void,
    kept: Kept,
    clock: Clock,
) -> View {
    component(move |cx| {
        let runtime = kept
            .borrow_mut()
            .get_or_insert_with(|| Box::new(cx.runtime()))
            .as_ref() as *const Runtime;
        // The clock's frame, lent to the build while the view lives.
        struct Lent(*const ());
        impl Drop for Lent {
            fn drop(&mut self) {
                // SAFETY: made by `into_raw` below, given back once.
                drop(unsafe { Signal::<f64>::from_raw(self.0) });
            }
        }
        let frame = clock.frame_signal().clone().into_raw();
        cx.retain(Lent(frame));
        let raw = RawClock {
            frame: frame.cast(),
            offset: clock.offset,
            duration: clock.duration,
            fps: clock.fps,
        };
        // SAFETY: the caller's: a view `zgx_view_build` made, or null.
        unsafe { take_view(build(data, user, runtime, &raw)) }
    })
}
/// Told true as a view render's work on the app's views begins (a call, or
/// in a page each of the page's turns it takes) and false as it ends: what
/// the app's builds run in is the render's in between, and its own outside.
pub type EnterFn = unsafe extern "C" fn(data: *mut c_void, user: *mut c_void, entering: bool);
pub(super) fn tell_entering(
    enter: Option<EnterFn>,
    data: *mut c_void,
    user: *mut c_void,
    entering: bool,
) {
    if let Some(enter) = enter {
        // SAFETY: the caller's.
        unsafe { enter(data, user, entering) }
    }
}

/// A still: a composition's frame, drawn.
pub struct Still(pub(super) zgx_video::Still);
/// Hears a still drawn, the caller's to let go (`zgx_video_still_release`).
pub type StillFn = unsafe extern "C" fn(data: *mut c_void, user: *mut c_void, still: *mut Still);
/// Hears that a file is written.
pub type WrittenFn = unsafe extern "C" fn(data: *mut c_void, user: *mut c_void);
/// `still` told to `done`, or let go if no one hears it.
///
/// # Safety
/// `still` is live and the caller's, `done` the caller's.
pub(super) unsafe fn told_still(
    still: *mut Still,
    done: Option<StillFn>,
    data: *mut c_void,
    user: *mut c_void,
) {
    match done {
        // SAFETY: the caller's.
        Some(done) => unsafe { done(data, user, still) },
        // SAFETY: the caller's: made by `Box::into_raw`.
        None => drop(unsafe { Box::from_raw(still) }),
    }
}
/// Its size in pixels, and its pixels (RGBA, a row at a time, `width * 4`
/// bytes a row), lent while it lives.
///
/// # Safety
/// `still` is live; `size` holds two.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_video_still_pixels(
    still: *const Still,
    size: *mut [u32; 2],
    len: *mut usize,
) -> *const u8 {
    // SAFETY: the caller's.
    let still = unsafe { &(*still).0 };
    // SAFETY: the caller's.
    unsafe {
        *size = [still.width, still.height];
        *len = still.pixels.len();
    }
    still.pixels.as_ptr()
}
/// # Safety
/// `still` came from `zgx_video_render_still` or its `_then`, let go once.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_video_still_release(still: *mut Still) {
    if !still.is_null() {
        // SAFETY: the caller's.
        drop(unsafe { Box::from_raw(still) });
    }
}
/// How to write a video (zgx-video's `EncodeOptions`).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct RawEncodeOptions {
    /// As `RawRenderOptions` numbers it (0: by `output`'s extension).
    pub format: u32,
    pub output: RawStr,
    pub width: u32,
    pub height: u32,
    pub fps: f64,
    /// Constant quality, lower better (16).
    pub quality: u32,
    /// A WAV to mux in (empty: none).
    pub audio: RawStr,
    /// The number a PNG sequence's first frame takes.
    pub first_index: usize,
}
