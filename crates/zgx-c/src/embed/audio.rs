//! Sound (zgx-audio): sounds decoded off the main thread, music streamed,
//! voices, buses and their effects, an app's own effects, and a control's
//! sound as it's activated (`ZGX_EXTRA_SOUND`). As Luau's `audio` has it:
//! a number followed from a state is one command a change, never a call
//! per audio block, and nothing is made until something asks.
//!
//! The engine is the thread's: in an app, the app's (zgx-desktop's, made
//! as first asked for, with zgx-c's `audio` feature); else one made by
//! [`zgx_audio_offline`], rendered by [`zgx_audio_render`] on a clock of its
//! own (tests, a file), or by [`zgx_audio_pulled`], whose frames the app's
//! own output pulls. Without either, what plays plays nothing.
use crate::{Instant, Runtime, bytes, platform::TextFn};
use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    ffi::c_void,
    rc::{Rc, Weak},
    sync::{Arc, Mutex, PoisonError, mpsc},
    thread::ThreadId,
    time::Duration,
};
use zgx::reactive::{Effect, Signal};
use zgx_audio::{
    Audio, Bus, Config, Curve, EffectHandle, Interpolation, Offline, PanLaw, Play, Pull, Ramp,
    Sound, Source, Time, Voice,
    effects::{
        Binaural, Compressor, Delay, Duck, HighPass, HrtfSet, LowPass, Peaking, Reverb, Slope,
    },
};
use zgx_script::native::{Callback, lent};

/// How long a play asked before its sound is ready may wait for it: past
/// it, a click would come long after its button, so it's dropped.
const LATE: Duration = Duration::from_millis(250);
/// A followed number's glide to each new value: long enough not to click.
const GLIDE: f64 = 0.010;
/// Threads that decode sounds.
const LOADERS: usize = 2;

/// The thread's engine, and what follows it.
struct Host {
    audio: Audio,
    runtime: zgx::reactive::Runtime,
    /// Its mixer, rendered by the app ([`zgx_audio_render`]): an offline one's.
    offline: RefCell<Option<Offline>>,
    /// The user's interface-sound setting.
    ui_sounds: Signal<bool>,
    /// Voices playing, by id: what turns each `playing` false as it ends.
    voices: RefCell<HashMap<u64, Weak<VoiceCell>>>,
    /// What follows state into each bus's gain, mute and solo, by its name:
    /// a later follow or a number replaces it, whichever handle set it.
    buses: RefCell<HashMap<(String, u32), Effect>>,
    /// Plays dropped for waiting on their sound past `LATE`.
    late: Cell<u64>,
    #[cfg(all(feature = "audio", not(target_arch = "wasm32")))]
    _listening: Option<zgx_desktop::AudioListening>,
}

thread_local! {
    static HOST: RefCell<Option<Rc<Host>>> = const { RefCell::new(None) };
    /// Sounds loading, by number: what each decoded sound is delivered to.
    static LOADING: RefCell<HashMap<u64, Weak<SoundSlot>>> = RefCell::default();
}

/// The thread's engine: made from the running app's as first asked for.
fn host() -> Option<Rc<Host>> {
    if let Some(host) = HOST.with_borrow(Clone::clone) {
        return Some(host);
    }
    #[cfg(all(feature = "audio", not(target_arch = "wasm32")))]
    if let Some((windows, runtime)) = crate::windows::factory() {
        let listening = windows.on_audio(|event| match event {
            zgx_desktop::AudioEvent::VoicesEnded(ids) => ended(ids),
            zgx_desktop::AudioEvent::UiSounds(on) => {
                if let Some(host) = HOST.with_borrow(Clone::clone) {
                    host.ui_sounds.set(*on);
                }
            }
        });
        let audio = windows.audio();
        let host = Rc::new(Host {
            ui_sounds: runtime.signal(audio.ui_sounds_enabled()),
            audio,
            runtime,
            offline: RefCell::default(),
            voices: RefCell::default(),
            buses: RefCell::default(),
            late: Cell::new(0),
            _listening: Some(listening),
        });
        HOST.set(Some(host.clone()));
        return Some(host);
    }
    // An app on a library built without sound says so once, rather than
    // playing nothing without a word.
    #[cfg(all(not(feature = "audio"), not(target_arch = "wasm32")))]
    if crate::windows::factory().is_some() {
        static SAID: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
        if !SAID.swap(true, std::sync::atomic::Ordering::Relaxed) {
            eprintln!(
                "zgx: this zgx library was built without sound (zgx-c's `audio` feature): \
                 what the app plays plays nothing"
            );
        }
    }
    None
}

/// The app has ended: its engine goes with it (an offline one stays).
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn app_ended() {
    let gone = HOST.with_borrow_mut(|h| match h {
        Some(host) if host.offline.borrow().is_none() => h.take(),
        _ => None,
    });
    drop(gone);
}

/// Voices ended: each one's `playing` turns false.
fn ended(ids: &[u64]) {
    let Some(host) = HOST.with_borrow(Clone::clone) else {
        return;
    };
    let cells: Vec<_> = {
        let mut voices = host.voices.borrow_mut();
        ids.iter()
            .filter_map(|id| voices.remove(id)?.upgrade())
            .collect()
    };
    for cell in cells {
        cell.follows.borrow_mut().iter_mut().for_each(|f| *f = None);
        cell.playing.set(false);
    }
}

/// A time on the engine's clock, `seconds` from its start.
fn time(audio: &Audio, seconds: f64) -> Time {
    Time((seconds.max(0.) * f64::from(audio.rate())).round() as u64)
}

/// `curve` 0 linear, 1 equal power, 2 exponential.
fn curve(curve: u32) -> Curve {
    match curve {
        1 => Curve::EqualPower,
        2 => Curve::Exponential,
        _ => Curve::Linear,
    }
}

/// A number state (`f64`) followed into `set`: now, and as it changes. A
/// value that isn't a finite number is passed over.
///
/// # Safety
/// `state` is a live number state.
unsafe fn follow(host: &Host, state: *const c_void, set: impl Fn(f32) + 'static) -> Effect {
    // SAFETY: the caller's.
    let state = Signal::clone(&*unsafe { lent::<f64>(state) });
    host.runtime.untracked(|| {
        host.runtime.effect(move || {
            let value = state.get();
            if value.is_finite() {
                set(value as f32);
            }
        })
    })
}

/// A flag state followed into `set`.
///
/// # Safety
/// `state` is a live flag state.
unsafe fn follow_flag(host: &Host, state: *const c_void, set: impl Fn(bool) + 'static) -> Effect {
    // SAFETY: the caller's.
    let state = Signal::clone(&*unsafe { lent::<bool>(state) });
    host.runtime
        .untracked(|| host.runtime.effect(move || set(state.get())))
}

// The engine.

/// How an engine is made, each 0 for zgx-audio's default: frames a second,
/// output channels, voices at once, the ceiling of master's limiter (below
/// 0: none), how voices read between frames (`interpolation` 0 cubic, 1
/// linear), master's gain to start with.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct RawAudioConfig {
    pub rate: u32,
    pub channels: u32,
    pub voices: u32,
    pub limiter: f32,
    pub interpolation: u32,
    pub gain: f32,
}

fn config(c: Option<&RawAudioConfig>) -> Config {
    let mut config = Config::default();
    if let Some(c) = c {
        if c.rate != 0 {
            config.rate = c.rate;
        }
        if c.channels != 0 {
            config.channels = c.channels as usize;
        }
        if c.voices != 0 {
            config.voices = c.voices as usize;
        }
        if c.limiter > 0. {
            config.limiter = Some(c.limiter);
        } else if c.limiter < 0. {
            config.limiter = None;
        }
        config.interpolation = match c.interpolation {
            1 => Interpolation::Linear,
            _ => Interpolation::Cubic,
        };
        if c.gain > 0. {
            config.gain = c.gain;
        }
    }
    config
}

fn made(runtime: &zgx::reactive::Runtime, audio: Audio, offline: Option<Offline>) {
    let host = Rc::new(Host {
        ui_sounds: runtime.signal(audio.ui_sounds_enabled()),
        audio,
        runtime: runtime.clone(),
        offline: RefCell::new(offline),
        voices: RefCell::default(),
        buses: RefCell::default(),
        late: Cell::new(0),
        #[cfg(all(feature = "audio", not(target_arch = "wasm32")))]
        _listening: None,
    });
    let before = HOST.replace(Some(host));
    drop(before);
}

/// Makes the thread's engine one rendered by [`zgx_audio_render`], on a
/// clock of its own (`config` may be null: the defaults), in place of the
/// one it had. False for a config zgx-audio refuses.
///
/// # Safety
/// `runtime` is live; `config` is null or live for the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_audio_offline(
    runtime: *const Runtime,
    config: *const RawAudioConfig,
) -> bool {
    // SAFETY: the caller's.
    let (runtime, config) = unsafe { (&*runtime, config.as_ref()) };
    match Audio::offline(self::config(config)) {
        Ok((audio, offline)) => {
            made(runtime, audio, Some(offline));
            true
        }
        Err(_) => false,
    }
}

/// Renders the thread's offline engine's next frames into `out` (`len`
/// samples, its channels interleaved: whole frames of them), then delivers
/// what it has done (voices ended, sounds decoded): false with none.
///
/// # Safety
/// `out` has room for `len` samples.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_audio_render(out: *mut f32, len: usize) -> bool {
    let Some(host) = HOST.with_borrow(Clone::clone) else {
        return false;
    };
    let mut offline = host.offline.borrow_mut();
    let Some(offline) = offline.as_mut() else {
        return false;
    };
    let len = len - len % offline.channels();
    if len > 0 {
        // SAFETY: the caller's.
        offline.render(unsafe { std::slice::from_raw_parts_mut(out, len) });
    }
    zgx_audio_update();
    true
}

