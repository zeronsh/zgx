//! Sound through the C interface, on an offline engine (each test's thread
//! its own): a sound plays on its frame and its voice says when it ends, a
//! play asked before its sound is decoded starts when it is, buses and
//! effects follow states, an app's effect runs in the mix, and a control's
//! sound plays before its click handler.
use std::{
    cell::RefCell,
    ffi::c_void,
    sync::atomic::{AtomicU32, Ordering},
    time::{Duration, Instant},
};
use zgx::reactive::Runtime;
use zgx_c::{
    embed::audio::*,
    platform::{RawStr, TextFn},
    *,
};

const RATE: f64 = 48_000.;

fn offline(runtime: &Runtime) {
    // SAFETY: a live runtime; no config: the defaults (48 kHz, stereo).
    assert!(unsafe { zgx_audio_offline(runtime, std::ptr::null()) });
}
/// `frames` frames of the engine, stereo.
fn render(frames: usize) -> Vec<f32> {
    let mut out = vec![0.; frames * 2];
    // SAFETY: room for them.
    assert!(unsafe { zgx_audio_render(out.as_mut_ptr(), out.len()) });
    out
}
/// A sound holding `value` for `frames` frames, mono.
fn level(runtime: &Runtime, value: f32, frames: usize) -> *const c_void {
    let samples = vec![value; frames];
    // SAFETY: a live runtime; the samples live for the call.
    unsafe { zgx_sound_from_samples(runtime, samples.as_ptr(), samples.len(), 1, 48_000) }
}
fn play() -> RawPlay {
    RawPlay {
        bus: std::ptr::null(),
        gain: 1.,
        pan: 0.,
        pitch: 1.,
        gain_state: std::ptr::null(),
        pan_state: std::ptr::null(),
        pitch_state: std::ptr::null(),
        at: -1.,
        loop_start: 0.,
        loop_end: 0.,
        fade_in: 0.,
        fade_curve: 0,
        law: 0,
        priority: 0,
        looping: false,
        cutoff: 0.,
        offset: 0.,
        send_buses: [std::ptr::null(); 2],
        send_levels: [0.; 2],
    }
}
fn bus(name: &str) -> *const c_void {
    // SAFETY: the name lives for the call.
    unsafe { zgx_audio_bus(name.as_ptr(), name.len()) }
}
fn loudest(out: &[f32]) -> f32 {
    out.iter().fold(0f32, |m, s| m.max(s.abs()))
}
fn text(f: impl FnOnce(TextFn, *mut c_void) -> bool) -> Option<String> {
    unsafe extern "C" fn into(data: *mut c_void, _: *mut c_void, at: *const u8, len: usize) {
        // SAFETY: lent for the call; `data` the string.
        let text = unsafe { std::slice::from_raw_parts(at, len) };
        unsafe { *data.cast::<String>() = String::from_utf8_lossy(text).into_owned() };
    }
    let mut out = String::new();
    f(into, (&raw mut out).cast()).then_some(out)
}
/// Renders until `done`, for at most two seconds of the wall clock.
fn render_until(done: impl Fn() -> bool) {
    let until = Instant::now() + Duration::from_secs(2);
    while !done() {
        assert!(Instant::now() < until, "not done in time");
        render(128);
        std::thread::sleep(Duration::from_millis(1));
    }
}

#[test]
fn a_sound_plays_on_its_frame_and_its_voice_says_when_it_ends() {
    let runtime = Runtime::new();
    offline(&runtime);
    let tone = level(&runtime, 0.5, 480);
    // SAFETY (each): live handles.
    unsafe {
        assert!(zgx_sound_ready(tone), "samples are ready at once");
        assert!((zgx_sound_duration(tone) - 0.01).abs() < 1e-9);
    }
    assert_eq!(
        text(|f, data| unsafe { zgx_sound_error(tone, f, data, std::ptr::null_mut()) }),
        None
    );
    let start = zgx_audio_now() + 0.01;
    let voice = unsafe {
        zgx_audio_play(
            tone,
            &RawPlay {
                at: start,
                ..play()
            },
        )
    };
    assert!(unsafe { zgx_voice_playing(voice) });
    assert_ne!(unsafe { zgx_voice_id(voice) }, 0, "started");
    let out = render(960);
    assert!(
        out[..480 * 2].iter().all(|&s| s == 0.),
        "nothing before its frame"
    );
    assert!(loudest(&out[480 * 2..]) > 0.4, "it plays from its frame");
    render(4800);
    assert!(!unsafe { zgx_voice_playing(voice) }, "ended");
    assert!((zgx_audio_now() - 5760. / RATE).abs() < 1e-9);
    let mut stats = RawAudioStats::default();
    unsafe { zgx_audio_stats(&mut stats) };
    assert_eq!((stats.voices, stats.frames), (0, 5760));
    // A voice stopped before it starts never does.
    let later = unsafe { zgx_audio_play(tone, &RawPlay { at: 1., ..play() }) };
    unsafe { zgx_voice_stop(later, -1.) };
    render(128);
    unsafe {
        zgx_voice_release(voice);
        zgx_voice_release(later);
        zgx_sound_release(tone);
    }
    zgx_audio_end();
}

