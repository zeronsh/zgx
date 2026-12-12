//! An app's windows through the C interface, as an Odin app opens them: one
//! opened, one declared (open while its state is), one for each item of a
//! list, and the app's own window's states; a close request refused and
//! then let through, and each window told as it closes. macOS, offscreen (an app runs
//! on the main thread, one a process, and `ZGX_OFFSCREEN` is read once);
//! elsewhere it passes without running.
fn main() {
    #[cfg(target_os = "macos")]
    mac::run();
}

#[cfg(target_os = "macos")]
mod mac {
    use std::{
        cell::Cell,
        ffi::c_void,
        sync::atomic::{AtomicU64, Ordering},
    };
    use zgx_c::{platform::RawStr, reactive::zgx_timer_new, text::zgx_replace_font, windows::*, *};

    fn s(text: &'static str) -> RawStr {
        RawStr {
            at: text.as_ptr(),
            len: text.len(),
        }
    }
    fn options(title: &'static str) -> RawWindowOptions {
        RawWindowOptions {
            title: s(title),
            width: 300.,
            height: 200.,
            min_width: 0.,
            min_height: 0.,
            max_width: 0.,
            max_height: 0.,
            x: 0,
            y: 0,
            under_x: 0.,
            under_y: 0.,
            max_frame_rate: 0.,
            caption_height: 0.,
            frame_autosave: s(""),
            tabbing_id: s(""),
            display: -1,
            display_name: s(""),
            flags: 0,
            titlebar: 0,
            glass: 0,
            tabbing: 0,
            visible: std::ptr::null(),
        }
    }

    /// A text showing `label`.
    fn view(label: &str) -> *mut zgx::compose::View {
        let props = [RawProp {
            prop: extra::TEXT,
            tag: tag::STR,
            slot: 0,
            word: 0,
            a: label.as_ptr() as u64,
            b: label.len() as u64,
            c: 0,
        }];
        let nodes = [RawNode {
            kind: kind::TEXT,
            flags: 0,
            props: 0,
            props_len: 1,
            kids: 0,
            kids_len: 0,
        }];
        let tree = RawTree {
            nodes: nodes.as_ptr(),
            nodes_len: 1,
            props: props.as_ptr(),
            props_len: 1,
            kids: std::ptr::null(),
            kids_len: 0,
        };
        // SAFETY: a whole tree, read in the call.
        unsafe { zgx_view_build(&tree) }
    }

    static SECOND: AtomicU64 = AtomicU64::new(0);
    static DECLARED: AtomicU64 = AtomicU64::new(0);
    static ITEM_10: AtomicU64 = AtomicU64::new(0);
    static ITEM_20: AtomicU64 = AtomicU64::new(0);
    static FREED: AtomicU64 = AtomicU64::new(0);
    static PASSED: AtomicU64 = AtomicU64::new(0);
    static ASKED: AtomicU64 = AtomicU64::new(0);
    static CLOSED: AtomicU64 = AtomicU64::new(0);
    static MAIN_CLOSED: AtomicU64 = AtomicU64::new(0);

    /// The second window's close request: refused the first time.
    unsafe extern "C" fn ask(_: *mut c_void, _: *mut c_void) -> bool {
        ASKED.fetch_add(1, Ordering::SeqCst) > 0
    }
    unsafe extern "C" fn closed(_: *mut c_void, _: *mut c_void) {
        CLOSED.fetch_add(1, Ordering::SeqCst);
    }
    unsafe extern "C" fn main_closed(_: *mut c_void, _: *mut c_void) {
        MAIN_CLOSED.fetch_add(1, Ordering::SeqCst);
    }
    unsafe extern "C" fn second(_: *mut c_void, _: *mut c_void, w: u64) -> *mut zgx::compose::View {
        SECOND.store(w, Ordering::SeqCst);
        // SAFETY: plain functions, no words.
        unsafe {
            assert!(zgx_window_on_close_request(
                ask,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                None
            ));
            assert!(zgx_window_on_closed(
                closed,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                None
            ));
        }
        view("second")
    }
    unsafe extern "C" fn declared(
        _: *mut c_void,
        _: *mut c_void,
        w: u64,
    ) -> *mut zgx::compose::View {
        DECLARED.store(w, Ordering::SeqCst);
        view("declared")
    }
    unsafe extern "C" fn freed(_: *mut c_void, _: *mut c_void) {
        FREED.fetch_add(1, Ordering::SeqCst);
    }
    unsafe extern "C" fn keys(_: *mut c_void, _: *mut c_void, count: u64, out: *mut u64) {
        for i in 0..count as usize {
            // SAFETY: room for `count`.
            unsafe { *out.add(i) = 10 * (i as u64 + 1) };
        }
    }
    unsafe extern "C" fn item_options(
        _: *mut c_void,
        _: *mut c_void,
        key: u64,
        out: *mut RawWindowOptions,
    ) {
        // SAFETY: the caller's.
        unsafe { *out = options(if key == 10 { "Ten" } else { "Twenty" }) };
    }
    unsafe extern "C" fn item(
        _: *mut c_void,
        _: *mut c_void,
        key: u64,
        w: u64,
    ) -> *mut zgx::compose::View {
        match key {
            10 => ITEM_10.store(w, Ordering::SeqCst),
            _ => ITEM_20.store(w, Ordering::SeqCst),
        }
        view("item")
    }