/// An engine whose frames the app's own output pulls: from `zgx_audio_pull_fill`,
/// on its audio thread, once `wake` is called (from the thread that
/// played, as the first sound starts) until it says the quiet has lasted.
/// The thread's engine from now on; null for a config zgx-audio refuses.
///
/// # Safety
/// `runtime` is live; `config` null or live for the call; `wake` may be
/// called from any thread, until `free` is.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_audio_pulled(
    runtime: *const Runtime,
    config: *const RawAudioConfig,
    wake: Callback,
    data: *mut c_void,
    user: *mut c_void,
    free: Option<Callback>,
) -> *mut c_void {
    struct Wake(Callback, *mut c_void, *mut c_void, Option<Callback>);
    // SAFETY: the caller's: `wake` may be called from any thread.
    unsafe impl Send for Wake {}
    unsafe impl Sync for Wake {}
    impl Drop for Wake {
        fn drop(&mut self) {
            if let Some(free) = self.3 {
                // SAFETY: the caller's: once.
                unsafe { free(self.1, self.2) }
            }
        }
    }
    let wake = Wake(wake, data, user, free);
    // SAFETY: the caller's.
    let (runtime, config) = unsafe { (&*runtime, config.as_ref()) };
    match Audio::pulled(self::config(config), move || {
        let w = &wake;
        // SAFETY: the caller's.
        unsafe { (w.0)(w.1, w.2) }
    }) {
        Ok((audio, pull)) => {
            made(runtime, audio, None);
            Box::into_raw(Box::new(pull)).cast()
        }
        Err(_) => std::ptr::null_mut(),
    }
}

/// Fills `out` (`len` samples, interleaved) with the engine's next frames,
/// on the output's thread: false once the quiet after the last sound has
/// lasted, when the output may stop asking until it is woken again.
///
/// # Safety
/// `pull` is `zgx_audio_pulled`'s, used by one thread at a time; `out` has
/// room for `len` samples.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_audio_pull_fill(pull: *mut c_void, out: *mut f32, len: usize) -> bool {
    // SAFETY: the caller's.
    let pull = unsafe { &mut *pull.cast::<Pull>() };
    // SAFETY: the caller's.
    pull.fill(unsafe { std::slice::from_raw_parts_mut(out, len) })
}

/// Lets go of a pulled engine's output.
///
/// # Safety
/// `pull` is `zgx_audio_pulled`'s, let go once.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_audio_pull_release(pull: *mut c_void) {
    // SAFETY: the caller's.
    drop(unsafe { Box::from_raw(pull.cast::<Pull>()) });
}
/// Whether the app's output should be running: false once the quiet after
/// the last sound has lasted (`zgx_audio_pull_fill` said so), until a sound
/// wakes it.
///
/// # Safety
/// `pull` is `zgx_audio_pulled`'s, used by one thread at a time.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_audio_pull_running(pull: *const c_void) -> bool {
    // SAFETY: the caller's.
    unsafe { &*pull.cast::<Pull>() }.running()
}
/// The app's output now runs at `rate` frames a second (its device changed):
/// the engine mixes at it from the next fill.
///
/// # Safety
/// `pull` is `zgx_audio_pulled`'s, used by one thread at a time.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_audio_pull_set_rate(pull: *mut c_void, rate: u32) {
    // SAFETY: the caller's.
    unsafe { &mut *pull.cast::<Pull>() }.set_rate(rate);
}

/// Lets go of the thread's engine, if it isn't an app's: what plays stops.
#[unsafe(no_mangle)]
pub extern "C" fn zgx_audio_end() {
    let gone = HOST.take();
    drop(gone);
}

/// Delivers what the engine has done since last asked: voices ended
/// (`playing` false) and sounds decoded (ready). An app's engine delivers
/// on its own; an offline one as it renders.
#[unsafe(no_mangle)]
pub extern "C" fn zgx_audio_update() {
    deliver();
    if let Some(host) = HOST.with_borrow(Clone::clone) {
        host.audio.update();
        let ended_now = host.audio.take_ended();
        if !ended_now.is_empty() {
            ended(&ended_now);
        }
    }
}

/// The engine's clock in seconds: the frame it mixes next, over its rate.
/// 0 with no engine.
#[unsafe(no_mangle)]
pub extern "C" fn zgx_audio_now() -> f64 {
    host().map_or(0., |h| h.audio.now().0 as f64 / f64::from(h.audio.rate()))
}

/// Starts the output now, for a sound soon to come.
#[unsafe(no_mangle)]
pub extern "C" fn zgx_audio_prewarm() {
    if let Some(host) = host() {
        host.audio.prewarm();
    }
}

/// Whether interface sounds (the `ui` bus) play: the user's setting,
/// followed in a computed value or an effect. True with no engine.
#[unsafe(no_mangle)]
pub extern "C" fn zgx_audio_ui_sounds_enabled() -> bool {
    host().is_none_or(|h| h.ui_sounds.get())
}
/// Follows the user's interface-sound setting, as an app with its own
/// output passes it on: off, the `ui` bus is silent and every other plays
/// on. False with no engine.
#[unsafe(no_mangle)]
pub extern "C" fn zgx_audio_set_ui_sounds(enabled: bool) -> bool {
    let Some(host) = host() else {
        return false;
    };
    host.ui_sounds.set(enabled);
    host.audio.set_ui_sounds(enabled).is_ok()
}
/// The engine's frames a second; 0 with none.
#[unsafe(no_mangle)]
pub extern "C" fn zgx_audio_rate() -> u32 {
    host().map_or(0, |h| h.audio.rate())
}
/// How many blocks took each number of microseconds to mix (the last
/// entry: that long or longer) since the engine was made, the first `room`
/// into `out`; how many entries there are (0 with no engine).
///
/// # Safety
/// `out` holds `room` (null if 0).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_audio_block_times(out: *mut u32, room: usize) -> usize {
    let times = host().map(|h| h.audio.block_times()).unwrap_or_default();
    for (i, n) in times.iter().take(room).enumerate() {
        // SAFETY: the caller's: room for `room`.
        unsafe { *out.add(i) = *n };
    }
    times.len()
}

/// What the mixer has done (`audio.stats()`), and when sound is heard:
/// `latency` frames between a command's time and its sound leaving the
/// mixer; on the device's clock in nanoseconds (0 until a device says),
/// when the last block was asked for and when its first frame will be
/// heard, when the latest play's first frame will be heard and when the
/// block that started it was asked for; how long the last start took the
/// device (microseconds), streams lost and started again, and starts that
/// failed (`zgx_audio_device_error` says why).
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct RawAudioStats {
    pub voices: u64,
    pub stolen: u64,
    pub dropped: u64,
    pub late: u64,
    pub dry: u64,
    pub streams: u64,
    pub underruns: u64,
    pub starts: u64,
    pub stops: u64,
    pub frames: u64,
    pub latency: u64,
    pub block_asked: u64,
    pub block_heard: u64,
    pub play_heard: u64,
    pub play_asked: u64,
    pub start_micros: u64,
    pub losses: u64,
    pub failures: u64,
    pub peak: f32,
    pub running: bool,
}

/// The mixer's counts into `out`: all 0 with no engine.
///
/// # Safety
/// `out` is live.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_audio_stats(out: *mut RawAudioStats) {
    let stats = host().map(|h| (h.audio.stats(), h.late.get(), h.audio.latency()));
    let raw = match stats {
        Some((s, late, latency)) => RawAudioStats {
            voices: s.voices,
            stolen: s.stolen,
            dropped: s.dropped,
            late: s.late + late,
            dry: s.dry,
            streams: s.streams,
            underruns: s.underruns,
            starts: s.starts,
            stops: s.stops,
            frames: s.frames,
            latency: latency as u64,
            block_asked: s.block_asked,
            block_heard: s.block_heard,
            play_heard: s.play_heard,
            play_asked: s.play_asked,
            start_micros: s.start_micros,
            losses: s.losses,
            failures: s.failures,
            peak: s.peak,
            running: s.running,
        },
        None => RawAudioStats::default(),
    };
    // SAFETY: the caller's.
    unsafe { out.write(raw) };
}

/// Why the output last failed to start, lent to `f`: false (and `f` not
/// called) if it hasn't.
///
/// # Safety
/// `f` may be called with `data` and `user`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_audio_device_error(
    f: TextFn,
    data: *mut c_void,
    user: *mut c_void,
) -> bool {
    match host().and_then(|h| h.audio.device_error()) {
        Some(why) => {
            // SAFETY: the caller's.
            unsafe { f(data, user, why.as_ptr(), why.len()) };
            true
        }
        None => false,
    }
}

// Sounds.

/// A sound, as the C interface holds it: decoded off the main thread.
pub struct SoundSlot {
    runtime: zgx::reactive::Runtime,
    source: RefCell<Option<Source>>,
    sound: RefCell<Option<Sound>>,
    ready: Signal<bool>,
    error: Signal<Option<String>>,
    duration: Signal<f64>,
    /// Plays asked for before it was ready.
    waiting: RefCell<Vec<(Rc<VoiceCell>, Spec, Instant)>>,
}

