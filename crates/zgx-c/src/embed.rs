//! The C functions of zgx's `embed` area (`zgx_script::native::areas::embed`):
//! declared in `include/zgx_embed.h`, called from `bindings/odin/zgx/embed.odin`.
//!
//! Terminals: a session made by [`zgx_term_new`] (its shell, or a command),
//! shown by a tree's `ZGX_KIND_TERMINAL` node, its state read field by field
//! (each read follows its field alone), its events told to the app. Web
//! views: a page made by [`zgx_web_new`], shown by a `ZGX_KIND_WEB_VIEW`
//! node, read, told and telling the same way. Sound: [`audio`].
use crate::{
    Runtime, bytes,
    platform::{RawStr, TextFn},
};
use std::{any::Any, cell::RefCell, collections::HashMap, ffi::c_void, path::PathBuf, rc::Rc};
use zgx::{
    reactive::{Effect, Signal},
    terminal::{
        ClipboardRead, Terminal, TerminalEvent, TerminalOptions, TerminalState,
        TerminalSubscription,
    },
    web_view::{WebView, WebViewEvent, WebViewState, WebViewSubscription},
};
use zgx_script::native::Callback;

pub mod audio;
#[cfg(feature = "scene3d")]
pub mod scene3d;
pub mod spatial;
#[cfg(feature = "video")]
pub mod video;

/// How a session starts: its command line (empty: the login shell), where
/// (empty: home; a leading `~` is home), what it adds to the environment
/// (`env_len` names and values, in turn) and its font size (0: the
/// configured one).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct RawTermOptions {
    pub command: RawStr,
    pub cwd: RawStr,
    pub env: *const RawStr,
    pub env_len: usize,
    pub font_size: f32,
}

/// An event a session tells: `kind` 0 its title set (`text`), 1 its working
/// directory (`text`), 2 its foreground process (`text`, `code` its pid),
/// 3 the bell, 4 a command finished (`code` its exit code if `has_code`,
/// `duration_ms`), 5 a notification (`text` its title, `body`), 6 it asks
/// to close (`alive`: something besides an idle shell runs), 7 its process
/// ended (`code`).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct RawTermEvent {
    pub kind: u32,
    pub text: RawStr,
    pub body: RawStr,
    pub code: i64,
    pub has_code: bool,
    pub alive: bool,
    pub duration_ms: f64,
}
/// A session's event, lent for the call.
pub type TermEventFn =
    unsafe extern "C" fn(data: *mut c_void, user: *mut c_void, event: *const RawTermEvent);
/// A program asks to read the clipboard: answer `request` once
/// ([`zgx_term_clipboard_answer`]), in the call or later.
pub type ClipboardReadFn =
    unsafe extern "C" fn(data: *mut c_void, user: *mut c_void, request: *mut c_void);

/// A function, its words, and what lets them go.
struct Told<F: Copy> {
    f: F,
    data: *mut c_void,
    user: *mut c_void,
    free: Option<Callback>,
}
impl<F: Copy> Drop for Told<F> {
    fn drop(&mut self) {
        if let Some(free) = self.free {
            // SAFETY: the caller's: called once, as it is let go.
            unsafe { free(self.data, self.user) }
        }
    }
}

/// A session, as the C interface holds it.
pub struct Term {
    term: Terminal,
    runtime: zgx::reactive::Runtime,
    /// Each field read, its signal and the effect keeping it up.
    fields: Fields,
    events: Rc<RefCell<Option<Told<TermEventFn>>>>,
    _subscription: TerminalSubscription,
}
impl Term {
    /// Field `which` (tracked alone).
    fn field<T: Clone + PartialEq + 'static>(&self, which: u32, get: fn(&TerminalState) -> T) -> T {
        tracked(&self.fields, &self.runtime, self.term.state(), which, get)
    }
}

/// Fields read of a state, each its signal and the effect keeping it up.
type Fields = RefCell<HashMap<u32, (Rc<dyn Any>, Effect)>>;

/// Field `which` of `state` (`get`'s), read so that only a change to it
/// reruns what read it: a signal of its own, kept up by an effect, made as
/// it is first read.
fn tracked<S: 'static, T: Clone + PartialEq + 'static>(
    fields: &Fields,
    runtime: &zgx::reactive::Runtime,
    state: Signal<S>,
    which: u32,
    get: fn(&S) -> T,
) -> T {
    let known = fields.borrow().get(&which).map(|(s, _)| s.clone());
    let signal = match known.and_then(|s| s.downcast::<Signal<T>>().ok()) {
        Some(signal) => (*signal).clone(),
        None => {
            let signal = runtime.signal(state.with_untracked(get));
            let field = signal.clone();
            let effect = runtime.untracked(|| {
                runtime.effect(move || {
                    let now = state.with(get);
                    if field.with_untracked(|v| *v != now) {
                        field.set(now);
                    }
                })
            });
            fields
                .borrow_mut()
                .insert(which, (Rc::new(signal.clone()), effect));
            signal
        }
    };
    signal.get()
}

/// # Safety
/// `t` is a live session.
unsafe fn term<'a>(t: *const c_void) -> &'a Term {
    // SAFETY: the caller's.
    unsafe { &*t.cast::<Term>() }
}
/// # Safety
/// As [`RawStr`]'s: `len` bytes at `at`, or none.
unsafe fn owned(s: RawStr) -> String {
    // SAFETY: the caller's.
    String::from_utf8_lossy(unsafe { bytes(s.at, s.len) }).into_owned()
}

/// The folder `~` names (the user's profile on Windows).
fn home() -> Option<PathBuf> {
    #[cfg(windows)]
    let home = std::env::var_os("USERPROFILE");
    #[cfg(not(windows))]
    let home = std::env::var_os("HOME");
    home.map(PathBuf::from)
}

/// # Safety
/// `raw`'s texts and environment are as long as they say.
unsafe fn options(raw: &RawTermOptions) -> TerminalOptions {
    // SAFETY (each): the caller's.
    let (command, cwd) = unsafe { (owned(raw.command), owned(raw.cwd)) };
    let env = match raw.env_len {
        0 => &[][..],
        n => unsafe { std::slice::from_raw_parts(raw.env, n * 2) },
    };
    TerminalOptions {
        command: (!command.is_empty()).then_some(command),
        working_directory: (!cwd.is_empty()).then(|| match (cwd.strip_prefix('~'), home()) {
            (Some(rest), Some(home)) => home.join(rest.trim_start_matches('/')),
            _ => PathBuf::from(cwd),
        }),
        env: env
            .as_chunks::<2>()
            .0
            .iter()
            .map(|&[name, value]| unsafe { (owned(name), owned(value)) })
            .collect(),
        font_size: (raw.font_size > 0.).then_some(raw.font_size),
    }
}

/// A session on `runtime`, started as `options` says once a view shows it
/// (the platform's terminal: Ghostty on macOS). Live until
/// [`zgx_term_release`].
///
/// # Safety
/// `runtime` is live; `options`' texts are as long as they say, live for
/// the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_term_new(
    runtime: *const Runtime,
    options: *const RawTermOptions,
) -> *const c_void {
    // SAFETY: the caller's.
    let (runtime, options) = unsafe { (&*runtime, self::options(&*options)) };
    let term = Terminal::new(runtime, options);
    let events: Rc<RefCell<Option<Told<TermEventFn>>>> = Rc::default();
    let heard = Rc::downgrade(&events);
    let subscription = term.on_event(move |event| {
        let Some(heard) = heard.upgrade() else {
            return;
        };
        let Some((f, data, user)) = heard.borrow().as_ref().map(|t| (t.f, t.data, t.user)) else {
            return;
        };
        let mut raw = RawTermEvent {
            kind: 0,
            text: RawStr::of(""),
            body: RawStr::of(""),
            code: 0,
            has_code: false,
            alive: false,
            duration_ms: 0.,
        };
        match event {
            TerminalEvent::TitleChanged { title } => raw.text = RawStr::of(title),
            TerminalEvent::PwdChanged { pwd } => (raw.kind, raw.text) = (1, RawStr::of(pwd)),
            TerminalEvent::ProcessChanged { process, pid } => {
                (raw.kind, raw.text, raw.code) = (2, RawStr::of(process), i64::from(*pid))
            }
            TerminalEvent::Bell => raw.kind = 3,
            TerminalEvent::CommandFinished {
                exit_code,
                duration_ms,
            } => {
                raw.kind = 4;
                raw.code = exit_code.map_or(0, i64::from);
                raw.has_code = exit_code.is_some();
                raw.duration_ms = *duration_ms as f64;
            }
            TerminalEvent::Notification { title, body } => {
                (raw.kind, raw.text, raw.body) = (5, RawStr::of(title), RawStr::of(body))
            }
            TerminalEvent::CloseRequested { process_alive } => {
                (raw.kind, raw.alive) = (6, *process_alive)
            }
            TerminalEvent::Exited { code } => (raw.kind, raw.code) = (7, i64::from(*code)),
        }
        // SAFETY: the function given with its words, live until another is;
        // the event lives through the call.
        unsafe { f(data, user, &raw) }
    });
    Box::into_raw(Box::new(Term {
        term,
        runtime: runtime.clone(),
        fields: RefCell::default(),
        events,
        _subscription: subscription,
    }))
    .cast()
}

