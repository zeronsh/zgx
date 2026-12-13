//! Posting costs an idle app nothing: over an idle interval, nobody
//! posting, an app run through `zgx_app_run` (posting built in, one post
//! made and run first) draws no frame and does not poll: its main run loop
//! wakes less than once a second, where any poll (a frame's, a timer's)
//! would wake it at its rate. The same interface run by zgx-desktop alone
//! is measured beside it and printed, not compared: wakes the system makes
//! (more under load) are no work of posting's, and come in either. macOS,
//! offscreen; elsewhere it passes without running. Each arm is a process
//! of its own (this one, run again): an app runs on the main thread, one a
//! process, and `ZGX_OFFSCREEN` is read once.
fn main() {
    #[cfg(target_os = "macos")]
    mac::run();
}

#[cfg(target_os = "macos")]
mod mac {
    use std::{
        ffi::c_void,
        sync::atomic::{AtomicBool, AtomicU64, Ordering},
        time::Duration,
    };
    use zgx_c::*;

    /// How long each arm rests first (its first frames, fonts, an idle
    /// trim), then how long it is watched.
    const SETTLE: Duration = Duration::from_secs(3);
    const IDLE: Duration = Duration::from_secs(6);
    /// Which arm a run is (unset: the parent, running both).
    const ARM: &str = "ZGX_IDLE_POST_ARM";

    /// The main run loop's wakes: each time it stops waiting.
    static WAKES: AtomicU64 = AtomicU64::new(0);
    /// The frames drawn, as the loop last went to wait.
    static FRAMES: AtomicU64 = AtomicU64::new(0);
    /// The post made before the interval ran.
    static POSTED: AtomicBool = AtomicBool::new(false);

    type Ref = *const c_void;
    type Observed = extern "C" fn(observer: Ref, activity: usize, info: *mut c_void);
    #[link(name = "CoreFoundation", kind = "framework")]
    unsafe extern "C" {
        fn CFRunLoopGetMain() -> Ref;
        fn CFRunLoopObserverCreate(
            allocator: Ref,
            activities: usize,
            repeats: bool,
            order: isize,
            callout: Observed,
            context: *mut c_void,
        ) -> Ref;
        fn CFRunLoopAddObserver(run_loop: Ref, observer: Ref, mode: Ref);
        static kCFRunLoopCommonModes: Ref;
    }
    /// `kCFRunLoopBeforeWaiting` and `kCFRunLoopAfterWaiting`.
    const BEFORE_WAITING: usize = 1 << 5;
    const AFTER_WAITING: usize = 1 << 6;
    extern "C" fn observed(_: Ref, activity: usize, _: *mut c_void) {
        if activity == AFTER_WAITING {
            WAKES.fetch_add(1, Ordering::SeqCst);
        } else {
            FRAMES.store(zgx::profile::frames_measured(), Ordering::SeqCst);
        }
    }
    /// Counts the main loop's wakes, and its frames as it goes to wait.
    fn observe() {
        zgx::profile::set_recording(true);
        // SAFETY: the main run loop, an observer kept for the process.
        unsafe {
            let observer = CFRunLoopObserverCreate(
                std::ptr::null(),
                BEFORE_WAITING | AFTER_WAITING,
                true,
                0,
                observed,
                std::ptr::null_mut(),
            );
            CFRunLoopAddObserver(CFRunLoopGetMain(), observer, kCFRunLoopCommonModes);
        }
    }

    fn p(prop: u16, tag: u8, a: u64, b: u64) -> RawProp {
        RawProp {
            prop,
            tag,
            slot: 0,
            word: 0,
            a,
            b,
            c: 0,
        }
    }
    fn node(kind: u16, props: u32, props_len: u32, kids_len: u32) -> RawNode {
        RawNode {
            kind,
            flags: 0,
            props,
            props_len,
            kids: 0,
            kids_len,
        }
    }
    /// A text and an input (not focused: no caret blinking), as an app of
    /// notes rests.
    fn view(runtime: *const zgx::reactive::Runtime) -> *mut zgx::compose::View {
        let (label, hint) = ("Resting", "Write a note");
        // SAFETY: a live runtime; the texts live for the build.
        unsafe {
            let draft = zgx_state_str_new(runtime, std::ptr::null(), 0);
            let props = [
                p(
                    extra::TEXT,
                    tag::STR,
                    label.as_ptr() as u64,
                    label.len() as u64,
                ),
                p(extra::INPUT_VALUE, tag::STATE_STR, draft as u64, 0),
                p(
                    extra::PLACEHOLDER,
                    tag::STR,
                    hint.as_ptr() as u64,
                    hint.len() as u64,
                ),
            ];
            let nodes = [
                node(kind::TEXT, 0, 1, 0),
                node(kind::INPUT, 1, 2, 0),
                node(kind::COLUMN, 3, 0, 2),
            ];
            let kids = [0u32, 1];
            let tree = RawTree {
                nodes: nodes.as_ptr(),
                nodes_len: nodes.len(),
                props: props.as_ptr(),
                props_len: props.len(),
                kids: kids.as_ptr(),
                kids_len: kids.len(),
            };
            let view = zgx_view_build(&tree);
            zgx_state_str_release(draft);
            view
        }
    }