    struct Test {
        open: *const c_void,
        count: *const c_void,
        step: Cell<u32>,
        ticks: Cell<u32>,
    }
    fn open(id: &AtomicU64) -> bool {
        let id = id.load(Ordering::SeqCst);
        id != 0 && zgx_window_open_now(id)
    }

    /// Each tick, the next step once what the last asked for has come.
    unsafe extern "C" fn tick(data: *mut c_void, _: *mut c_void) -> bool {
        // SAFETY: the test's, live while the app runs.
        let t = unsafe { &*(data as *const Test) };
        t.ticks.set(t.ticks.get() + 1);
        if t.ticks.get() > 150 {
            eprintln!("app_windows: stuck at step {}", t.step.get());
            zgx_app_quit();
            return false;
        }
        // SAFETY: live states of the test's.
        unsafe {
            match t.step.get() {
                0 if open(&SECOND) && open(&ITEM_10) && open(&ITEM_20) => {
                    assert_eq!(DECLARED.load(Ordering::SeqCst), 0, "declared closed");
                    zgx_state_bool_set(t.open, true);
                }
                1 if open(&DECLARED) => {
                    zgx_state_bool_set(t.open, false);
                    // The second item goes: its window closes.
                    zgx_state_int_set(t.count, 1);
                }
                2 if !open(&DECLARED) && !open(&ITEM_20) && open(&ITEM_10) => {
                    let main = zgx_window_main();
                    assert_ne!(main, 0);
                    assert!(!zgx_window_bool(main, 0).is_null(), "active");
                    let width = zgx_window_num(main, 1);
                    assert_eq!(zgx_state_num_get(width), 300.);
                    let zoom = zgx_window_num(main, 0);
                    assert_eq!(zgx_state_num_get(zoom), 1.);
                    // A window that has closed: nothing.
                    assert!(zgx_window_bool(DECLARED.load(Ordering::SeqCst), 0).is_null());
                    let menu = RawMenu {
                        label: s(""),
                        entries: std::ptr::null(),
                        entries_len: 0,
                    };
                    let gone = DECLARED.load(Ordering::SeqCst);
                    assert!(!zgx_window_context_menu(gone, &menu, 10., 10.));
                    zgx_window_do(main, 5);
                    // Outside a window's build: refused, its words let go.
                    let before = FREED.load(Ordering::SeqCst);
                    let null = std::ptr::null_mut();
                    assert!(!zgx_window_on_closed(closed, null, null, Some(freed)));
                    assert_eq!(FREED.load(Ordering::SeqCst), before + 1);
                    FREED.store(before, Ordering::SeqCst);
                    // A font in place of the families it holds, in every window.
                    let font = include_bytes!("../../zgx-desktop/assets/DejaVuSans.ttf");
                    let mut families = Vec::<String>::new();
                    assert!(zgx_replace_font(
                        font.as_ptr(),
                        font.len(),
                        Some(family),
                        None,
                        (&mut families as *mut Vec<String>).cast(),
                        null
                    ));
                    assert_eq!(families, ["DejaVu Sans"]);
                    // Asked to close: its handler refuses the first time.
                    zgx_window_do(SECOND.load(Ordering::SeqCst), 2);
                }
                3 if ASKED.load(Ordering::SeqCst) == 1 => {
                    assert!(open(&SECOND), "kept open by its handler");
                    assert_eq!(CLOSED.load(Ordering::SeqCst), 0);
                    zgx_window_do(SECOND.load(Ordering::SeqCst), 2);
                }
                4 if !open(&SECOND) => {
                    assert_eq!(ASKED.load(Ordering::SeqCst), 2);
                    assert_eq!(CLOSED.load(Ordering::SeqCst), 1, "told as it closed");
                    // The opened window's data let go as it closed.
                    assert_eq!(FREED.load(Ordering::SeqCst), 1);
                    PASSED.store(1, Ordering::SeqCst);
                    zgx_app_quit();
                    return false;
                }
                _ => return true,
            }
        }
        t.step.set(t.step.get() + 1);
        true
    }