/// Lets a session go: its process ends and what showed it shows nothing.
///
/// # Safety
/// `t` came from [`zgx_term_new`], released once, after every view of it.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_term_release(t: *const c_void) {
    // SAFETY: the caller's.
    let t = unsafe { Box::from_raw(t.cast_mut().cast::<Term>()) };
    t.term.close();
}

/// Its events to `f` (with `data` and `user`), in place of the last; `free`
/// lets them go then, or as it is released. None: none.
///
/// # Safety
/// `t` is a live session; `f` may be called with `data` and `user` until
/// `free` is.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_term_on_event(
    t: *const c_void,
    f: Option<TermEventFn>,
    data: *mut c_void,
    user: *mut c_void,
    free: Option<Callback>,
) {
    // SAFETY: the caller's.
    let t = unsafe { term(t) };
    let told = f.map(|f| Told {
        f,
        data,
        user,
        free,
    });
    let old = t.events.replace(told);
    drop(old);
}

/// Programs reading the clipboard (OSC 52) ask `f`, which answers each
/// request once with [`zgx_term_clipboard_answer`]; none: the platform's
/// terminal answers.
///
/// # Safety
/// As [`zgx_term_on_event`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_term_on_clipboard_read(
    t: *const c_void,
    f: Option<ClipboardReadFn>,
    data: *mut c_void,
    user: *mut c_void,
    free: Option<Callback>,
) {
    // SAFETY: the caller's.
    let t = unsafe { term(t) };
    match f {
        None => t.term.on_clipboard_read(None::<fn(ClipboardRead)>),
        Some(f) => {
            let told = Told {
                f,
                data,
                user,
                free,
            };
            t.term
                .on_clipboard_read(Some(move |request: ClipboardRead| {
                    let request = Box::into_raw(Box::new(request));
                    // SAFETY: the function given with its words, live while
                    // this reader is.
                    unsafe { (told.f)(told.data, told.user, request.cast()) }
                }));
        }
    }
}

/// Answers a clipboard request: `allow` gives the program the clipboard's
/// text.
///
/// # Safety
/// `request` came to a clipboard reader, answered once.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_term_clipboard_answer(request: *mut c_void, allow: bool) {
    // SAFETY: the caller's.
    let request = unsafe { Box::from_raw(request.cast::<ClipboardRead>()) };
    if allow {
        request.allow();
    } else {
        request.deny();
    }
}

/// A text field (tracked alone): 0 its title, 1 its working directory, 2
/// its foreground process, lent to `f` for the call.
///
/// # Safety
/// `t` is a live session.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_term_text(
    t: *const c_void,
    which: u32,
    f: TextFn,
    data: *mut c_void,
    user: *mut c_void,
) {
    // SAFETY: the caller's.
    let t = unsafe { term(t) };
    let text = match which {
        0 => t.field(0, |s| s.title.clone()),
        1 => t.field(1, |s| s.pwd.clone()),
        _ => t.field(2, |s| s.process.clone()),
    };
    // SAFETY: the caller's.
    unsafe { f(data, user, text.as_ptr(), text.len()) }
}

/// A number field (tracked alone): 0 its foreground process's id (0
/// unknown), 1 columns, 2 rows, 3 progress (0 to 1, negative while
/// indeterminate, NaN without a report), 4 its exit code (NaN while it
/// runs), 5 focused, 6 the bell rang, 7 its progress is an error (1 or 0).
///
/// # Safety
/// `t` is a live session.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_term_num(t: *const c_void, which: u32) -> f64 {
    // SAFETY: the caller's.
    let t = unsafe { term(t) };
    match which {
        0 => f64::from(t.field(10, |s| s.pid)),
        1 => f64::from(t.field(11, |s| s.columns)),
        2 => f64::from(t.field(12, |s| s.rows)),
        3 => t.field(13, |s| s.progress).map_or(f64::NAN, f64::from),
        4 => t.field(14, |s| s.exited).map_or(f64::NAN, f64::from),
        5 => f64::from(u8::from(t.field(15, |s| s.focused))),
        6 => f64::from(u8::from(t.field(16, |s| s.bell))),
        7 => f64::from(u8::from(t.field(17, |s| s.progress_error))),
        _ => f64::NAN,
    }
}

/// What the running program says of itself (OSC 7501), tracked: `state`
/// idle, working, done, blocked, error (0 to 4), `progress` 0 to 100 (-1
/// none), the rest lent texts. False before it says.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct RawProgramStatus {
    pub state: u32,
    pub progress: i32,
    pub child_blocked: bool,
    pub since_ms: u64,
    pub kind: RawStr,
    pub app: RawStr,
    pub title: RawStr,
    pub msg: RawStr,
}
pub type StatusFn =
    unsafe extern "C" fn(data: *mut c_void, user: *mut c_void, status: *const RawProgramStatus);
/// # Safety
/// `t` is a live session.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_term_status(
    t: *const c_void,
    f: StatusFn,
    data: *mut c_void,
    user: *mut c_void,
) -> bool {
    use zgx::terminal::ProgramState;
    // SAFETY: the caller's.
    let t = unsafe { term(t) };
    let Some(status) = t.field(20, |s| s.status.clone()) else {
        return false;
    };
    let text = |s: &Option<String>| RawStr::of(s.as_deref().unwrap_or(""));
    let raw = RawProgramStatus {
        state: match status.state {
            ProgramState::Idle => 0,
            ProgramState::Working => 1,
            ProgramState::Done => 2,
            ProgramState::Blocked => 3,
            ProgramState::Error => 4,
        },
        progress: status.progress.map_or(-1, i32::from),
        child_blocked: status.child_blocked,
        since_ms: status.since_ms,
        kind: text(&status.kind),
        app: text(&status.app),
        title: text(&status.title),
        msg: text(&status.msg),
    };
    // SAFETY: the caller's; the status lives through the call.
    unsafe { f(data, user, &raw) };
    true
}

/// Where the pointer is over it (points from its top left), into `out`;
/// false while it is outside.
///
/// # Safety
/// `t` is a live session; `out` holds two floats.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_term_pointer(t: *const c_void, out: *mut f32) -> bool {
    // SAFETY: the caller's.
    let Some((x, y)) = (unsafe { term(t) }).term.pointer() else {
        return false;
    };
    // SAFETY: the caller's.
    unsafe {
        *out = x;
        *out.add(1) = y
    };
    true
}

/// What it does: 0 focus, 1 blur, 2 close.
///
/// # Safety
/// `t` is a live session.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_term_do(t: *const c_void, what: u32) {
    // SAFETY: the caller's.
    let t = unsafe { term(t) };
    match what {
        0 => t.term.focus(),
        1 => t.term.blur(),
        2 => t.term.close(),
        _ => {}
    }
}

/// Text to it: 0 typed (`input`), 1 pasted (bracketed), 2 a Ghostty
/// binding action ("clear_screen", "copy_to_clipboard").
///
/// # Safety
/// `t` is a live session; `text` is `len` bytes, live for the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_term_send(t: *const c_void, how: u32, text: *const u8, len: usize) {
    // SAFETY: the caller's.
    let (t, text) = unsafe {
        (
            term(t),
            String::from_utf8_lossy(bytes(text, len)).into_owned(),
        )
    };
    match how {
        0 => t.term.input(text),
        1 => t.term.paste(text),
        _ => t.term.binding(text),
    }
}

/// Whether closing it would end something besides an idle shell.
///
/// # Safety
/// `t` is a live session.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_term_needs_confirm(t: *const c_void) -> bool {
    // SAFETY: the caller's.
    unsafe { term(t) }.term.needs_confirm_close()
}

/// Its id, unique among sessions.
///
/// # Safety
/// `t` is a live session.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_term_id(t: *const c_void) -> u64 {
    // SAFETY: the caller's.
    unsafe { term(t) }.term.id()
}

/// The terminal a session is, for a tree's terminal node (`a` of its
/// `TERM` property).
///
/// # Safety
/// `t` is a live session.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_term_terminal(t: *const c_void) -> *const c_void {
    // SAFETY: the caller's.
    (&unsafe { term(t) }.term as *const Terminal).cast()
}