    unsafe extern "C" fn ran(_: *mut c_void, _: *mut c_void) {
        POSTED.store(true, Ordering::SeqCst);
    }
    /// Rests, then counts the wakes and frames over `IDLE`, prints them
    /// and ends the process.
    fn measure(post: bool) {
        std::thread::spawn(move || {
            std::thread::sleep(SETTLE);
            if post {
                // SAFETY: a function of no data.
                unsafe { zgx_post(Some(ran), std::ptr::null_mut(), std::ptr::null_mut(), None) };
                while !POSTED.load(Ordering::SeqCst) {
                    std::thread::sleep(Duration::from_millis(5));
                }
                // Its turn done, the loop gone back to waiting.
                std::thread::sleep(Duration::from_millis(100));
            }
            let (wakes, frames) = (WAKES.load(Ordering::SeqCst), FRAMES.load(Ordering::SeqCst));
            std::thread::sleep(IDLE);
            let wakes = WAKES.load(Ordering::SeqCst) - wakes;
            let drawn = FRAMES.load(Ordering::SeqCst) - frames;
            println!("measured {wakes} {drawn} {frames}");
            std::process::exit(0);
        });
    }

    unsafe extern "C" fn setup(_: *mut c_void, app: *mut App<'_>) {
        observe();
        // SAFETY: the app lent.
        unsafe { zgx_app_render(app, view(zgx_app_runtime(app))) };
        measure(true);
    }

    fn arm(name: &str) {
        let options = zgx_desktop::WindowOptions {
            title: "idle".into(),
            width: 320.,
            height: 200.,
            ..Default::default()
        };
        if name == "posting" {
            let window = WindowSpec {
                title: options.title.as_ptr(),
                title_len: options.title.len(),
                width: options.width,
                height: options.height,
            };
            // SAFETY: a window spec and a setup of no data.
            unsafe { zgx_app_run(&window, setup, std::ptr::null_mut()) };
        } else {
            let _ = zgx_desktop::Application::new().window(options).run(|cx| {
                observe();
                // SAFETY: a view `zgx_view_build` made.
                cx.render(unsafe { take_view(view(&cx.ui.runtime)) });
                measure(false);
            });
        }
        eprintln!("idle_post: the {name} app ended before it was measured");
        std::process::exit(1);
    }

    /// Runs this process again as arm `name`: its wakes, frames, and the
    /// frames it drew before the interval.
    fn run_arm(name: &str) -> (u64, u64, u64) {
        let out = std::process::Command::new(std::env::current_exe().unwrap())
            .env(ARM, name)
            .env("ZGX_OFFSCREEN", "1")
            .env("ZGX_NO_ACTIVATE", "1")
            .output()
            .expect("run an arm");
        let text = String::from_utf8_lossy(&out.stdout);
        let line = text.lines().find_map(|l| l.strip_prefix("measured "));
        let numbers: Vec<u64> = line
            .unwrap_or_else(|| {
                panic!(
                    "the {name} arm measured nothing: {}",
                    String::from_utf8_lossy(&out.stderr)
                )
            })
            .split(' ')
            .map(|n| n.parse().unwrap())
            .collect();
        (numbers[0], numbers[1], numbers[2])
    }

    pub fn run() {
        if let Ok(name) = std::env::var(ARM) {
            return arm(&name);
        }
        let (plain_wakes, plain_frames, plain_before) = run_arm("plain");
        let (wakes, frames, before) = run_arm("posting");
        println!(
            "idle_post: {:.0} s idle: zgx-desktop alone {plain_wakes} wakes, {plain_frames} \
             frames; with posting {wakes} wakes, {frames} frames (each drew {plain_before} and \
             {before} frames before)",
            IDLE.as_secs_f64()
        );
        assert!(plain_before > 0 && before > 0, "each arm drew its window");
        assert_eq!(
            (plain_frames, frames),
            (0, 0),
            "an idle window draws nothing"
        );
        assert!(
            wakes < IDLE.as_secs(),
            "an idle app that posts polls: {wakes} wakes in {:.0} s ({plain_wakes} without \
             posting)",
            IDLE.as_secs_f64()
        );
    }
}
