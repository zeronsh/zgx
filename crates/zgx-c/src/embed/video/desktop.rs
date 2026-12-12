//! What draws or writes a video's frames, on the desktop: renders, stills,
//! stages, films, the encoder and joining its files, a script followed as
//! it's saved, and a player drawing its frames on a thread of its own. A
//! page has no GPU to draw them with nor disk to write them to.
use super::*;
use crate::take_view;
use std::time::Duration;
use zgx::{
    compose::{View, component},
    reactive::{Runtime, Signal},
    scene::Color,
};
use zgx_video::{
    Film, Progress, RenderOptions, Report, ScriptStage, Stage, StageOptions,
    compose::{self as video, Clock, RustComposition},
    encode::{EncodeOptions, Sink},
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
unsafe fn render_options(o: &RawRenderOptions) -> Result<RenderOptions, String> {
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
/// How a render's frames become a file's.
fn timing_of(o: &RawRenderOptions) -> Timing {
    Timing {
        fps: (o.fps > 0.).then_some(o.fps),
        samples: o.samples.max(1),
        shutter: if o.shutter > 0. {
            o.shutter.min(1.)
        } else {
            0.5
        },
    }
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
fn report(r: &Report) -> RawReport {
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
fn heard(
    progress: Option<ProgressFn>,
    data: *mut c_void,
    user: *mut c_void,
) -> impl FnMut(Progress) -> bool {
    move |p| match progress {
        // SAFETY: the caller's.
        Some(f) => unsafe { f(data, user, p.done, p.total) },
        None => true,
    }
}
fn rendered(
    made: Result<Report, String>,
    out: *mut RawReport,
    error: Option<TextFn>,
    data: *mut c_void,
    user: *mut c_void,
) -> bool {
    match made {
        Ok(r) => {
            if !out.is_null() {
                // SAFETY: the caller's.
                unsafe { *out = report(&r) };
            }
            true
        }
        Err(message) => {
            tell(error, data, user, &message);
            false
        }
    }
}

/// Renders the composition of the script `options` names to its output;
/// `progress` (if given) hears after each frame and stops it by returning
/// false. What it did into `out`; false, and why to `error`, if it failed.
///
/// # Safety
/// `options` points to one whose texts are live for the call; `out` is null
/// or points to one.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_video_render(
    options: *const RawRenderOptions,
    progress: Option<ProgressFn>,
    error: Option<TextFn>,
    data: *mut c_void,
    user: *mut c_void,
    out: *mut RawReport,
) -> bool {
    // SAFETY: the caller's.
    let made = unsafe { render_options(&*options) }
        .and_then(|o| zgx_video::render(&o, heard(progress, data, user)));
    rendered(made, out, error, data, user)
}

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
fn composition(c: &RawComposition) -> RustComposition {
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
type Kept = Rc<RefCell<Option<Box<Runtime>>>>;
/// `build`'s view for `clock`, its runtime kept in `kept`.
fn built(build: ViewFn, data: *mut c_void, user: *mut c_void, kept: Kept, clock: Clock) -> View {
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

/// Renders `composition`, `build`'s view at each frame, to `options`'
/// output (its script and composition unused), as `zgx_video_render` does a
/// script's.
///
/// # Safety
/// As `zgx_video_render`; `build` may be called with `data` and `user`
/// during the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_video_render_view(
    c: *const RawComposition,
    options: *const RawRenderOptions,
    build: ViewFn,
    progress: Option<ProgressFn>,
    error: Option<TextFn>,
    data: *mut c_void,
    user: *mut c_void,
    out: *mut RawReport,
) -> bool {
    // Its stage's runtime, kept past the stage: the view's own hold on it
    // goes as the stage tears down, which must not be the last.
    let kept = Kept::default();
    let held = kept.clone();
    // SAFETY: the caller's.
    let (c, options) = (composition(unsafe { &*c }), unsafe {
        render_options(&*options)
    });
    let made = options.and_then(|o| {
        video::render_view(
            &c,
            &o,
            move |clock| built(build, data, user, held, clock),
            heard(progress, data, user),
        )
    });
    drop(kept);
    rendered(made, out, error, data, user)
}

/// A still: a composition's frame, drawn.
pub struct Still(zgx_video::Still);
/// Frame `frame` of the script's composition `options` names, drawn as a
/// render of the whole would draw it, encoding nothing; with `max_width`
/// above 0, no wider than that many pixels. Null, and why to `error`, if it
/// couldn't be.
///
/// # Safety
/// As `zgx_video_render`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_video_render_still(
    options: *const RawRenderOptions,
    frame: u64,
    max_width: u32,
    error: Option<TextFn>,
    data: *mut c_void,
    user: *mut c_void,
) -> *mut Still {
    // SAFETY: the caller's.
    let made = unsafe { render_options(&*options) }
        .and_then(|o| zgx_video::render_still(&o, frame, (max_width > 0).then_some(max_width)));
    match made {
        Ok(still) => Box::into_raw(Box::new(Still(still))),
        Err(message) => {
            tell(error, data, user, &message);
            std::ptr::null_mut()
        }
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
/// Writes it as a PNG at `path`; false, and why to `error`, if it couldn't.
///
/// # Safety
/// `still` is live; `path` is live for the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_video_still_write_png(
    still: *const Still,
    path: RawStr,
    error: Option<TextFn>,
    data: *mut c_void,
    user: *mut c_void,
) -> bool {
    // SAFETY: the caller's.
    let (still, path) = unsafe { (&(*still).0, string(path)) };
    match still.write_png(Path::new(&path)) {
        Ok(()) => true,
        Err(message) => {
            tell(error, data, user, &message);
            false
        }
    }
}
/// # Safety
/// `still` came from `zgx_video_render_still`, let go once.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_video_still_release(still: *mut Still) {
    if !still.is_null() {
        // SAFETY: the caller's.
        drop(unsafe { Box::from_raw(still) });
    }
}

// Stages and films.

/// A stage's size and pace (zgx-video's `StageOptions`).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct RawStageOptions {
    pub width: f32,
    pub height: f32,
    pub fps: f64,
    /// Pixels per point (1).
    pub scale: f32,
    /// What's behind the view, 0xRRGGBBAA: transparent keeps its alpha.
    pub background: u32,
    /// Font files its text may name, beside the system's.
    pub fonts: *const RawStr,
    pub font_count: usize,
}
fn color(rgba: u32) -> Color {
    let [r, g, b, a] = rgba.to_be_bytes();
    Color(r, g, b, a)
}
/// A view on a virtual clock of its own, drawn offscreen a frame at a time,
/// and its runtime: the stage first, so a film's stage is lent as one.
#[repr(C)]
pub struct VideoStage {
    stage: Stage,
    _runtime: Box<Runtime>,
}
/// Builds a stage's view on its `runtime`.
pub type StageFn = unsafe extern "C" fn(
    data: *mut c_void,
    user: *mut c_void,
    runtime: *const Runtime,
) -> *mut View;
/// `build`'s view on a stage of its own, mounted, laid out and standing at
/// frame 0; null, and why to `error`, if it couldn't be. The thread's clock
/// is the stage's while it lives: one stage a thread at a time.
///
/// # Safety
/// `options` points to one whose fonts are live for the call; `build` is
/// called with `data` and `user` during it.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_video_stage_new(
    options: *const RawStageOptions,
    build: StageFn,
    error: Option<TextFn>,
    data: *mut c_void,
    user: *mut c_void,
) -> *mut VideoStage {
    // SAFETY: the caller's.
    let o = unsafe { &*options };
    let mut fonts = Vec::new();
    for i in 0..o.font_count {
        // SAFETY: the caller's: `font_count` texts.
        let path = unsafe { string(*o.fonts.add(i)) };
        match std::fs::read(&path)
            .map_err(|e| e.to_string())
            .and_then(|b| zgx_gpu::text::FontData::new(b).map_err(str::to_owned))
        {
            Ok(font) => fonts.push(font),
            Err(message) => {
                tell(error, data, user, &format!("{path}: {message}"));
                return std::ptr::null_mut();
            }
        }
    }
    let options = StageOptions {
        width: o.width,
        height: o.height,
        fps: if o.fps > 0. { o.fps } else { 30. },
        scale: if o.scale > 0. { o.scale } else { 1. },
        background: color(o.background),
        fonts,
    };
    let mut runtime = None;
    let made = Stage::new(options, |setting| {
        let kept = Box::new(setting.runtime.clone());
        let at: *const Runtime = &*kept;
        runtime = Some(kept);
        // SAFETY: the caller's.
        Ok(unsafe { take_view(build(data, user, at)) })
    });
    match (made, runtime) {
        (Ok(stage), Some(runtime)) => Box::into_raw(Box::new(VideoStage {
            stage,
            _runtime: runtime,
        })),
        (Err(message), _) => {
            tell(error, data, user, &message);
            std::ptr::null_mut()
        }
        (Ok(_), None) => std::ptr::null_mut(),
    }
}
/// # Safety
/// `stage` is live.
unsafe fn staged<'a>(stage: *mut VideoStage) -> &'a mut Stage {
    // SAFETY: the caller's: a `VideoStage` (its stage first) or a film's
    // stage lent.
    unsafe { &mut *stage.cast::<Stage>() }
}
/// The frame it stands at.
///
/// # Safety
/// `stage` is live.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_video_stage_frame(stage: *mut VideoStage) -> u64 {
    // SAFETY: the caller's.
    unsafe { staged(stage) }.frame()
}
/// Its time at `frame`, in seconds.
///
/// # Safety
/// `stage` is live.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_video_stage_time_of(stage: *mut VideoStage, frame: u64) -> f64 {
    // SAFETY: the caller's.
    unsafe { staged(stage) }.time_of(frame).as_secs_f64()
}
/// Its size in pixels.
///
/// # Safety
/// `stage` is live; `out` holds two.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_video_stage_pixel_size(stage: *mut VideoStage, out: *mut [u32; 2]) {
    // SAFETY: the caller's.
    let (w, h) = unsafe { staged(stage) }.pixel_size();
    // SAFETY: the caller's.
    unsafe { *out = [w, h] };
}
/// Moves on a frame (`to` false), or to frame `frame` (`to` true; behind
/// it stays), drawing nothing; false, and why to `error`, if the view
/// failed.
///
/// # Safety
/// `stage` is live.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_video_stage_step(
    stage: *mut VideoStage,
    to: bool,
    frame: u64,
    error: Option<TextFn>,
    data: *mut c_void,
    user: *mut c_void,
) -> bool {
    // SAFETY: the caller's.
    let stage = unsafe { staged(stage) };
    let stepped = if to {
        stage.step_to(frame)
    } else {
        stage.step()
    };
    stepped
        .map_err(|message| tell(error, data, user, &message))
        .is_ok()
}
/// Runs what is due without moving its clock (posted work, effects).
///
/// # Safety
/// `stage` is live.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_video_stage_settle(stage: *mut VideoStage) {
    // SAFETY: the caller's.
    unsafe { staged(stage) }.settle();
}
/// Draws the frame it stands at into `out` (RGBA, premultiplied, `width *
/// height * 4` bytes, as `zgx_video_stage_pixel_size` measures); false,
/// and why to `error`, if it couldn't or `len` is short.
///
/// # Safety
/// `stage` is live; `out` holds `len` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_video_stage_draw(
    stage: *mut VideoStage,
    out: *mut u8,
    len: usize,
    error: Option<TextFn>,
    data: *mut c_void,
    user: *mut c_void,
) -> bool {
    // SAFETY: the caller's.
    let stage = unsafe { staged(stage) };
    let mut pixels = Vec::new();
    let drawn = stage.draw(&mut pixels).map_err(|e| e.to_string());
    // SAFETY: the caller's.
    unsafe { copied(drawn, &pixels, out, len, error, data, user) }
}
/// `pixels` into `out`, if they were drawn and fit.
///
/// # Safety
/// `out` holds `len` bytes.
unsafe fn copied(
    drawn: Result<(), String>,
    pixels: &[u8],
    out: *mut u8,
    len: usize,
    error: Option<TextFn>,
    data: *mut c_void,
    user: *mut c_void,
) -> bool {
    let fits = drawn.and_then(|()| {
        if pixels.len() > len {
            Err(format!("{} bytes to draw into {len}", pixels.len()))
        } else {
            Ok(())
        }
    });
    match fits {
        Ok(()) => {
            // SAFETY: the caller's: `len` bytes, no fewer than these.
            unsafe { std::ptr::copy_nonoverlapping(pixels.as_ptr(), out, pixels.len()) };
            true
        }
        Err(message) => {
            tell(error, data, user, &message);
            false
        }
    }
}
/// # Safety
/// `stage` came from `zgx_video_stage_new`, let go once.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_video_stage_release(stage: *mut VideoStage) {
    if !stage.is_null() {
        // SAFETY: the caller's.
        drop(unsafe { Box::from_raw(stage) });
    }
}