/// Decoded, waiting for the thread that asked: its number, and what came.
type Decoded = (ThreadId, u64, Result<Sound, String>);
static DECODED: Mutex<Vec<Decoded>> = Mutex::new(Vec::new());
static LOADS: Mutex<Option<mpsc::Sender<(ThreadId, u64, Source)>>> = Mutex::new(None);
static NEXT_LOAD: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

/// Decodes `source` on a loader thread, for this thread's `slot`.
fn load(slot: &Rc<SoundSlot>) {
    let Some(source) = slot.source.borrow_mut().take() else {
        return;
    };
    let number = NEXT_LOAD.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    LOADING.with_borrow_mut(|l| l.insert(number, Rc::downgrade(slot)));
    // No threads in a browser: decoded here, delivered at the loop's next
    // turn as a loader's are.
    #[cfg(target_arch = "wasm32")]
    {
        let decoded = source.decode().map_err(|e| e.to_string());
        DECODED
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push((std::thread::current().id(), number, decoded));
        // SAFETY: a function with no words.
        unsafe {
            crate::post::zgx_post(
                Some(delivered),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                None,
            )
        };
        return;
    }
    #[cfg_attr(target_arch = "wasm32", allow(unreachable_code))]
    let mut loads = LOADS.lock().unwrap_or_else(PoisonError::into_inner);
    let send = loads.get_or_insert_with(|| {
        let (send, receive) = mpsc::channel::<(ThreadId, u64, Source)>();
        let receive = Arc::new(Mutex::new(receive));
        for _ in 0..LOADERS {
            let receive = receive.clone();
            let _ = std::thread::Builder::new()
                .name("zgx-c sounds".into())
                .spawn(move || {
                    loop {
                        let next = receive
                            .lock()
                            .unwrap_or_else(PoisonError::into_inner)
                            .recv();
                        let Ok((thread, number, source)) = next else {
                            break;
                        };
                        // Its error names its file.
                        let decoded = source.decode().map_err(|e| e.to_string());
                        DECODED
                            .lock()
                            .unwrap_or_else(PoisonError::into_inner)
                            .push((thread, number, decoded));
                        // The app's thread delivers it at its loop's next
                        // turn; an offline engine as it renders.
                        // SAFETY: a function with no words.
                        unsafe {
                            crate::post::zgx_post(
                                Some(delivered),
                                std::ptr::null_mut(),
                                std::ptr::null_mut(),
                                None,
                            )
                        };
                    }
                });
        }
        send
    });
    let _ = send.send((std::thread::current().id(), number, source));
}

unsafe extern "C" fn delivered(_: *mut c_void, _: *mut c_void) {
    deliver();
}

/// Sounds decoded for this thread, given to their slots.
fn deliver() {
    let me = std::thread::current().id();
    let mine: Vec<_> = {
        let mut decoded = DECODED.lock().unwrap_or_else(PoisonError::into_inner);
        if decoded.is_empty() {
            return;
        }
        let (mine, others) = std::mem::take(&mut *decoded)
            .into_iter()
            .partition(|(thread, _, _)| *thread == me);
        *decoded = others;
        mine
    };
    for (_, number, decoded) in mine {
        if let Some(slot) = LOADING.with_borrow_mut(|l| l.remove(&number)?.upgrade()) {
            slot.loaded(decoded);
        }
    }
}

impl SoundSlot {
    fn new(runtime: &zgx::reactive::Runtime, source: Source) -> Rc<SoundSlot> {
        Rc::new(SoundSlot {
            runtime: runtime.clone(),
            source: RefCell::new(Some(source)),
            sound: RefCell::default(),
            ready: runtime.signal(false),
            error: runtime.signal(None),
            duration: runtime.signal(0.),
            waiting: RefCell::default(),
        })
    }
    fn loaded(&self, loaded: Result<Sound, String>) {
        let waiting = std::mem::take(&mut *self.waiting.borrow_mut());
        match loaded {
            Ok(sound) => {
                *self.sound.borrow_mut() = Some(sound.clone());
                self.duration.set(sound.duration().as_secs_f64());
                self.ready.set(true);
                let now = Instant::now();
                for (cell, spec, asked) in waiting {
                    if cell.cancelled.get() {
                        continue;
                    }
                    if now.saturating_duration_since(asked) > LATE {
                        if let Some(host) = HOST.with_borrow(Clone::clone) {
                            host.late.set(host.late.get() + 1);
                        }
                        cell.playing.set(false);
                        continue;
                    }
                    start(&sound, &cell, spec);
                }
            }
            Err(error) => {
                self.error.set(Some(error));
                for (cell, _, _) in waiting {
                    cell.playing.set(false);
                }
            }
        }
    }
}

/// # Safety
/// `s` is a live sound.
unsafe fn slot<'a>(s: *const c_void) -> &'a Rc<SoundSlot> {
    // SAFETY: the caller's: a `Box<Rc<SoundSlot>>`.
    unsafe { &*s.cast::<Rc<SoundSlot>>() }
}

/// A sound from the file at `path` (WAV; Ogg Vorbis, MP3 and Opus with
/// zgx-c's features of those names), decoded whole on a thread of its own
/// (`preload`: now; else as it's first played). Ready
/// ([`zgx_sound_ready`]) once decoded; a play asked for before is started
/// then, if that's within 250 ms of the ask.
///
/// # Safety
/// `runtime` is live; `path` is `len` bytes of UTF-8.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_sound_load(
    runtime: *const Runtime,
    path: *const u8,
    len: usize,
    preload: bool,
) -> *const c_void {
    // SAFETY: the caller's.
    let path = String::from_utf8_lossy(unsafe { bytes(path, len) }).into_owned();
    // SAFETY: the caller's.
    let slot = SoundSlot::new(unsafe { &*runtime }, Source::file(path));
    if preload {
        load(&slot);
    }
    Box::into_raw(Box::new(slot)).cast()
}

/// A sound from a file's bytes, copied, decoded as [`zgx_sound_load`]'s.
///
/// # Safety
/// `runtime` is live; `len` bytes at `at`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_sound_load_bytes(
    runtime: *const Runtime,
    at: *const u8,
    len: usize,
) -> *const c_void {
    // SAFETY: the caller's.
    let source = Source::bytes(unsafe { bytes(at, len) }.to_vec());
    // SAFETY: the caller's.
    let slot = SoundSlot::new(unsafe { &*runtime }, source);
    load(&slot);
    Box::into_raw(Box::new(slot)).cast()
}

/// A sound of `len` samples (`channels` interleaved, at `rate`), copied:
/// ready at once, or with its error.
///
/// # Safety
/// `runtime` is live; `len` samples at `samples`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_sound_from_samples(
    runtime: *const Runtime,
    samples: *const f32,
    len: usize,
    channels: u32,
    rate: u32,
) -> *const c_void {
    let samples = match samples.is_null() || len == 0 {
        true => &[][..],
        // SAFETY: the caller's.
        false => unsafe { std::slice::from_raw_parts(samples, len) },
    };
    // SAFETY: the caller's.
    let slot = SoundSlot::new(unsafe { &*runtime }, Source::bytes(Vec::new()));
    slot.source.take();
    slot.loaded(Sound::from_samples(samples, channels as usize, rate).map_err(|e| e.to_string()));
    Box::into_raw(Box::new(slot)).cast()
}

/// Lets go of the caller's sound: what plays it plays on.
///
/// # Safety
/// `s` is a live sound, let go once.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_sound_release(s: *const c_void) {
    // SAFETY: the caller's.
    drop(unsafe { Box::from_raw(s.cast_mut().cast::<Rc<SoundSlot>>()) });
}

/// Whether it's decoded: followed in a computed value or an effect.
///
/// # Safety
/// `s` is a live sound.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_sound_ready(s: *const c_void) -> bool {
    // SAFETY: the caller's.
    unsafe { slot(s) }.ready.get()
}

/// Its length in seconds once ready (else 0), followed.
///
/// # Safety
/// `s` is a live sound.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_sound_duration(s: *const c_void) -> f64 {
    // SAFETY: the caller's.
    unsafe { slot(s) }.duration.get()
}
/// Its frames, channels and rate into `out`; false (nothing written) until
/// it's decoded.
///
/// # Safety
/// `s` is a live sound; `out` holds three.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_sound_format(s: *const c_void, out: *mut [u64; 3]) -> bool {
    // SAFETY: the caller's.
    let sound = unsafe { slot(s) }.sound.borrow();
    let Some(sound) = sound.as_ref() else {
        return false;
    };
    let format = [
        sound.frames() as u64,
        sound.channels() as u64,
        u64::from(sound.rate()),
    ];
    // SAFETY: the caller's.
    unsafe { *out = format };
    true
}

/// Why it couldn't be loaded, lent to `f`, followed: false (and `f` not
/// called) while it could.
///
/// # Safety
/// `s` is a live sound.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_sound_error(
    s: *const c_void,
    f: TextFn,
    data: *mut c_void,
    user: *mut c_void,
) -> bool {
    // SAFETY: the caller's.
    unsafe { slot(s) }.error.with(|error| match error {
        Some(error) => {
            // SAFETY: the caller's.
            unsafe { f(data, user, error.as_ptr(), error.len()) };
            true
        }
        None => false,
    })
}

/// A control's sound at a level and pitch of its own: `gain` and `pitch`
/// (each 0 to 16, to 1/4096) as one word, a `ZGX_EXTRA_SOUND` property's
/// `c` for [`zgx_sound_activate`] (0: as recorded).
#[unsafe(no_mangle)]
pub extern "C" fn zgx_sound_level(gain: f32, pitch: f32) -> *mut c_void {
    let q = |v: f32| (v.clamp(0., 15.999) * 4096.).round() as usize & 0xFFFF;
    (q(gain) | q(pitch) << 16) as *mut c_void
}