#[test]
fn a_play_asked_before_its_sound_is_decoded_starts_as_it_is() {
    let runtime = Runtime::new();
    offline(&runtime);
    let samples = vec![0.5f32; 4800];
    let wav =
        zgx_audio::wav::write(&samples, 1, 48_000, zgx_audio::wav::Encoding::Float32).unwrap();
    // SAFETY (each): live handles; texts and bytes live for the call.
    let sound = unsafe { zgx_sound_load_bytes(&runtime, wav.as_ptr(), wav.len()) };
    let voice = unsafe { zgx_audio_play(sound, &play()) };
    assert!(unsafe { zgx_voice_playing(voice) }, "waiting, not ended");
    render_until(|| unsafe { zgx_sound_ready(sound) });
    assert!((unsafe { zgx_sound_duration(sound) } - 0.1).abs() < 1e-9);
    assert_ne!(
        unsafe { zgx_voice_id(voice) },
        0,
        "started as its sound was decoded"
    );
    assert!(loudest(&render(480)) > 0.4);

    // A file that isn't there: its error, and plays that end at once.
    let path = "/nonexistent/zgx-c-test.wav";
    let missing = unsafe { zgx_sound_load(&runtime, path.as_ptr(), path.len(), true) };
    let error =
        || text(|f, data| unsafe { zgx_sound_error(missing, f, data, std::ptr::null_mut()) });
    render_until(|| error().is_some());
    assert!(error().unwrap().contains("zgx-c-test.wav"), "{:?}", error());
    assert!(!unsafe { zgx_sound_ready(missing) });
    let nothing = unsafe { zgx_audio_play(missing, &play()) };
    assert!(!unsafe { zgx_voice_playing(nothing) });
    unsafe {
        zgx_voice_release(voice);
        zgx_voice_release(nothing);
        zgx_sound_release(sound);
        zgx_sound_release(missing);
    }
    zgx_audio_end();
}

#[test]
fn buses_and_voices_follow_states() {
    let runtime = Runtime::new();
    offline(&runtime);
    assert!(bus("nope").is_null());
    let world = bus("world");
    let name = text(|f, data| {
        unsafe { zgx_bus_name(world, f, data, std::ptr::null_mut()) };
        true
    });
    assert_eq!(name.as_deref(), Some("world"));
    let (dialogue, parent) = ("dialogue", "world");
    // SAFETY (each): live handles; texts live for the call.
    let added = unsafe {
        zgx_audio_add_bus(
            dialogue.as_ptr(),
            dialogue.len(),
            parent.as_ptr(),
            parent.len(),
        )
    };
    assert!(!added.is_null());

    let tone = level(&runtime, 0.5, 4800);
    let voice = unsafe {
        zgx_audio_play(
            tone,
            &RawPlay {
                looping: true,
                ..play()
            },
        )
    };
    assert!((loudest(&render(960)) - 0.5).abs() < 0.01);

    // The bus's gain follows a state: each block, the mixer's glide.
    let gain = unsafe { zgx_state_num_new(&runtime, 1.) };
    unsafe { zgx_bus_set(world, 0, 0., gain) };
    unsafe { zgx_state_num_set(gain, 0.) };
    render(2400);
    assert!(loudest(&render(480)) < 1e-4, "followed down");
    unsafe { zgx_state_num_set(gain, 1.) };
    render(2400);
    assert!((loudest(&render(480)) - 0.5).abs() < 0.01, "and up");

    // Mute follows a flag state.
    let muted = unsafe { zgx_state_bool_new(&runtime, true) };
    unsafe { zgx_bus_set(world, 1, 0., muted) };
    render(960);
    assert!(loudest(&render(480)) < 1e-4, "muted");
    unsafe { zgx_state_bool_set(muted, false) };
    render(960);
    assert!(loudest(&render(480)) > 0.4, "unmuted");

    // The voice's gain follows a state of its own, until faded.
    let voice_gain = unsafe { zgx_state_num_new(&runtime, 0.5) };
    unsafe { zgx_voice_set(voice, 0, 0., voice_gain) };
    render(960);
    assert!((loudest(&render(480)) - 0.25).abs() < 0.01);
    unsafe { zgx_voice_fade(voice, 1., 0.01, 2) };
    unsafe { zgx_state_num_set(voice_gain, 0.) };
    render(960);
    assert!(
        (loudest(&render(480)) - 0.5).abs() < 0.01,
        "the fade took it over"
    );

    // At a frame: the stop lands there, not now.
    unsafe { zgx_voice_at(voice, zgx_audio_now() + 0.02) };
    unsafe { zgx_voice_stop(voice, 0.) };
    assert!(loudest(&render(480)) > 0.4, "before its frame");
    render(960);
    assert!(!unsafe { zgx_voice_playing(voice) });

    let mut both = [0f32; 2];
    unsafe { zgx_bus_level(world, both.as_mut_ptr()) };
    unsafe {
        zgx_voice_release(voice);
        zgx_sound_release(tone);
        zgx_bus_release(world);
        zgx_bus_release(added);
        zgx_state_num_release(gain);
        zgx_state_num_release(voice_gain);
        zgx_state_bool_release(muted);
    }
    zgx_audio_end();
}

