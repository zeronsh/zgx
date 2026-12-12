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
//!
//! In a page (`page`) its scripts and sounds are the app's files, and its
//! player is a live preview. With `video-render` it draws frames through
//! the browser's WebGPU at its turns: renders, stills (`export`), stages
//! and films (`stage`), and the encoder's files (`export`), each told
//! rather than waited for (`_then`). A script followed as it's saved is
//! one watch on both (here): on the disk, or in a page its app files as
//! `zgx serve` says they change.
use crate::{
    bytes,
    platform::{RawStr, TextFn},
};
use serde_json::Value as Json;
use std::{
    cell::RefCell,
    ffi::c_void,
    path::{Path, PathBuf},
    rc::Rc,
};
use zgx_video::{
    Composition, Format, Script, Ticks, Timing,
    motion::{self as video, Interpolate, Spring},
};

#[cfg(not(target_arch = "wasm32"))]
mod desktop;
#[cfg(not(target_arch = "wasm32"))]
pub use desktop::*;
#[cfg(target_arch = "wasm32")]
mod page;
#[cfg(target_arch = "wasm32")]
pub use page::*;
#[cfg(any(not(target_arch = "wasm32"), feature = "video-render"))]
mod render;
#[cfg(any(not(target_arch = "wasm32"), feature = "video-render"))]
pub use render::*;
#[cfg(any(not(target_arch = "wasm32"), feature = "video-render"))]
mod stage;
#[cfg(any(not(target_arch = "wasm32"), feature = "video-render"))]
pub use stage::*;
#[cfg(all(target_arch = "wasm32", feature = "video-render"))]
mod export;
#[cfg(all(target_arch = "wasm32", feature = "video-render"))]
pub use export::*;

/// The script at `path` (a file, or a directory holding `video.luau`): on
/// the disk, or in a page among the app's files.
fn script_at(path: &str) -> Result<Script, String> {
    #[cfg(not(target_arch = "wasm32"))]
    return Ok(Script::Path(PathBuf::from(path)));
    #[cfg(target_arch = "wasm32")]
    return page::script_at(path);
}
/// The sound file at `path`, decoded: from the disk (WAV here, others
/// through ffmpeg or macOS's afconvert), or in a page a WAV among the
/// app's files.
fn decode(path: &Path) -> Result<zgx_video::audio::Sound, String> {
    #[cfg(not(target_arch = "wasm32"))]
    return zgx_video::audio::decode(path);
    #[cfg(target_arch = "wasm32")]
    return zgx_video::audio::decode_bytes(&crate::page::file(path)?, path);
}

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
/// directory holding `video.luau`; in a page, among the app's files)
/// declares, the one named `selected` given `props` (JSON) over its
/// defaults. Nothing is mounted or drawn. False, and why to `error`, if it
/// couldn't be read.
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
        zgx_video::compositions_of(
            &script_at(&script)?,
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

// Sounds: decoded, mixed, analysed for drawing.

/// Decoded sound: interleaved stereo at 48 kHz (`zgx_video_sound_samples`).
pub struct VideoSound(Rc<zgx_video::audio::Sound>);
/// The sound file at `path`, decoded (WAV here; others through ffmpeg or
/// macOS's afconvert; in a page, a WAV among the app's files); null, and
/// why to `error`, if it couldn't be.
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
    match decode(Path::new(&unsafe { string(path) })) {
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
            .or_insert_with(|| decode(path).ok().map(Rc::new))
            .clone()
    });
    Box::into_raw(Box::new(VideoSound(Rc::new(zgx_video::audio::Sound(
        mixed,
    )))))
}
/// `len` interleaved stereo samples at 48 kHz written as a 24-bit WAV at
/// `path`; false, and why to `error`, if it couldn't be. A page has no
/// disk to write at once: `zgx_video_wav_bytes`, then `zgx_write_file`.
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
    #[cfg(target_arch = "wasm32")]
    let written: Result<(), String> = {
        let _ = samples;
        Err("a page has no disk to write at once: write zgx_video_wav_bytes' WAV with zgx_write_file".into())
    };
    #[cfg(not(target_arch = "wasm32"))]
    let written = zgx_video::audio::write_wav(Path::new(&path), samples).map_err(|e| e.to_string());
    written
        .map_err(|e| tell(error, data, user, &format!("{path}: {e}")))
        .is_ok()
}
/// `len` interleaved stereo samples at 48 kHz as a 24-bit WAV file's
/// bytes, lent to `f` for the call.
///
/// # Safety
/// `samples` holds `len`; `f` is called during the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_video_wav_bytes(
    samples: *const f32,
    len: usize,
    f: TextFn,
    data: *mut c_void,
    user: *mut c_void,
) {
    let samples = if len == 0 {
        &[][..]
    } else {
        // SAFETY: the caller's.
        unsafe { std::slice::from_raw_parts(samples, len) }
    };
    let wav = zgx_video::audio::wav_bytes(samples);
    // SAFETY: the caller's.
    unsafe { f(data, user, wav.as_ptr(), wav.len()) };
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

/// What a player told: `kind` 0 a frame shown (`frame`; `width` by
/// `height` pixels, RGBA premultiplied, lent for the call, where it drew
/// them: none where its view shows them as the system's pixel buffers, nor
/// in a page, which draws none), 1 a composition opened (`text` its name),
/// 2 the sequences shown so far changed, 3 playing stopped, 4 why it
/// couldn't go on (`text`).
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
/// thread's tasks (an app's, or a headless interface's once it mounts). In
/// a page its files are the app's, followed as `zgx serve` says they change
/// (and not at all, served otherwise).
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
    let made = script_at(&script).and_then(|script| {
        zgx_video::script::ScriptWatch::of(
            &script,
            // SAFETY: the caller's.
            move |_| unsafe { (heard.listed)(heard.data, heard.user) },
            move |why| tell(said.failed, said.data, said.user, why),
        )
    });
    match made {
        Ok(watch) => {
            // In a page, its files follow the page's as `zgx serve` says
            // they change.
            #[cfg(target_arch = "wasm32")]
            zgx_dom::follow_app_files();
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