/// Plays `sound` on the `ui` bus now, at `level`'s ([`zgx_sound_level`]):
/// a `ZGX_EXTRA_SOUND` property's function, called as its control is
/// activated, before its click handler.
///
/// # Safety
/// `sound` is a live sound.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_sound_activate(sound: *mut c_void, level: *mut c_void) {
    let Some(host) = host() else {
        return;
    };
    let level = level as usize;
    let (gain, pitch) = match level {
        0 => (1., 1.),
        _ => (
            (level & 0xFFFF) as f32 / 4096.,
            (level >> 16 & 0xFFFF) as f32 / 4096.,
        ),
    };
    let spec = Spec {
        bus: host.audio.bus("ui"),
        gain: (gain, std::ptr::null()),
        pan: (0., std::ptr::null()),
        pitch: (pitch, std::ptr::null()),
        ..Spec::default()
    };
    // SAFETY: the caller's.
    let slot = unsafe { slot(sound) };
    drop(play(slot, spec));
}

// Voices.

/// A voice, as the C interface holds it: playing, or waiting for its sound.
pub struct VoiceCell {
    voice: RefCell<Option<Voice>>,
    pub(super) playing: Signal<bool>,
    /// Stopped before it started: it never will.
    cancelled: Cell<bool>,
    /// The frame the next call lands on (`zgx_voice_at`).
    at: Cell<Option<Time>>,
    /// What follows state into its gain, pan and pitch.
    follows: RefCell<[Option<Effect>; 4]>,
}
impl VoiceCell {
    /// Its voice, for the next call: at the frame `zgx_voice_at` set.
    pub(super) fn voice(&self) -> Option<Voice> {
        let voice = self.voice.borrow().clone()?;
        Some(match self.at.take() {
            Some(at) => voice.at(at),
            None => voice,
        })
    }
}

/// How a sound plays (`audio.play`'s options): into `bus` (null: the
/// call's default), at `gain`, `pan` (-1 left to 1 right) and `pitch` (2 an
/// octave up), each followed from a number state if one is given instead;
/// `at` a time on `zgx_audio_now`'s clock (below 0: as soon as it can);
/// `looping`, between `loop_start` and `loop_end` seconds into the sound
/// (`loop_end` at most `loop_start`: the whole); kept over lower
/// `priority` when every voice plays; faded in over `fade_in` seconds along
/// `fade_curve`; panned by `law` (0 a balance, 1 equal power); through its
/// own low-pass at `cutoff` Hz (0: none); started `offset` seconds into the
/// sound; sent to up to two buses (null: none) at their levels.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct RawPlay {
    pub bus: *const c_void,
    pub gain: f32,
    pub pan: f32,
    pub pitch: f32,
    pub gain_state: *const c_void,
    pub pan_state: *const c_void,
    pub pitch_state: *const c_void,
    pub at: f64,
    pub loop_start: f64,
    pub loop_end: f64,
    pub fade_in: f64,
    pub fade_curve: u32,
    pub law: u32,
    pub priority: i8,
    pub looping: bool,
    pub cutoff: f32,
    pub offset: f64,
    pub send_buses: [*const c_void; 2],
    pub send_levels: [f32; 2],
}

/// A play, as asked.
#[derive(Clone)]
struct Spec {
    bus: Option<Bus>,
    gain: (f32, *const c_void),
    pan: (f32, *const c_void),
    pitch: (f32, *const c_void),
    at: Option<Time>,
    looping: bool,
    loop_points: Option<(f64, f64)>,
    priority: i8,
    fade_in: Option<Ramp>,
    law: PanLaw,
    cutoff: Option<f32>,
    /// Seconds into the sound.
    offset: f64,
    sends: Vec<(Bus, f32)>,
}
impl Default for Spec {
    fn default() -> Self {
        Spec {
            bus: None,
            gain: (1., std::ptr::null()),
            pan: (0., std::ptr::null()),
            pitch: (1., std::ptr::null()),
            at: None,
            looping: false,
            loop_points: None,
            priority: 0,
            fade_in: None,
            law: PanLaw::Balance,
            cutoff: None,
            offset: 0.,
            sends: Vec::new(),
        }
    }
}

/// `raw` as a play's spec, into `default_bus` unless it says.
///
/// # Safety
/// `raw` is live, its bus and states live.
unsafe fn spec(host: &Host, raw: &RawPlay, default_bus: &str) -> Spec {
    let bus = match raw.bus.is_null() {
        // SAFETY: the caller's.
        false => Some(unsafe { bus_of(raw.bus) }.bus.clone()),
        true => host.audio.bus(default_bus),
    };
    // A state's value now, or the number.
    let now = |n: f32, s: *const c_void| match s.is_null() {
        true => (n, s),
        // SAFETY: the caller's.
        false => (unsafe { lent::<f64>(s) }.with_untracked(|v| *v) as f32, s),
    };
    Spec {
        bus,
        gain: now(raw.gain, raw.gain_state),
        pan: now(raw.pan, raw.pan_state),
        pitch: now(raw.pitch, raw.pitch_state),
        at: (raw.at >= 0.).then(|| time(&host.audio, raw.at)),
        looping: raw.looping,
        loop_points: (raw.loop_end > raw.loop_start).then_some((raw.loop_start, raw.loop_end)),
        priority: raw.priority,
        fade_in: (raw.fade_in > 0.)
            .then(|| Ramp::seconds(raw.fade_in).curve(curve(raw.fade_curve))),
        law: match raw.law {
            1 => PanLaw::EqualPower,
            _ => PanLaw::Balance,
        },
        cutoff: (raw.cutoff > 0.).then_some(raw.cutoff),
        offset: if raw.offset > 0. { raw.offset } else { 0. },
        sends: (raw.send_buses.iter().zip(raw.send_levels))
            .filter(|(b, _)| !b.is_null())
            // SAFETY: the caller's: live buses.
            .map(|(b, level)| (unsafe { bus_of(*b) }.bus.clone(), level))
            .collect(),
    }
}

impl Spec {
    fn play(&self) -> Play {
        let mut play = Play::new()
            .gain(self.gain.0)
            .pan(self.pan.0)
            .pitch(self.pitch.0)
            .priority(self.priority)
            .law(self.law);
        if let Some(bus) = &self.bus {
            play = play.bus(bus);
        }
        if let Some(at) = self.at {
            play = play.at(at);
        }
        if let Some(fade) = self.fade_in {
            play = play.fade_in(fade);
        }
        if let Some(hz) = self.cutoff {
            play = play.cutoff(hz);
        }
        for (bus, level) in &self.sends {
            play = play.send(bus, *level);
        }
        play
    }
    /// Its offset in frames of a sound at `rate`.
    fn offset_at(&self, rate: u32) -> u64 {
        (self.offset * f64::from(rate)).round() as u64
    }
}

/// Plays `slot`'s sound as `spec` says: now if it's ready, when it is if
/// it isn't.
fn play(slot: &Rc<SoundSlot>, spec: Spec) -> Rc<VoiceCell> {
    let runtime = HOST.with_borrow(|h| h.as_ref().map(|h| h.runtime.clone()));
    let cell = Rc::new(VoiceCell {
        voice: RefCell::default(),
        playing: match &runtime {
            Some(runtime) => runtime.signal(true),
            None => slot.runtime.signal(false),
        },
        cancelled: Cell::new(false),
        at: Cell::new(None),
        follows: RefCell::default(),
    });
    if runtime.is_none() {
        return cell;
    }
    let sound = slot.sound.borrow().clone();
    match sound {
        Some(sound) => start(&sound, &cell, spec),
        None if slot.error.with_untracked(Option::is_some) => {
            cell.playing.set(false);
        }
        None => {
            slot.waiting
                .borrow_mut()
                .push((cell.clone(), spec, Instant::now()));
            load(slot);
        }
    }
    cell
}

/// Starts `sound` for `cell`, as `spec` says.
fn start(sound: &Sound, cell: &Rc<VoiceCell>, spec: Spec) {
    let Some(host) = HOST.with_borrow(Clone::clone) else {
        cell.playing.set(false);
        return;
    };
    let mut play = spec.play().offset(spec.offset_at(sound.rate()));
    if spec.looping {
        play = match spec.loop_points {
            Some((start, end)) => {
                let rate = f64::from(sound.rate());
                let frame = |s: f64| (s.max(0.) * rate).round() as u64;
                play.loop_frames(frame(start)..frame(end).min(sound.frames() as u64))
            }
            None => play.looping(true),
        };
    }
    match host.audio.play(sound, play) {
        Ok(voice) => track(&host, voice, cell, &spec),
        Err(error) => {
            eprintln!("zgx: a sound's play: {error}");
            cell.playing.set(false);
        }
    }
}

/// Keeps `voice`, now playing: its `playing`, and what follows state into
/// its gain, pan and pitch.
fn track(host: &Host, voice: Voice, cell: &Rc<VoiceCell>, spec: &Spec) {
    *cell.voice.borrow_mut() = Some(voice.clone());
    host.voices
        .borrow_mut()
        .insert(voice.id(), Rc::downgrade(cell));
    let mut follows = cell.follows.borrow_mut();
    for (which, (_, state)) in [spec.gain, spec.pan, spec.pitch].into_iter().enumerate() {
        if !state.is_null() {
            // SAFETY: the caller's: a live number state.
            follows[which] = Some(unsafe { follow(host, state, voice_setter(&voice, which)) });
        }
    }
}