static PREPARED: AtomicU32 = AtomicU32::new(0);
static FREED: AtomicU32 = AtomicU32::new(0);
unsafe extern "C" fn prepare(_: *mut c_void, _: *mut c_void, rate: u32, channels: u32, _: usize) {
    assert_eq!((rate, channels), (48_000, 2));
    PREPARED.fetch_add(1, Ordering::Relaxed);
}
/// Scales the block by its parameter 0.
unsafe extern "C" fn scale(
    _: *mut c_void,
    _: *mut c_void,
    block: *mut f32,
    len: usize,
    cx: *const c_void,
) {
    // SAFETY: the block and context, for the call.
    let (block, by) = unsafe {
        (
            std::slice::from_raw_parts_mut(block, len),
            zgx_effect_context_value(cx, 0),
        )
    };
    for s in block {
        *s *= by;
    }
}
unsafe extern "C" fn freed(_: *mut c_void, _: *mut c_void) {
    FREED.fetch_add(1, Ordering::Relaxed);
}

#[test]
fn effects_are_set_by_name_and_an_apps_effect_runs_in_the_mix() {
    let runtime = Runtime::new();
    offline(&runtime);
    let world = bus("world");
    let filter = RawEffect {
        kind: 0,
        values: [500., f32::NAN, 0., 0., 0., 0., 0., 0.],
        states: [std::ptr::null(); 8],
        slope: 24,
        longest: 0.,
    };
    // SAFETY (each): live handles; texts live for the call.
    let low = unsafe { zgx_bus_add_effect(world, &filter) };
    assert!(!low.is_null());
    let (cutoff, nope) = ("cutoff", "nope");
    assert!(unsafe {
        zgx_audio_effect_set(low, cutoff.as_ptr(), cutoff.len(), 800., std::ptr::null())
    });
    assert!(!unsafe { zgx_audio_effect_set(low, nope.as_ptr(), nope.len(), 1., std::ptr::null()) });
    assert!(unsafe { zgx_audio_effect_fade(low, cutoff.as_ptr(), cutoff.len(), 20_000., 0.01, 0) });
    unsafe { zgx_audio_effect_remove(low) };

    let name = "gain";
    let parameters = [RawParameter {
        name: RawStr {
            at: name.as_ptr(),
            len: name.len(),
        },
        default: 1.,
        min: 0.,
        max: 1.,
        wraps: false,
    }];
    let custom = RawCustomEffect {
        parameters: parameters.as_ptr(),
        count: 1,
        prepare: Some(prepare),
        process: scale,
        tail: None,
        data: std::ptr::null_mut(),
        user: std::ptr::null_mut(),
        free: Some(freed),
        side: std::ptr::null(),
    };
    let mine = unsafe { zgx_bus_add_custom_effect(world, &custom) };
    assert!(!mine.is_null());
    assert_eq!(PREPARED.load(Ordering::Relaxed), 1);
    let tone = level(&runtime, 0.5, 48_000);
    let voice = unsafe { zgx_audio_play(tone, &play()) };
    assert!(
        (loudest(&render(960)) - 0.5).abs() < 0.01,
        "at its default, 1"
    );
    let by = unsafe { zgx_state_num_new(&runtime, 0.5) };
    assert!(unsafe { zgx_audio_effect_set(mine, name.as_ptr(), name.len(), 0., by) });
    render(960);
    assert!(
        (loudest(&render(480)) - 0.25).abs() < 0.01,
        "followed: half"
    );
    unsafe { zgx_audio_effect_remove(mine) };
    render(480);
    zgx_audio_update();
    assert_eq!(FREED.load(Ordering::Relaxed), 1, "let go once gone");
    unsafe {
        zgx_audio_effect_release(low);
        zgx_audio_effect_release(mine);
        zgx_voice_release(voice);
        zgx_sound_release(tone);
        zgx_bus_release(world);
        zgx_state_num_release(by);
    }
    zgx_audio_end();
}

