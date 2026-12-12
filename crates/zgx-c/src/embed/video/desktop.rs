//! What draws or writes a video's frames, on the desktop: renders and
//! stills waited for, the encoder and joining its files, a script followed
//! as it's saved, and a player drawing its frames on a thread of its own.
//! A page (`video-render`) draws renders and stills at its turns
//! (`export`); stages and films are both's (`stage`).
use super::*;
use zgx::{compose::component, reactive::Runtime};
use zgx_video::{
    Progress, Report, compose as video,
    encode::{EncodeOptions, Sink},
};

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

/// [`zgx_video_render`], what it did told to `done` (or why it failed to
/// `error`) rather than returned. Here, before it returns; in a page
/// (`video-render`), whose frames are drawn and encoded at its later turns,
/// once the file is written.
///
/// # Safety
/// `options` points to one whose texts are live for the call; `done`,
/// `error` and `progress` may be called with `data` and `user` until one of
/// `done` and `error` has been, once.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_video_render_then(
    options: *const RawRenderOptions,
    progress: Option<ProgressFn>,
    done: Option<RenderDoneFn>,
    error: Option<TextFn>,
    data: *mut c_void,
    user: *mut c_void,
) {
    // SAFETY: the caller's.
    let made = unsafe { render_options(&*options) }
        .and_then(|o| zgx_video::render(&o, heard(progress, data, user)));
    match made {
        // SAFETY: the caller's.
        Ok(r) => {
            if let Some(done) = done {
                unsafe { done(data, user, &report(&r)) }
            }
        }
        Err(message) => tell(error, data, user, &message),
    }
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
    // SAFETY: the caller's.
    let made = unsafe { render_view(c, options, build, progress, data, user) };
    rendered(made, out, error, data, user)
}

/// The GPU, `done` told at once: on the desktop each stage finds its own.
/// In a page (`video-render`), the page's device, asked of the browser,
/// told once it's there (stages and films are made on it then).
///
/// # Safety
/// `done` and `error` may be called with `data` and `user` during the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_video_gpu_then(
    done: Option<WrittenFn>,
    _error: Option<TextFn>,
    data: *mut c_void,
    user: *mut c_void,
) {
    if let Some(done) = done {
        // SAFETY: the caller's.
        unsafe { done(data, user) }
    }
}

/// [`zgx_video_render_view`], what it did told to `done` (or why it failed
/// to `error`) rather than returned, and `enter` (if given) told true
/// before `build` may be called and false after. Here, before it returns;
/// in a page (`video-render`), whose frames are drawn and encoded at its
/// later turns, once the file is written, `enter` told at each turn.
///
/// # Safety
/// As `zgx_video_render_then`; `build` may be called with `data` and `user`
/// while `enter` has said true.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_video_render_view_then(
    c: *const RawComposition,
    options: *const RawRenderOptions,
    build: ViewFn,
    enter: Option<EnterFn>,
    progress: Option<ProgressFn>,
    done: Option<RenderDoneFn>,
    error: Option<TextFn>,
    data: *mut c_void,
    user: *mut c_void,
) {
    tell_entering(enter, data, user, true);
    // SAFETY: the caller's.
    let made = unsafe { render_view(c, options, build, progress, data, user) };
    tell_entering(enter, data, user, false);
    match made {
        // SAFETY: the caller's.
        Ok(r) => {
            if let Some(done) = done {
                unsafe { done(data, user, &report(&r)) }
            }
        }
        Err(message) => tell(error, data, user, &message),
    }
}