/// What sets a voice's gain (0), pan (1), pitch (2) or cutoff (3), with the
/// glide.
fn voice_setter(voice: &Voice, which: usize) -> impl Fn(f32) + 'static {
    let voice = voice.clone();
    move |value| {
        let ramp = Ramp::seconds(GLIDE);
        let _ = match which {
            0 => voice.set_gain(value, ramp),
            1 => voice.set_pan(value, ramp),
            2 => voice.set_pitch(value, ramp),
            _ => voice.set_cutoff(value, ramp),
        };
    }
}

/// # Safety
/// `v` is a live voice.
pub(super) unsafe fn cell<'a>(v: *const c_void) -> &'a Rc<VoiceCell> {
    // SAFETY: the caller's: a `Box<Rc<VoiceCell>>`.
    unsafe { &*v.cast::<Rc<VoiceCell>>() }
}

fn voice_handle(cell: Rc<VoiceCell>) -> *const c_void {
    Box::into_raw(Box::new(cell)).cast()
}

/// Plays `sound` as `play` says (on the `world` bus unless it says): its
/// voice, playing, or waiting for the sound to be decoded.
///
/// # Safety
/// `sound` is a live sound; `play` live for the call, its bus and states live.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_audio_play(
    sound: *const c_void,
    play: *const RawPlay,
) -> *const c_void {
    // SAFETY: the caller's.
    let slot = unsafe { slot(sound) };
    let spec = match host() {
        // SAFETY: the caller's.
        Some(host) => unsafe { spec(&host, &*play, "world") },
        None => Spec::default(),
    };
    voice_handle(self::play(slot, spec))
}

/// Streams the file at `path` as it decodes (on the `music` bus unless
/// `play` says): music, ambience, anything long. It loops whole.
///
/// # Safety
/// `path` is `len` bytes of UTF-8; `play` as [`zgx_audio_play`]'s.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_audio_music(
    path: *const u8,
    len: usize,
    play: *const RawPlay,
) -> *const c_void {
    // SAFETY: the caller's.
    let path = String::from_utf8_lossy(unsafe { bytes(path, len) }).into_owned();
    let Some(host) = host() else {
        let runtime = zgx::reactive::Runtime::new();
        return voice_handle(Rc::new(VoiceCell {
            voice: RefCell::default(),
            playing: runtime.signal(false),
            cancelled: Cell::new(true),
            at: Cell::new(None),
            follows: RefCell::default(),
        }));
    };
    // SAFETY: the caller's.
    let spec = unsafe { spec(&host, &*play, "music") };
    let cell = Rc::new(VoiceCell {
        voice: RefCell::default(),
        playing: host.runtime.signal(true),
        cancelled: Cell::new(false),
        at: Cell::new(None),
        follows: RefCell::default(),
    });
    match host
        .audio
        .stream(Source::file(&path), spec.play().looping(spec.looping))
    {
        Ok(voice) => track(&host, voice, &cell, &spec),
        Err(error) => {
            eprintln!("zgx: music {path}: {error}");
            cell.playing.set(false);
        }
    }
    voice_handle(cell)
}

/// Lets go of the caller's voice: it plays on, and stops following state.
///
/// # Safety
/// `v` is a live voice, let go once.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_voice_release(v: *const c_void) {
    // SAFETY: the caller's.
    let cell = unsafe { Box::from_raw(v.cast_mut().cast::<Rc<VoiceCell>>()) };
    cell.follows.borrow_mut().iter_mut().for_each(|f| *f = None);
}

/// Whether it plays: true until it has ended or been stopped, followed.
///
/// # Safety
/// `v` is a live voice.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_voice_playing(v: *const c_void) -> bool {
    // SAFETY: the caller's.
    unsafe { cell(v) }.playing.get()
}

/// Its number (zgx-audio's `Voice::id`): 0 until it has started.
///
/// # Safety
/// `v` is a live voice.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_voice_id(v: *const c_void) -> u64 {
    // SAFETY: the caller's.
    unsafe { cell(v) }
        .voice
        .borrow()
        .as_ref()
        .map_or(0, Voice::id)
}

/// The next call on it lands on the frame `seconds` on the engine's clock.
///
/// # Safety
/// `v` is a live voice.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_voice_at(v: *const c_void, seconds: f64) {
    if let Some(host) = host() {
        // SAFETY: the caller's.
        unsafe { cell(v) }.at.set(Some(time(&host.audio, seconds)));
    }
}

/// Fades it out over `seconds` (below 0: 5 ms) and stops it.
///
/// # Safety
/// `v` is a live voice.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_voice_stop(v: *const c_void, seconds: f64) {
    // SAFETY: the caller's.
    let cell = unsafe { cell(v) };
    match cell.voice() {
        Some(voice) => {
            let _ = match seconds >= 0. {
                true => voice.stop_after(Ramp::seconds(seconds)),
                false => voice.stop(),
            };
        }
        None => {
            cell.cancelled.set(true);
            cell.playing.set(false);
        }
    }
}

/// Moves its gain to `gain` over `seconds` along `curve`, taking it over
/// from a state it followed.
///
/// # Safety
/// `v` is a live voice.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_voice_fade(v: *const c_void, gain: f32, seconds: f64, curve: u32) {
    // SAFETY: the caller's.
    let cell = unsafe { cell(v) };
    cell.follows.borrow_mut()[0] = None;
    if let Some(voice) = cell.voice() {
        let _ = voice.set_gain(gain, Ramp::seconds(seconds).curve(self::curve(curve)));
    }
}

/// Sets its gain (`which` 0), pan (1), pitch (2) or own low-pass's cutoff
/// (3, Hz) to `value`, or follows it from `state` (a number state) if one
/// is given, replacing what followed before.
///
/// # Safety
/// `v` is a live voice; `state` null or a live number state.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_voice_set(
    v: *const c_void,
    which: u32,
    value: f32,
    state: *const c_void,
) {
    // SAFETY: the caller's.
    let cell = unsafe { cell(v) };
    let which = which.min(3) as usize;
    cell.follows.borrow_mut()[which] = None;
    let Some(voice) = cell.voice() else {
        return;
    };
    let set = voice_setter(&voice, which);
    match (state.is_null(), host()) {
        (true, _) => set(value),
        // SAFETY: the caller's.
        (false, Some(host)) => {
            cell.follows.borrow_mut()[which] = Some(unsafe { follow(&host, state, set) })
        }
        (false, None) => {}
    }
}

/// Mixes it into `bus` too, at `level` (a gain) over `seconds`: a send (to
/// a bus with a reverb, a binaural effect). Two buses at most: a third is
/// refused until one is brought to 0, which takes it away.
///
/// # Safety
/// `v` is a live voice; `bus` a live bus.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_voice_send(
    v: *const c_void,
    bus: *const c_void,
    level: f32,
    seconds: f64,
) {
    // SAFETY: the caller's.
    let (cell, bus) = unsafe { (cell(v), &bus_of(bus).bus) };
    if let Some(voice) = cell.voice() {
        let _ = voice.set_send(bus, level, Ramp::seconds(seconds.max(0.)));
    }
}

/// Fades it out (and stops it) while `to`, started silent, comes up to
/// `gain`, over `seconds`, along equal-power curves.
///
/// # Safety
/// `v` and `to` are live voices.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_voice_crossfade(
    v: *const c_void,
    to: *const c_void,
    seconds: f64,
    gain: f32,
) {
    let ramp = Ramp::seconds(seconds).curve(Curve::EqualPower);
    // SAFETY: the caller's.
    let (from, to) = unsafe { (cell(v), cell(to)) };
    from.follows.borrow_mut()[0] = None;
    match from.voice() {
        Some(voice) => {
            let _ = voice.stop_after(ramp);
        }
        None => {
            from.cancelled.set(true);
            from.playing.set(false);
        }
    }
    to.follows.borrow_mut()[0] = None;
    if let Some(voice) = to.voice() {
        let _ = voice.set_gain(gain, ramp);
    }
}

// Buses.

/// A bus, as the C interface holds it.
pub struct BusCell {
    bus: Bus,
    name: String,
    at: Cell<Option<Time>>,
}
impl BusCell {
    fn bus(&self) -> Bus {
        match self.at.take() {
            Some(at) => self.bus.at(at),
            None => self.bus.clone(),
        }
    }
}

/// # Safety
/// `b` is a live bus.
unsafe fn bus_of<'a>(b: *const c_void) -> &'a BusCell {
    // SAFETY: the caller's.
    unsafe { &*b.cast::<BusCell>() }
}

fn bus_handle(bus: Bus) -> *const c_void {
    let name = bus.name();
    Box::into_raw(Box::new(BusCell {
        bus,
        name,
        at: Cell::new(None),
    }))
    .cast()
}

/// The bus named `name` (empty: master; `ui`, `music` and `world` are
/// there from the start), or null.
///
/// # Safety
/// `name` is `len` bytes of UTF-8.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_audio_bus(name: *const u8, len: usize) -> *const c_void {
    let Some(host) = host() else {
        return std::ptr::null();
    };
    // SAFETY: the caller's.
    let name = String::from_utf8_lossy(unsafe { bytes(name, len) });
    let bus = match name.is_empty() {
        true => Some(host.audio.master()),
        false => host.audio.bus(&name),
    };
    bus.map_or(std::ptr::null(), bus_handle)
}