    unsafe extern "C" fn family(data: *mut c_void, _: *mut c_void, at: *const u8, len: usize) {
        // SAFETY: the test's list; the name lent for the call.
        unsafe {
            let name = std::slice::from_raw_parts(at, len);
            (*(data as *mut Vec<String>)).push(String::from_utf8_lossy(name).into_owned());
        }
    }

    unsafe extern "C" fn setup(data: *mut c_void, app: *mut App<'_>) {
        // SAFETY: the app lent, live for the call; the test's data.
        unsafe {
            let runtime = zgx_app_runtime(app);
            zgx_app_render(app, view("first"));
            // The first window's build: its close handlers are its own.
            let null = std::ptr::null_mut();
            assert!(zgx_window_on_closed(main_closed, null, null, None));
            let t = &mut *(data as *mut Test);
            t.open = zgx_state_bool_new(runtime, false);
            t.count = zgx_state_int_new(runtime, 2);
            assert_ne!(
                zgx_window_open(
                    &options("Second"),
                    second,
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    Some(freed)
                ),
                0
            );
            let d = zgx_window_declare(
                t.open,
                &options("Declared"),
                declared,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                None,
            );
            assert_ne!(d, 0);
            let items = RawItemWindows {
                count: t.count,
                keys,
                options: item_options,
                build: item,
                closed: None,
                data: std::ptr::null_mut(),
                user: std::ptr::null_mut(),
                free: None,
            };
            assert_ne!(zgx_windows_follow(&items), 0);
            // The app's menus, as an Odin app sets them.
            let entries = [RawMenuEntry {
                kind: 0,
                flags: 0,
                standard: 0,
                label: s("New"),
                action: s("new"),
                keys: s("cmd+n"),
                submenu: RawMenu {
                    label: s(""),
                    entries: std::ptr::null(),
                    entries_len: 0,
                },
            }];
            let menus = [RawMenu {
                label: s("File"),
                entries: entries.as_ptr(),
                entries_len: 1,
            }];
            assert!(zgx_set_menus(
                menus.as_ptr(),
                1,
                None,
                std::ptr::null_mut(),
                std::ptr::null_mut()
            ));
            assert!(zgx_set_menu_state(b"new".as_ptr(), 3, 0, 2));
            zgx_timer_new(200., true, tick, data, std::ptr::null_mut());
        }
    }

    pub fn run() {
        // SAFETY: before any thread, or zgx, reads the environment.
        unsafe { std::env::set_var("ZGX_OFFSCREEN", "1") };
        let mut test = Test {
            open: std::ptr::null(),
            count: std::ptr::null(),
            step: Cell::new(0),
            ticks: Cell::new(0),
        };
        let app = RawAppOptions {
            window: options("First"),
            application_id: s(""),
            desktop_id: s(""),
            keep_running: false,
            on_event: None,
            data: std::ptr::null_mut(),
            user: std::ptr::null_mut(),
        };
        // SAFETY: whole options; the test lives while the app runs.
        let ran = unsafe { zgx_app_run_with(&app, setup, (&mut test as *mut Test).cast()) };
        assert_eq!(ran, 0);
        assert_eq!(PASSED.load(Ordering::SeqCst), 1, "every step passed");
        assert_eq!(
            MAIN_CLOSED.load(Ordering::SeqCst),
            1,
            "the first window's told"
        );
        // An application id that isn't reverse-DNS: refused before it runs.
        let bad = RawAppOptions {
            application_id: s("notes"),
            ..app
        };
        // SAFETY: as above; `setup` is never called.
        assert_eq!(
            unsafe { zgx_app_run_with(&bad, setup, std::ptr::null_mut()) },
            2
        );
        println!("app_windows: ok");
    }
}