/// A composition's frames of a file on a stage: the caller's view, or a
/// script's.
pub enum VideoFilm {
    View(Box<Film>, Kept),
    Script(Box<ScriptStage>),
}
impl VideoFilm {
    fn film(&mut self) -> &mut Film {
        match self {
            Self::View(film, _) => film.as_mut(),
            Self::Script(stage) => &mut stage.film,
        }
    }
}
/// `composition`, `build`'s view at each frame, as a film of the file
/// `options` describe (its timing, scale and background), standing at its
/// first frame; null, and why to `error`, if it couldn't be.
///
/// # Safety
/// As `zgx_video_render_view`; `build` may be called while the film lives.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_video_film_new(
    c: *const RawComposition,
    options: *const RawRenderOptions,
    build: ViewFn,
    error: Option<TextFn>,
    data: *mut c_void,
    user: *mut c_void,
) -> *mut VideoFilm {
    let kept = Kept::default();
    let held = kept.clone();
    // SAFETY: the caller's.
    let (c, options) = (composition(unsafe { &*c }), unsafe {
        render_options(&*options)
    });
    let made = options.and_then(|o| {
        let background = if o.transparent {
            Color(0, 0, 0, 0)
        } else {
            Color(0, 0, 0, 255)
        };
        video::film(&c, &o, background, move |clock| {
            built(build, data, user, held, clock)
        })
    });
    match made {
        Ok(film) => Box::into_raw(Box::new(VideoFilm::View(Box::new(film), kept))),
        Err(message) => {
            tell(error, data, user, &message);
            std::ptr::null_mut()
        }
    }
}
/// The script's composition `options` names as a film (zgx-video's
/// `ScriptStage`), given its props, scale and timing; null, and why to
/// `error`, if it couldn't be.
///
/// # Safety
/// As `zgx_video_render`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_video_film_of_script(
    options: *const RawRenderOptions,
    error: Option<TextFn>,
    data: *mut c_void,
    user: *mut c_void,
) -> *mut VideoFilm {
    // SAFETY: the caller's.
    let raw = unsafe { &*options };
    // SAFETY: the caller's.
    let made = unsafe { render_options(raw) }.and_then(|o| {
        let background = if o.transparent {
            Color(0, 0, 0, 0)
        } else {
            Color(0, 0, 0, 255)
        };
        ScriptStage::new(
            &o.script,
            o.composition.as_deref(),
            &o.props,
            o.scale,
            background,
            timing_of(raw),
        )
    });
    match made {
        Ok(stage) => Box::into_raw(Box::new(VideoFilm::Script(Box::new(stage)))),
        Err(message) => {
            tell(error, data, user, &message);
            std::ptr::null_mut()
        }
    }
}
/// # Safety
/// `film` is live.
unsafe fn filmed<'a>(film: *mut VideoFilm) -> &'a mut Film {
    // SAFETY: the caller's.
    unsafe { &mut *film }.film()
}

