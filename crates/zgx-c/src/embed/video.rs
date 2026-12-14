//! Videos (zgx-video, the `video` feature): an interface played on a
//! virtual clock, a frame at a time, and written to a file. A composition
//! is a Luau script's (`zgx_video_render`) or a view the caller builds for
//! each stage (`zgx_video_render_view`): its states live in the stage's own
//! runtime, which the build is given, and its time is the clock's frame (a
//! number state, followed where it's read).
//!
//! Lower down: a stage (`zgx_video_stage_*`, a view drawn offscreen a frame
//! at a time), a film (`zgx_video_film_*`, a composition's frames of a file
//! on a stage), a script's stage, an encoder (`zgx_video_sink_*`), sounds
//! decoded, mixed and analysed for drawing, captions, and a player of a
//! script's compositions for any app (`zgx_video_player_*`).
use crate::{
    bytes,
    platform::{RawStr, TextFn},
    take_view,
};
use serde_json::Value as Json;
use std::{
    cell::RefCell,
    ffi::c_void,
    path::{Path, PathBuf},
    rc::Rc,
    time::Duration,
};
use zgx::{
    compose::{View, component},
    reactive::{Runtime, Signal},
    scene::Color,
};
use zgx_script::native::areas::reactive::hosted;
use zgx_video::{
    Composition, Film, Format, Progress, RenderOptions, Report, ScriptStage, Stage, StageOptions,
    Ticks, Timing,
    compose::{self as video, Clock, Interpolate, RustComposition, Spring},
    encode::{EncodeOptions, Sink},
};

/// Says `message` to `error`, if given.
fn tell(error: Option<TextFn>, data: *mut c_void, user: *mut c_void, message: &str) {
    if let Some(error) = error {
        // SAFETY: the caller's: lent for the call.
        unsafe { error(data, user, message.as_ptr(), message.len()) };
    }
}
/// The text `s` lends.
///
/// # Safety
/// `s` is `len` bytes, live for the call.
unsafe fn string(s: RawStr) -> String {
    // SAFETY: the caller's.
    String::from_utf8_lossy(unsafe { bytes(s.at, s.len) }).into_owned()
}
/// JSON text, `{}` when empty.
fn json(text: &str) -> Result<Json, String> {
    if text.trim().is_empty() {
        return Ok(Json::Object(Default::default()));
    }
    serde_json::from_str(text).map_err(|error| format!("props: {error}"))
}

/// A format by number: 0 by the output's extension, 1 H.264, 2 HEVC, 3
/// ProRes 4444, 4 VP9 in WebM, 5 AV1, 6 numbered PNGs, 7 a GIF.
fn format_of(n: u32) -> Option<Format> {
    Some(match n {
        1 => Format::H264,
        2 => Format::Hevc,
        3 => Format::ProRes,
        4 => Format::WebM,
        5 => Format::Av1,
        6 => Format::Png,
        7 => Format::Gif,
        _ => return None,
    })
}
fn number_of(format: Format) -> u32 {
    match format {
        Format::H264 => 1,
        Format::Hevc => 2,
        Format::ProRes => 3,
        Format::WebM => 4,
        Format::Av1 => 5,
        Format::Png => 6,
        Format::Gif => 7,
    }
}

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
            move |clock| hosted(built(build, data, user, held, clock)),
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

/// A composition a script declares: its name, measure and props (JSON),
/// lent for the call.
#[repr(C)]
pub struct RawCompositionInfo {
    pub id: RawStr,
    pub width: f32,
    pub height: f32,
    pub fps: f64,
    pub duration: u64,
    /// What it's given (its defaults with the input over them), what it
    /// takes when given nothing, and what each prop may be (`{ name: { min,
    /// max, step, options } }`).
    pub props: RawStr,
    pub defaults: RawStr,
    pub schema: RawStr,
}
/// Hears a composition.
pub type CompositionFn =
    unsafe extern "C" fn(data: *mut c_void, user: *mut c_void, c: *const RawCompositionInfo);
