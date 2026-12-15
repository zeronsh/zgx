//! IBus over D-Bus on X11, as GTK's and Qt's IBus modules talk to it: a key
//! goes to the input method first (`ProcessKeyEvent`), and what it composes
//! comes back as signals of the window's input context. XIM, the fallback,
//! carries a preedit's marks only as reverse and underline, and none of the
//! text around the caret an engine reads and edits (`SetSurroundingText`,
//! `DeleteSurroundingText`): Hangul's, Thai's and typing-booster's
//! reconversion.
//!
//! The process chooses as GTK does, before its event loop would open XIM
//! (`choose`). Each window's context is served on a thread of its own that
//! sleeps on IBus's socket, a wake descriptor and its stop: an idle window
//! costs nothing. A key is held until IBus answers whether it took it; the
//! answers are taken in the order the keys went, and a key IBus never
//! answers goes on as untaken after D-Bus's default timeout, GTK's.
use dbus::{
    Message,
    arg::{ArgType, PropMap, RefArg, Variant},
    channel::Channel,
    message::MessageType,
};
use std::{
    collections::VecDeque,
    ops::Range,
    os::fd::{AsRawFd, FromRawFd, OwnedFd},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    thread,
    time::{Duration, Instant},
};
use zgx::text_edit::ClauseStyle;

const SERVICE: &str = "org.freedesktop.IBus";
const PATH: &str = "/org/freedesktop/IBus";
const CONTEXT: &str = "org.freedesktop.IBus.InputContext";

/// How long a key waits for IBus's answer before it goes on as untaken:
/// D-Bus's default reply timeout, which GTK's IBus module waits (it passes
/// -1, GDBus's default) and libdbus's too.
pub(crate) const KEY_TIMEOUT: Duration = Duration::from_secs(25);

const CAP_PREEDIT_TEXT: u32 = 1 << 0;
const CAP_FOCUS: u32 = 1 << 3;
const CAP_SURROUNDING_TEXT: u32 = 1 << 5;

const SHIFT_MASK: u32 = 1 << 0;
const CONTROL_MASK: u32 = 1 << 2;
const MOD1_MASK: u32 = 1 << 3;
const MOD4_MASK: u32 = 1 << 6;
const SUPER_MASK: u32 = 1 << 26;
const META_MASK: u32 = 1 << 28;
/// A key's release (`IBUS_RELEASE_MASK`).
pub(crate) const RELEASE_MASK: u32 = 1 << 30;

const ATTR_UNDERLINE: u32 = 1;
const ATTR_BACKGROUND: u32 = 3;
const ATTR_HINT: u32 = 4;
const UNDERLINE_NONE: u32 = 0;
const HINT_WHOLE: u32 = 2;
const HINT_SELECTION: u32 = 3;
const HINT_PREDICTION: u32 = 4;
const HINT_PREFIX: u32 = 5;
const HINT_SUFFIX: u32 = 6;

/// The text around the caret IBus is told, at most this many characters
/// each side, as GTK's text view tells it a paragraph.
const SURROUNDING_CHARS: usize = 1024;

/// Whether this process composes through IBus over D-Bus on X11, else XIM. Chosen as GTK chooses its input method module: `ZGX_IME` (`ibus`,
/// `xim`) first; then a module `GTK_IM_MODULE` names, else one
/// `XMODIFIERS` does (`@im=ibus`); naming none, IBus, GTK's default where
/// it is installed. Then only if its daemon is there (`address`). Asked
/// once, before the event loop opens: where it says IBus, the loop opens
/// no XIM (`winit::platform::x11::disable_input_method`).
pub(crate) fn choose() -> bool {
    let chosen = wanted(var) && address(var).is_some();
    CHOSEN.store(chosen, std::sync::atomic::Ordering::Relaxed);
    chosen
}

static CHOSEN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// The address to connect to now, where the process chose IBus: read again
/// for each connection, the daemon maybe restarted since.
pub(crate) fn chosen_address() -> Option<String> {
    CHOSEN
        .load(std::sync::atomic::Ordering::Relaxed)
        .then(|| address(var))
        .flatten()
}

fn var(name: &str) -> Option<String> {
    std::env::var(name).ok().filter(|value| !value.is_empty())
}

fn wanted(var: impl Fn(&str) -> Option<String>) -> bool {
    match var("ZGX_IME").as_deref() {
        Some("ibus") => return true,
        Some("xim") => return false,
        _ => {}
    }
    // winit takes Wayland there, and its text input.
    if var("WAYLAND_DISPLAY").is_some() || var("WAYLAND_SOCKET").is_some() {
        return false;
    }
    if let Some(module) = var("GTK_IM_MODULE") {
        return module == "ibus";
    }
    match var("XMODIFIERS")
        .as_deref()
        .and_then(|modifiers| modifiers.strip_prefix("@im="))
    {
        Some(name) if !name.is_empty() && name != "none" => name == "ibus",
        _ => true,
    }
}

