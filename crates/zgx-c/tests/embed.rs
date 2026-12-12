//! The embed area's C functions: a terminal's or a page's state read field
//! by field, their events and requests told, as the platform's terminal or
//! web engine (here the test, through `zgx::terminal::Terminal` and
//! `zgx::web_view::WebView`) reports them; and sessions of the app's own.
use std::{cell::RefCell, ffi::c_void, rc::Rc};
use zgx::{
    reactive::Runtime,
    terminal::{ClipboardRead, Terminal, TerminalEvent},
    web_view::{
        DownloadRequest, DownloadResponder, DownloadStatus, FindOptions, FindResult, HistoryItem,
        NavigationKind, NavigationRequest, SchemeRequest, SchemeResponder, WebProfile, WebView,
        WebViewBackend, WebViewCommand, WebViewEvent,
    },
};
use zgx_c::{embed::*, platform::RawStr};

fn lend(text: &str) -> RawStr {
    RawStr {
        at: text.as_ptr(),
        len: text.len(),
    }
}
fn none() -> RawStr {
    RawStr {
        at: std::ptr::null(),
        len: 0,
    }
}

fn new(runtime: &Runtime) -> *const c_void {
    let options = RawTermOptions {
        command: none(),
        cwd: none(),
        env: std::ptr::null(),
        env_len: 0,
        font_size: 0.,
    };
    // SAFETY: a live runtime; options live for the call.
    unsafe { zgx_term_new(runtime, &options) }
}

fn terminal<'a>(t: *const c_void) -> &'a Terminal {
    // SAFETY: a live session's terminal.
    unsafe { &*zgx_term_terminal(t).cast::<Terminal>() }
}

unsafe extern "C" fn into(data: *mut c_void, _: *mut c_void, at: *const u8, len: usize) {
    // SAFETY: a String, and `len` bytes at `at`.
    unsafe {
        *data.cast::<String>() =
            String::from_utf8_lossy(std::slice::from_raw_parts(at, len)).into_owned()
    }
}
fn text(t: *const c_void, which: u32) -> String {
    let mut out = String::new();
    // SAFETY: a live session; `into` writes `out`.
    unsafe { zgx_term_text(t, which, into, (&raw mut out).cast(), std::ptr::null_mut()) };
    out
}

#[test]
fn fields_follow_the_state_and_each_read_alone() {
    let runtime = Runtime::new();
    let t = new(&runtime);
    assert_eq!(text(t, 0), "");
    // SAFETY (each): a live session.
    assert!(
        unsafe { zgx_term_num(t, 4) }.is_nan(),
        "running: no exit code"
    );
    assert!(unsafe { zgx_term_num(t, 3) }.is_nan(), "no progress report");

    let titles = Rc::new(RefCell::new(Vec::new()));
    let seen_columns = Rc::new(RefCell::new(0));
    let (to, seen) = (titles.clone(), seen_columns.clone());
    let _title = runtime.effect(move || to.borrow_mut().push(text(t, 0)));
    let _columns = runtime.effect(move || {
        // SAFETY: a live session.
        unsafe { zgx_term_num(t, 1) };
        *seen.borrow_mut() += 1;
    });
    terminal(t).update_state(|s| s.title = "vim".into());
    assert_eq!(*titles.borrow(), ["", "vim"]);
    assert_eq!(
        *seen_columns.borrow(),
        1,
        "a title doesn't rerun what reads columns"
    );
    terminal(t).update_state(|s| s.columns = 120);
    // SAFETY: a live session.
    assert_eq!(unsafe { zgx_term_num(t, 1) }, 120.);
    assert_eq!(*seen_columns.borrow(), 2);
    assert_eq!(
        titles.borrow().len(),
        2,
        "columns don't rerun what reads the title"
    );

    terminal(t).update_state(|s| s.exited = Some(3));
    // SAFETY: a live session.
    assert_eq!(unsafe { zgx_term_num(t, 4) }, 3.);
    drop((_title, _columns));
    // SAFETY: made above, released once.
    unsafe { zgx_term_release(t) };
}