/// Its ticks, how many frames its file has, and the one it stands at.
///
/// # Safety
/// `film` is live; `out` is null or points to one.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_video_film_frames(
    film: *mut VideoFilm,
    out: *mut RawTicks,
    at: *mut u64,
) -> u64 {
    // SAFETY: the caller's.
    let film = unsafe { filmed(film) };
    if !out.is_null() {
        // SAFETY: the caller's.
        unsafe { *out = ticks(film.ticks()) };
    }
    if !at.is_null() {
        // SAFETY: the caller's.
        unsafe { *at = film.output_frame() };
    }
    film.output_frames()
}
/// Its stage, lent while it lives (`zgx_video_stage_*` but release).
///
/// # Safety
/// `film` is live.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_video_film_stage(film: *mut VideoFilm) -> *mut VideoStage {
    // SAFETY: the caller's. Lent as a `VideoStage`, whose stage is first:
    // only its stage is reached through it.
    std::ptr::from_mut(&mut unsafe { filmed(film) }.stage).cast()
}
/// Moves to the file's frame `frame` (`composition` false) or on until it
/// has stood at the composition's (true), drawing nothing; false, and why
/// to `error`, if the view failed.
///
/// # Safety
/// `film` is live.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_video_film_step_to(
    film: *mut VideoFilm,
    frame: u64,
    composition: bool,
    error: Option<TextFn>,
    data: *mut c_void,
    user: *mut c_void,
) -> bool {
    // SAFETY: the caller's.
    let film = unsafe { filmed(film) };
    let stepped = if composition {
        film.step_to_composition_frame(frame)
    } else {
        film.step_to(frame)
    };
    stepped
        .map_err(|message| tell(error, data, user, &message))
        .is_ok()
}
/// Whether its stage's ticks are longer than the composition's frames, so
/// it may never stand inside some.
///
/// # Safety
/// `film` is live.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_video_film_skips_frames(film: *mut VideoFilm) -> bool {
    // SAFETY: the caller's.
    unsafe { filmed(film) }.skips_frames()
}
/// The file's frame `frame`, drawn into `out` (RGBA, premultiplied, as its
/// stage measures): its samples blended, what holds it waited for up to
/// `hold_timeout` seconds; false, and why to `error`, if it couldn't be.
///
/// # Safety
/// `film` is live; `out` holds `len` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_video_film_draw(
    film: *mut VideoFilm,
    frame: u64,
    hold_timeout: f64,
    out: *mut u8,
    len: usize,
    error: Option<TextFn>,
    data: *mut c_void,
    user: *mut c_void,
) -> bool {
    // SAFETY: the caller's.
    let film = unsafe { filmed(film) };
    let mut pixels = Vec::new();
    let timeout = Duration::from_secs_f64(if hold_timeout > 0. { hold_timeout } else { 60. });
    let drawn = film.draw_output(frame, &mut pixels, timeout);
    // SAFETY: the caller's.
    unsafe { copied(drawn, &pixels, out, len, error, data, user) }
}
/// A script's film: the composition it plays, as `zgx_video_compositions`
/// tells one; false for the caller's view.
///
/// # Safety
/// `film` is live.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_video_film_composition(
    film: *mut VideoFilm,
    f: CompositionFn,
    data: *mut c_void,
    user: *mut c_void,
) -> bool {
    // SAFETY: the caller's.
    match unsafe { &*film } {
        VideoFilm::Script(stage) => {
            tell_composition(f, data, user, stage.composition());
            true
        }
        VideoFilm::View(..) => false,
    }
}