/// A picture of what it shows now, at most `max_width` pixels wide: its
/// RGBA pixels lent to `f` for the call. False before it shows, or where
/// the platform takes none.
pub type PixelsFn = unsafe extern "C" fn(
    data: *mut c_void,
    user: *mut c_void,
    width: u32,
    height: u32,
    rgba: *const u8,
    len: usize,
);
/// # Safety
/// `t` is a live session.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_term_snapshot(
    t: *const c_void,
    max_width: u32,
    f: PixelsFn,
    data: *mut c_void,
    user: *mut c_void,
) -> bool {
    // SAFETY: the caller's.
    let Some(image) = (unsafe { term(t) }).term.snapshot(max_width) else {
        return false;
    };
    let rgba = image.pixels_now();
    // SAFETY: the caller's; the pixels live through the call.
    unsafe {
        f(
            data,
            user,
            image.width(),
            image.height(),
            rgba.as_ptr(),
            rgba.len(),
        )
    };
    true
}

/// The program in front of a terminal's session, as an app's resolver
/// says: `name` as it presents itself, `pid`, `idle` (the shell itself, at
/// rest), and its `status` if `has_status`.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct RawForeground {
    pub name: RawStr,
    pub pid: u32,
    pub idle: bool,
    pub has_status: bool,
    pub status: RawProgramStatus,
}
/// Sees through a terminal's foreground process (`pid`): true with `out`
/// filled (its texts live through the call) replaces what the terminal
/// reports, false keeps it.
pub type ResolveFn = unsafe extern "C" fn(
    data: *mut c_void,
    user: *mut c_void,
    pid: u32,
    out: *mut RawForeground,
) -> bool;

/// # Safety
/// As [`RawStr`]'s.
#[cfg(not(target_arch = "wasm32"))]
unsafe fn some(s: RawStr) -> Option<String> {
    // SAFETY: the caller's.
    let s = unsafe { owned(s) };
    (!s.is_empty()).then_some(s)
}

/// How to see through a terminal's foreground process, for an app keeping
/// shells in a session server of its own (`zgx_desktop`'s
/// `resolve_terminal_processes`): `f` asked on the UI thread, about twice a
/// second per terminal unless pushed, and as one is asked to close. Once,
/// for the app's life: `free` is never called but by a later resolver. In a
/// browser, with no terminals to ask about, let go at once.
///
/// # Safety
/// `f` may be called with `data` and `user` until `free` is.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_term_resolve_processes(
    f: ResolveFn,
    data: *mut c_void,
    user: *mut c_void,
    free: Option<Callback>,
) {
    let told = Told {
        f,
        data,
        user,
        free,
    };
    #[cfg(target_arch = "wasm32")]
    drop(told);
    #[cfg(not(target_arch = "wasm32"))]
    resolve_processes(told);
}
#[cfg(not(target_arch = "wasm32"))]
fn resolve_processes(told: Told<ResolveFn>) {
    use zgx::terminal::{ProgramState, ProgramStatus};
    zgx_desktop::resolve_terminal_processes(move |pid| {
        // SAFETY: plain data, every field written by the resolver or left.
        let mut out: RawForeground = unsafe { std::mem::zeroed() };
        // SAFETY: the function given with its words.
        if !unsafe { (told.f)(told.data, told.user, pid, &mut out) } {
            return None;
        }
        let s = out.status;
        // SAFETY (each): its texts live through the call, which is now.
        Some(zgx_desktop::ForegroundProcess {
            name: unsafe { owned(out.name) },
            pid: out.pid,
            idle: out.idle,
            status: out.has_status.then(|| ProgramStatus {
                state: match s.state {
                    1 => ProgramState::Working,
                    2 => ProgramState::Done,
                    3 => ProgramState::Blocked,
                    4 => ProgramState::Error,
                    _ => ProgramState::Idle,
                },
                kind: unsafe { some(s.kind) },
                progress: u8::try_from(s.progress).ok().map(|p| p.min(100)),
                app: unsafe { some(s.app) },
                title: unsafe { some(s.title) },
                msg: unsafe { some(s.msg) },
                child_blocked: s.child_blocked,
                since_ms: s.since_ms,
            }),
        })
    });
}

/// Whether the app says each time what is in front of its terminals changes
/// ([`zgx_term_processes_changed`]): they aren't polled then.
#[unsafe(no_mangle)]
pub extern "C" fn zgx_term_processes_pushed(pushed: bool) {
    #[cfg(not(target_arch = "wasm32"))]
    zgx_desktop::terminal_processes_pushed(pushed);
    #[cfg(target_arch = "wasm32")]
    let _ = pushed;
}

/// What is in front of the terminals may have changed: each asks the
/// resolver again. From any thread.
#[unsafe(no_mangle)]
pub extern "C" fn zgx_term_processes_changed() {
    #[cfg(not(target_arch = "wasm32"))]
    zgx_desktop::terminal_processes_changed();
}

// Web views.

/// How a page is made: `profile` empty for the default store, "ephemeral",
/// or a store's name; `user_agent` empty for the platform's; each of
/// `inspectable`, `messages`, `new_windows`, `accelerated` 0 for its
/// default, 1 off, 2 on; `engine` 0 the platform's, 1 Ladybird; `scripts`
/// run in each page before its own, `schemes` the app serves (both may be
/// null with a count of 0).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct RawWebOptions {
    pub profile: RawStr,
    pub user_agent: RawStr,
    pub transparent: bool,
    pub favicons: bool,
    pub inspectable: u8,
    pub messages: u8,
    pub new_windows: u8,
    pub accelerated: u8,
    pub engine: u32,
    pub scripts: *const RawUserScript,
    pub script_count: usize,
    pub schemes: *const RawScheme,
    pub scheme_count: usize,
}

/// A script run in each page before the page's own: in every frame, or
/// the top one alone with `main_frame_only`.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct RawUserScript {
    pub source: RawStr,
    pub main_frame_only: bool,
}

/// A request for a URL in a scheme the app serves: `headers` one
/// `Name: value` a line.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct RawSchemeRequest {
    pub web_view: u64,
    pub url: RawStr,
    pub main_document_url: RawStr,
    pub method: RawStr,
    pub headers: RawStr,
    pub body: *const u8,
    pub body_len: usize,
}

/// Serves a request (lent for the call): answer `responder` once, now or
/// later from any thread, with [`zgx_scheme_respond`] or
/// [`zgx_scheme_fail`].
pub type SchemeFn = unsafe extern "C" fn(
    data: *mut c_void,
    user: *mut c_void,
    request: *const RawSchemeRequest,
    responder: *mut c_void,
);

/// A scheme the app serves (`myapp`, without `:`), by `f` with `data` and
/// `user` (`free` once the page has gone).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct RawScheme {
    pub scheme: RawStr,
    pub f: SchemeFn,
    pub data: *mut c_void,
    pub user: *mut c_void,
    pub free: Option<Callback>,
}

/// An event a page tells: `kind` 0 a navigation started, 1 committed, 2
/// finished, 3 failed (`text` its error), 4 its URL changed, 5 its title
/// (`text`), 6 a message (`text` its JSON, `origin`, `main_frame`), 7 it asks
/// for a new window, 8 its process ended, 9 its icon changed, 10 it stopped
/// answering, 11 it answers again, 12 a visit (`text` its title, for
/// history). `url` where it says one.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct RawWebEvent {
    pub kind: u32,
    pub url: RawStr,
    pub text: RawStr,
    pub origin: RawStr,
    pub main_frame: bool,
}
/// A page's event, lent for the call.
pub type WebEventFn =
    unsafe extern "C" fn(data: *mut c_void, user: *mut c_void, event: *const RawWebEvent);
/// A download a page started: answer `request` once
/// ([`zgx_web_download_save`] or [`zgx_web_download_cancel`]), now or later.
pub type DownloadFn = unsafe extern "C" fn(
    data: *mut c_void,
    user: *mut c_void,
    request: *mut c_void,
    url: RawStr,
    name: RawStr,
    mime: RawStr,
);
/// How a saved download goes: `state` 0 progress (`received` of `total`,
/// -1 unknown), 1 finished, 2 failed (`error`).
pub type DownloadStatusFn = unsafe extern "C" fn(
    data: *mut c_void,
    user: *mut c_void,
    state: u32,
    received: u64,
    total: i64,
    error: RawStr,
);
/// An answer: ok and its text (a script's value as JSON, or how many
/// records a site's data was), or not and the error.
pub type ReplyFn =
    unsafe extern "C" fn(data: *mut c_void, user: *mut c_void, ok: bool, text: RawStr);