/// The address of IBus's own bus, as `ibus_get_address` finds it:
/// `IBUS_ADDRESS`, else the address file its daemon wrote for this display,
/// that daemon still running.
fn address(var: impl Fn(&str) -> Option<String>) -> Option<String> {
    if let Some(address) = var("IBUS_ADDRESS") {
        return Some(address);
    }
    let path = match var("IBUS_ADDRESS_FILE") {
        Some(path) => std::path::PathBuf::from(path),
        None => {
            let config = var("XDG_CONFIG_HOME")
                .map(std::path::PathBuf::from)
                .or_else(|| Some(std::path::PathBuf::from(var("HOME")?).join(".config")))?;
            let machine = ["/var/lib/dbus/machine-id", "/etc/machine-id"]
                .iter()
                .find_map(|path| std::fs::read_to_string(path).ok())
                .map_or_else(|| "machine-id".to_owned(), |id| id.trim().to_owned());
            config.join("ibus/bus").join(socket_name(
                &machine,
                var("WAYLAND_DISPLAY").as_deref(),
                var("DISPLAY").as_deref(),
            ))
        }
    };
    let (address, pid) = address_file(&std::fs::read_to_string(path).ok()?);
    // SAFETY: signal 0 sends nothing; it asks whether the process is there.
    (pid.is_some_and(|pid| unsafe { libc::kill(pid, 0) } == 0))
        .then_some(address)
        .flatten()
}

/// The address file's name for a display (`ibus_get_socket_path`):
/// `<machine id>-<host>-<display number>`, the host `unix` for a local one.
fn socket_name(machine: &str, wayland: Option<&str>, display: Option<&str>) -> String {
    if let Some(wayland) = wayland {
        return format!("{machine}-unix-{wayland}");
    }
    let display = display.unwrap_or_default();
    let (host, number) = display.split_once(':').unwrap_or((display, "0"));
    let number = number.split('.').next().unwrap_or_default();
    let host = if host.is_empty() { "unix" } else { host };
    format!("{machine}-{host}-{number}")
}

/// `IBUS_ADDRESS` and `IBUS_DAEMON_PID` of an address file.
fn address_file(text: &str) -> (Option<String>, Option<i32>) {
    let mut address = None;
    let mut pid = None;
    for line in text.lines().filter(|line| !line.starts_with('#')) {
        if let Some(value) = line.strip_prefix("IBUS_ADDRESS=") {
            address = Some(value.to_owned());
        } else if let Some(value) = line.strip_prefix("IBUS_DAEMON_PID=") {
            pid = value.trim().parse().ok();
        }
    }
    (address, pid)
}

/// One of a preedit's attributes (`IBusAttribute`), over characters.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Attribute {
    pub kind: u32,
    pub value: u32,
    pub start: u32,
    pub end: u32,
}

/// What a window's input context said, in the order it said it.
#[derive(Debug, PartialEq)]
pub(crate) enum Signal {
    /// IBus answered a key `Context::key` sent: whether it took it.
    Key {
        id: u64,
        taken: bool,
    },
    Commit(String),
    /// The preedit, its cursor a character index.
    Preedit {
        text: String,
        cursor: usize,
        attributes: Vec<Attribute>,
        visible: bool,
        /// Shown in IBus's commit mode (`IBUS_ENGINE_PREEDIT_COMMIT`): the
        /// field losing focus takes it (`Context::commits_preedit`).
        commit_mode: bool,
    },
    ShowPreedit,
    HidePreedit,
    /// A key the input method sends back to the app (`IBUS_RELEASE_MASK`
    /// in `state` for a release); `keycode` an evdev code.
    Forward {
        keysym: u32,
        keycode: u32,
        state: u32,
    },
    /// Delete `chars` characters from `offset` characters past the caret.
    DeleteSurrounding {
        offset: i32,
        chars: u32,
    },
    /// The engine reads the text around the caret: tell it as it changes.
    RequireSurrounding,
    /// The context could not be made, or IBus went: keys go straight on.
    Gone,
}

/// What a window asks of its context.
#[derive(Debug)]
enum Request {
    FocusIn,
    FocusOut,
    Reset,
    Cursor([i32; 4]),
    Surrounding(String, u32, u32),
    ContentType(u32, u32),
    Key {
        id: u64,
        keysym: u32,
        keycode: u32,
        state: u32,
    },
}

/// A counter eventfd: written to wake the thread, read as it wakes.
struct Wake(OwnedFd);

impl Wake {
    fn new() -> Option<Self> {
        // SAFETY: takes no pointers; a new descriptor or -1.
        let fd = unsafe { libc::eventfd(0, libc::EFD_CLOEXEC | libc::EFD_NONBLOCK) };
        // SAFETY: the descriptor just made, owned by nothing else.
        (fd >= 0).then(|| Self(unsafe { OwnedFd::from_raw_fd(fd) }))
    }
    fn wake(&self) {
        let one = 1u64;
        // SAFETY: 8 readable bytes to the eventfd `self` owns.
        unsafe { libc::write(self.0.as_raw_fd(), (&one as *const u64).cast(), 8) };
    }
    fn clear(&self) {
        let mut count = 0u64;
        // SAFETY: 8 writable bytes from the nonblocking eventfd `self` owns.
        unsafe { libc::read(self.0.as_raw_fd(), (&mut count as *mut u64).cast(), 8) };
    }
}