/// A script's film: the sequences it has shown so far, each to `f`.
///
/// # Safety
/// `film` is live.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_video_film_tracks(
    film: *mut VideoFilm,
    f: TrackFn,
    data: *mut c_void,
    user: *mut c_void,
) {
    // SAFETY: the caller's.
    if let VideoFilm::Script(stage) = unsafe { &*film } {
        for t in stage.tracks() {
            let duration = t.duration.map_or(-1, |d| d as i64);
            // SAFETY: the caller's.
            unsafe { f(data, user, t.name.as_ptr(), t.name.len(), t.from, duration) };
        }
    }
}

/// Hears a placed sound, lent for the call.
pub type AudioClipFn =
    unsafe extern "C" fn(data: *mut c_void, user: *mut c_void, clip: *const RawAudioClip);
/// A script's film: the sounds it has placed so far, each to `f`.
///
/// # Safety
/// `film` is live.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_video_film_audio(
    film: *mut VideoFilm,
    f: AudioClipFn,
    data: *mut c_void,
    user: *mut c_void,
) {
    // SAFETY: the caller's.
    if let VideoFilm::Script(stage) = unsafe { &*film } {
        for c in stage.audio() {
            let src = c.src.to_string_lossy();
            let volumes = c.volumes.as_deref().unwrap_or(&[]);
            let raw = RawAudioClip {
                src: lend(&src),
                from: c.from,
                timed: c.duration.is_some(),
                duration: c.duration.unwrap_or(0),
                trim: c.trim,
                volume: c.volume,
                fade_in: c.fade_in,
                fade_out: c.fade_out,
                looped: c.looped,
                optional: c.optional,
                volumes: volumes.as_ptr(),
                volumes_len: volumes.len(),
            };
            // SAFETY: the caller's.
            unsafe { f(data, user, &raw) };
        }
    }
}
/// # Safety
/// `film` came from `zgx_video_film_new` or `_of_script`, let go once.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_video_film_release(film: *mut VideoFilm) {
    if !film.is_null() {
        // SAFETY: the caller's.
        drop(unsafe { Box::from_raw(film) });
    }
}