fn lend(s: &str) -> RawStr {
    RawStr {
        at: s.as_ptr(),
        len: s.len(),
    }
}
fn tell_composition(f: CompositionFn, data: *mut c_void, user: *mut c_void, c: &Composition) {
    let (props, defaults, schema) = (
        c.props.to_string(),
        c.defaults.to_string(),
        c.schema.to_string(),
    );
    let info = RawCompositionInfo {
        id: lend(&c.id),
        width: c.width,
        height: c.height,
        fps: c.fps,
        duration: c.duration,
        props: lend(&props),
        defaults: lend(&defaults),
        schema: lend(&schema),
    };
    // SAFETY: the caller's.
    unsafe { f(data, user, &info) };
}
/// Tells `each` the compositions the script at `script` (a file, or a
/// directory holding `video.luau`) declares, the one named `selected` given
/// `props` (JSON) over its defaults. Nothing is mounted or drawn. False,
/// and why to `error`, if it couldn't be read.
///
/// # Safety
/// The texts are live for the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_video_compositions(
    script: RawStr,
    selected: RawStr,
    props: RawStr,
    each: CompositionFn,
    error: Option<TextFn>,
    data: *mut c_void,
    user: *mut c_void,
) -> bool {
    // SAFETY: the caller's.
    let (script, selected, props) = unsafe { (string(script), string(selected), string(props)) };
    let listed = json(&props).and_then(|props| {
        zgx_video::compositions(
            Path::new(&script),
            (!selected.is_empty()).then_some(selected.as_str()),
            &props,
        )
    });
    match listed {
        Ok(list) => {
            for c in &list {
                tell_composition(each, data, user, c);
            }
            true
        }
        Err(message) => {
            tell(error, data, user, &message);
            false
        }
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
/// is the stage's while it lives: one stage a thread at a time. Its view is
/// the interface shown (`ui.animate` animates its named elements) until it
/// goes, and the app's again after.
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
        Ok(hosted(unsafe { take_view(build(data, user, at)) }))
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
            hosted(built(build, data, user, held, clock))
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
/// How its frames become the file's: frames a second, the stage's ticks a
/// frame, and those blended.
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct RawTicks {
    pub output_fps: f64,
    pub per_frame: u32,
    pub samples: u32,
}
fn ticks(t: Ticks) -> RawTicks {
    RawTicks {
        output_fps: t.output_fps,
        per_frame: t.per_frame,
        samples: t.samples,
    }
}
/// `timing` (the file's frames a second, 0 the composition's; samples;
/// shutter) of a composition at `fps`, in a stage's ticks.
#[unsafe(no_mangle)]
pub extern "C" fn zgx_video_ticks(fps: f64, file_fps: f64, samples: u32, shutter: f64) -> RawTicks {
    ticks(Ticks::of(
        Timing {
            fps: (file_fps > 0.).then_some(file_fps),
            samples: samples.max(1),
            shutter: if shutter > 0. { shutter.min(1.) } else { 0.5 },
        },
        fps,
    ))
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
/// A sequence a script has shown: its name, first frame, and length (`-1`
/// on to the end), lent for the call.
pub type TrackFn = unsafe extern "C" fn(
    data: *mut c_void,
    user: *mut c_void,
    name: *const u8,
    len: usize,
    from: u64,
    duration: i64,
);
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
/// A sound placed in a video (zgx-video's `AudioClip`): its file, its
/// first frame, its length (`duration`, if `timed`), frames of it skipped,
/// its volume (and, if given, its volume at each frame from its start),
/// its fades in frames, whether it repeats, whether a missing one is
/// silence.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct RawAudioClip {
    pub src: RawStr,
    pub from: u64,
    pub timed: bool,
    pub duration: u64,
    pub trim: u64,
    pub volume: f64,
    pub fade_in: u64,
    pub fade_out: u64,
    pub looped: bool,
    pub optional: bool,
    pub volumes: *const f32,
    pub volumes_len: usize,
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

// Formats and encoding.

/// The format a name says (`h264`, `hevc`, `prores`, `vp9` or `webm`,
/// `av1`, `png`, `gif`), as `RawRenderOptions` numbers it; 0 for none.
///
/// # Safety
/// `name` is live for the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_video_format_named(name: RawStr) -> u32 {
    // SAFETY: the caller's.
    Format::named(&unsafe { string(name) }).map_or(0, number_of)
}
/// The format an output path's extension says; 0 for none.
///
/// # Safety
/// `path` is live for the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_video_format_of_path(path: RawStr) -> u32 {
    // SAFETY: the caller's.
    Format::of_path(Path::new(&unsafe { string(path) })).map_or(0, number_of)
}
/// Whether `format` keeps alpha (`which` 0) or is encoded by ffmpeg with
/// its sound muxed in (`which` 1).
#[unsafe(no_mangle)]
pub extern "C" fn zgx_video_format_is(format: u32, which: u32) -> bool {
    format_of(format).is_some_and(|f| match which {
        0 => f.has_alpha(),
        _ => f.is_encoded(),
    })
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

// Sounds: decoded, mixed, analysed for drawing.

/// Decoded sound: interleaved stereo at 48 kHz (`zgx_video_sound_samples`).
pub struct VideoSound(Rc<zgx_video::audio::Sound>);
/// The sound file at `path`, decoded (WAV here; others through ffmpeg or
/// macOS's afconvert); null, and why to `error`, if it couldn't be.
///
/// # Safety
/// `path` is live for the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_video_sound_decode(
    path: RawStr,
    error: Option<TextFn>,
    data: *mut c_void,
    user: *mut c_void,
) -> *mut VideoSound {
    // SAFETY: the caller's.
    match zgx_video::audio::decode(Path::new(&unsafe { string(path) })) {
        Ok(sound) => Box::into_raw(Box::new(VideoSound(Rc::new(sound)))),
        Err(message) => {
            tell(error, data, user, &message);
            std::ptr::null_mut()
        }
    }
}
/// A sound of `len` interleaved stereo samples at 48 kHz, copied.
///
/// # Safety
/// `samples` holds `len`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_video_sound_new(samples: *const f32, len: usize) -> *mut VideoSound {
    let samples = if len == 0 {
        Vec::new()
    } else {
        // SAFETY: the caller's.
        unsafe { std::slice::from_raw_parts(samples, len) }.to_vec()
    };
    Box::into_raw(Box::new(VideoSound(Rc::new(zgx_video::audio::Sound(
        samples,
    )))))
}
/// Its samples, lent while it lives.
///
/// # Safety
/// `sound` is live; `len` points to one.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_video_sound_samples(
    sound: *const VideoSound,
    len: *mut usize,
) -> *const f32 {
    // SAFETY: the caller's.
    let samples = &unsafe { &*sound }.0.0;
    // SAFETY: the caller's.
    unsafe { *len = samples.len() };
    samples.as_ptr()
}
/// # Safety
/// `sound` came from `zgx_video_sound_decode` or `_new`, let go once.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_video_sound_release(sound: *mut VideoSound) {
    if !sound.is_null() {
        // SAFETY: the caller's.
        drop(unsafe { Box::from_raw(sound) });
    }
}
/// How bars read loudness: how many, the lowest and highest frequency shown
/// (hertz), and the quietest level that shows (decibels).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct RawBars {
    pub count: usize,
    pub low: f32,
    pub high: f32,
    pub floor_db: f32,
}
/// `sound`'s spectrum at `seconds`, as `bars.count` values from 0 to 1
/// into `out`, in bands spaced as hearing spaces pitch.
///
/// # Safety
/// `sound` is live; `bars` points to one; `out` holds `bars.count`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_video_bars(
    sound: *const VideoSound,
    seconds: f64,
    bars: *const RawBars,
    out: *mut f32,
) {
    // SAFETY: the caller's.
    let (sound, b) = unsafe { (&(*sound).0, *bars) };
    let values = zgx_video::analysis::bars(
        sound,
        seconds,
        zgx_video::analysis::Bars {
            count: b.count,
            low: b.low,
            high: b.high,
            floor_db: b.floor_db,
        },
    );
    // SAFETY: the caller's: `count` of them.
    unsafe { std::ptr::copy_nonoverlapping(values.as_ptr(), out, values.len().min(b.count)) };
}
/// `sound`'s loudness at `seconds`, from 0 (silence, or `floor_db` and
/// below) to 1 (a full-scale sine).
///
/// # Safety
/// `sound` is live.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_video_level(
    sound: *const VideoSound,
    seconds: f64,
    floor_db: f32,
) -> f32 {
    // SAFETY: the caller's.
    zgx_video::analysis::level(unsafe { &(*sound).0 }, seconds, floor_db)
}
/// `sound`'s waveform from `seconds` for `span` seconds, as `count` peaks
/// from -1 to 1 into `out`.
///
/// # Safety
/// `sound` is live; `out` holds `count`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_video_waveform(
    sound: *const VideoSound,
    seconds: f64,
    span: f64,
    out: *mut f32,
    count: usize,
) {
    // SAFETY: the caller's.
    let peaks = zgx_video::analysis::waveform(unsafe { &(*sound).0 }, seconds, span, count);
    // SAFETY: the caller's: `count` of them.
    unsafe { std::ptr::copy_nonoverlapping(peaks.as_ptr(), out, peaks.len().min(count)) };
}
/// `count` placed sounds mixed for a video of `frames` frames at `fps`:
/// interleaved stereo at 48 kHz, as a sound. Each file is decoded once; one
/// that can't be is silence.
///
/// # Safety
/// `clips` holds `count`, their texts and volumes live for the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_video_mix(
    clips: *const RawAudioClip,
    count: usize,
    fps: f64,
    frames: u64,
) -> *mut VideoSound {
    let raw = if count == 0 {
        &[][..]
    } else {
        // SAFETY: the caller's.
        unsafe { std::slice::from_raw_parts(clips, count) }
    };
    let clips: Vec<zgx_video::AudioClip> = raw
        .iter()
        .map(|c| zgx_video::AudioClip {
            // SAFETY: the caller's.
            src: PathBuf::from(unsafe { string(c.src) }),
            from: c.from,
            duration: c.timed.then_some(c.duration),
            trim: c.trim,
            volume: c.volume,
            fade_in: c.fade_in,
            fade_out: c.fade_out,
            looped: c.looped,
            optional: c.optional,
            volumes: (!c.volumes.is_null() && c.volumes_len > 0)
                // SAFETY: the caller's.
                .then(|| unsafe { std::slice::from_raw_parts(c.volumes, c.volumes_len) }.to_vec()),
        })
        .collect();
    let decoded: RefCell<std::collections::HashMap<PathBuf, Option<Rc<zgx_video::audio::Sound>>>> =
        RefCell::default();
    let mixed = zgx_video::audio::mix(&clips, fps, frames, |path| {
        decoded
            .borrow_mut()
            .entry(path.to_owned())
            .or_insert_with(|| zgx_video::audio::decode(path).ok().map(Rc::new))
            .clone()
    });
    Box::into_raw(Box::new(VideoSound(Rc::new(zgx_video::audio::Sound(
        mixed,
    )))))
}
/// `len` interleaved stereo samples at 48 kHz written as a 16-bit WAV at
/// `path`; false, and why to `error`, if it couldn't be.
///
/// # Safety
/// `path` is live for the call; `samples` holds `len`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_video_write_wav(
    path: RawStr,
    samples: *const f32,
    len: usize,
    error: Option<TextFn>,
    data: *mut c_void,
    user: *mut c_void,
) -> bool {
    let samples = if len == 0 {
        &[][..]
    } else {
        // SAFETY: the caller's.
        unsafe { std::slice::from_raw_parts(samples, len) }
    };
    // SAFETY: the caller's.
    let path = unsafe { string(path) };
    zgx_video::audio::write_wav(Path::new(&path), samples)
        .map_err(|e| tell(error, data, user, &format!("{path}: {e}")))
        .is_ok()
}