/// A page, as the C interface holds it.
pub struct Web {
    web: WebView,
    runtime: zgx::reactive::Runtime,
    fields: Fields,
    events: Rc<RefCell<Option<Told<WebEventFn>>>>,
    _subscription: WebViewSubscription,
}
impl Web {
    /// Field `which` (tracked alone).
    fn field<T: Clone + PartialEq + 'static>(&self, which: u32, get: fn(&WebViewState) -> T) -> T {
        tracked(&self.fields, &self.runtime, self.web.state(), which, get)
    }
}

/// # Safety
/// `w` is a live page.
unsafe fn web<'a>(w: *const c_void) -> &'a Web {
    // SAFETY: the caller's.
    unsafe { &*w.cast::<Web>() }
}

/// A page on `runtime`, made as `options` says, shown by a tree's web view
/// node (its `WEB` property's `a` [`zgx_web_view`]'s). Live until
/// [`zgx_web_release`].
///
/// # Safety
/// `runtime` is live; `options`' texts are as long as they say, live for
/// the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_web_new(
    runtime: *const Runtime,
    options: *const RawWebOptions,
) -> *const c_void {
    use zgx::web_view::{WebEngine, WebProfile, WebViewOptions};
    // SAFETY: the caller's.
    let (runtime, raw) = unsafe { (&*runtime, &*options) };
    // SAFETY (each): the caller's.
    let (profile, user_agent) = unsafe { (owned(raw.profile), owned(raw.user_agent)) };
    let mut options = WebViewOptions {
        transparent: raw.transparent,
        favicons: raw.favicons,
        profile: match profile.as_str() {
            "" | "default" => WebProfile::Default,
            "ephemeral" => WebProfile::Ephemeral,
            _ => WebProfile::Named(profile),
        },
        user_agent: (!user_agent.is_empty()).then_some(user_agent),
        engine: if raw.engine == 1 {
            WebEngine::Ladybird
        } else {
            WebEngine::Platform
        },
        ..WebViewOptions::default()
    };
    if raw.script_count > 0 && !raw.scripts.is_null() {
        // SAFETY: the caller's: `script_count` scripts.
        let scripts = unsafe { std::slice::from_raw_parts(raw.scripts, raw.script_count) };
        options.scripts = scripts
            .iter()
            .map(|script| zgx::web_view::UserScript {
                // SAFETY: the caller's.
                source: unsafe { owned(script.source) },
                main_frame_only: script.main_frame_only,
            })
            .collect();
    }
    if raw.scheme_count > 0 && !raw.schemes.is_null() {
        // SAFETY: the caller's: `scheme_count` schemes.
        let schemes = unsafe { std::slice::from_raw_parts(raw.schemes, raw.scheme_count) };
        options.schemes = schemes
            .iter()
            .map(|scheme| {
                let told = Told {
                    f: scheme.f,
                    data: scheme.data,
                    user: scheme.user,
                    free: scheme.free,
                };
                // SAFETY: the caller's.
                let name = unsafe { owned(scheme.scheme) };
                zgx::web_view::SchemeHandler::new(name, move |request, responder| {
                    let headers: String = request
                        .headers
                        .iter()
                        .map(|(name, value)| format!("{name}: {value}\n"))
                        .collect();
                    let raw = RawSchemeRequest {
                        web_view: request.web_view,
                        url: RawStr::of(&request.url),
                        main_document_url: RawStr::of(&request.main_document_url),
                        method: RawStr::of(&request.method),
                        headers: RawStr::of(&headers),
                        body: request.body.as_ptr(),
                        body_len: request.body.len(),
                    };
                    let responder = Box::into_raw(Box::new(responder)).cast::<c_void>();
                    // SAFETY: the function given with its words; the request
                    // lent for the call, the responder the app's to answer.
                    unsafe { (told.f)(told.data, told.user, &raw, responder) };
                })
            })
            .collect();
    }
    for (given, field) in [
        (raw.inspectable, &mut options.inspectable),
        (raw.messages, &mut options.messages),
        (raw.new_windows, &mut options.new_windows),
        (raw.accelerated, &mut options.accelerated),
    ] {
        if given != 0 {
            *field = given == 2;
        }
    }
    let page = WebView::new(runtime, options);
    let events: Rc<RefCell<Option<Told<WebEventFn>>>> = Rc::default();
    let heard = Rc::downgrade(&events);
    let subscription = page.on_event(move |event| {
        let Some(heard) = heard.upgrade() else {
            return;
        };
        let Some((f, data, user)) = heard.borrow().as_ref().map(|t| (t.f, t.data, t.user)) else {
            return;
        };
        let none = RawStr::of("");
        let mut raw = RawWebEvent {
            kind: 0,
            url: none,
            text: none,
            origin: none,
            main_frame: false,
        };
        match event {
            WebViewEvent::NavigationStarted { url } => raw.url = RawStr::of(url),
            WebViewEvent::NavigationCommitted { url } => (raw.kind, raw.url) = (1, RawStr::of(url)),
            WebViewEvent::NavigationFinished { url } => (raw.kind, raw.url) = (2, RawStr::of(url)),
            WebViewEvent::NavigationFailed { url, error } => {
                (raw.kind, raw.url, raw.text) = (3, RawStr::of(url), RawStr::of(error))
            }
            WebViewEvent::UrlChanged { url } => (raw.kind, raw.url) = (4, RawStr::of(url)),
            WebViewEvent::TitleChanged { title } => (raw.kind, raw.text) = (5, RawStr::of(title)),
            WebViewEvent::Message {
                body,
                origin,
                main_frame,
            } => {
                raw.kind = 6;
                (raw.text, raw.origin, raw.main_frame) =
                    (RawStr::of(body), RawStr::of(origin), *main_frame);
            }
            WebViewEvent::NewWindowRequested { url } => (raw.kind, raw.url) = (7, RawStr::of(url)),
            WebViewEvent::ProcessTerminated => raw.kind = 8,
            WebViewEvent::FaviconChanged => raw.kind = 9,
            WebViewEvent::Unresponsive => raw.kind = 10,
            WebViewEvent::Responsive => raw.kind = 11,
            WebViewEvent::Visited { url, title } => {
                (raw.kind, raw.url, raw.text) = (12, RawStr::of(url), RawStr::of(title))
            }
        }
        // SAFETY: the function given with its words, live until another is;
        // the event lives through the call.
        unsafe { f(data, user, &raw) }
    });
    Box::into_raw(Box::new(Web {
        web: page,
        runtime: runtime.clone(),
        fields: RefCell::default(),
        events,
        _subscription: subscription,
    }))
    .cast()
}

/// Lets a page go: it closes, and what showed it shows nothing.
///
/// # Safety
/// `w` came from [`zgx_web_new`], released once, after every view of it.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_web_release(w: *const c_void) {
    // SAFETY: the caller's.
    let w = unsafe { Box::from_raw(w.cast_mut().cast::<Web>()) };
    w.web.close();
}

/// The web view a page is, for a tree's web view node (`a` of its `WEB`
/// property).
///
/// # Safety
/// `w` is a live page.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_web_view(w: *const c_void) -> *const c_void {
    // SAFETY: the caller's.
    (&unsafe { web(w) }.web as *const WebView).cast()
}

/// Its id, unique among pages.
///
/// # Safety
/// `w` is a live page.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_web_id(w: *const c_void) -> u64 {
    // SAFETY: the caller's.
    unsafe { web(w) }.web.id()
}

/// Its events to `f`, in place of the last; `free` lets them go then, or as
/// it is released. None: none.
///
/// # Safety
/// `w` is a live page; `f` may be called with `data` and `user` until
/// `free` is.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_web_on_event(
    w: *const c_void,
    f: Option<WebEventFn>,
    data: *mut c_void,
    user: *mut c_void,
    free: Option<Callback>,
) {
    // SAFETY: the caller's.
    let w = unsafe { web(w) };
    let old = w.events.replace(f.map(|f| Told {
        f,
        data,
        user,
        free,
    }));
    drop(old);
}