/// Joins `parts` (`len` paths, segments of one encoding in `format`, in
/// order) into `output` without encoding them again, muxing the WAV at
/// `audio` in if given (empty: none). False, and why to `error`, if ffmpeg
/// couldn't.
///
/// # Safety
/// `parts` is `len` texts, live for the call, as the others are.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_video_concat(
    parts: *const RawStr,
    len: usize,
    output: RawStr,
    format: u32,
    audio: RawStr,
    error: Option<TextFn>,
    data: *mut c_void,
    user: *mut c_void,
) -> bool {
    let Some(format) = format_of(format) else {
        tell(error, data, user, "no such format");
        return false;
    };
    let parts: Vec<PathBuf> = match len {
        0 => Vec::new(),
        // SAFETY: the caller's.
        n => unsafe { std::slice::from_raw_parts(parts, n) }
            .iter()
            .map(|p| PathBuf::from(unsafe { string(*p) }))
            .collect(),
    };
    // SAFETY: the caller's.
    let (output, audio) = unsafe { (string(output), string(audio)) };
    let audio = (!audio.is_empty()).then(|| PathBuf::from(audio));
    match zgx_video::encode::concat(&parts, Path::new(&output), format, audio.as_deref()) {
        Ok(()) => true,
        Err(why) => {
            tell(error, data, user, &why);
            false
        }
    }
}

/// The file the script at `path` starts at, to `f`: `path` if a file, else
/// the directory's `video.luau`, `app.luau`, `main.luau` or `init.luau`.
/// False, and why to `error`, with none.
///
/// # Safety
/// `path` is live for the call; `f` and `error` are called during it.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_video_entry_of(
    path: RawStr,
    f: TextFn,
    error: Option<TextFn>,
    data: *mut c_void,
    user: *mut c_void,
) -> bool {
    // SAFETY: the caller's.
    match zgx_video::script::entry_of(Path::new(&unsafe { string(path) })) {
        Ok(entry) => {
            let entry = entry.to_string_lossy();
            // SAFETY: the caller's.
            unsafe { f(data, user, entry.as_ptr(), entry.len()) };
            true
        }
        Err(why) => {
            tell(error, data, user, &why);
            false
        }
    }
}

// Following a script as it's saved.

/// A script followed as it's saved (zgx-video's `ScriptWatch`), until
/// [`zgx_video_watch_release`].
pub struct Watch {
    watch: zgx_video::script::ScriptWatch,
    stop: Rc<Stop>,
}
/// Whether a task is to end, and what wakes it to.
#[derive(Default)]
struct Stop {
    stopped: std::cell::Cell<bool>,
    waker: RefCell<Option<std::task::Waker>>,
}
/// `task`, until its stop says so: it ends then, letting what it holds go.
struct Until<F> {
    task: std::pin::Pin<Box<F>>,
    stop: Rc<Stop>,
}
impl<F: std::future::Future<Output = ()>> std::future::Future for Until<F> {
    type Output = ();
    fn poll(
        mut self: std::pin::Pin<&mut Self>,
        cx: &mut std::task::Context<'_>,
    ) -> std::task::Poll<()> {
        if self.stop.stopped.get() {
            return std::task::Poll::Ready(());
        }
        *self.stop.waker.borrow_mut() = Some(cx.waker().clone());
        self.task.as_mut().poll(cx)
    }
}
/// A watch's calls and words, and what lets them go (once, as the last
/// holder drops).
struct Words {
    listed: crate::Callback,
    failed: Option<TextFn>,
    data: *mut c_void,
    user: *mut c_void,
    free: Option<crate::Callback>,
}
impl Drop for Words {
    fn drop(&mut self) {
        if let Some(free) = self.free {
            // SAFETY: the caller's: called once, as they are let go.
            unsafe { free(self.data, self.user) }
        }
    }
}

