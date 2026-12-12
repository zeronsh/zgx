//! Stages and films, on the desktop and (with `video-render`) in a page:
//! a view on a virtual clock drawn offscreen a frame at a time, and a
//! composition's frames of a file on one. In a page a stage draws through
//! the page's WebGPU device (`zgx_video_gpu_then` waits for it), its fonts
//! and scripts are the app's files, and a draw is told at the page's later
//! turns (`_draw_then`): the rest is as on the desktop.
use super::*;
use crate::take_view;
use std::time::Duration;
use zgx::{compose::View, reactive::Runtime, scene::Color};
use zgx_video::{Film, ScriptStage, Stage, StageOptions, compose as video};

/// The font file at `path`: on the disk, or in a page among the app's files.
fn font_file(path: &str) -> Result<Vec<u8>, String> {
    #[cfg(not(target_arch = "wasm32"))]
    return std::fs::read(path).map_err(|e| e.to_string());
    #[cfg(target_arch = "wasm32")]
    return crate::page::file(Path::new(path));
}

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
        match font_file(&path).and_then(|b| zgx_video::FontData::new(b).map_err(str::to_owned)) {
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
/// and why to `error`, if it couldn't or `len` is short. A page can't wait
/// for a draw: false there, and why (`zgx_video_stage_draw_then` draws).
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
    #[cfg(target_arch = "wasm32")]
    {
        let _ = (stage, out, len);
        let why =
            "a page can't wait for a draw: zgx_video_stage_draw_then draws, telling once drawn";
        tell(error, data, user, why);
        false
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        // SAFETY: the caller's.
        let stage = unsafe { staged(stage) };
        let mut pixels = Vec::new();
        let drawn = stage.draw(&mut pixels).map_err(|e| e.to_string());
        // SAFETY: the caller's.
        unsafe { copied(drawn, &pixels, out, len, error, data, user) }
    }
}
/// [`zgx_video_stage_draw`], `done` told once drawn (or why not, `error`)
/// rather than returned, and `enter` (if given) true before the stage's
/// view may be built and false after. Here, before it returns; in a page,
/// whose reads are waited for at its later turns, once drawn, `enter` told
/// at each turn. The stage isn't used, nor `out` read, until then.
///
/// # Safety
/// As `zgx_video_stage_draw`, `stage` and `out` live until `done` or
/// `error` is told, once.
#[unsafe(no_mangle)]
#[allow(clippy::too_many_arguments)]
pub unsafe extern "C" fn zgx_video_stage_draw_then(
    stage: *mut VideoStage,
    out: *mut u8,
    len: usize,
    enter: Option<EnterFn>,
    done: Option<WrittenFn>,
    error: Option<TextFn>,
    data: *mut c_void,
    user: *mut c_void,
) {
    let stage = stage as usize;
    #[cfg(target_arch = "wasm32")]
    let draw = async move |pixels: &mut Vec<u8>| {
        // SAFETY: the caller's: live until told.
        let stage = unsafe { staged(stage as *mut VideoStage) };
        stage.draw_async(pixels).await.map_err(|e| e.to_string())
    };
    #[cfg(not(target_arch = "wasm32"))]
    let draw = move |pixels: &mut Vec<u8>| {
        // SAFETY: the caller's.
        let stage = unsafe { staged(stage as *mut VideoStage) };
        stage.draw(pixels).map_err(|e| e.to_string())
    };
    // SAFETY: the caller's.
    unsafe { drawn_then(draw, out, len, enter, done, error, data, user) }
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
    let made = unsafe { render_options(&*options) }.and_then(|o| {
        let background = if o.transparent {
            Color(0, 0, 0, 0)
        } else {
            Color(0, 0, 0, 255)
        };
        ScriptStage::of(
            &script_at(&o.script.to_string_lossy())?,
            o.composition.as_deref(),
            &o.props,
            o.scale,
            background,
            o.timing(),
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
    #[cfg(target_arch = "wasm32")]
    {
        let _ = (film, frame, hold_timeout, out, len);
        let why =
            "a page can't wait for a draw: zgx_video_film_draw_then draws, telling once drawn";
        tell(error, data, user, why);
        false
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        // SAFETY: the caller's.
        let film = unsafe { filmed(film) };
        let mut pixels = Vec::new();
        let drawn = film.draw_output(frame, &mut pixels, hold(hold_timeout));
        // SAFETY: the caller's.
        unsafe { copied(drawn, &pixels, out, len, error, data, user) }
    }
}
/// [`zgx_video_film_draw`], told as `zgx_video_stage_draw_then` tells: in
/// a page, what holds the frame waited for at the page's turns too.
///
/// # Safety
/// As `zgx_video_stage_draw_then`, `film` live until told.
#[unsafe(no_mangle)]
#[allow(clippy::too_many_arguments)]
pub unsafe extern "C" fn zgx_video_film_draw_then(
    film: *mut VideoFilm,
    frame: u64,
    hold_timeout: f64,
    out: *mut u8,
    len: usize,
    enter: Option<EnterFn>,
    done: Option<WrittenFn>,
    error: Option<TextFn>,
    data: *mut c_void,
    user: *mut c_void,
) {
    let film = film as usize;
    let timeout = hold(hold_timeout);
    #[cfg(target_arch = "wasm32")]
    let draw = async move |pixels: &mut Vec<u8>| {
        // SAFETY: the caller's: live until told.
        let film = unsafe { filmed(film as *mut VideoFilm) };
        film.draw_output_async(frame, pixels, timeout).await
    };
    #[cfg(not(target_arch = "wasm32"))]
    let draw = move |pixels: &mut Vec<u8>| {
        // SAFETY: the caller's.
        let film = unsafe { filmed(film as *mut VideoFilm) };
        film.draw_output(frame, pixels, timeout)
    };
    // SAFETY: the caller's.
    unsafe { drawn_then(draw, out, len, enter, done, error, data, user) }
}
/// How long a frame waits for what holds it: `seconds`, or 60.
fn hold(seconds: f64) -> Duration {
    Duration::from_secs_f64(if seconds > 0. { seconds } else { 60. })
}
/// `draw`'s pixels into `out`, then `done` told (or why not, `error`),
/// `enter` told around the draw.
///
/// # Safety
/// `out` holds `len` bytes; the rest the caller's.
#[cfg(not(target_arch = "wasm32"))]
#[allow(clippy::too_many_arguments)]
unsafe fn drawn_then(
    draw: impl FnOnce(&mut Vec<u8>) -> Result<(), String>,
    out: *mut u8,
    len: usize,
    enter: Option<EnterFn>,
    done: Option<WrittenFn>,
    error: Option<TextFn>,
    data: *mut c_void,
    user: *mut c_void,
) {
    let mut pixels = Vec::new();
    tell_entering(enter, data, user, true);
    let drawn = draw(&mut pixels);
    tell_entering(enter, data, user, false);
    // SAFETY: the caller's.
    unsafe { told_drawn(drawn, &pixels, out, len, done, error, data, user) }
}
/// `draw`'s pixels into `out` once drawn at the page's later turns, `enter`
/// told around each, then `done` told (or why not, `error`).
///
/// # Safety
/// `out` holds `len` bytes until told; the rest the caller's.
#[cfg(target_arch = "wasm32")]
#[allow(clippy::too_many_arguments)]
unsafe fn drawn_then(
    draw: impl AsyncFnOnce(&mut Vec<u8>) -> Result<(), String> + 'static,
    out: *mut u8,
    len: usize,
    enter: Option<EnterFn>,
    done: Option<WrittenFn>,
    error: Option<TextFn>,
    data: *mut c_void,
    user: *mut c_void,
) {
    let (out, data, user) = (out as usize, data as usize, user as usize);
    zgx_script::native::areas::reactive::spawn(async move {
        let mut pixels = Vec::new();
        let drawn = entered(draw(&mut pixels), enter, data, user).await;
        let (out, data, user) = (out as *mut u8, data as *mut c_void, user as *mut c_void);
        // SAFETY: the caller's.
        unsafe { told_drawn(drawn, &pixels, out, len, done, error, data, user) }
    });
}
/// # Safety
/// As `copied`; `done` the caller's, told once.
#[allow(clippy::too_many_arguments)]
unsafe fn told_drawn(
    drawn: Result<(), String>,
    pixels: &[u8],
    out: *mut u8,
    len: usize,
    done: Option<WrittenFn>,
    error: Option<TextFn>,
    data: *mut c_void,
    user: *mut c_void,
) {
    // SAFETY: the caller's.
    if unsafe { copied(drawn, pixels, out, len, error, data, user) }
        && let Some(done) = done
    {
        // SAFETY: the caller's: once.
        unsafe { done(data, user) }
    }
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