/// A text field (tracked alone), lent to `f` for the call; false (and `f`
/// not called) where it has none: 0 its URL, 1 its title, 2 its last
/// navigation's error, 3 the link under the pointer, 4 its theme colour
/// ("#rrggbbaa"), 5 why its process last ended ("crashed",
/// "out_of_memory", "killed", "unknown").
///
/// # Safety
/// `w` is a live page.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_web_text(
    w: *const c_void,
    which: u32,
    f: TextFn,
    data: *mut c_void,
    user: *mut c_void,
) -> bool {
    use zgx::web_view::Termination;
    // SAFETY: the caller's.
    let w = unsafe { web(w) };
    let text = match which {
        0 => Some(w.field(0, |s| s.url.clone())),
        1 => Some(w.field(1, |s| s.title.clone())),
        2 => w.field(2, |s| s.error.clone()),
        3 => w.field(3, |s| s.hovered_link.clone()),
        4 => w
            .field(4, |s| s.theme_color)
            .map(|zgx::scene::Color(r, g, b, a)| format!("#{r:02x}{g:02x}{b:02x}{a:02x}")),
        5 => w.field(5, |s| s.termination).map(|t| {
            match t {
                Termination::Crashed => "crashed",
                Termination::OutOfMemory => "out_of_memory",
                Termination::Killed => "killed",
                _ => "unknown",
            }
            .to_string()
        }),
        _ => None,
    };
    let Some(text) = text else {
        return false;
    };
    // SAFETY: the caller's.
    unsafe { f(data, user, text.as_ptr(), text.len()) };
    true
}

/// A number field (tracked alone): 0 loading, 1 progress (0 to 1), 2 can go
/// back, 3 can go forward, 4 focused, 5 full screen, 6 unresponsive (1 or 0
/// but progress).
///
/// # Safety
/// `w` is a live page.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_web_num(w: *const c_void, which: u32) -> f64 {
    // SAFETY: the caller's.
    let w = unsafe { web(w) };
    let yes = |b: bool| f64::from(u8::from(b));
    match which {
        0 => yes(w.field(10, |s| s.loading)),
        1 => w.field(11, |s| s.progress),
        2 => yes(w.field(12, |s| s.can_go_back)),
        3 => yes(w.field(13, |s| s.can_go_forward)),
        4 => yes(w.field(14, |s| s.focused)),
        5 => yes(w.field(15, |s| s.full_screen)),
        6 => yes(w.field(16, |s| s.unresponsive)),
        _ => f64::NAN,
    }
}

/// Where the pointer is over it (points from its top left), into `out`;
/// false while it is outside.
///
/// # Safety
/// `w` is a live page; `out` holds two floats.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_web_pointer(w: *const c_void, out: *mut f32) -> bool {
    // SAFETY: the caller's.
    let Some((x, y)) = (unsafe { web(w) }).web.pointer() else {
        return false;
    };
    // SAFETY: the caller's.
    unsafe {
        *out = x;
        *out.add(1) = y;
    }
    true
}

/// Its icon (tracked), with `favicons` on: its RGBA pixels lent to `f`;
/// false without one.
///
/// # Safety
/// `w` is a live page.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_web_favicon(
    w: *const c_void,
    f: PixelsFn,
    data: *mut c_void,
    user: *mut c_void,
) -> bool {
    // SAFETY: the caller's.
    let Some(image) = (unsafe { web(w) }).field(6, |s| s.favicon.clone()) else {
        return false;
    };
    let rgba = image.pixels_now();
    // SAFETY: the caller's; the pixels live through the call.
    unsafe {
        f(
            data,
            user,
            image.width(),
            image.height(),
            rgba.as_ptr(),
            rgba.len(),
        )
    };
    true
}

/// What it does: 0 back, 1 forward, 2 reload, 3 stop, 4 focus, 5 blur, 6
/// open its inspector, 7 end its full screen, 8 close, 9 reload ignoring
/// its cache; then editing: 10 copy, 11 cut, 12 paste, 13 select all, 14
/// undo, 15 redo; 16 print (the platform's dialog), 17 end a find (its
/// highlights go). False where its engine can't.
///
/// # Safety
/// `w` is a live page.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_web_do(w: *const c_void, what: u32) -> bool {
    use zgx::web_view::EditCommand;
    // SAFETY: the caller's.
    let w = &unsafe { web(w) }.web;
    let edit = |c| w.edit(c).is_ok();
    match what {
        0 => w.go_back(),
        1 => w.go_forward(),
        2 => w.reload(),
        3 => w.stop(),
        4 => w.focus(),
        5 => w.blur(),
        6 => w.open_devtools(),
        7 => w.exit_full_screen(),
        8 => w.close(),
        9 => return w.reload_ignoring_cache().is_ok(),
        10 => return edit(EditCommand::Copy),
        11 => return edit(EditCommand::Cut),
        12 => return edit(EditCommand::Paste),
        13 => return edit(EditCommand::SelectAll),
        14 => return edit(EditCommand::Undo),
        15 => return edit(EditCommand::Redo),
        16 => w.print(),
        17 => w.clear_find(),
        _ => return false,
    }
    true
}

/// Text to it: 0 load the URL `text`, 1 show the HTML `text` (relative
/// URLs against `base`, if not empty), 2 run the script `text`.
///
/// # Safety
/// `w` is a live page; `text` and `base` are as long as they say, live for
/// the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_web_send(w: *const c_void, how: u32, text: RawStr, base: RawStr) {
    // SAFETY (each): the caller's.
    let (w, text, base) = unsafe { (&web(w).web, owned(text), owned(base)) };
    match how {
        0 => w.load_url(text),
        1 => w.load_html(text, (!base.is_empty()).then_some(base.as_str())),
        _ => w.run_js(text),
    }
}

/// Zooms the page (1 its size).
///
/// # Safety
/// `w` is a live page.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_web_zoom(w: *const c_void, zoom: f64) {
    // SAFETY: the caller's.
    unsafe { web(w) }.web.set_zoom(zoom);
}

/// Answers a scheme's request (`zgx_web_options`' `schemes`) with an HTTP
/// response: `status` (200 for OK), `headers` one `Name: value` a line,
/// `len` bytes of body. The responder is gone after.
///
/// # Safety
/// `responder` is one a scheme's function was given, not yet answered;
/// `headers` and `body` are as long as they say, live for the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_scheme_respond(
    responder: *mut c_void,
    status: u16,
    headers: RawStr,
    body: *const u8,
    len: usize,
) {
    // SAFETY: the caller's: a responder given, answered once.
    let responder = unsafe { Box::from_raw(responder.cast::<zgx::web_view::SchemeResponder>()) };
    // SAFETY: the caller's.
    let headers = unsafe { owned(headers) };
    let body = if len == 0 || body.is_null() {
        Vec::new()
    } else {
        // SAFETY: the caller's: `len` bytes.
        unsafe { std::slice::from_raw_parts(body, len) }.to_vec()
    };
    responder.respond(zgx::web_view::SchemeResponse {
        status,
        headers: headers
            .lines()
            .filter_map(|line| line.split_once(':'))
            .map(|(name, value)| (name.trim().to_owned(), value.trim().to_owned()))
            .collect(),
        body,
    });
}

/// Fails a scheme's request (as a network error does). The responder is
/// gone after.
///
/// # Safety
/// As [`zgx_scheme_respond`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_scheme_fail(responder: *mut c_void) {
    // SAFETY: the caller's: a responder given, answered once.
    drop(unsafe { Box::from_raw(responder.cast::<zgx::web_view::SchemeResponder>()) });
}

/// Goes `n` pages through its history (-1 back, 1 forward).
///
/// # Safety
/// `w` is a live page.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_web_go_to_history(w: *const c_void, n: i32) {
    // SAFETY: the caller's.
    unsafe { web(w) }.web.go_to_history(n);
}

/// A page of its history: its URL and title, lent for the call.
pub type HistoryFn =
    unsafe extern "C" fn(data: *mut c_void, user: *mut c_void, url: RawStr, title: RawStr);

/// The pages back from this one (`forward` false) or forward, nearest
/// first, each to `f` (with `data` and `user`) during the call: how many
/// (reactive).
///
/// # Safety
/// `w` is a live page; `f` is called with `data` and `user` during the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_web_history(
    w: *const c_void,
    forward: bool,
    f: HistoryFn,
    data: *mut c_void,
    user: *mut c_void,
) -> usize {
    // SAFETY: the caller's.
    let w = &unsafe { web(w) }.web;
    let pages = if forward {
        w.forward_list()
    } else {
        w.back_list()
    };
    for page in &pages {
        // SAFETY: the caller's.
        unsafe { f(data, user, RawStr::of(&page.url), RawStr::of(&page.title)) };
    }
    pages.len()
}

