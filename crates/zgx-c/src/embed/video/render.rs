//! What a render takes and says, on the desktop and (with `video-render`)
//! in a page: its options, its report and its progress.
use super::*;
use std::time::Duration;
use zgx_video::{RenderOptions, Report};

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