thread_local! {
    static HEARD: RefCell<Vec<&'static str>> = const { RefCell::new(Vec::new()) };
}
unsafe extern "C" fn sounded(_: *mut c_void, _: *mut c_void) {
    HEARD.with_borrow_mut(|h| h.push("sound"));
}
unsafe extern "C" fn clicked(_: *mut c_void, _: *mut c_void) {
    HEARD.with_borrow_mut(|h| h.push("click"));
}

#[test]
fn a_controls_sound_plays_before_its_click_handler() {
    let fn_prop = |prop: u16, f: Callback| RawProp {
        prop,
        tag: tag::FN,
        slot: 0,
        word: 0,
        a: f as *const () as u64,
        b: 0,
        c: 0,
    };
    let text = |s: &'static str| RawProp {
        prop: extra::TEXT,
        tag: tag::STR,
        slot: 0,
        word: 0,
        a: s.as_ptr() as u64,
        b: s.len() as u64,
        c: 0,
    };
    let sound = areas::embed::extra::SOUND;
    let props = [
        text("Save"),
        fn_prop(extra::ON_CLICK, clicked),
        fn_prop(sound, sounded),
        text("Beep"),
        fn_prop(sound, sounded),
    ];
    let node = |k, props: std::ops::Range<u32>, kids: std::ops::Range<u32>| RawNode {
        kind: k,
        flags: if k == kind::BUTTON { flag::AREA } else { 0 },
        props: props.start,
        props_len: props.end - props.start,
        kids: kids.start,
        kids_len: kids.end - kids.start,
    };
    let nodes = [
        node(kind::TEXT, 0..1, 0..0),
        node(kind::BUTTON, 1..3, 0..1),
        node(kind::TEXT, 3..4, 0..0),
        node(kind::BUTTON, 4..5, 1..2),
        node(kind::COLUMN, 0..0, 2..4),
    ];
    let kids = [0u32, 2, 1, 3];
    let tree = RawTree {
        nodes: nodes.as_ptr(),
        nodes_len: nodes.len(),
        props: props.as_ptr(),
        props_len: props.len(),
        kids: kids.as_ptr(),
        kids_len: kids.len(),
    };
    let h = zgx_headless_new(300., 200.);
    // SAFETY (each): a whole tree, live through the build; the interface live.
    unsafe { zgx_headless_mount(h, zgx_view_build(&tree)) };
    let click = |s: &str| unsafe { zgx_headless_click_text(h, s.as_ptr(), s.len()) };
    assert!(click("Save"));
    assert!(click("Beep"), "a sound alone makes it activate");
    HEARD.with_borrow(|heard| assert_eq!(*heard, ["sound", "click", "sound"]));

    // zgx_sound_activate: on `ui`, now, at the level given.
    let runtime = unsafe { &*zgx_headless_runtime(h) };
    offline(runtime);
    let tone = level(runtime, 0.5, 4800);
    unsafe { zgx_sound_activate(tone.cast_mut(), zgx_sound_level(0.5, 1.)) };
    assert!((loudest(&render(960)) - 0.25).abs() < 0.01);
    let ui = bus("ui");
    unsafe { zgx_bus_set(ui, 1, 1., std::ptr::null()) };
    render(960);
    unsafe { zgx_sound_activate(tone.cast_mut(), std::ptr::null_mut()) };
    assert!(loudest(&render(960)) < 1e-4, "on the ui bus: muted");
    unsafe {
        zgx_bus_release(ui);
        zgx_sound_release(tone);
    }
    zgx_audio_end();
    unsafe { zgx_headless_free(h) };
}