/// Finds `text` in the page as a browser's find bar does (the previous
/// match with `backwards`; case counting with `case_sensitive`) and tells
/// `f` once, later, whether there is one (`ok`) and how many (`text`, empty
/// where the platform doesn't count); `free` after.
///
/// # Safety
/// As [`zgx_web_eval`].
#[unsafe(no_mangle)]
#[allow(clippy::too_many_arguments)]
pub unsafe extern "C" fn zgx_web_find(
    w: *const c_void,
    text: RawStr,
    backwards: bool,
    case_sensitive: bool,
    f: ReplyFn,
    data: *mut c_void,
    user: *mut c_void,
    free: Option<Callback>,
) {
    let reply = Reply(Told {
        f,
        data,
        user,
        free,
    });
    // SAFETY (each): the caller's.
    let (w, text) = unsafe { (&web(w).web, owned(text)) };
    let options = zgx::web_view::FindOptions::default()
        .backwards(backwards)
        .case_sensitive(case_sensitive);
    w.find(&text, options, move |found| {
        let count = found.matches.map(|n| n.to_string()).unwrap_or_default();
        reply.give(found.found, &count);
    });
}

/// Decides each navigation before it starts: `f` (with `data` and `user`,
/// on the interface's thread, answering at once) gets where it goes, whether
/// the top frame goes, what started it (`kind`: 0 a link, 1 a form, 2 back
/// or forward, 3 a reload, 4 a form again, 5 anything else) and the page
/// that started it; false cancels it. Null lets every navigation go; `free`
/// once replaced or the page has gone.
pub type NavigationFn = unsafe extern "C" fn(
    data: *mut c_void,
    user: *mut c_void,
    url: RawStr,
    main_frame: bool,
    kind: u32,
    source: RawStr,
) -> bool;
/// # Safety
/// `w` is a live page; `f` may be called with `data` and `user` until
/// `free` is.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_web_navigation_policy(
    w: *const c_void,
    f: Option<NavigationFn>,
    data: *mut c_void,
    user: *mut c_void,
    free: Option<Callback>,
) {
    use zgx::web_view::NavigationKind;
    // SAFETY: the caller's.
    let w = &unsafe { web(w) }.web;
    let Some(f) = f else {
        w.set_navigation_policy(|_| true);
        return;
    };
    let told = Told {
        f,
        data,
        user,
        free,
    };
    w.set_navigation_policy(move |request| {
        let kind = match request.kind {
            NavigationKind::Link => 0,
            NavigationKind::FormSubmission => 1,
            NavigationKind::BackForward => 2,
            NavigationKind::Reload => 3,
            NavigationKind::FormResubmission => 4,
            NavigationKind::Other => 5,
        };
        // SAFETY: the function given with its words, until `free`.
        unsafe {
            (told.f)(
                told.data,
                told.user,
                RawStr::of(&request.url),
                request.main_frame,
                kind,
                RawStr::of(&request.source_url),
            )
        }
    });
}

/// A reply to `f`, once, then `free`.
struct Reply(Told<ReplyFn>);
impl Reply {
    fn give(self, ok: bool, text: &str) {
        // SAFETY: the function given with its words, called once before
        // `free` (as `self` drops).
        unsafe { (self.0.f)(self.0.data, self.0.user, ok, RawStr::of(text)) }
    }
}

/// Runs the script `js` and tells `f` its value (as JSON) or its error,
/// once, later; `free` after.
///
/// # Safety
/// `w` is a live page; `js` is as long as it says; `f` may be called once
/// with `data` and `user` until `free` is.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_web_eval(
    w: *const c_void,
    js: RawStr,
    f: ReplyFn,
    data: *mut c_void,
    user: *mut c_void,
    free: Option<Callback>,
) {
    let reply = Reply(Told {
        f,
        data,
        user,
        free,
    });
    // SAFETY (each): the caller's.
    let (w, js) = unsafe { (&web(w).web, owned(js)) };
    w.evaluate_js(js, move |result| match result {
        Ok(value) => reply.give(true, &value),
        Err(error) => reply.give(false, &error),
    });
}

/// Forgets `url`'s site, as a browser's "Remove site data", for every page
/// on its profile, and tells `f` how many records went (or the error).
///
/// # Safety
/// As [`zgx_web_eval`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_web_clear_site_data(
    w: *const c_void,
    url: RawStr,
    f: ReplyFn,
    data: *mut c_void,
    user: *mut c_void,
    free: Option<Callback>,
) {
    let reply = Reply(Told {
        f,
        data,
        user,
        free,
    });
    // SAFETY (each): the caller's.
    let (w, url) = unsafe { (&web(w).web, owned(url)) };
    w.clear_site_data(&url, move |result| match result {
        Ok(n) => reply.give(true, &n.to_string()),
        Err(error) => reply.give(false, &error),
    });
}

/// Its pixels, what shows (`full_page` false) or the whole document, to
/// `f` once, later: `ok` with them, or not with the error (`rgba` its
/// bytes); `free` after.
pub type SnapshotFn = unsafe extern "C" fn(
    data: *mut c_void,
    user: *mut c_void,
    ok: bool,
    width: u32,
    height: u32,
    rgba: *const u8,
    len: usize,
);
/// # Safety
/// As [`zgx_web_eval`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_web_snapshot(
    w: *const c_void,
    full_page: bool,
    f: SnapshotFn,
    data: *mut c_void,
    user: *mut c_void,
    free: Option<Callback>,
) {
    use zgx::web_view::SnapshotArea;
    let told = Told {
        f,
        data,
        user,
        free,
    };
    // SAFETY: the caller's.
    let w = &unsafe { web(w) }.web;
    let area = if full_page {
        SnapshotArea::FullPage
    } else {
        SnapshotArea::Visible
    };
    w.snapshot(area, move |result| {
        // SAFETY: the function given with its words, once, before `free`.
        match result {
            Ok(image) => {
                let rgba = image.pixels_now();
                unsafe {
                    (told.f)(
                        told.data,
                        told.user,
                        true,
                        image.width(),
                        image.height(),
                        rgba.as_ptr(),
                        rgba.len(),
                    )
                }
            }
            Err(error) => unsafe {
                (told.f)(
                    told.data,
                    told.user,
                    false,
                    0,
                    0,
                    error.as_ptr(),
                    error.len(),
                )
            },
        }
    });
}

/// Downloads its pages start go to `f`, which answers each once; none:
/// none is saved.
///
/// # Safety
/// As [`zgx_web_on_event`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_web_on_download(
    w: *const c_void,
    f: Option<DownloadFn>,
    data: *mut c_void,
    user: *mut c_void,
    free: Option<Callback>,
) {
    // SAFETY: the caller's.
    let w = &unsafe { web(w) }.web;
    let told = f.map(|f| Told {
        f,
        data,
        user,
        free,
    });
    let Some(told) = told else {
        w.set_download_handler(|_, responder| responder.cancel());
        return;
    };
    w.set_download_handler(move |request, responder| {
        let answer = Box::into_raw(Box::new(responder));
        // SAFETY: the function given with its words, live while this
        // handler is; the request's texts live through the call.
        unsafe {
            (told.f)(
                told.data,
                told.user,
                answer.cast(),
                RawStr::of(&request.url),
                RawStr::of(&request.name),
                RawStr::of(&request.mime),
            )
        }
    });
}

/// Saves a download at `path`, `f` hearing how it goes (each lent for the
/// call) until it ends; `free` then.
///
/// # Safety
/// `request` came to a download handler, answered once; `path` is as long
/// as it says.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_web_download_save(
    request: *mut c_void,
    path: RawStr,
    f: Option<DownloadStatusFn>,
    data: *mut c_void,
    user: *mut c_void,
    free: Option<Callback>,
) {
    use zgx::web_view::{DownloadResponder, DownloadStatus};
    // SAFETY (each): the caller's.
    let (responder, path) = unsafe {
        (
            Box::from_raw(request.cast::<DownloadResponder>()),
            owned(path),
        )
    };
    let told = Told {
        f,
        data,
        user,
        free,
    };
    responder.save_to(path, move |status| {
        let Some(f) = told.f else { return };
        let (state, received, total, error) = match &status {
            DownloadStatus::Progress { received, total } => {
                (0, *received, total.map_or(-1, |t| t as i64), "")
            }
            DownloadStatus::Finished => (1, 0, -1, ""),
            DownloadStatus::Failed(error) => (2, 0, -1, error.as_str()),
            _ => return,
        };
        // SAFETY: the function given with its words, until `free`.
        unsafe {
            f(
                told.data,
                told.user,
                state,
                received,
                total,
                RawStr::of(error),
            )
        }
    });
}

/// Saves nothing of a download.
///
/// # Safety
/// `request` came to a download handler, answered once.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_web_download_cancel(request: *mut c_void) {
    use zgx::web_view::DownloadResponder;
    // SAFETY: the caller's.
    unsafe { Box::from_raw(request.cast::<DownloadResponder>()) }.cancel();
}

// Terminal sessions of the app's own: a shell on a pseudoterminal and its
// screen, with no view (zgx_terminal's `Session`), for an app that keeps
// shells running apart from what shows them.