/// A bus named `name` under `parent`'s (empty: master), or the one of that
/// name there is (64 at most): null past that, or with no engine.
///
/// # Safety
/// `name` and `parent` are UTF-8, as long as they say.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_audio_add_bus(
    name: *const u8,
    name_len: usize,
    parent: *const u8,
    parent_len: usize,
) -> *const c_void {
    let Some(host) = host() else {
        return std::ptr::null();
    };
    // SAFETY: the caller's.
    let (name, parent) = unsafe {
        (
            String::from_utf8_lossy(bytes(name, name_len)),
            String::from_utf8_lossy(bytes(parent, parent_len)),
        )
    };
    let parent = match parent.is_empty() {
        true => Some(host.audio.master()),
        false => host.audio.bus(&parent),
    };
    let Some(parent) = parent else {
        return std::ptr::null();
    };
    match host.audio.bus(&name) {
        Some(bus) => bus_handle(bus),
        None => host
            .audio
            .add_bus(&name, &parent)
            .map_or(std::ptr::null(), bus_handle),
    }
}

/// Lets go of the caller's handle: the bus stays, and what follows state
/// into it.
///
/// # Safety
/// `b` is a live bus, let go once.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_bus_release(b: *const c_void) {
    // SAFETY: the caller's.
    drop(unsafe { Box::from_raw(b.cast_mut().cast::<BusCell>()) });
}

/// Its name, lent to `f`.
///
/// # Safety
/// `b` is a live bus.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_bus_name(
    b: *const c_void,
    f: TextFn,
    data: *mut c_void,
    user: *mut c_void,
) {
    // SAFETY: the caller's.
    let name = &unsafe { bus_of(b) }.name;
    // SAFETY: the caller's.
    unsafe { f(data, user, name.as_ptr(), name.len()) }
}

/// The next call on it lands on the frame `seconds` on the engine's clock.
///
/// # Safety
/// `b` is a live bus.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_bus_at(b: *const c_void, seconds: f64) {
    if let Some(host) = host() {
        // SAFETY: the caller's.
        unsafe { bus_of(b) }
            .at
            .set(Some(time(&host.audio, seconds)));
    }
}

/// Sets its gain (`which` 0: `value`, glided to over 10 ms), mute (1) or
/// solo (2: `value` not 0, over 5 ms), or follows it from `state` if one
/// is given (a number state for its gain, read by the mixer each block; a
/// flag state for mute and solo), replacing what followed before.
///
/// # Safety
/// `b` is a live bus; `state` null or a live state of its kind.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_bus_set(
    b: *const c_void,
    which: u32,
    value: f32,
    state: *const c_void,
) {
    let Some(host) = host() else {
        return;
    };
    // SAFETY: the caller's.
    let cell = unsafe { bus_of(b) };
    let which = which.min(2);
    let key = (cell.name.clone(), which);
    host.buses.borrow_mut().remove(&key);
    let bus = cell.bus();
    if state.is_null() {
        let _ = match which {
            0 => bus.set_gain(value, Ramp::seconds(GLIDE)),
            1 => bus.mute(value != 0.),
            _ => bus.solo(value != 0.),
        };
        return;
    }
    // SAFETY: the caller's.
    let effect = unsafe {
        match which {
            0 => {
                let drive = bus.drive();
                follow(&host, state, move |gain| drive.set(gain))
            }
            1 => follow_flag(&host, state, move |on| drop(bus.mute(on))),
            _ => follow_flag(&host, state, move |on| drop(bus.solo(on))),
        }
    };
    host.buses.borrow_mut().insert(key, effect);
}

/// Moves its gain to `gain` over `seconds` along `curve`, taking it over
/// from a state it followed.
///
/// # Safety
/// `b` is a live bus.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_bus_fade(b: *const c_void, gain: f32, seconds: f64, curve: u32) {
    let Some(host) = host() else {
        return;
    };
    // SAFETY: the caller's.
    let cell = unsafe { bus_of(b) };
    host.buses.borrow_mut().remove(&(cell.name.clone(), 0));
    let _ = cell.bus().fade_to(gain, seconds, self::curve(curve));
}

/// Its level into `out`: the root of its mean square over about 300 ms,
/// and its loudest sample since last asked (gains, 1 full scale). Metered
/// from the first ask: 0 until a block has been mixed since.
///
/// # Safety
/// `b` is a live bus; `out` has room for 2.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_bus_level(b: *const c_void, out: *mut f32) {
    // SAFETY: the caller's.
    let bus = &unsafe { bus_of(b) }.bus;
    let _ = bus.set_metered(true);
    let level = bus.level();
    // SAFETY: the caller's.
    unsafe { out.cast::<[f32; 2]>().write([level.rms, level.peak]) };
}

// Effects.

/// An effect on a bus, as the C interface holds it.
pub struct EffectCell {
    handle: EffectHandle,
    /// Its parameters' names, by index.
    names: Vec<&'static str>,
    at: Cell<Option<Time>>,
    follows: RefCell<HashMap<usize, Effect>>,
}
impl EffectCell {
    fn handle(&self) -> EffectHandle {
        match self.at.take() {
            Some(at) => self.handle.at(at),
            None => self.handle.clone(),
        }
    }
    fn index(&self, name: &str) -> Option<usize> {
        self.names.iter().position(|n| *n == name)
    }
}

/// Effect `e`'s handle, at the time `zgx_audio_effect_at` put its next call.
///
/// # Safety
/// `e` is a live effect.
pub(super) unsafe fn effect_handle_of(e: *const c_void) -> EffectHandle {
    // SAFETY: the caller's.
    unsafe { effect_of(e) }.handle()
}
/// # Safety
/// `e` is a live effect.
unsafe fn effect_of<'a>(e: *const c_void) -> &'a EffectCell {
    // SAFETY: the caller's.
    unsafe { &*e.cast::<EffectCell>() }
}

/// A stock effect: `kind` 0 low pass, 1 high pass, 2 peaking, 3 delay, 4
/// reverb, 5 compressor, its parameters (by index, as `audio.low_pass`'s
/// and its kin's are named: not a number for the default) each a number
/// or followed from a number state; a filter's `slope` 12 or 24 dB an
/// octave, a delay's `longest` time in seconds (0: 1 s, or `time`).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct RawEffect {
    pub kind: u32,
    pub values: [f32; 8],
    pub states: [*const c_void; 8],
    pub slope: u32,
    pub longest: f32,
}

/// Each stock kind's parameters, with the value each starts at.
fn defaults(kind: u32) -> &'static [(&'static str, f32)] {
    match kind {
        0 => &[("cutoff", 20_000.), ("resonance", zgx_audio::effects::FLAT)],
        1 => &[("cutoff", 20.), ("resonance", zgx_audio::effects::FLAT)],
        2 => &[("frequency", 1_000.), ("q", 1.), ("gain", 0.)],
        3 => &[("time", 0.25), ("feedback", 0.5), ("wet", 0.5), ("dry", 1.)],
        4 => &[
            ("size", 1.),
            ("decay", 1.5),
            ("damping", 0.5),
            ("pre_delay", 0.01),
            ("wet", 0.3),
            ("dry", 1.),
        ],
        5 => &[
            ("threshold", -18.),
            ("ratio", 4.),
            ("attack", 0.01),
            ("release", 0.1),
            ("knee", 6.),
            ("makeup", 0.),
        ],
        _ => &[
            ("depth", -9.),
            ("threshold", -40.),
            ("attack", 0.05),
            ("release", 0.4),
        ],
    }
}

/// Keeps `handle`, following the parameters `states` give.
///
/// # Safety
/// `states` null or live number states.
unsafe fn effect_handle(
    host: &Host,
    handle: EffectHandle,
    names: Vec<&'static str>,
    states: &[*const c_void],
) -> *const c_void {
    let cell = EffectCell {
        handle,
        names,
        at: Cell::new(None),
        follows: RefCell::default(),
    };
    for (index, state) in states.iter().enumerate().take(cell.names.len()) {
        if !state.is_null() {
            let handle = cell.handle.clone();
            // SAFETY: the caller's.
            let effect = unsafe {
                follow(host, *state, move |v| {
                    drop(handle.set(index, v, Ramp::seconds(GLIDE)))
                })
            };
            cell.follows.borrow_mut().insert(index, effect);
        }
    }
    Box::into_raw(Box::new(cell)).cast()
}

/// Puts a stock effect on the bus, after those it has (8 at most): it,
/// or null.
///
/// # Safety
/// `b` is a live bus; `effect` live for the call, its states live.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_bus_add_effect(
    b: *const c_void,
    effect: *const RawEffect,
) -> *const c_void {
    let Some(host) = host() else {
        return std::ptr::null();
    };
    // SAFETY: the caller's.
    let (bus, raw) = unsafe { (bus_of(b).bus(), &*effect) };
    let given = defaults(raw.kind);
    let v = |i: usize| match raw.values[i].is_nan() {
        true => given[i].1,
        false => raw.values[i],
    };
    let slope = match raw.slope {
        24 => Slope::Db24,
        _ => Slope::Db12,
    };
    let added = match raw.kind {
        0 => bus.add_effect(LowPass::new(v(0)).resonance(v(1)).slope(slope)),
        1 => bus.add_effect(HighPass::new(v(0)).resonance(v(1)).slope(slope)),
        2 => bus.add_effect(Peaking::new(v(0), v(2), v(1))),
        3 => {
            let longest = match raw.longest > 0. {
                true => raw.longest,
                false => v(0).max(1.),
            };
            bus.add_effect(Delay::new(v(0), longest).feedback(v(1)).mix(v(2), v(3)))
        }
        4 => bus.add_effect(
            Reverb::new(v(0), v(1))
                .damping(v(2))
                .pre_delay(v(3))
                .mix(v(4), v(5)),
        ),
        5 => bus.add_effect(
            Compressor::new(v(0), v(1))
                .times(v(2), v(3))
                .knee(v(4), v(5)),
        ),
        _ => return std::ptr::null(),
    };
    match added {
        // SAFETY: the caller's.
        Ok(handle) => unsafe {
            effect_handle(
                &host,
                handle,
                given.iter().map(|p| p.0).collect(),
                &raw.states,
            )
        },
        Err(_) => std::ptr::null(),
    }
}