/// A window's IBus input context, served on its own thread.
pub(crate) struct Context {
    requests: mpsc::Sender<Request>,
    signals: mpsc::Receiver<Signal>,
    wake: Arc<Wake>,
    stop: Arc<crate::linux_dbus::Stop>,
    next_key: u64,
    gone: bool,
    commits_preedit: Arc<AtomicBool>,
}

impl Context {
    /// A context on the bus at `address`; `notify` (from its thread) as it
    /// has signals for `signals`.
    pub(crate) fn new(address: String, notify: impl Fn() + Send + 'static) -> Option<Self> {
        let (requests, asked) = mpsc::channel();
        let (said, signals) = mpsc::channel();
        let wake = Arc::new(Wake::new()?);
        let stop = Arc::new(crate::linux_dbus::Stop::new()?);
        let (woken, stopped) = (wake.clone(), stop.clone());
        let commits_preedit = Arc::new(AtomicBool::new(false));
        let commits = commits_preedit.clone();
        thread::Builder::new()
            .name("zgx-ibus".into())
            .spawn(move || {
                let tell = |signal| {
                    let _ = said.send(signal);
                    notify();
                };
                match connect(&address) {
                    Some((channel, path, client_commits)) => {
                        commits.store(client_commits, Ordering::Relaxed);
                        serve(&channel, &path, &asked, &woken, &stopped, &said, &notify)
                    }
                    None => tell(Signal::Gone),
                }
            })
            .ok()?;
        Some(Self {
            requests,
            signals,
            wake,
            stop,
            next_key: 0,
            gone: false,
            commits_preedit,
        })
    }

    /// Whether the app commits a composition shown in commit mode itself
    /// as its field loses focus, IBus no longer committing it as the context
    /// resets or loses focus (`ClientCommitPreedit`, IBus 1.5.27 on, as
    /// GTK's IBus module sets it).
    pub(crate) fn commits_preedit(&self) -> bool {
        self.commits_preedit.load(Ordering::Relaxed)
    }

    fn ask(&self, request: Request) {
        if !self.gone && self.requests.send(request).is_ok() {
            self.wake.wake();
        }
    }

    pub(crate) fn is_gone(&self) -> bool {
        self.gone
    }

    pub(crate) fn focus_in(&self) {
        self.ask(Request::FocusIn);
    }

    pub(crate) fn focus_out(&self) {
        self.ask(Request::FocusOut);
    }

    pub(crate) fn reset(&self) {
        self.ask(Request::Reset);
    }

    /// Where the caret is, in the root window's pixels, for the candidates.
    pub(crate) fn cursor(&self, rect: [i32; 4]) {
        self.ask(Request::Cursor(rect));
    }

    /// The text around the caret, its caret and anchor character indices.
    pub(crate) fn surrounding(&self, text: String, cursor: u32, anchor: u32) {
        self.ask(Request::Surrounding(text, cursor, anchor));
    }

    /// GTK's input purpose and hints (the context's `ContentType`).
    pub(crate) fn content_type(&self, purpose: u32, hints: u32) {
        self.ask(Request::ContentType(purpose, hints));
    }

    /// Send an X key event; its id comes back in `Signal::Key`. `None` when
    /// IBus has gone: the key goes straight on.
    pub(crate) fn key(&mut self, keysym: u32, keycode: u32, state: u32) -> Option<u64> {
        if self.gone {
            return None;
        }
        self.next_key += 1;
        let id = self.next_key;
        self.ask(Request::Key {
            id,
            keysym,
            // IBus takes evdev's codes, X's less 8, as GTK sends them.
            keycode: keycode.saturating_sub(8),
            state,
        });
        Some(id)
    }

    /// What the context said since last asked.
    pub(crate) fn signals(&mut self) -> Vec<Signal> {
        let signals: Vec<_> = self.signals.try_iter().collect();
        if signals.contains(&Signal::Gone) {
            self.gone = true;
        }
        signals
    }
}

impl Drop for Context {
    fn drop(&mut self) {
        // Its connection closing ends the context on IBus's side.
        self.stop.stop();
    }
}