/// How a session starts: as [`RawTermOptions`], and `scrollback` lines kept
/// (0: 10,000).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct RawSessionOptions {
    pub command: RawStr,
    pub cwd: RawStr,
    pub env: *const RawStr,
    pub env_len: usize,
    pub scrollback: usize,
}

/// A grid's size in cells, and a cell's in pixels (0 unknown).
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct RawGridSize {
    pub columns: u16,
    pub rows: u16,
    pub cell_width: u16,
    pub cell_height: u16,
}

/// A session's default colours, each 0xRRGGBB: the sixteen ANSI colours,
/// text, behind it, and the cursor.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct RawPalette {
    pub ansi: [u32; 16],
    pub foreground: u32,
    pub background: u32,
    pub cursor: u32,
}

/// What happened in a session: `kind` 0 its title (`text`), 1 its working
/// directory (`text`), 2 the bell, 3 progress (`progress` 0 over, 1 this
/// far, 2 failed, 3 under way, 4 paused; `value` 0 to 100 or -1), 4 a
/// command finished (`code` if `has_code`, `duration_ms`), 5 a notification
/// (`text` its title, `body`), 6 it put `text` on the clipboard, 7 it asks
/// to read the clipboard (`request`, answered once with
/// [`zgx_session_answer_clipboard`]), 8 its process ended (`code`).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct RawSessionEvent {
    pub kind: u32,
    pub text: RawStr,
    pub body: RawStr,
    pub code: i64,
    pub has_code: bool,
    pub progress: u32,
    pub value: i32,
    pub duration_ms: f64,
    pub request: *mut c_void,
}
/// A session's event, lent for the call.
pub type SessionEventFn =
    unsafe extern "C" fn(data: *mut c_void, user: *mut c_void, event: *const RawSessionEvent);

#[cfg(not(target_arch = "wasm32"))]
/// A wake from the session's thread: its function and words, which the
/// caller made safe to call from there.
struct Wake(Told<Callback>);
#[cfg(not(target_arch = "wasm32"))]
// SAFETY: `zgx_session_spawn`'s caller: `f` may be called with its words
// from the session's thread, and let go from any.
unsafe impl Send for Wake {}
#[cfg(not(target_arch = "wasm32"))]
// SAFETY: as above.
unsafe impl Sync for Wake {}

/// Starts `options`' command (empty: the login shell) on a pseudoterminal
/// of `size`; `wake` is called from the session's own thread when there is
/// something to read and the app hasn't been told since it last read
/// ([`zgx_session_events`]). Null if it couldn't start, `error` (if given)
/// told why.
///
/// # Safety
/// `options`' and `size`'s as [`zgx_term_new`]'s; `wake` may be called
/// with `data` and `user` from another thread until `free` is (from any).
#[cfg(not(target_arch = "wasm32"))]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_session_spawn(
    options: *const RawSessionOptions,
    size: *const RawGridSize,
    wake: Option<Callback>,
    data: *mut c_void,
    user: *mut c_void,
    free: Option<Callback>,
    error: Option<TextFn>,
    error_data: *mut c_void,
) -> *const c_void {
    // SAFETY: the caller's.
    let (raw, size) = unsafe { (&*options, *size) };
    // SAFETY: the caller's.
    let term = unsafe {
        self::options(&RawTermOptions {
            command: raw.command,
            cwd: raw.cwd,
            env: raw.env,
            env_len: raw.env_len,
            font_size: 0.,
        })
    };
    let mut options = zgx_terminal::SessionOptions {
        command: term.command,
        working_directory: term.working_directory,
        env: term.env,
        ..Default::default()
    };
    if raw.scrollback > 0 {
        options.scrollback = raw.scrollback;
    }
    let wake = wake.map(|f| {
        Wake(Told {
            f,
            data,
            user,
            free,
        })
    });
    let grid = grid(size);
    let spawned = zgx_terminal::Session::spawn(&options, grid, move || {
        if let Some(Wake(told)) = &wake {
            // SAFETY: the caller's: callable from this thread.
            unsafe { (told.f)(told.data, told.user) }
        }
    });
    match spawned {
        Ok(session) => Box::into_raw(Box::new(session)).cast(),
        Err(e) => {
            if let Some(error) = error {
                let e = e.to_string();
                // SAFETY: the caller's; the text lives through the call.
                unsafe { error(error_data, std::ptr::null_mut(), e.as_ptr(), e.len()) }
            }
            std::ptr::null()
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn grid(size: RawGridSize) -> zgx_terminal::GridSize {
    zgx_terminal::GridSize {
        cell_width: size.cell_width,
        cell_height: size.cell_height,
        ..zgx_terminal::GridSize::new(size.columns, size.rows)
    }
}

/// # Safety
/// `s` is a live session.
#[cfg(not(target_arch = "wasm32"))]
unsafe fn session<'a>(s: *const c_void) -> &'a zgx_terminal::Session {
    // SAFETY: the caller's.
    unsafe { &*s.cast::<zgx_terminal::Session>() }
}

/// Hangs up its shell (SIGHUP; on Windows its pseudoconsole closes) and
/// lets it go.
///
/// # Safety
/// `s` came from [`zgx_session_spawn`], released once.
#[cfg(not(target_arch = "wasm32"))]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_session_release(s: *const c_void) {
    // SAFETY: the caller's.
    drop(unsafe { Box::from_raw(s.cast_mut().cast::<zgx_terminal::Session>()) });
}

/// Sends `len` bytes to its program, as typed.
///
/// # Safety
/// `s` is a live session; `bytes` is `len` bytes, live for the call.
#[cfg(not(target_arch = "wasm32"))]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_session_write(s: *const c_void, bytes: *const u8, len: usize) {
    // SAFETY: the caller's.
    let (s, bytes) = unsafe { (session(s), crate::bytes(bytes, len)) };
    s.write(bytes.to_vec());
}

/// Gives its grid a new size: the screen reflows and the program is told.
///
/// # Safety
/// `s` is a live session; `size` is live for the call.
#[cfg(not(target_arch = "wasm32"))]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_session_resize(s: *const c_void, size: *const RawGridSize) {
    // SAFETY: the caller's.
    let (s, size) = unsafe { (session(s), *size) };
    s.resize(grid(size));
}

/// Its grid's size, into `out`.
///
/// # Safety
/// `s` is a live session; `out` is writable.
#[cfg(not(target_arch = "wasm32"))]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_session_size(s: *const c_void, out: *mut RawGridSize) {
    // SAFETY: the caller's.
    let size = unsafe { session(s) }.size();
    // SAFETY: the caller's.
    unsafe {
        *out = RawGridSize {
            columns: size.columns,
            rows: size.rows,
            cell_width: size.cell_width,
            cell_height: size.cell_height,
        }
    };
}

/// The colours programs asking (OSC 4, 10, 11) are told are its defaults:
/// the ones the app draws it with.
///
/// # Safety
/// `s` is a live session; `palette` is live for the call.
#[cfg(not(target_arch = "wasm32"))]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_session_set_palette(s: *const c_void, palette: *const RawPalette) {
    use zgx_terminal::alacritty_terminal::vte::ansi::Rgb;
    let rgb = |c: u32| Rgb {
        r: (c >> 16) as u8,
        g: (c >> 8) as u8,
        b: c as u8,
    };
    // SAFETY: the caller's.
    let (s, raw) = unsafe { (session(s), &*palette) };
    s.set_palette(zgx_terminal::Palette {
        ansi: raw.ansi.map(rgb),
        foreground: rgb(raw.foreground),
        background: rgb(raw.background),
        cursor: rgb(raw.cursor),
    });
}