/// # Safety
/// As `zgx_video_render_view`.
unsafe fn render_view(
    c: *const RawComposition,
    options: *const RawRenderOptions,
    build: ViewFn,
    progress: Option<ProgressFn>,
    data: *mut c_void,
    user: *mut c_void,
) -> Result<Report, String> {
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
    made
}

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
/// [`zgx_video_render_still`], the still (the caller's to let go) told to
/// `done`, or why not to `error`, rather than returned. Here, before it
/// returns; in a page (`video-render`), whose frame is drawn at its later
/// turns, once drawn.
///
/// # Safety
/// As `zgx_video_render_then`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_video_render_still_then(
    options: *const RawRenderOptions,
    frame: u64,
    max_width: u32,
    done: Option<StillFn>,
    error: Option<TextFn>,
    data: *mut c_void,
    user: *mut c_void,
) {
    // SAFETY: the caller's.
    let still = unsafe { zgx_video_render_still(options, frame, max_width, error, data, user) };
    if !still.is_null() {
        // SAFETY: the caller's: once.
        unsafe { told_still(still, done, data, user) }
    }
}
/// [`zgx_video_still_write_png`], `done` told once it's written (or why
/// not, `error`). Here, before it returns; in a page, whose files are
/// written at its later turns, once written. `still` may be let go once
/// the call returns.
///
/// # Safety
/// `still` is live; `path` is live for the call; `done` and `error` may be
/// called with `data` and `user` until one of them has been, once.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_video_still_write_png_then(
    still: *const Still,
    path: RawStr,
    done: Option<WrittenFn>,
    error: Option<TextFn>,
    data: *mut c_void,
    user: *mut c_void,
) {
    // SAFETY: the caller's.
    if unsafe { zgx_video_still_write_png(still, path, error, data, user) }
        && let Some(done) = done
    {
        // SAFETY: the caller's: once.
        unsafe { done(data, user) }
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

/// [`zgx_video_concat`], `done` told once the file is written (or why not,
/// `error`). Here, before it returns; in a page (`video-render`), which
/// reads the parts back (MP4s and WebMs this library wrote) and joins them
/// itself, once written where the page may write.
///
/// # Safety
/// As `zgx_video_concat`; `done` and `error` may be called with `data` and
/// `user` until one of them has been, once.
#[unsafe(no_mangle)]
#[allow(clippy::too_many_arguments)]
pub unsafe extern "C" fn zgx_video_concat_then(
    parts: *const RawStr,
    len: usize,
    output: RawStr,
    format: u32,
    audio: RawStr,
    done: Option<WrittenFn>,
    error: Option<TextFn>,
    data: *mut c_void,
    user: *mut c_void,
) {
    // SAFETY: the caller's.
    if unsafe { zgx_video_concat(parts, len, output, format, audio, error, data, user) }
        && let Some(done) = done
    {
        // SAFETY: the caller's: once.
        unsafe { done(data, user) }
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
/// Hears an encoder started, the caller's to finish.
pub type SinkFn = unsafe extern "C" fn(data: *mut c_void, user: *mut c_void, sink: *mut Sink);
/// [`zgx_video_sink_start`], the encoder told to `done` (or why not to
/// `error`) rather than returned. Here, before it returns; in a page
/// (`video-render`), whose browser opens its encoder at a later turn, once
/// open.
///
/// # Safety
/// As `zgx_video_sink_start`; `done` and `error` may be called with `data`
/// and `user` until one of them has been, once.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_video_sink_start_then(
    options: *const RawEncodeOptions,
    done: Option<SinkFn>,
    error: Option<TextFn>,
    data: *mut c_void,
    user: *mut c_void,
) {
    // SAFETY: the caller's.
    let sink = unsafe { zgx_video_sink_start(options, error, data, user) };
    match (sink.is_null(), done) {
        (true, _) => {}
        // SAFETY: the caller's: once.
        (false, Some(done)) => unsafe { done(data, user, sink) },
        // SAFETY: made just above; no one to finish it.
        (false, None) => drop(unsafe { Box::from_raw(sink) }),
    }
}
/// [`zgx_video_sink_push`], `done` told once the frame is taken (or why
/// not, `error`). Here, before it returns; in a page, once its encoder has
/// it. `pixels` is copied at the call; the next frame waits for `done`.
///
/// # Safety
/// As `zgx_video_sink_push`; `done` and `error` as `zgx_video_sink_start_then`'s.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_video_sink_push_then(
    sink: *mut Sink,
    pixels: *const u8,
    len: usize,
    done: Option<WrittenFn>,
    error: Option<TextFn>,
    data: *mut c_void,
    user: *mut c_void,
) {
    // SAFETY: the caller's.
    if unsafe { zgx_video_sink_push(sink, pixels, len, error, data, user) }
        && let Some(done) = done
    {
        // SAFETY: the caller's: once.
        unsafe { done(data, user) }
    }
}
/// [`zgx_video_sink_finish`], `done` told once the file is written (or why
/// not, `error`). Here, before it returns; in a page, once written where
/// the page may write. `sink` is let go at the call.
///
/// # Safety
/// As `zgx_video_sink_finish`; `done` and `error` as `zgx_video_sink_start_then`'s.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_video_sink_finish_then(
    sink: *mut Sink,
    done: Option<WrittenFn>,
    error: Option<TextFn>,
    data: *mut c_void,
    user: *mut c_void,
) {
    // SAFETY: the caller's.
    if unsafe { zgx_video_sink_finish(sink, error, data, user) }
        && let Some(done) = done
    {
        // SAFETY: the caller's: once.
        unsafe { done(data, user) }
    }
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