/// A caption: shown from `start` to `end` seconds, saying `text` (its
/// lines joined by `\n`), lent for the call.
pub type CueFn = unsafe extern "C" fn(
    data: *mut c_void,
    user: *mut c_void,
    start: f64,
    end: f64,
    text: *const u8,
    len: usize,
);
/// The cues of an SRT or WebVTT file's text, in order of their start, each
/// to `f`, tags taken out; how many.
///
/// # Safety
/// `text` is live for the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_video_captions(
    text: RawStr,
    f: CueFn,
    data: *mut c_void,
    user: *mut c_void,
) -> usize {
    // SAFETY: the caller's.
    let cues = zgx_video::captions::parse(&unsafe { string(text) });
    for c in &cues {
        // SAFETY: the caller's.
        unsafe { f(data, user, c.start, c.end, c.text.as_ptr(), c.text.len()) };
    }
    cues.len()
}

// Time: easings, interpolation, springs.

/// An easing from 0 to 1: the app's own.
pub type EaseFn = unsafe extern "C" fn(data: *mut c_void, x: f64) -> f64;
/// Easing `ease` at `x`: 0 linear, 1 in quad, 2 out quad, 3 in cubic, 4 out
/// cubic, 5 in-out cubic, 6 out expo, 7 out back.
#[unsafe(no_mangle)]
pub extern "C" fn zgx_video_ease(ease: u32, x: f64) -> f64 {
    ease_of(ease)(x)
}
fn ease_of(ease: u32) -> video::Ease {
    use video::eases::*;
    match ease {
        1 => in_quad,
        2 => out_quad,
        3 => in_cubic,
        4 => out_cubic,
        5 => in_out_cubic,
        6 => out_expo,
        7 => out_back,
        _ => linear,
    }
}
/// `x` mapped from `input` (rising) to `output`, `count` points each, a
/// piece at a time, each piece eased by `ease` (or the app's own, `own`
/// given), held at the ends if `clamp`. `x` itself with fewer than two.
///
/// # Safety
/// `input` and `output` hold `count`; `own` may be called with `data`
/// during the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_video_interpolate(
    x: f64,
    input: *const f64,
    output: *const f64,
    count: usize,
    ease: u32,
    own: Option<EaseFn>,
    data: *mut c_void,
    clamp: bool,
) -> f64 {
    if count < 2 {
        return x;
    }
    // SAFETY: the caller's.
    let (input, output) = unsafe {
        (
            std::slice::from_raw_parts(input, count),
            std::slice::from_raw_parts(output, count),
        )
    };
    let Some(own) = own else {
        return video::interpolate(
            x,
            input,
            output,
            Interpolate {
                ease: ease_of(ease),
                clamp,
            },
        );
    };
    // The app's easing: as `interpolate`, a piece at a time.
    let mapped = video::interpolate(
        x,
        input,
        input,
        Interpolate {
            ease: video::eases::linear,
            clamp,
        },
    );
    let last = count - 1;
    let piece = input[..last]
        .iter()
        .rposition(|at| mapped >= *at)
        .unwrap_or(0)
        .min(last - 1);
    let mut t = (mapped - input[piece]) / (input[piece + 1] - input[piece]);
    if (0. ..=1.).contains(&t) {
        // SAFETY: the caller's.
        t = unsafe { own(data, t) };
    }
    output[piece] + (output[piece + 1] - output[piece]) * t
}
/// A damped spring, as a function of the frame (zgx-video's `Spring`).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct RawSpring {
    pub from: f64,
    pub to: f64,
    pub stiffness: f64,
    pub damping: f64,
    pub mass: f64,
    pub velocity: f64,
    pub delay: f64,
    pub overshoot: bool,
}
/// Where `spring` is at `frame` of a `fps` video, in closed form.
///
/// # Safety
/// `spring` points to one.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_video_spring(frame: f64, fps: f64, spring: *const RawSpring) -> f64 {
    // SAFETY: the caller's.
    let s = unsafe { *spring };
    video::spring(
        frame,
        fps,
        &Spring {
            from: s.from,
            to: s.to,
            stiffness: s.stiffness,
            damping: s.damping,
            mass: s.mass,
            velocity: s.velocity,
            delay: s.delay,
            overshoot: s.overshoot,
        },
    )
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
/// What a player's thread told: `kind` 0 a frame drawn (`frame`, `width`
/// by `height` pixels, RGBA premultiplied, lent for the call: none where
/// its view shows them as the system's pixel buffers), 1 a composition
/// opened (`text` its name), 2 the sequences shown so far changed, 3
/// playing stopped, 4 why it couldn't go on (`text`).
#[repr(C)]
pub struct RawPlayerEvent {
    pub kind: u32,
    pub frame: u64,
    pub width: u32,
    pub height: u32,
    pub pixels: *const u8,
    pub pixels_len: usize,
    pub text: RawStr,
}
/// Hears a player's events, on the thread of the app showing it.
pub type EventFn =
    unsafe extern "C" fn(data: *mut c_void, user: *mut c_void, event: *const RawPlayerEvent);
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