/// Follows the script at `script` (a file, or a directory holding
/// `video.luau`) as it's saved: it's loaded again, showing nothing, when a
/// file of it changes, which the system says (nothing polls), on this
/// thread's tasks (an app's, or a headless interface's once it mounts).
/// `listed` is told as each load lists its compositions
/// (read them with `zgx_video_watch_compositions`), the first during this
/// call; `failed` a load's error. Null, why to `error` and `free` called,
/// if there's no script there.
///
/// # Safety
/// `script` is live for the call; `listed`, `failed` and `error` may be
/// called with `data` and `user` until `free` has been, which is after
/// [`zgx_video_watch_release`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_video_watch_new(
    script: RawStr,
    listed: crate::Callback,
    failed: Option<TextFn>,
    error: Option<TextFn>,
    data: *mut c_void,
    user: *mut c_void,
    free: Option<crate::Callback>,
) -> *mut Watch {
    let words = Rc::new(Words {
        listed,
        failed,
        data,
        user,
        free,
    });
    let (heard, said) = (words.clone(), words.clone());
    // SAFETY: the caller's.
    let script = unsafe { string(script) };
    let made = zgx_video::script::ScriptWatch::new(
        Path::new(&script),
        // SAFETY: the caller's.
        move |_| unsafe { (heard.listed)(heard.data, heard.user) },
        move |why| tell(said.failed, said.data, said.user, why),
    );
    match made {
        Ok(watch) => {
            let stop = Rc::new(Stop::default());
            zgx_script::native::areas::reactive::spawn(Until {
                task: Box::pin(watch.follow()),
                stop: stop.clone(),
            });
            Box::into_raw(Box::new(Watch { watch, stop }))
        }
        Err(why) => {
            tell(error, data, user, &why);
            std::ptr::null_mut()
        }
    }
}

/// What the script last declared, each to `each`: how many.
///
/// # Safety
/// `watch` is live; `each` is called during the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_video_watch_compositions(
    watch: *const Watch,
    each: CompositionFn,
    data: *mut c_void,
    user: *mut c_void,
) -> usize {
    // SAFETY: the caller's.
    let list = unsafe { &*watch }.watch.compositions();
    for c in &list {
        tell_composition(each, data, user, c);
    }
    list.len()
}

/// Stops following, and lets the watch go (its `free` once its task has
/// ended).
///
/// # Safety
/// `watch` is live, and isn't used again.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_video_watch_release(watch: *mut Watch) {
    // SAFETY: the caller's.
    let watch = unsafe { Box::from_raw(watch) };
    watch.stop.stopped.set(true);
    if let Some(waker) = watch.stop.waker.take() {
        waker.wake();
    }
}

/// ffmpeg's path, to `f`: false if there's none (on the PATH, or where a
/// package manager puts it).
///
/// # Safety
/// `f` is called during the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_video_ffmpeg(f: TextFn, data: *mut c_void, user: *mut c_void) -> bool {
    match zgx_video::encode::ffmpeg() {
        Some(path) => {
            let path = path.to_string_lossy();
            // SAFETY: the caller's.
            unsafe { f(data, user, path.as_ptr(), path.len()) };
            true
        }
        None => false,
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
/// Starts writing a video, frames going to an encoder on a thread of its
/// own; null, and why to `error`, if it couldn't.
///
/// # Safety
/// `options` points to one whose texts are live for the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_video_sink_start(
    options: *const RawEncodeOptions,
    error: Option<TextFn>,
    data: *mut c_void,
    user: *mut c_void,
) -> *mut Sink {
    // SAFETY: the caller's.
    let (o, output, audio) = unsafe {
        (
            &*options,
            string((*options).output),
            string((*options).audio),
        )
    };
    let format = format_of(o.format)
        .or_else(|| Format::of_path(Path::new(&output)))
        .ok_or_else(|| format!("{output}: say which format"));
    let started = format.and_then(|format| {
        Sink::start(EncodeOptions {
            format,
            output: PathBuf::from(&output),
            size: (o.width, o.height),
            fps: o.fps,
            quality: (o.quality > 0).then_some(o.quality),
            audio: (!audio.is_empty()).then(|| PathBuf::from(audio)),
            first_index: o.first_index,
        })
    });
    match started {
        Ok(sink) => Box::into_raw(Box::new(sink)),
        Err(message) => {
            tell(error, data, user, &message);
            std::ptr::null_mut()
        }
    }
}
/// Queues a frame (RGBA, premultiplied, `width * height * 4` bytes),
/// waiting while the encoder is behind; false, and why to `error`, if it
/// stopped.
///
/// # Safety
/// `sink` is live; `pixels` holds `len` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_video_sink_push(
    sink: *mut Sink,
    pixels: *const u8,
    len: usize,
    error: Option<TextFn>,
    data: *mut c_void,
    user: *mut c_void,
) -> bool {
    // SAFETY: the caller's.
    let sink = unsafe { &mut *sink };
    let mut frame = sink.buffer();
    frame.clear();
    // SAFETY: the caller's.
    frame.extend_from_slice(unsafe { bytes(pixels, len) });
    sink.push(frame)
        .map_err(|message| tell(error, data, user, &message))
        .is_ok()
}
/// Every frame sent: waits for the file, and lets go of `sink`; false, and
/// why to `error`, if it couldn't be written.
///
/// # Safety
/// `sink` came from `zgx_video_sink_start`, finished once.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_video_sink_finish(
    sink: *mut Sink,
    error: Option<TextFn>,
    data: *mut c_void,
    user: *mut c_void,
) -> bool {
    // SAFETY: the caller's.
    let sink = unsafe { Box::from_raw(sink) };
    sink.finish()
        .map_err(|message| tell(error, data, user, &message))
        .is_ok()
}