/// What happened since the last call, in order, each to `f` (lent for the
/// call); it wakes the app again on the next change after this.
///
/// # Safety
/// `s` is a live session.
#[cfg(not(target_arch = "wasm32"))]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_session_events(
    s: *const c_void,
    f: SessionEventFn,
    data: *mut c_void,
    user: *mut c_void,
) {
    use zgx_terminal::{Progress, SessionEvent};
    // SAFETY: the caller's.
    for event in unsafe { session(s) }.take_events() {
        let none = RawStr::of("");
        let mut raw = RawSessionEvent {
            kind: 0,
            text: none,
            body: none,
            code: 0,
            has_code: false,
            progress: 0,
            value: -1,
            duration_ms: 0.,
            request: std::ptr::null_mut(),
        };
        let value = |v: Option<u8>| v.map_or(-1, i32::from);
        match &event {
            SessionEvent::Title(title) => raw.text = RawStr::of(title),
            SessionEvent::Pwd(pwd) => (raw.kind, raw.text) = (1, RawStr::of(pwd)),
            SessionEvent::Bell => raw.kind = 2,
            SessionEvent::Progress(p) => {
                raw.kind = 3;
                (raw.progress, raw.value) = match *p {
                    Progress::Remove => (0, -1),
                    Progress::Set(v) => (1, i32::from(v)),
                    Progress::Error(v) => (2, value(v)),
                    Progress::Indeterminate => (3, -1),
                    Progress::Paused(v) => (4, value(v)),
                };
            }
            SessionEvent::CommandFinished {
                exit_code,
                duration_ms,
            } => {
                raw.kind = 4;
                raw.code = exit_code.map_or(0, i64::from);
                raw.has_code = exit_code.is_some();
                raw.duration_ms = *duration_ms as f64;
            }
            SessionEvent::Notification { title, body } => {
                (raw.kind, raw.text, raw.body) = (5, RawStr::of(title), RawStr::of(body))
            }
            SessionEvent::ClipboardStore(text) => (raw.kind, raw.text) = (6, RawStr::of(text)),
            SessionEvent::ClipboardLoad(request) => {
                raw.kind = 7;
                raw.request = Box::into_raw(Box::new(request.clone())).cast();
            }
            SessionEvent::Exited(code) => (raw.kind, raw.code) = (8, i64::from(*code)),
        }
        // SAFETY: the caller's; the event lives through the call.
        unsafe { f(data, user, &raw) };
    }
}

/// Answers a program's clipboard read, once: `allow` gives it `text`.
///
/// # Safety
/// `s` is the live session whose event gave `request`, answered once;
/// `text` is as long as it says.
#[cfg(not(target_arch = "wasm32"))]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_session_answer_clipboard(
    s: *const c_void,
    request: *mut c_void,
    allow: bool,
    text: RawStr,
) {
    // SAFETY: the caller's.
    let request = unsafe { Box::from_raw(request.cast::<zgx_terminal::ClipboardRequest>()) };
    if allow {
        // SAFETY: the caller's.
        let (s, text) = unsafe { (session(s), owned(text)) };
        s.write(request.reply(&text).into_bytes());
    }
}

/// A number: 0 the shell's pid, 1 the process in front's (0 unknown), 2
/// whether only the shell runs (1 or 0), 3 its exit code (NaN while it
/// runs), 4 whether pictures programs send can arrive (1 or 0).
///
/// # Safety
/// `s` is a live session.
#[cfg(not(target_arch = "wasm32"))]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_session_num(s: *const c_void, which: u32) -> f64 {
    // SAFETY: the caller's.
    let s = unsafe { session(s) };
    let yes = |b: bool| f64::from(u8::from(b));
    match which {
        0 => f64::from(s.pid()),
        1 => f64::from(s.foreground_pid()),
        2 => yes(s.is_idle()),
        3 => s.exited().map_or(f64::NAN, f64::from),
        4 => yes(s.shows_pictures()),
        _ => f64::NAN,
    }
}

/// The text its screen shows, a line a row, trailing blanks trimmed, lent
/// to `f`.
///
/// # Safety
/// `s` is a live session.
#[cfg(not(target_arch = "wasm32"))]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_session_screen(
    s: *const c_void,
    f: TextFn,
    data: *mut c_void,
    user: *mut c_void,
) {
    use zgx_terminal::alacritty_terminal::{
        grid::Dimensions,
        index::{Column, Line},
        term::cell::Flags,
    };
    // SAFETY: the caller's.
    let text = {
        let term = unsafe { session(s) }.term();
        let grid = term.grid();
        (0..grid.screen_lines() as i32)
            .map(|line| {
                let row = &grid[Line(line)];
                let text: String = (0..grid.columns())
                    .map(|column| &row[Column(column)])
                    .filter(|cell| !cell.flags.contains(Flags::WIDE_CHAR_SPACER))
                    .map(|cell| cell.c)
                    .collect();
                text.trim_end().to_owned()
            })
            .collect::<Vec<_>>()
            .join("\n")
    };
    // SAFETY: the caller's; the text lives through the call.
    unsafe { f(data, user, text.as_ptr(), text.len()) }
}

/// A process's name as it presents itself (its `argv[0]` without its
/// directory or a login shell's `-`, else its executable's), lent to `f`;
/// empty if it can't be read.
///
/// # Safety
/// As `f`'s.
#[cfg(not(target_arch = "wasm32"))]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_process_name(
    pid: u32,
    f: TextFn,
    data: *mut c_void,
    user: *mut c_void,
) {
    let name = zgx_terminal::process_name(pid);
    // SAFETY: the caller's; the text lives through the call.
    unsafe { f(data, user, name.as_ptr(), name.len()) }
}

/// Terminal sessions in a browser: a page runs no programs, so none starts
/// (as Luau's `ui.terminal` has no session there). The rest take only
/// what a spawn returned, which is never.
#[cfg(target_arch = "wasm32")]
mod sessions_web {
    use super::{RawGridSize, RawPalette, RawSessionOptions, RawStr, SessionEventFn, TextFn};
    use std::ffi::c_void;
    use zgx_script::native::Callback;

    /// Null, `error` (if given) told why; `free` is called at once.
    ///
    /// # Safety
    /// As the desktop's.
    #[unsafe(no_mangle)]
    pub unsafe extern "C" fn zgx_session_spawn(
        _options: *const RawSessionOptions,
        _size: *const RawGridSize,
        _wake: Option<Callback>,
        data: *mut c_void,
        user: *mut c_void,
        free: Option<Callback>,
        error: Option<TextFn>,
        error_data: *mut c_void,
    ) -> *const c_void {
        if let Some(error) = error {
            let e = "no terminal sessions in a browser";
            // SAFETY: the caller's; the text lives through the call.
            unsafe { error(error_data, std::ptr::null_mut(), e.as_ptr(), e.len()) }
        }
        if let Some(free) = free {
            // SAFETY: the caller's.
            unsafe { free(data, user) }
        }
        std::ptr::null()
    }

    /// # Safety
    /// None: no session is live.
    #[unsafe(no_mangle)]
    pub unsafe extern "C" fn zgx_session_release(_s: *const c_void) {}

    /// # Safety
    /// None: no session is live.
    #[unsafe(no_mangle)]
    pub unsafe extern "C" fn zgx_session_write(_s: *const c_void, _bytes: *const u8, _len: usize) {}

    /// # Safety
    /// None: no session is live.
    #[unsafe(no_mangle)]
    pub unsafe extern "C" fn zgx_session_resize(_s: *const c_void, _size: *const RawGridSize) {}

    /// Leaves `out` as it was.
    ///
    /// # Safety
    /// None: no session is live.
    #[unsafe(no_mangle)]
    pub unsafe extern "C" fn zgx_session_size(_s: *const c_void, _out: *mut RawGridSize) {}

    /// # Safety
    /// None: no session is live.
    #[unsafe(no_mangle)]
    pub unsafe extern "C" fn zgx_session_set_palette(
        _s: *const c_void,
        _palette: *const RawPalette,
    ) {
    }

    /// Nothing happens.
    ///
    /// # Safety
    /// None: no session is live.
    #[unsafe(no_mangle)]
    pub unsafe extern "C" fn zgx_session_events(
        _s: *const c_void,
        _f: SessionEventFn,
        _data: *mut c_void,
        _user: *mut c_void,
    ) {
    }

    /// # Safety
    /// None: no session is live.
    #[unsafe(no_mangle)]
    pub unsafe extern "C" fn zgx_session_answer_clipboard(
        _s: *const c_void,
        _request: *mut c_void,
        _allow: bool,
        _text: RawStr,
    ) {
    }

    /// NaN: there is no such number.
    ///
    /// # Safety
    /// None: no session is live.
    #[unsafe(no_mangle)]
    pub unsafe extern "C" fn zgx_session_num(_s: *const c_void, _which: u32) -> f64 {
        f64::NAN
    }

    /// Empty.
    ///
    /// # Safety
    /// As `f`'s.
    #[unsafe(no_mangle)]
    pub unsafe extern "C" fn zgx_session_screen(
        _s: *const c_void,
        f: TextFn,
        data: *mut c_void,
        user: *mut c_void,
    ) {
        // SAFETY: the caller's.
        unsafe { f(data, user, "".as_ptr(), 0) }
    }

    /// Empty: a page sees no processes.
    ///
    /// # Safety
    /// As `f`'s.
    #[unsafe(no_mangle)]
    pub unsafe extern "C" fn zgx_process_name(
        _pid: u32,
        f: TextFn,
        data: *mut c_void,
        user: *mut c_void,
    ) {
        // SAFETY: the caller's.
        unsafe { f(data, user, "".as_ptr(), 0) }
    }
}