/// A terminal's event as heard: its kind, texts, code and whether it has one.
type TermHeard = (u32, String, String, i64, bool);
thread_local! {
    static HEARD: RefCell<Vec<TermHeard>> = const { RefCell::new(Vec::new()) };
    static FREED: RefCell<u32> = const { RefCell::new(0) };
}
unsafe extern "C" fn heard(_: *mut c_void, _: *mut c_void, e: *const RawTermEvent) {
    // SAFETY: an event lent for the call.
    let e = unsafe { &*e };
    let s = |s: RawStr| unsafe {
        String::from_utf8_lossy(std::slice::from_raw_parts(s.at, s.len)).into_owned()
    };
    HEARD.with_borrow_mut(|h| h.push((e.kind, s(e.text), s(e.body), e.code, e.has_code)));
}
unsafe extern "C" fn freed(_: *mut c_void, _: *mut c_void) {
    FREED.with_borrow_mut(|n| *n += 1);
}

#[test]
fn events_go_to_the_last_listener_which_is_freed() {
    let runtime = Runtime::new();
    let t = new(&runtime);
    let nul = std::ptr::null_mut();
    // SAFETY (each): a live session; functions with no words.
    unsafe { zgx_term_on_event(t, Some(heard), nul, nul, Some(freed)) };
    terminal(t).emit(TerminalEvent::Notification {
        title: "Built".into(),
        body: "in 3s".into(),
    });
    terminal(t).emit(TerminalEvent::CommandFinished {
        exit_code: Some(2),
        duration_ms: 40,
    });
    terminal(t).emit(TerminalEvent::Exited { code: 0 });
    HEARD.with_borrow(|h| {
        assert_eq!(
            *h,
            [
                (5, "Built".into(), "in 3s".into(), 0, false),
                (4, "".into(), "".into(), 2, true),
                (7, "".into(), "".into(), 0, false),
            ]
        )
    });
    unsafe { zgx_term_on_event(t, None, nul, nul, None) };
    assert_eq!(FREED.with_borrow(|n| *n), 1, "replaced, the last is freed");
    terminal(t).emit(TerminalEvent::Bell);
    assert_eq!(HEARD.with_borrow(|h| h.len()), 3);
    unsafe { zgx_term_release(t) };
}

thread_local! {
    static REQUEST: RefCell<*mut c_void> = const { RefCell::new(std::ptr::null_mut()) };
}
unsafe extern "C" fn asked(_: *mut c_void, _: *mut c_void, request: *mut c_void) {
    REQUEST.with_borrow_mut(|r| *r = request);
}

#[test]
fn a_clipboard_read_is_answered_later() {
    let runtime = Runtime::new();
    let t = new(&runtime);
    let nul = std::ptr::null_mut();
    // SAFETY (each): a live session.
    unsafe { zgx_term_on_clipboard_read(t, Some(asked), nul, nul, None) };
    let answer = std::rc::Rc::new(RefCell::new(None));
    let to = answer.clone();
    let left = terminal(t).request_clipboard_read(ClipboardRead::new(move |allow| {
        *to.borrow_mut() = Some(allow)
    }));
    assert!(left.is_none(), "a reader took it");
    assert_eq!(*answer.borrow(), None, "not yet answered");
    let request = REQUEST.with_borrow(|r| *r);
    assert!(!request.is_null());
    unsafe { zgx_term_clipboard_answer(request, true) };
    assert_eq!(*answer.borrow(), Some(true));
    unsafe { zgx_term_release(t) };
}

// Web views.

fn new_web(runtime: &Runtime) -> *const c_void {
    let options = RawWebOptions {
        profile: lend("ephemeral"),
        user_agent: none(),
        transparent: false,
        favicons: false,
        inspectable: 0,
        messages: 1,
        new_windows: 0,
        accelerated: 1,
        engine: 0,
        scripts: std::ptr::null(),
        script_count: 0,
        schemes: std::ptr::null(),
        scheme_count: 0,
    };
    // SAFETY: a live runtime; options live for the call.
    unsafe { zgx_web_new(runtime, &options) }
}
fn page<'a>(w: *const c_void) -> &'a WebView {
    // SAFETY: a live page's view.
    unsafe { &*zgx_web_view(w).cast::<WebView>() }
}
fn web_text(w: *const c_void, which: u32) -> Option<String> {
    let mut out = String::new();
    // SAFETY: a live page; `into` writes `out`.
    unsafe { zgx_web_text(w, which, into, (&raw mut out).cast(), std::ptr::null_mut()) }
        .then_some(out)
}