// A player: a script's compositions playing live in any app.

/// A composition playing live (zgx-video's `Player`): its frames made on a
/// thread of its own, shown by the host view it's registered as.
pub struct VideoPlayer {
    player: Rc<zgx_video::Player>,
    name: String,
    hearer: Hearer,
}
/// What hears a player's thread, as its view follows it.
type Hearer = Rc<RefCell<Option<(EventFn, usize, usize)>>>;
fn tell_event(f: EventFn, data: usize, user: usize, event: &zgx_video::Event) {
    use zgx_video::Event;
    let mut raw = RawPlayerEvent {
        kind: 0,
        frame: 0,
        width: 0,
        height: 0,
        pixels: std::ptr::null(),
        pixels_len: 0,
        text: lend(""),
    };
    match event {
        Event::Frame {
            frame,
            width,
            height,
            pixels,
        } => {
            (raw.frame, raw.width, raw.height) = (*frame, *width, *height);
            (raw.pixels, raw.pixels_len) = (pixels.as_ptr(), pixels.len());
        }
        Event::Opened { composition } => {
            raw.kind = 1;
            raw.text = lend(&composition.id);
        }
        Event::Tracks(_) => raw.kind = 2,
        Event::Stopped => raw.kind = 3,
        Event::Error(error) => {
            raw.kind = 4;
            raw.text = lend(error);
        }
    }
    // SAFETY: the caller's: live while the player is heard.
    unsafe { f(data as *mut c_void, user as *mut c_void, &raw) };
}
thread_local! {
    static PLAYERS: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}