/// A connection to IBus's bus, a new input context's path on it, and
/// whether the app commits its compositions (`Context::commits_preedit`).
fn connect(address: &str) -> Option<(Channel, String, bool)> {
    let mut channel = Channel::open_private(address).ok()?;
    channel.register().ok()?;
    channel.set_watch_enabled(true);
    let client = std::env::current_exe()
        .ok()
        .and_then(|exe| Some(exe.file_stem()?.to_string_lossy().into_owned()))
        .unwrap_or_default();
    let create = Message::new_method_call(SERVICE, PATH, SERVICE, "CreateInputContext")
        .ok()?
        .append1(format!("zgx:{client}"));
    let reply = channel
        .send_with_reply_and_block(create, Duration::from_secs(5))
        .ok()?;
    let path: dbus::Path = reply.read1().ok()?;
    let path = path.to_string();
    // A composition shown in commit mode is the app's to commit, into the
    // field losing focus, as GTK's IBus module does
    // (`ibus_input_context_set_client_commit_preedit`): IBus commits it as
    // the context resets, by then for the field focus went to. An IBus
    // older than 1.5.27 refuses the property and commits as before.
    let client_commits = Message::new_method_call(
        SERVICE,
        path.as_str(),
        "org.freedesktop.DBus.Properties",
        "Set",
    )
    .ok()?
    .append3(CONTEXT, "ClientCommitPreedit", Variant((true,)));
    let client_commits = channel
        .send_with_reply_and_block(client_commits, Duration::from_secs(5))
        .is_ok();
    // Its signals come to this connection alone; the rule says so to a
    // daemon that asks.
    let rule = format!("type='signal',interface='{CONTEXT}',path='{path}'");
    let add = Message::new_method_call(
        "org.freedesktop.DBus",
        "/org/freedesktop/DBus",
        "org.freedesktop.DBus",
        "AddMatch",
    )
    .ok()?
    .append1(rule);
    let _ = channel.send(add);
    let capabilities = method(&path, "SetCapabilities")?
        .append1(CAP_PREEDIT_TEXT | CAP_FOCUS | CAP_SURROUNDING_TEXT);
    channel.send(capabilities).ok()?;
    channel.flush();
    Some((channel, path, client_commits))
}

fn method(path: &str, name: &str) -> Option<Message> {
    Message::new_method_call(SERVICE, path, CONTEXT, name).ok()
}

/// The message a request is, and a key's id.
fn message(path: &str, request: Request) -> Option<(Message, Option<u64>)> {
    Some(match request {
        Request::FocusIn => (method(path, "FocusIn")?, None),
        Request::FocusOut => (method(path, "FocusOut")?, None),
        Request::Reset => (method(path, "Reset")?, None),
        Request::Cursor([x, y, w, h]) => (
            method(path, "SetCursorLocation")?
                .append3(x, y, w)
                .append1(h),
            None,
        ),
        Request::Surrounding(text, cursor, anchor) => (
            method(path, "SetSurroundingText")?.append3(ibus_text(&text, &[]), cursor, anchor),
            None,
        ),
        // A property, not a method (as GTK's IBus module sets it): the
        // context has no `SetContentType`, and IBus drops a call to one.
        Request::ContentType(purpose, hints) => (
            Message::new_method_call(SERVICE, path, "org.freedesktop.DBus.Properties", "Set")
                .ok()?
                .append3(CONTEXT, "ContentType", Variant((purpose, hints))),
            None,
        ),
        Request::Key {
            id,
            keysym,
            keycode,
            state,
        } => (
            method(path, "ProcessKeyEvent")?.append3(keysym, keycode, state),
            Some(id),
        ),
    })
}

/// Serve `path`'s context on `channel` until `stop`: send what is asked,
/// pass on what IBus says, and time out keys it never answers. Between,
/// the thread sleeps on the socket, `wake` and `stop`, or until the
/// earliest key's timeout.
fn serve(
    channel: &Channel,
    path: &str,
    asked: &mpsc::Receiver<Request>,
    wake: &Wake,
    stop: &crate::linux_dbus::Stop,
    said: &mpsc::Sender<Signal>,
    notify: &dyn Fn(),
) {
    // Keys sent and not yet answered: their serial, id and deadline, in the
    // order sent.
    let mut keys: VecDeque<(u32, u64, Instant)> = VecDeque::new();
    loop {
        wake.clear();
        let mut told = false;
        let mut gone = false;
        for request in asked.try_iter() {
            let Some((message, id)) = message(path, request) else {
                continue;
            };
            match (channel.send(message), id) {
                (Ok(serial), Some(id)) => {
                    keys.push_back((serial, id, Instant::now() + KEY_TIMEOUT))
                }
                (Ok(_), None) => {}
                (Err(()), _) => gone = true,
            }
        }
        channel.flush();
        if channel.read_write(Some(Duration::ZERO)).is_err() {
            gone = true;
        }
        while let Some(message) = channel.pop_message() {
            match message.msg_type() {
                MessageType::MethodReturn | MessageType::Error => {
                    let Some(serial) = message.get_reply_serial() else {
                        continue;
                    };
                    if let Some(at) = keys.iter().position(|(sent, ..)| *sent == serial) {
                        let (_, id, _) = keys.remove(at).unwrap();
                        let taken = message.msg_type() == MessageType::MethodReturn
                            && message.read1::<bool>().unwrap_or(false);
                        let _ = said.send(Signal::Key { id, taken });
                        told = true;
                    }
                }
                MessageType::Signal => {
                    if message.interface().as_deref() == Some("org.freedesktop.DBus.Local") {
                        gone = true;
                    } else if message.interface().as_deref() == Some(CONTEXT)
                        && message.path().as_deref() == Some(path)
                        && let Some(signal) = signal(&message)
                    {
                        let _ = said.send(signal);
                        told = true;
                    }
                }
                MessageType::MethodCall => {}
            }
        }
        let now = Instant::now();
        while keys.front().is_some_and(|(.., deadline)| *deadline <= now) {
            let (_, id, _) = keys.pop_front().unwrap();
            let _ = said.send(Signal::Key { id, taken: false });
            told = true;
        }
        if gone {
            for (_, id, _) in keys.drain(..) {
                let _ = said.send(Signal::Key { id, taken: false });
            }
            let _ = said.send(Signal::Gone);
            notify();
            return;
        }
        if told {
            notify();
        }
        let timeout = keys.front().map_or(-1, |(.., deadline)| {
            i32::try_from(deadline.saturating_duration_since(now).as_millis() + 1)
                .unwrap_or(i32::MAX)
        });
        let mut fds =
            [channel.watch().fd, wake.0.as_raw_fd(), stop.as_raw_fd()].map(|fd| libc::pollfd {
                fd,
                events: libc::POLLIN,
                revents: 0,
            });
        // SAFETY: three initialized `pollfd`s, written for the call only; the
        // descriptors are open while `channel`, `wake` and `stop` are.
        unsafe { libc::poll(fds.as_mut_ptr(), 3, timeout) };
        if fds[2].revents != 0 {
            return;
        }
    }
}