/// Ducks the bus under `side`: down by `depth` dB while `side` sounds
/// past `threshold` dB, over `attack` and `release` seconds (each not a
/// number for its default, or followed from its state in `states`). The
/// duck, an effect whose parameters are those four; or null.
///
/// # Safety
/// `b` and `side` are live buses; `values` has 4, `states` 4 (null, or
/// live number states).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_bus_duck(
    b: *const c_void,
    side: *const c_void,
    values: *const f32,
    states: *const *const c_void,
) -> *const c_void {
    let Some(host) = host() else {
        return std::ptr::null();
    };
    // SAFETY: the caller's.
    let (bus, side, values, states) = unsafe {
        (
            bus_of(b).bus(),
            &bus_of(side).bus,
            &*values.cast::<[f32; 4]>(),
            &*states.cast::<[*const c_void; 4]>(),
        )
    };
    let given = defaults(6);
    let v = |i: usize| match values[i].is_nan() {
        true => given[i].1,
        false => values[i],
    };
    match bus.duck(side, Duck::new(v(0), v(2), v(3)).threshold(v(1))) {
        // SAFETY: the caller's.
        Ok(handle) => unsafe {
            effect_handle(&host, handle, given.iter().map(|p| p.0).collect(), states)
        },
        Err(_) => std::ptr::null(),
    }
}

/// Lets go of the caller's handle: the effect stays on its bus, and stops
/// following state.
///
/// # Safety
/// `e` is a live effect, let go once.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_audio_effect_release(e: *const c_void) {
    // SAFETY: the caller's.
    drop(unsafe { Box::from_raw(e.cast_mut().cast::<EffectCell>()) });
}

/// The next call on it lands on the frame `seconds` on the engine's clock.
///
/// # Safety
/// `e` is a live effect.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_audio_effect_at(e: *const c_void, seconds: f64) {
    if let Some(host) = host() {
        // SAFETY: the caller's.
        unsafe { effect_of(e) }
            .at
            .set(Some(time(&host.audio, seconds)));
    }
}

/// Sets its parameter `name` to `value` (over 10 ms), or follows it from
/// `state` if one is given, replacing what followed before: false for a
/// name it hasn't.
///
/// # Safety
/// `e` is a live effect; `name` `len` bytes of UTF-8; `state` null or a
/// live number state.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_audio_effect_set(
    e: *const c_void,
    name: *const u8,
    len: usize,
    value: f32,
    state: *const c_void,
) -> bool {
    // SAFETY: the caller's.
    let (cell, name) = unsafe { (effect_of(e), String::from_utf8_lossy(bytes(name, len))) };
    let Some(index) = cell.index(&name) else {
        return false;
    };
    cell.follows.borrow_mut().remove(&index);
    let handle = cell.handle();
    match (state.is_null(), host()) {
        (true, _) => drop(handle.set(index, value, Ramp::seconds(GLIDE))),
        (false, Some(host)) => {
            // SAFETY: the caller's.
            let effect = unsafe {
                follow(&host, state, move |v| {
                    drop(handle.set(index, v, Ramp::seconds(GLIDE)))
                })
            };
            cell.follows.borrow_mut().insert(index, effect);
        }
        (false, None) => {}
    }
    true
}

/// Moves its parameter `name` to `value` over `seconds` along `curve`,
/// taking it over from a state it followed: false for a name it hasn't.
///
/// # Safety
/// `e` is a live effect; `name` `len` bytes of UTF-8.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_audio_effect_fade(
    e: *const c_void,
    name: *const u8,
    len: usize,
    value: f32,
    seconds: f64,
    curve: u32,
) -> bool {
    // SAFETY: the caller's.
    let (cell, name) = unsafe { (effect_of(e), String::from_utf8_lossy(bytes(name, len))) };
    let Some(index) = cell.index(&name) else {
        return false;
    };
    cell.follows.borrow_mut().remove(&index);
    let _ = cell.handle().set(
        index,
        value,
        Ramp::seconds(seconds).curve(self::curve(curve)),
    );
    true
}

/// Takes it off its bus, its tail cut.
///
/// # Safety
/// `e` is a live effect.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_audio_effect_remove(e: *const c_void) {
    // SAFETY: the caller's.
    let cell = unsafe { effect_of(e) };
    cell.follows.borrow_mut().clear();
    let _ = cell.handle().remove();
}

// The app's own effects: its functions on the audio thread.

/// An effect's parameter: its name, the value it starts at, its range,
/// and whether that range is one turn of a circle (an angle).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct RawParameter {
    pub name: crate::platform::RawStr,
    pub default: f32,
    pub min: f32,
    pub max: f32,
    pub wraps: bool,
}

/// Called off the audio thread before the effect's first block, and again
/// as the output's format changes: its rate and channels, and the most
/// frames a block will have. Make every buffer here.
pub type EffectPrepareFn = unsafe extern "C" fn(
    data: *mut c_void,
    user: *mut c_void,
    rate: u32,
    channels: u32,
    max_block: usize,
);
/// Called on the audio thread with the bus's frames (`len` samples, two
/// channels interleaved) to change in place, and `context` for
/// `zgx_effect_context_*`. No locks, allocation, freeing or system calls.
pub type EffectProcessFn = unsafe extern "C" fn(
    data: *mut c_void,
    user: *mut c_void,
    block: *mut f32,
    len: usize,
    context: *const c_void,
);
/// How long its sound outlasts its input, in seconds (infinite: for
/// ever); asked on the audio thread.
pub type EffectTailFn = unsafe extern "C" fn(data: *mut c_void, user: *mut c_void) -> f64;

/// An effect of the app's: its parameters (`count`), its functions, and
/// their words, which `free` lets go of (on the app's thread) once the
/// effect is gone; given `side`'s level each block (null: none, the
/// context's side chain).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct RawCustomEffect {
    pub parameters: *const RawParameter,
    pub count: usize,
    pub prepare: Option<EffectPrepareFn>,
    pub process: EffectProcessFn,
    pub tail: Option<EffectTailFn>,
    pub data: *mut c_void,
    pub user: *mut c_void,
    pub free: Option<Callback>,
    pub side: *const c_void,
}

/// The app's effect, as zgx-audio runs it.
struct Custom {
    parameters: Vec<zgx_audio::Parameter>,
    raw: RawCustomEffect,
}
// SAFETY: the caller's: its functions run on the audio thread, as told.
unsafe impl Send for Custom {}
impl Drop for Custom {
    fn drop(&mut self) {
        if let Some(free) = self.raw.free {
            // SAFETY: the caller's: once.
            unsafe { free(self.raw.data, self.raw.user) }
        }
    }
}
impl zgx_audio::Effect for Custom {
    fn parameters(&self) -> &[zgx_audio::Parameter] {
        &self.parameters
    }
    fn prepare(&mut self, format: zgx_audio::Format, max_block: usize) {
        if let Some(prepare) = self.raw.prepare {
            // SAFETY: the caller's.
            unsafe {
                prepare(
                    self.raw.data,
                    self.raw.user,
                    format.rate,
                    format.channels as u32,
                    max_block,
                )
            }
        }
    }
    fn process(&mut self, block: &mut [f32], context: &zgx_audio::Context<'_>) {
        // SAFETY: the caller's.
        unsafe {
            (self.raw.process)(
                self.raw.data,
                self.raw.user,
                block.as_mut_ptr(),
                block.len(),
                std::ptr::from_ref(context).cast(),
            )
        }
    }
    fn tail(&self) -> Duration {
        let Some(tail) = self.raw.tail else {
            return Duration::ZERO;
        };
        // SAFETY: the caller's.
        let seconds = unsafe { tail(self.raw.data, self.raw.user) };
        Duration::try_from_secs_f64(seconds.max(0.)).unwrap_or(Duration::MAX)
    }
}

/// A parameter's name, kept for the process: each name once.
fn interned(name: &str) -> &'static str {
    static NAMES: Mutex<Vec<&'static str>> = Mutex::new(Vec::new());
    let mut names = NAMES.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(known) = names.iter().find(|n| **n == name) {
        return known;
    }
    let name: &'static str = Box::leak(name.into());
    names.push(name);
    name
}