/// A player of the script at `path` (a file, or a directory holding
/// `video.luau`) in `runtime`, its frames drawn `scale` pixels a point (no
/// wider than 1280), showing nothing until `zgx_video_player_open`. Its
/// picture is the host view `zgx_video_player_name` names, scaled to fit
/// the box it's given. Null, and why to `error`, if there's no script.
///
/// # Safety
/// `runtime` is live; `path` is live for the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_video_player_new(
    runtime: *const Runtime,
    path: RawStr,
    scale: f32,
    error: Option<TextFn>,
    data: *mut c_void,
    user: *mut c_void,
) -> *mut VideoPlayer {
    // SAFETY: the caller's.
    let (runtime, path) = unsafe { (&*runtime, string(path)) };
    let scale = if scale > 0. { scale } else { 1. };
    let player = match zgx_video::Player::new(runtime, Path::new(&path), scale) {
        Ok(player) => player,
        Err(message) => {
            tell(error, data, user, &message);
            return std::ptr::null_mut();
        }
    };
    let n = PLAYERS.with(|n| {
        n.set(n.get() + 1);
        n.get()
    });
    let name = format!("zgx.video.player.{n}");
    let hearer = Hearer::default();
    let (weak, heard) = (Rc::downgrade(&player), hearer.clone());
    zgx_script::host_view(name.clone(), move || {
        let Some(player) = weak.upgrade() else {
            return zgx::compose::div();
        };
        let heard = heard.clone();
        component(move |cx| {
            // Its events to the app's hearer, as the view follows them (the
            // first to listen follows; the view's own then ends at once).
            cx.tasks().spawn(player.listen(move |event| {
                if let Some((f, data, user)) = *heard.borrow() {
                    tell_event(f, data, user, event);
                }
            }));
            player.view()
        })
    });
    Box::into_raw(Box::new(VideoPlayer {
        player,
        name,
        hearer,
    }))
}
/// # Safety
/// `p` is live.
unsafe fn played<'a>(p: *const VideoPlayer) -> &'a VideoPlayer {
    // SAFETY: the caller's.
    unsafe { &*p }
}
/// The host view showing it (`ui.host_view`), lent while it lives.
///
/// # Safety
/// `p` is live; `len` points to one.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_video_player_name(
    p: *const VideoPlayer,
    len: *mut usize,
) -> *const u8 {
    // SAFETY: the caller's.
    let name = &unsafe { played(p) }.name;
    // SAFETY: the caller's.
    unsafe { *len = name.len() };
    name.as_ptr()
}
/// Hears what its thread tells, while its view shows it (null: nothing).
///
/// # Safety
/// `p` is live; `f` may be called with `data` and `user` while it lives.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_video_player_listen(
    p: *const VideoPlayer,
    f: Option<EventFn>,
    data: *mut c_void,
    user: *mut c_void,
) {
    // SAFETY: the caller's.
    *unsafe { played(p) }.hearer.borrow_mut() = f.map(|f| (f, data as usize, user as usize));
}
/// Shows composition `id` with `props` (JSON, empty none) over its
/// defaults, at `frame`; false, and why to `error`, if `props` isn't JSON.
///
/// # Safety
/// `p` is live; the texts are live for the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_video_player_open(
    p: *const VideoPlayer,
    id: RawStr,
    props: RawStr,
    frame: u64,
    error: Option<TextFn>,
    data: *mut c_void,
    user: *mut c_void,
) -> bool {
    // SAFETY: the caller's.
    let (p, id, props) = unsafe { (played(p), string(id), string(props)) };
    match json(&props) {
        Ok(props) => {
            p.player.open(&id, props, frame);
            true
        }
        Err(message) => {
            tell(error, data, user, &message);
            false
        }
    }
}
/// Shows `frame`.
///
/// # Safety
/// `p` is live.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_video_player_seek(p: *const VideoPlayer, frame: u64) {
    // SAFETY: the caller's.
    unsafe { played(p) }.player.seek(frame);
}
/// `which` 0: plays at real speed, or stops; 1: plays again from its start
/// at its end (on to begin with), or stops there; 2: whether what it shows
/// is seen (its view says so itself).
///
/// # Safety
/// `p` is live.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_video_player_set(p: *const VideoPlayer, which: u32, on: bool) {
    // SAFETY: the caller's.
    let player = &unsafe { played(p) }.player;
    match which {
        0 => player.play(on),
        1 => player.looping(on),
        _ => player.watch(on),
    }
}
/// Builds the script again (it changed), staying at the frame it shows.
///
/// # Safety
/// `p` is live.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_video_player_reload(p: *const VideoPlayer) {
    // SAFETY: the caller's.
    unsafe { played(p) }.player.reload();
}
/// The frame it shows, and (into `playing`) whether it plays: followed
/// where read.
///
/// # Safety
/// `p` is live; `playing` is null or points to one.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_video_player_frame(p: *const VideoPlayer, playing: *mut bool) -> u64 {
    // SAFETY: the caller's.
    let player = &unsafe { played(p) }.player;
    if !playing.is_null() {
        // SAFETY: the caller's.
        unsafe { *playing = player.playing.get() };
    }
    player.frame.get()
}
/// Why it couldn't go on, to `f`, until it can: false if nothing is wrong.
/// Followed where read.
///
/// # Safety
/// `p` is live.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_video_player_error(
    p: *const VideoPlayer,
    f: TextFn,
    data: *mut c_void,
    user: *mut c_void,
) -> bool {
    // SAFETY: the caller's.
    unsafe { played(p) }.player.error.with(|error| match error {
        Some(error) => {
            // SAFETY: the caller's.
            unsafe { f(data, user, error.as_ptr(), error.len()) };
            true
        }
        None => false,
    })
}
/// What it opened, to `f`, as `zgx_video_compositions` tells one: false
/// before it opens one. Followed where read.
///
/// # Safety
/// `p` is live.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_video_player_composition(
    p: *const VideoPlayer,
    f: CompositionFn,
    data: *mut c_void,
    user: *mut c_void,
) -> bool {
    // SAFETY: the caller's.
    unsafe { played(p) }.player.composition.with(|c| {
        c.as_ref()
            .map(|c| tell_composition(f, data, user, c))
            .is_some()
    })
}
/// The sequences shown so far, each to `f`. Followed where read.
///
/// # Safety
/// `p` is live.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_video_player_tracks(
    p: *const VideoPlayer,
    f: TrackFn,
    data: *mut c_void,
    user: *mut c_void,
) {
    // SAFETY: the caller's.
    unsafe { played(p) }.player.tracks.with(|tracks| {
        for t in tracks {
            let duration = t.duration.map_or(-1, |d| d as i64);
            // SAFETY: the caller's.
            unsafe { f(data, user, t.name.as_ptr(), t.name.len(), t.from, duration) };
        }
    });
}
/// Lets go of the player: its thread stops, and its view shows nothing.
///
/// # Safety
/// `p` came from `zgx_video_player_new`, let go once.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_video_player_release(p: *mut VideoPlayer) {
    if !p.is_null() {
        // SAFETY: the caller's.
        drop(unsafe { Box::from_raw(p) });
    }
}