/// A context's signal, read; `None` for one zgx does nothing with.
fn signal(message: &Message) -> Option<Signal> {
    Some(match &*message.member()? {
        "CommitText" => {
            let text: Variant<Box<dyn RefArg>> = message.read1().ok()?;
            Signal::Commit(text_of(&*text.0)?.0)
        }
        "UpdatePreeditText" | "UpdatePreeditTextWithMode" => {
            let mut args = message.iter_init();
            let text: Variant<Box<dyn RefArg>> = args.read().ok()?;
            let cursor: u32 = args.read().ok()?;
            let visible: bool = args.read().ok()?;
            // `UpdatePreeditTextWithMode`'s: 1 commit, 0 clear.
            let mode: u32 = args.read().unwrap_or(0);
            let (text, attributes) = text_of(&*text.0)?;
            Signal::Preedit {
                text,
                cursor: cursor as usize,
                attributes,
                visible,
                commit_mode: mode == 1,
            }
        }
        "ShowPreeditText" => Signal::ShowPreedit,
        "HidePreeditText" => Signal::HidePreedit,
        "ForwardKeyEvent" => {
            let (keysym, keycode, state) = message.read3().ok()?;
            Signal::Forward {
                keysym,
                keycode,
                state,
            }
        }
        "DeleteSurroundingText" => {
            let (offset, chars) = message.read2().ok()?;
            Signal::DeleteSurrounding { offset, chars }
        }
        "RequireSurroundingText" => Signal::RequireSurrounding,
        _ => return None,
    })
}

/// A variant's value, else `arg` itself.
fn inner(arg: &dyn RefArg) -> &dyn RefArg {
    if arg.arg_type() == ArgType::Variant {
        arg.as_iter()
            .and_then(|mut values| values.next())
            .unwrap_or(arg)
    } else {
        arg
    }
}

/// An `IBusText`'s text and attributes: `(s a{sv} s v)`, its name
/// "IBusText", the attributes an `IBusAttrList` (`(s a{sv} av)`) of
/// `IBusAttribute`s (`(s a{sv} u u u u)`: type, value, start, end).
fn text_of(arg: &dyn RefArg) -> Option<(String, Vec<Attribute>)> {
    let mut fields = inner(arg).as_iter()?;
    if fields.next()?.as_str()? != "IBusText" {
        return None;
    }
    fields.next()?;
    let text = fields.next()?.as_str()?.to_owned();
    let attributes = fields.next().map(attributes_of).unwrap_or_default();
    Some((text, attributes))
}

fn attributes_of(arg: &dyn RefArg) -> Vec<Attribute> {
    let attribute = |arg: &dyn RefArg| {
        let mut fields = inner(arg).as_iter()?;
        if fields.next()?.as_str()? != "IBusAttribute" {
            return None;
        }
        fields.next()?;
        let mut number = || u32::try_from(fields.next()?.as_u64()?).ok();
        Some(Attribute {
            kind: number()?,
            value: number()?,
            start: number()?,
            end: number()?,
        })
    };
    let list = || {
        let mut fields = inner(arg).as_iter()?;
        if fields.next()?.as_str()? != "IBusAttrList" {
            return None;
        }
        fields.next()?;
        Some(fields.next()?.as_iter()?.filter_map(attribute).collect())
    };
    list().unwrap_or_default()
}