/// A platform web view that answers scripts with their length and records
/// what it is told.
struct Fake(RefCell<Vec<String>>);
impl WebViewBackend for Fake {
    fn run(&self, command: WebViewCommand) {
        match command {
            WebViewCommand::Evaluate { script, reply } => {
                if let Some(reply) = reply {
                    reply(if script.is_empty() {
                        Err("no script".into())
                    } else {
                        Ok(script.len().to_string())
                    })
                }
            }
            other => self.0.borrow_mut().push(format!("{other:?}")),
        }
    }
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}

#[test]
fn a_page_is_made_as_asked_and_its_fields_follow_its_state() {
    let runtime = Runtime::new();
    let w = new_web(&runtime);
    let options = page(w).options();
    assert_eq!(options.profile, WebProfile::Ephemeral);
    assert!(!options.messages && options.new_windows && !options.accelerated);
    assert_eq!(web_text(w, 0).as_deref(), Some(""));
    assert_eq!(web_text(w, 2), None, "no error");
    page(w).update_state(|s| {
        s.url = "https://zgx.dev/".into();
        s.loading = true;
        s.progress = 0.5;
        s.error = Some("offline".into());
    });
    assert_eq!(web_text(w, 0).as_deref(), Some("https://zgx.dev/"));
    assert_eq!(web_text(w, 2).as_deref(), Some("offline"));
    // SAFETY (each): a live page.
    assert_eq!(unsafe { zgx_web_num(w, 0) }, 1.);
    assert_eq!(unsafe { zgx_web_num(w, 1) }, 0.5);
    // Headless, no engine: what needs one says so.
    assert!(!unsafe { zgx_web_do(w, 9) });
    assert!(!unsafe { zgx_web_do(w, 10) });
    unsafe { zgx_web_release(w) };
}

/// A page's event as heard: its kind, URL, text, origin and frame.
type WebHeard = (u32, String, String, String, bool);
thread_local! {
    static WEB_HEARD: RefCell<Vec<WebHeard>> = const { RefCell::new(Vec::new()) };
    static REPLIES: RefCell<Vec<(bool, String)>> = const { RefCell::new(Vec::new()) };
}
unsafe extern "C" fn web_heard(_: *mut c_void, _: *mut c_void, e: *const RawWebEvent) {
    // SAFETY: an event lent for the call.
    let e = unsafe { &*e };
    let s = |s: RawStr| unsafe {
        String::from_utf8_lossy(std::slice::from_raw_parts(s.at, s.len)).into_owned()
    };
    WEB_HEARD.with_borrow_mut(|h| h.push((e.kind, s(e.url), s(e.text), s(e.origin), e.main_frame)));
}
unsafe extern "C" fn replied(_: *mut c_void, _: *mut c_void, ok: bool, text: RawStr) {
    // SAFETY: text lent for the call.
    let text = unsafe {
        String::from_utf8_lossy(std::slice::from_raw_parts(text.at, text.len)).into_owned()
    };
    REPLIES.with_borrow_mut(|r| r.push((ok, text)));
}