/// Puts the app's effect on the bus (`zgx_audio::Effect`'s): it, or null
/// (its `free` called).
///
/// # Safety
/// `b` is a live bus; `effect` live for the call, its parameters' names
/// UTF-8; its functions callable on the audio thread with their words.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_bus_add_custom_effect(
    b: *const c_void,
    effect: *const RawCustomEffect,
) -> *const c_void {
    // SAFETY: the caller's.
    let raw = unsafe { *effect };
    let given = match raw.parameters.is_null() {
        true => &[][..],
        // SAFETY: the caller's.
        false => unsafe { std::slice::from_raw_parts(raw.parameters, raw.count) },
    };
    let parameters: Vec<_> = given
        .iter()
        .map(|p| {
            // SAFETY: the caller's.
            let name = interned(&String::from_utf8_lossy(unsafe {
                bytes(p.name.at, p.name.len)
            }));
            let parameter = zgx_audio::Parameter::new(name, p.default, p.min, p.max);
            match p.wraps {
                true => parameter.wrapping(),
                false => parameter,
            }
        })
        .collect();
    let names = parameters.iter().map(|p| p.name).collect();
    let side = raw.side;
    let custom = Custom { parameters, raw };
    let Some(host) = host() else {
        return std::ptr::null();
    };
    // SAFETY: the caller's.
    let bus = unsafe { bus_of(b) }.bus();
    let added = match side.is_null() {
        true => bus.add_effect(custom),
        // SAFETY: the caller's: a live bus.
        false => bus.add_effect_keyed(custom, &unsafe { bus_of(side) }.bus),
    };
    match added {
        // SAFETY: no states.
        Ok(handle) => unsafe { effect_handle(&host, handle, names, &[]) },
        Err(_) => std::ptr::null(),
    }
}

/// # Safety
/// `context` is the one an effect's process was given, for the call.
unsafe fn context<'a>(context: *const c_void) -> &'a zgx_audio::Context<'a> {
    // SAFETY: the caller's.
    unsafe { &*context.cast::<zgx_audio::Context<'_>>() }
}

/// Parameter `index`'s value for this block's first frame, smoothed.
///
/// # Safety
/// `cx` is the context an effect's process was given, for the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_effect_context_value(cx: *const c_void, index: usize) -> f32 {
    // SAFETY: the caller's.
    unsafe { context(cx) }.value(index)
}

/// Parameter `index`'s value at `frame` of this block, as it moves.
///
/// # Safety
/// `cx` is the context an effect's process was given, for the call; `frame` within the block.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_effect_context_value_at(
    cx: *const c_void,
    index: usize,
    frame: usize,
) -> f32 {
    // SAFETY: the caller's.
    unsafe { context(cx) }.value_at(index, frame)
}

/// This block's first frame on the engine's clock, its frames, and the
/// output's rate.
///
/// # Safety
/// `cx` is the context an effect's process was given, for the call; `out` has room for 3.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_effect_context_block(cx: *const c_void, out: *mut u64) {
    // SAFETY: the caller's.
    let cx = unsafe { context(cx) };
    let block = [cx.time().0, cx.frames() as u64, u64::from(cx.format().rate)];
    // SAFETY: the caller's.
    unsafe { out.cast::<[u64; 3]>().write(block) };
}
/// The level of the bus the effect was given as its side chain over the
/// block before this one (the root of its mean square); not a number for
/// an effect added without one.
///
/// # Safety
/// `cx` is the context an effect's process was given, for the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_effect_context_side_chain(cx: *const c_void) -> f32 {
    // SAFETY: the caller's.
    unsafe { context(cx) }.side_chain().unwrap_or(f32::NAN)
}

// Sound in two ears.

/// A set of head-related impulse responses: `count` directions (unit
/// vectors, y up, -z ahead, x right) and each one's left and right
/// responses, `taps` samples each, direction by direction, at `rate`
/// (copied). Null, with why lent to `error` (if given), if they aren't one.
///
/// # Safety
/// `directions` holds `count`; `left` and `right` `count * taps` each.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_hrtf_set_new(
    rate: u32,
    directions: *const [f32; 3],
    count: usize,
    left: *const f32,
    right: *const f32,
    taps: usize,
    error: Option<TextFn>,
    data: *mut c_void,
    user: *mut c_void,
) -> *const c_void {
    let list = |at: *const f32| match at.is_null() || taps == 0 {
        true => vec![Vec::new(); count],
        // SAFETY: the caller's: `count * taps`.
        false => unsafe { std::slice::from_raw_parts(at, count * taps) }
            .chunks(taps)
            .map(<[f32]>::to_vec)
            .collect(),
    };
    let directions = match directions.is_null() || count == 0 {
        true => Vec::new(),
        // SAFETY: the caller's.
        false => unsafe { std::slice::from_raw_parts(directions, count) }.to_vec(),
    };
    match HrtfSet::new(rate, directions, list(left), list(right)) {
        Ok(set) => Arc::into_raw(Arc::new(set)).cast(),
        Err(why) => {
            if let Some(f) = error {
                let why = why.to_string();
                // SAFETY: the caller's.
                unsafe { f(data, user, why.as_ptr(), why.len()) }
            }
            std::ptr::null()
        }
    }
}
/// Lets go of a set: effects made with it keep it.
///
/// # Safety
/// `set` is `zgx_hrtf_set_new`'s, let go once.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_hrtf_set_release(set: *const c_void) {
    // SAFETY: the caller's.
    drop(unsafe { Arc::from_raw(set.cast::<HrtfSet>()) });
}
/// Puts the bus's sound in two ears, from `azimuth` degrees (-180 to 180,
/// 0 ahead, 90 right) and `elevation` (-90 to 90), through `set` (null:
/// a spherical head, made at the engine's rate): the effect, whose
/// parameters are those two (each not a number for 0, or followed from its
/// state in `states`); or null.
///
/// # Safety
/// `b` is a live bus; `set` null or live; `values` has 2, `states` 2
/// (null, or live number states).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_bus_add_binaural(
    b: *const c_void,
    set: *const c_void,
    values: *const f32,
    states: *const *const c_void,
) -> *const c_void {
    let Some(host) = host() else {
        return std::ptr::null();
    };
    // SAFETY: the caller's.
    let (bus, values, states) = unsafe {
        (
            bus_of(b).bus(),
            &*values.cast::<[f32; 2]>(),
            &*states.cast::<[*const c_void; 2]>(),
        )
    };
    let binaural = match set.is_null() {
        true => Binaural::spherical(),
        // SAFETY: the caller's: a live set, counted once more here.
        false => Binaural::new(unsafe {
            Arc::increment_strong_count(set.cast::<HrtfSet>());
            Arc::from_raw(set.cast::<HrtfSet>())
        }),
    };
    let v = |i: usize| match values[i].is_nan() {
        true => 0.,
        false => values[i],
    };
    match bus.add_effect(binaural.facing(v(0), v(1))) {
        // SAFETY: the caller's.
        Ok(handle) => unsafe { effect_handle(&host, handle, vec!["azimuth", "elevation"], states) },
        Err(_) => std::ptr::null(),
    }
}

// WAV files.

/// What a WAV file's samples are lent to: `len` samples, `channels`
/// interleaved, at `rate`.
pub type SamplesFn = unsafe extern "C" fn(
    data: *mut c_void,
    user: *mut c_void,
    at: *const f32,
    len: usize,
    channels: u32,
    rate: u32,
);

/// Reads a WAV file's bytes (8, 16, 24 or 32-bit PCM, or 32 or 64-bit
/// float), its samples lent to `f`. False, with why lent to `error` (if
/// given), if they aren't one.
///
/// # Safety
/// `bytes` holds `len`; `f` a function of this type; `error` null or one.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_wav_read(
    at: *const u8,
    len: usize,
    f: SamplesFn,
    error: Option<TextFn>,
    data: *mut c_void,
    user: *mut c_void,
) -> bool {
    // SAFETY: the caller's.
    match zgx_audio::wav::read(unsafe { bytes(at, len) }) {
        Ok(wav) => {
            // SAFETY: the caller's: lent for the call.
            unsafe {
                f(
                    data,
                    user,
                    wav.samples.as_ptr(),
                    wav.samples.len(),
                    wav.channels as u32,
                    wav.rate,
                )
            };
            true
        }
        Err(why) => {
            if let Some(e) = error {
                let why = why.to_string();
                // SAFETY: the caller's.
                unsafe { e(data, user, why.as_ptr(), why.len()) }
            }
            false
        }
    }
}

/// Writes `len` samples (`channels` interleaved, at `rate`) to `path` as a
/// WAV file: `encoding` 0 16-bit, 1 24-bit, 2 32-bit float. False, with
/// why lent to `error` (if given), if it couldn't be.
///
/// # Safety
/// `path` is `path_len` bytes of UTF-8; `len` samples at `samples`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_wav_write(
    path: *const u8,
    path_len: usize,
    samples: *const f32,
    len: usize,
    channels: u32,
    rate: u32,
    encoding: u32,
    error: Option<TextFn>,
    data: *mut c_void,
    user: *mut c_void,
) -> bool {
    // SAFETY: the caller's.
    let path = String::from_utf8_lossy(unsafe { bytes(path, path_len) }).into_owned();
    let samples = match samples.is_null() || len == 0 {
        true => &[][..],
        // SAFETY: the caller's.
        false => unsafe { std::slice::from_raw_parts(samples, len) },
    };
    let encoding = match encoding {
        1 => zgx_audio::wav::Encoding::Pcm24,
        2 => zgx_audio::wav::Encoding::Float32,
        _ => zgx_audio::wav::Encoding::Pcm16,
    };
    let written = zgx_audio::wav::write(samples, channels as usize, rate, encoding)
        .map_err(|e| e.to_string())
        .and_then(|bytes| std::fs::write(&path, bytes).map_err(|e| format!("{path}: {e}")));
    match written {
        Ok(()) => true,
        Err(why) => {
            if let Some(f) = error {
                // SAFETY: the caller's.
                unsafe { f(data, user, why.as_ptr(), why.len()) }
            }
            false
        }
    }
}