/// An `IBusText` (`text_of`'s form) to send.
fn ibus_text(text: &str, attributes: &[Attribute]) -> Variant<Box<dyn RefArg>> {
    let attribute = |a: &Attribute| -> Variant<Box<dyn RefArg>> {
        Variant(Box::new((
            "IBusAttribute".to_owned(),
            PropMap::new(),
            a.kind,
            a.value,
            a.start,
            a.end,
        )))
    };
    let list: Variant<Box<dyn RefArg>> = Variant(Box::new((
        "IBusAttrList".to_owned(),
        PropMap::new(),
        attributes.iter().map(attribute).collect::<Vec<_>>(),
    )));
    Variant(Box::new((
        "IBusText".to_owned(),
        PropMap::new(),
        text.to_owned(),
        list,
    )))
}

/// A preedit's clauses, as GTK's IBus module draws its attributes: a
/// background (or the hint of the selection) is the clause being
/// converted, the thick underline; an underline (or a whole, prefix,
/// suffix or prediction hint) a thin one. `None` where nothing is
/// converted: the composition's own underline.
pub(crate) fn clauses(
    text: &str,
    attributes: &[Attribute],
) -> Option<Vec<(Range<usize>, ClauseStyle)>> {
    const REVERSE: u32 = 1;
    const UNDERLINE: u32 = 2;
    let bits = |at: u32| {
        attributes
            .iter()
            .filter(|a| a.start <= at && at < a.end)
            .fold(0, |bits, a| match (a.kind, a.value) {
                (ATTR_BACKGROUND, _) | (ATTR_HINT, HINT_SELECTION) => bits | REVERSE,
                (ATTR_UNDERLINE, value) if value != UNDERLINE_NONE => bits | UNDERLINE,
                (ATTR_HINT, HINT_WHOLE | HINT_PREFIX | HINT_SUFFIX | HINT_PREDICTION) => {
                    bits | UNDERLINE
                }
                _ => bits,
            })
    };
    // Runs of characters marked alike, as byte ranges.
    let mut runs: Vec<(Range<usize>, u32)> = Vec::new();
    for (at, (byte, c)) in text.char_indices().enumerate() {
        let marks = bits(at as u32);
        let end = byte + c.len_utf8();
        match runs.last_mut() {
            Some((range, last)) if *last == marks => range.end = end,
            _ => runs.push((byte..end, marks)),
        }
    }
    crate::native_ime::clauses_of_feedback(text, runs)
}

/// A character index of `text` as a byte index (its end past the last).
pub(crate) fn byte_at(text: &str, chars: usize) -> usize {
    text.char_indices()
        .nth(chars)
        .map_or(text.len(), |(byte, _)| byte)
}

/// The text around `caret` and `anchor` (byte indices of `text`) IBus is
/// told, and their character indices in it: at most `SURROUNDING_CHARS`
/// characters before and after.
pub(crate) fn surrounding(text: &str, caret: usize, anchor: usize) -> (String, u32, u32) {
    let (low, high) = (caret.min(anchor), caret.max(anchor));
    let start = text[..low]
        .char_indices()
        .rev()
        .nth(SURROUNDING_CHARS - 1)
        .map_or(0, |(byte, _)| byte);
    let end = text[high..]
        .char_indices()
        .nth(SURROUNDING_CHARS)
        .map_or(text.len(), |(byte, _)| high + byte);
    let chars = |byte: usize| text[start..byte].chars().count() as u32;
    (text[start..end].to_owned(), chars(caret), chars(anchor))
}

/// GTK's input purpose and hints (`GtkInputPurpose`, `GtkInputHints`),
/// which IBus takes, for an editor's input mode, spelling and secrecy.
pub(crate) fn content_type(
    mode: zgx::text_edit::InputMode,
    spellchecked: bool,
    secret: bool,
) -> (u32, u32) {
    use zgx::text_edit::InputMode;
    const SPELLCHECK: u32 = 1 << 0;
    const NO_SPELLCHECK: u32 = 1 << 1;
    const INHIBIT_OSK: u32 = 1 << 7;
    let purpose = match mode {
        _ if secret => 8,
        InputMode::Text | InputMode::Search | InputMode::None => 0,
        InputMode::Numeric => 2,
        InputMode::Decimal => 3,
        InputMode::Tel => 4,
        InputMode::Url => 5,
        InputMode::Email => 6,
    };
    let hints = if spellchecked {
        SPELLCHECK
    } else {
        NO_SPELLCHECK
    } | if mode == InputMode::None {
        INHIBIT_OSK
    } else {
        0
    };
    (purpose, hints)
}

/// A key IBus sends back (`ForwardKeyEvent`), as winit would have made it.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Forwarded {
    pub logical: winit::keyboard::Key,
    pub physical: winit::keyboard::PhysicalKey,
    pub text: Option<String>,
    pub pressed: bool,
    pub modifiers: zgx::input::Modifiers,
}