#[test]
fn a_pages_events_scripts_and_commands_reach_its_engine_and_the_app() {
    let runtime = Runtime::new();
    let w = new_web(&runtime);
    let nul = std::ptr::null_mut();
    let engine = Rc::new(Fake(RefCell::default()));
    page(w).attach(engine.clone());
    // SAFETY (each): a live page; functions with no words.
    unsafe { zgx_web_on_event(w, Some(web_heard), nul, nul, None) };
    page(w).emit(WebViewEvent::NavigationFailed {
        url: "https://a.test/".into(),
        error: "refused".into(),
    });
    page(w).emit(WebViewEvent::Message {
        body: r#"{"n":1}"#.into(),
        origin: "https://a.test".into(),
        main_frame: true,
    });
    page(w).emit(WebViewEvent::Visited {
        url: "https://a.test/".into(),
        title: "A".into(),
    });
    WEB_HEARD.with_borrow(|h| {
        assert_eq!(
            *h,
            [
                (
                    3,
                    "https://a.test/".into(),
                    "refused".into(),
                    "".into(),
                    false
                ),
                (
                    6,
                    "".into(),
                    r#"{"n":1}"#.into(),
                    "https://a.test".into(),
                    true
                ),
                (12, "https://a.test/".into(), "A".into(), "".into(), false),
            ]
        )
    });

    unsafe { zgx_web_eval(w, lend("1 + 1"), replied, nul, nul, None) };
    unsafe { zgx_web_eval(w, lend(""), replied, nul, nul, None) };
    unsafe { zgx_web_clear_site_data(w, lend("not a url"), replied, nul, nul, None) };
    REPLIES.with_borrow(|r| {
        assert_eq!(r[..2], [(true, "5".into()), (false, "no script".into())]);
        assert!(!r[2].0, "no site: an error");
    });

    unsafe { zgx_web_send(w, 0, lend("https://b.test/"), none()) };
    unsafe { zgx_web_zoom(w, 1.5) };
    assert!(unsafe { zgx_web_do(w, 0) });
    assert_eq!(
        *engine.0.borrow(),
        [r#"LoadUrl("https://b.test/")"#, "SetZoom(1.5)", "GoBack"]
    );
    unsafe { zgx_web_release(w) };
}

thread_local! {
    static DOWNLOAD: RefCell<*mut c_void> = const { RefCell::new(std::ptr::null_mut()) };
    static STATUS: RefCell<Vec<(u32, u64, i64)>> = const { RefCell::new(Vec::new()) };
}
unsafe extern "C" fn download(
    _: *mut c_void,
    _: *mut c_void,
    request: *mut c_void,
    url: RawStr,
    name: RawStr,
    _: RawStr,
) {
    // SAFETY: texts lent for the call.
    let (url, name) = unsafe {
        (
            std::str::from_utf8(std::slice::from_raw_parts(url.at, url.len)).unwrap(),
            std::str::from_utf8(std::slice::from_raw_parts(name.at, name.len)).unwrap(),
        )
    };
    assert_eq!((url, name), ("https://a.test/f.zip", "f.zip"));
    DOWNLOAD.with_borrow_mut(|d| *d = request);
}
unsafe extern "C" fn status(
    _: *mut c_void,
    _: *mut c_void,
    state: u32,
    received: u64,
    total: i64,
    _: RawStr,
) {
    STATUS.with_borrow_mut(|s| s.push((state, received, total)));
}

#[test]
fn a_download_is_saved_where_the_app_says() {
    let runtime = Runtime::new();
    let w = new_web(&runtime);
    let nul = std::ptr::null_mut();
    // SAFETY (each): a live page.
    unsafe { zgx_web_on_download(w, Some(download), nul, nul, None) };
    let saved = Rc::new(RefCell::new(None));
    let to = saved.clone();
    page(w).download(
        DownloadRequest::new("https://a.test/f.zip", "f.zip", "application/zip"),
        DownloadResponder::new(move |answer| *to.borrow_mut() = answer),
    );
    assert!(saved.borrow().is_none(), "unanswered yet");
    let request = DOWNLOAD.with_borrow(|d| *d);
    unsafe { zgx_web_download_save(request, lend("/tmp/f.zip"), Some(status), nul, nul, None) };
    let (path, mut heard) = saved.borrow_mut().take().expect("saved");
    assert_eq!(path, std::path::PathBuf::from("/tmp/f.zip"));
    heard(DownloadStatus::Progress {
        received: 10,
        total: None,
    });
    heard(DownloadStatus::Finished);
    STATUS.with_borrow(|s| assert_eq!(*s, [(0, 10, -1), (1, 0, -1)]));
    unsafe { zgx_web_release(w) };
}

// Sessions of the app's own: they run a shell, so unix only, as their test.

#[cfg(unix)]
thread_local! {
    static SCREEN: RefCell<Vec<(u32, String, i64)>> = const { RefCell::new(Vec::new()) };
}
#[cfg(unix)]
unsafe extern "C" fn session_heard(_: *mut c_void, _: *mut c_void, e: *const RawSessionEvent) {
    // SAFETY: an event lent for the call.
    let e = unsafe { &*e };
    let text = unsafe {
        String::from_utf8_lossy(std::slice::from_raw_parts(e.text.at, e.text.len)).into_owned()
    };
    SCREEN.with_borrow_mut(|s| s.push((e.kind, text, e.code)));
}

#[cfg(unix)]
#[test]
fn a_session_runs_its_command_and_tells_what_happened() {
    let command = "printf '\\033]2;built\\007hello'; exit 3";
    let options = RawSessionOptions {
        command: lend(command),
        cwd: none(),
        env: std::ptr::null(),
        env_len: 0,
        scrollback: 0,
    };
    let size = RawGridSize {
        columns: 30,
        rows: 4,
        ..RawGridSize::default()
    };
    let none_ = std::ptr::null_mut();
    // SAFETY (each): options and size live for the call; no words.
    let s = unsafe { zgx_session_spawn(&options, &size, None, none_, none_, None, None, none_) };
    assert!(!s.is_null());
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
    let screen = |s| {
        let mut out = String::new();
        unsafe { zgx_session_screen(s, into, (&raw mut out).cast(), none_) };
        out
    };
    while !(unsafe { zgx_session_num(s, 3) } == 3. && screen(s).contains("hello")) {
        assert!(
            std::time::Instant::now() < deadline,
            "never ended: {:?}",
            screen(s)
        );
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert!(screen(s).starts_with("hello"));
    unsafe { zgx_session_events(s, session_heard, none_, none_) };
    SCREEN.with_borrow(|e| {
        assert!(e.contains(&(0, "built".into(), 0)), "{e:?}");
        assert!(e.contains(&(8, "".into(), 3)), "{e:?}");
    });
    let mut size = RawGridSize::default();
    unsafe { zgx_session_size(s, &mut size) };
    assert_eq!((size.columns, size.rows), (30, 4));
    unsafe { zgx_session_release(s) };
}

#[test]
fn a_process_is_named_as_it_presents_itself() {
    let mut name = String::new();
    // SAFETY: `into` writes `name`.
    unsafe {
        zgx_process_name(
            std::process::id(),
            into,
            (&raw mut name).cast(),
            std::ptr::null_mut(),
        )
    };
    assert!(name.starts_with("embed"), "{name}");
}

/// An engine that finds three of anything, and records its prints.
struct Finder(RefCell<Vec<String>>);
impl WebViewBackend for Finder {
    fn run(&self, command: WebViewCommand) {
        self.0.borrow_mut().push(format!("{command:?}"));
    }
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn print(&self) {
        self.0.borrow_mut().push("print".into());
    }
    fn find(&self, text: &str, options: &FindOptions, reply: Box<dyn FnOnce(FindResult)>) {
        self.0.borrow_mut().push(format!(
            "find {text} {} {}",
            options.backwards, options.case_sensitive
        ));
        let mut found = FindResult::default();
        found.found = true;
        found.matches = Some(3);
        reply(found);
    }
    fn clear_find(&self) {
        self.0.borrow_mut().push("clear_find".into());
    }
}

unsafe extern "C" fn told(data: *mut c_void, _: *mut c_void, ok: bool, text: RawStr) {
    // SAFETY: `data` is the test's `Option<(bool, String)>`.
    let out = unsafe { &mut *data.cast::<Option<(bool, String)>>() };
    // SAFETY: lent for the call.
    let text = unsafe { std::slice::from_raw_parts(text.at, text.len) };
    *out = Some((ok, String::from_utf8_lossy(text).into_owned()));
}
unsafe extern "C" fn page_of(data: *mut c_void, _: *mut c_void, url: RawStr, title: RawStr) {
    // SAFETY: `data` is the test's `Vec<String>`; the texts lent for the call.
    let out = unsafe { &mut *data.cast::<Vec<String>>() };
    let text = |s: RawStr| unsafe {
        String::from_utf8_lossy(std::slice::from_raw_parts(s.at, s.len)).into_owned()
    };
    out.push(format!("{} {}", text(url), text(title)));
}
unsafe extern "C" fn only_links(
    _: *mut c_void,
    _: *mut c_void,
    url: RawStr,
    main_frame: bool,
    kind: u32,
    _: RawStr,
) -> bool {
    // SAFETY: lent for the call.
    let url = unsafe { std::slice::from_raw_parts(url.at, url.len) };
    kind == 0 && main_frame && !url.starts_with(b"https://blocked")
}
unsafe extern "C" fn serve(
    data: *mut c_void,
    _: *mut c_void,
    request: *const zgx_c::embed::RawSchemeRequest,
    responder: *mut c_void,
) {
    // SAFETY: lent for the call.
    let request = unsafe { &*request };
    let url = unsafe { std::slice::from_raw_parts(request.url.at, request.url.len) };
    let headers = unsafe { std::slice::from_raw_parts(request.headers.at, request.headers.len) };
    // SAFETY: `data` is the test's `Vec<String>`.
    let seen = unsafe { &mut *data.cast::<Vec<String>>() };
    seen.push(format!(
        "{} {}",
        String::from_utf8_lossy(url),
        String::from_utf8_lossy(headers).trim_end()
    ));
    if url.ends_with(b"missing") {
        // SAFETY: a responder given, answered once.
        unsafe { zgx_scheme_fail(responder) };
        return;
    }
    let body = b"<p>served</p>";
    // SAFETY: a responder given, answered once; the texts live for the call.
    unsafe {
        zgx_scheme_respond(
            responder,
            200,
            lend("Content-Type: text/html\nX-Kind: page"),
            body.as_ptr(),
            body.len(),
        )
    };
}

#[test]
fn a_page_finds_prints_steps_its_history_and_serves_its_scheme() {
    let runtime = Runtime::new();
    let mut seen: Vec<String> = Vec::new();
    let scripts = [
        RawUserScript {
            source: lend("window.app = 1"),
            main_frame_only: true,
        },
        RawUserScript {
            source: lend("window.frames_too = 1"),
            main_frame_only: false,
        },
    ];
    let schemes = [RawScheme {
        scheme: lend("myapp"),
        f: serve,
        data: (&raw mut seen).cast(),
        user: std::ptr::null_mut(),
        free: None,
    }];
    let options = RawWebOptions {
        profile: none(),
        user_agent: none(),
        transparent: false,
        favicons: false,
        inspectable: 0,
        messages: 0,
        new_windows: 0,
        accelerated: 0,
        engine: 0,
        scripts: scripts.as_ptr(),
        script_count: scripts.len(),
        schemes: schemes.as_ptr(),
        scheme_count: schemes.len(),
    };
    // SAFETY: a live runtime; options live for the call.
    let w = unsafe { zgx_web_new(&runtime, &options) };
    let options = page(w).options();
    assert_eq!(options.scripts.len(), 2);
    assert_eq!(options.scripts[0].source, "window.app = 1");
    assert!(options.scripts[0].main_frame_only && !options.scripts[1].main_frame_only);
    assert_eq!(options.schemes.len(), 1);
    assert_eq!(options.schemes[0].scheme, "myapp");
    // The scheme serves, from the app's function.
    type Answer = Option<(u16, Vec<(String, String)>, Vec<u8>)>;
    let answer: Rc<RefCell<Vec<Answer>>> = Rc::default();
    for url in ["myapp://page", "myapp://missing"] {
        let heard = std::sync::Arc::new(std::sync::Mutex::new(None));
        let into = heard.clone();
        let responder = SchemeResponder::new(move |response| {
            *into.lock().unwrap() = Some(response.map(|r| (r.status, r.headers, r.body)));
        });
        let request = SchemeRequest {
            url: url.into(),
            method: "GET".into(),
            headers: vec![("Accept".into(), "text/html".into())],
            ..SchemeRequest::default()
        };
        (options.schemes[0].serve)(request, responder);
        answer
            .borrow_mut()
            .push(heard.lock().unwrap().take().unwrap());
    }
    assert_eq!(
        seen,
        [
            "myapp://page Accept: text/html",
            "myapp://missing Accept: text/html"
        ]
    );
    let answer = answer.borrow();
    let (status, headers, body) = answer[0].clone().unwrap();
    assert_eq!(status, 200);
    assert_eq!(
        headers,
        [
            ("Content-Type".to_owned(), "text/html".to_owned()),
            ("X-Kind".to_owned(), "page".to_owned())
        ]
    );
    assert_eq!(body, b"<p>served</p>");
    assert!(answer[1].is_none(), "failed");
    // No engine yet: nothing found.
    let mut found: Option<(bool, String)> = None;
    // SAFETY (each): a live page; `told` writes `found` during the call.
    unsafe {
        zgx_web_find(
            w,
            lend("zgx"),
            false,
            false,
            told,
            (&raw mut found).cast(),
            std::ptr::null_mut(),
            None,
        )
    };
    assert_eq!(found, Some((false, String::new())));
    // With one: found, counted; print and the find's end reach it.
    let engine = Rc::new(Finder(RefCell::default()));
    page(w).attach(engine.clone());
    unsafe {
        zgx_web_find(
            w,
            lend("zgx"),
            true,
            true,
            told,
            (&raw mut found).cast(),
            std::ptr::null_mut(),
            None,
        )
    };
    assert_eq!(found, Some((true, "3".into())));
    assert!(unsafe { zgx_web_do(w, 16) } && unsafe { zgx_web_do(w, 17) });
    unsafe { zgx_web_go_to_history(w, -2) };
    let log = engine.0.borrow().clone();
    assert_eq!(log[0], "find zgx true true");
    assert!(log.contains(&"print".to_owned()) && log.contains(&"clear_find".to_owned()));
    assert!(log.iter().any(|l| l.contains("GoToHistory(-2)")), "{log:?}");
    // Its history, nearest first.
    page(w).update_state(|s| {
        let item = |url: &str, title: &str| HistoryItem {
            url: url.into(),
            title: title.into(),
        };
        s.back_list = vec![item("https://b/", "B"), item("https://a/", "A")];
        s.forward_list = vec![item("https://c/", "C")];
    });
    let mut pages: Vec<String> = Vec::new();
    let back = unsafe {
        zgx_web_history(
            w,
            false,
            page_of,
            (&raw mut pages).cast(),
            std::ptr::null_mut(),
        )
    };
    assert_eq!(back, 2);
    let forward = unsafe {
        zgx_web_history(
            w,
            true,
            page_of,
            (&raw mut pages).cast(),
            std::ptr::null_mut(),
        )
    };
    assert_eq!(forward, 1);
    assert_eq!(pages, ["https://b/ B", "https://a/ A", "https://c/ C"]);
    // A policy decides each navigation; none lets all go.
    let request = |url: &str, kind| {
        let mut r = NavigationRequest {
            url: url.into(),
            main_frame: true,
            kind,
            source_url: String::new(),
        };
        r.main_frame = true;
        r
    };
    unsafe {
        zgx_web_navigation_policy(
            w,
            Some(only_links),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            None,
        )
    };
    assert!(page(w).allows(&request("https://ok/", NavigationKind::Link)));
    assert!(!page(w).allows(&request("https://blocked/", NavigationKind::Link)));
    assert!(!page(w).allows(&request("https://ok/", NavigationKind::Reload)));
    unsafe { zgx_web_navigation_policy(w, None, std::ptr::null_mut(), std::ptr::null_mut(), None) };
    assert!(page(w).allows(&request("https://blocked/", NavigationKind::Reload)));
    unsafe { zgx_web_release(w) };
}