/// `Signal::Forward`'s key: its keysym a character (Latin-1, or Unicode's
/// `0x1000000` range) or a key winit names; its modifiers and release from
/// `state`. `None` for a keysym neither.
pub(crate) fn forwarded(keysym: u32, keycode: u32, state: u32) -> Option<Forwarded> {
    use winit::keyboard::{Key, NamedKey};
    let character = match keysym {
        0x20..=0x7e | 0xa0..=0xff => char::from_u32(keysym),
        0x0100_0100..=0x0110_ffff => char::from_u32(keysym - 0x0100_0000),
        _ => None,
    };
    let logical = match character {
        Some(c) => Key::Character(c.to_string().into()),
        None => match winit::platform::x11::keysym_to_key(keysym) {
            key @ Key::Named(_) => key,
            _ => return None,
        },
    };
    let modifiers = zgx::input::Modifiers {
        shift: state & SHIFT_MASK != 0,
        control: state & CONTROL_MASK != 0,
        alt: state & (MOD1_MASK | META_MASK) != 0,
        meta: state & (MOD4_MASK | SUPER_MASK) != 0,
    };
    let text = match &logical {
        Key::Character(c) => Some(c.to_string()),
        Key::Named(NamedKey::Space) => Some(" ".into()),
        Key::Named(NamedKey::Enter) => Some("\r".into()),
        Key::Named(NamedKey::Tab) => Some("\t".into()),
        _ => None,
    };
    Some(Forwarded {
        physical: <winit::keyboard::PhysicalKey as winit::platform::scancode::PhysicalKeyExtScancode>::from_scancode(
            keycode,
        ),
        logical,
        text,
        pressed: state & RELEASE_MASK == 0,
        modifiers,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_input_method_is_chosen_as_gtk_chooses_it() {
        let with = |vars: &'static [(&'static str, &'static str)]| {
            wanted(move |name: &str| {
                vars.iter()
                    .find(|(key, _)| *key == name)
                    .map(|(_, value)| value.to_string())
            })
        };
        // Naming none: IBus, GTK's default.
        assert!(with(&[]));
        assert!(with(&[("XMODIFIERS", "@im=ibus")]));
        assert!(with(&[
            ("GTK_IM_MODULE", "ibus"),
            ("XMODIFIERS", "@im=fcitx")
        ]));
        // Another named: its XIM.
        assert!(!with(&[("XMODIFIERS", "@im=fcitx")]));
        assert!(!with(&[("GTK_IM_MODULE", "fcitx")]));
        assert!(!with(&[
            ("GTK_IM_MODULE", "xim"),
            ("XMODIFIERS", "@im=ibus")
        ]));
        // zgx's own word first; Wayland has its text input.
        assert!(!with(&[("ZGX_IME", "xim"), ("GTK_IM_MODULE", "ibus")]));
        assert!(with(&[("ZGX_IME", "ibus"), ("XMODIFIERS", "@im=fcitx")]));
        assert!(!with(&[("WAYLAND_DISPLAY", "wayland-1")]));
    }

    /// The content type is the context's `ContentType` property, set as
    /// GTK's IBus module sets it: IBus has no `SetContentType` method.
    #[test]
    fn the_content_type_is_set_as_a_property() {
        let (message, id) = message("/ctx", Request::ContentType(6, 1)).unwrap();
        assert_eq!(id, None);
        assert_eq!(
            &*message.interface().unwrap(),
            "org.freedesktop.DBus.Properties"
        );
        assert_eq!(&*message.member().unwrap(), "Set");
        let (interface, name, value): (String, String, Variant<(u32, u32)>) =
            message.read3().unwrap();
        assert_eq!(
            (interface.as_str(), name.as_str()),
            (CONTEXT, "ContentType")
        );
        assert_eq!(value.0, (6, 1));
    }

    #[test]
    fn the_address_file_is_found_as_ibus_writes_it() {
        assert_eq!(socket_name("m", None, Some(":0")), "m-unix-0");
        assert_eq!(socket_name("m", None, Some(":1.0")), "m-unix-1");
        assert_eq!(socket_name("m", None, Some("host:12.3")), "m-host-12");
        assert_eq!(
            socket_name("m", Some("wayland-0"), Some(":0")),
            "m-unix-wayland-0"
        );
        assert_eq!(
            address_file("# comment\nIBUS_ADDRESS=unix:path=/tmp/x,guid=1\nIBUS_DAEMON_PID=42\n"),
            (Some("unix:path=/tmp/x,guid=1".into()), Some(42))
        );
    }

    #[test]
    fn an_ibus_text_reads_back_with_its_attributes() {
        let attributes = [
            Attribute {
                kind: ATTR_BACKGROUND,
                value: 0x00c8c8f0,
                start: 0,
                end: 2,
            },
            Attribute {
                kind: ATTR_UNDERLINE,
                value: 1,
                start: 2,
                end: 5,
            },
        ];
        let message = Message::new_signal(
            "/org/freedesktop/IBus/InputContext_1",
            CONTEXT,
            "UpdatePreeditText",
        )
        .unwrap()
        .append3(ibus_text("你好abc", &attributes), 2u32, true);
        assert_eq!(
            signal(&message),
            Some(Signal::Preedit {
                text: "你好abc".into(),
                cursor: 2,
                attributes: attributes.to_vec(),
                visible: true,
                commit_mode: false,
            })
        );
        let with_mode = Message::new_signal("/p", CONTEXT, "UpdatePreeditTextWithMode")
            .unwrap()
            .append3(ibus_text("ka", &[]), 2u32, true)
            .append1(1u32);
        assert_eq!(
            signal(&with_mode),
            Some(Signal::Preedit {
                text: "ka".into(),
                cursor: 2,
                attributes: Vec::new(),
                visible: true,
                commit_mode: true,
            }),
            "IBus's commit mode"
        );
        let commit = Message::new_signal("/p", CONTEXT, "CommitText")
            .unwrap()
            .append1(ibus_text("你好", &[]));
        assert_eq!(signal(&commit), Some(Signal::Commit("你好".into())));
    }

    #[test]
    fn attributes_mark_clauses_as_gtk_draws_them() {
        let attribute = |kind, value, start, end| Attribute {
            kind,
            value,
            start,
            end,
        };
        // A background over 你好 (bytes 0..6), an underline after: converted,
        // then typed.
        assert_eq!(
            clauses(
                "你好abc",
                &[
                    attribute(ATTR_BACKGROUND, 0, 0, 2),
                    attribute(ATTR_UNDERLINE, 1, 2, 5)
                ]
            ),
            Some(vec![
                (0..6, ClauseStyle::Target),
                (6..9, ClauseStyle::Input)
            ])
        );
        // The selection hint is the converted clause too.
        assert_eq!(
            clauses(
                "abc",
                &[
                    attribute(ATTR_HINT, HINT_SELECTION, 1, 2),
                    attribute(ATTR_HINT, HINT_WHOLE, 0, 3)
                ]
            ),
            Some(vec![
                (0..1, ClauseStyle::Input),
                (1..2, ClauseStyle::Target),
                (2..3, ClauseStyle::Input)
            ])
        );
        // An underline alone: the composition's own.
        assert_eq!(clauses("abc", &[attribute(ATTR_UNDERLINE, 1, 0, 3)]), None);
        assert_eq!(clauses("abc", &[]), None);
    }

    #[test]
    fn the_surrounding_text_counts_characters_around_the_caret() {
        // "añb|c": the caret at byte 4, after b.
        assert_eq!(surrounding("añbc", 4, 4), ("añbc".into(), 3, 3));
        assert_eq!(surrounding("añbc", 4, 1), ("añbc".into(), 3, 1));
        let long = "x".repeat(3000);
        let (text, cursor, anchor) = surrounding(&long, 1500, 1500);
        assert_eq!((text.len(), cursor, anchor), (2048, 1024, 1024));
        assert_eq!(byte_at("añbc", 2), 3);
        assert_eq!(byte_at("añbc", 9), 5);
    }

    #[test]
    fn a_forwarded_key_has_its_modifiers_and_release() {
        use winit::keyboard::{Key, KeyCode, NamedKey, PhysicalKey};
        let a = forwarded(0x61, 30, 0).unwrap();
        assert_eq!(a.logical, Key::Character("a".into()));
        assert_eq!(a.physical, PhysicalKey::Code(KeyCode::KeyA));
        assert_eq!(a.text.as_deref(), Some("a"));
        assert!(a.pressed);
        assert_eq!(a.modifiers, zgx::input::Modifiers::default());
        // Shift+Control, released.
        let released = forwarded(0x41, 30, SHIFT_MASK | CONTROL_MASK | RELEASE_MASK).unwrap();
        assert_eq!(released.logical, Key::Character("A".into()));
        assert!(!released.pressed);
        assert!(released.modifiers.shift && released.modifiers.control);
        assert!(!released.modifiers.alt && !released.modifiers.meta);
        // Alt and Super.
        let held = forwarded(0x61, 30, MOD1_MASK | MOD4_MASK).unwrap();
        assert!(held.modifiers.alt && held.modifiers.meta);
        // Named keys, and a character past Latin-1.
        let backspace = forwarded(0xff08, 14, 0).unwrap();
        assert_eq!(backspace.logical, Key::Named(NamedKey::Backspace));
        assert_eq!(backspace.text, None);
        assert_eq!(
            forwarded(0xff0d, 28, 0).unwrap().logical,
            Key::Named(NamedKey::Enter)
        );
        assert_eq!(
            forwarded(0xff51, 105, 0).unwrap().logical,
            Key::Named(NamedKey::ArrowLeft)
        );
        assert_eq!(
            forwarded(0x0100_4f60, 0, 0).unwrap().text.as_deref(),
            Some("你")
        );
        // A keysym that is neither.
        assert_eq!(forwarded(0xfe50, 0, 0), None);
    }

    #[test]
    fn an_editor_tells_its_purpose_and_hints() {
        use zgx::text_edit::InputMode;
        assert_eq!(content_type(InputMode::Text, true, false), (0, 1));
        assert_eq!(content_type(InputMode::Email, false, false), (6, 2));
        assert_eq!(content_type(InputMode::Text, false, true), (8, 2));
        assert_eq!(content_type(InputMode::None, false, false), (0, 2 | 1 << 7));
    }
}
