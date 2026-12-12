//! `zgx serve`: a page's site served to a browser, and the app folder it
//! was built from followed as it's saved. Each change goes to the page as
//! a server-sent event at [`CHANGES`] (`{"root", "changed", "removed"}`,
//! paths from the app's folder), and the changed files come from
//! [`FILES`]. The page's app files then change, and so does what follows
//! them (a Luau app's `ScriptHost::watch`, Odin's script watches), as the
//! desktop's do. The system says when a file changes (`file_events`, as
//! for an app's own hot reload), so nothing polls. An HTML page is served
//! with `globalThis.zgxServe` set first, which tells the page it may
//! subscribe; served otherwise, it doesn't.
//!
//! Files of the app's folder go to the page as `bindings/odin/web/build.sh`
//! puts them in: those whose names start with `.` and Odin's sources
//! (`.odin`) stay out.
use crate::file_events::FileEvents;
use std::{
    collections::BTreeMap,
    future::Future,
    io::{self, BufRead, BufReader, Write},
    net::{SocketAddr, TcpListener, TcpStream},
    path::{Component, Path, PathBuf},
    sync::{Arc, Mutex, PoisonError, mpsc},
    task::{Context, Poll, Wake},
    thread,
    time::{Duration, Instant, SystemTime},
};

/// Where a page hears what changed: server-sent events, one a change.
pub const CHANGES: &str = "/__zgx/changes";
/// Where a page reads a file of the app's folder, by its path in it.
pub const FILES: &str = "/__zgx/files/";
/// What tells a page it is served by `zgx serve`, and where to ask:
/// first in each HTML page, while an app's folder is followed.
pub const MARK: &str = "<script>globalThis.zgxServe = { changes: \"/__zgx/changes\", files: \"/__zgx/files/\" };</script>\n";
/// An editor's save can be several writes: they're told once they stop.
const SETTLE: Duration = Duration::from_millis(50);

/// What to serve, and where.
pub struct Options {
    /// The site's folder: `bindings/odin/web/build.sh`'s `<out>`, say.
    pub site: PathBuf,
    /// The app's folder, followed: if `None`, the one the site's
    /// `files.js` was built from, if it says.
    pub app: Option<PathBuf>,
    /// Where to listen: this machine's alone unless told otherwise.
    pub address: SocketAddr,
}

/// A site being served, until the process ends.
pub struct Server {
    address: SocketAddr,
    app: Option<PathBuf>,
}
impl Server {
    /// Where it listens.
    pub fn address(&self) -> SocketAddr {
        self.address
    }
    /// The app's folder it follows, if any.
    pub fn app(&self) -> Option<&Path> {
        self.app.as_deref()
    }
}

/// What the threads share.
struct Shared {
    site: PathBuf,
    app: Option<PathBuf>,
    /// A sender to each page listening for changes.
    listeners: Mutex<Vec<mpsc::Sender<String>>>,
}

/// Serves `options.site` on a thread of its own, and follows the app's
/// folder on another; why not, if the site or the app's folder isn't
/// there, the address can't be listened on, or the system can't say when
/// a file changes.
pub fn start(options: Options) -> io::Result<Server> {
    let site = options.site.canonicalize().map_err(|error| {
        io::Error::new(error.kind(), format!("{}: {error}", options.site.display()))
    })?;
    if !site.is_dir() {
        return Err(io::Error::other(format!(
            "{} isn't a folder",
            site.display()
        )));
    }
    let app = match options.app {
        Some(app) => Some(app.canonicalize().map_err(|error| {
            io::Error::new(error.kind(), format!("{}: {error}", app.display()))
        })?),
        None => built_from(&site),
    };
    let listener = TcpListener::bind(options.address)?;
    let address = listener.local_addr()?;
    let shared = Arc::new(Shared {
        site,
        app: app.clone(),
        listeners: Mutex::default(),
    });
    if let Some(app) = &app {
        follow(app.clone(), shared.clone())?;
    }
    thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let shared = shared.clone();
            thread::spawn(move || drop(answer(&shared, stream)));
        }
    });
    Ok(Server { address, app })
}

/// The app's folder a site's `files.js` says it was built from
/// (`export const root = "…";`), if it's there.
fn built_from(site: &Path) -> Option<PathBuf> {
    let files = std::fs::read_to_string(site.join("files.js")).ok()?;
    let root = files
        .lines()
        .find_map(|line| line.strip_prefix("export const root = \""))?
        .strip_suffix("\";")?;
    Path::new(root).canonicalize().ok().filter(|p| p.is_dir())
}

/// Answers one request on `stream`.
fn answer(shared: &Shared, stream: TcpStream) -> io::Result<()> {
    let mut reader = BufReader::new(stream.try_clone()?);
    let mut line = String::new();
    reader.read_line(&mut line)?;
    let mut words = line.split_whitespace();
    let (method, target) = (words.next().unwrap_or(""), words.next().unwrap_or(""));
    // The headers, which nothing here reads.
    let mut header = String::new();
    while reader.read_line(&mut header)? > 2 {
        header.clear();
    }
    let mut out = stream;
    let head = method == "HEAD";
    if method != "GET" && !head {
        return respond(&mut out, 405, "text/plain", b"GET only", head);
    }
    let Some(path) = decoded(target.split(['?', '#']).next().unwrap_or("/")) else {
        return respond(&mut out, 400, "text/plain", b"not a path", head);
    };
    let missing = |out: &mut TcpStream| respond(out, 404, "text/plain", b"not here", head);
    if path == CHANGES {
        return match &shared.app {
            Some(app) => changes(shared, app, out),
            None => missing(&mut out),
        };
    }
    if let Some(name) = path.strip_prefix(FILES) {
        let file = shared
            .app
            .as_deref()
            .and_then(|app| under(app, name).and_then(|file| inside(app, &file)))
            .filter(|file| goes_to_page(file) && file.is_file());
        return match file.map(std::fs::read) {
            Some(Ok(bytes)) => respond(&mut out, 200, type_of(&path), &bytes, head),
            _ => missing(&mut out),
        };
    }
    let Some(mut file) = under(&shared.site, &path) else {
        return missing(&mut out);
    };
    if file.is_dir() {
        file.push("index.html");
    }
    let Some(file) = inside(&shared.site, &file) else {
        return missing(&mut out);
    };
    match std::fs::read(&file) {
        Ok(bytes) => {
            let kind = type_of(&file.to_string_lossy());
            let bytes = if kind.starts_with("text/html") && shared.app.is_some() {
                marked(&bytes)
            } else {
                bytes
            };
            respond(&mut out, 200, kind, &bytes, head)
        }
        Err(_) => missing(&mut out),
    }
}

/// `body`, as a whole response, the connection closed after it.
fn respond(
    out: &mut TcpStream,
    status: u16,
    kind: &str,
    body: &[u8],
    head: bool,
) -> io::Result<()> {
    let reason = match status {
        200 => "OK",
        400 => "Bad Request",
        404 => "Not Found",
        _ => "Method Not Allowed",
    };
    write!(
        out,
        "HTTP/1.1 {status} {reason}\r\nContent-Type: {kind}\r\nContent-Length: {}\r\n\
         Cache-Control: no-store\r\nConnection: close\r\n\r\n",
        body.len()
    )?;
    if !head {
        out.write_all(body)?;
    }
    out.flush()
}

/// Each change to `app` to the page on `out`, until it goes.
fn changes(shared: &Shared, app: &Path, mut out: TcpStream) -> io::Result<()> {
    let (tell, heard) = mpsc::channel();
    shared
        .listeners
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .push(tell);
    write!(
        out,
        "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nCache-Control: no-store\r\n\
         Connection: keep-alive\r\n\r\n: following {}\n\n",
        shown(app)
    )?;
    out.flush()?;
    for message in heard {
        write!(out, "data: {message}\n\n")?;
        out.flush()?;
    }
    Ok(())
}

/// `html` with [`MARK`] first: after its doctype, if it has one.
fn marked(html: &[u8]) -> Vec<u8> {
    let doctype = html.len() >= 9 && html[..9].eq_ignore_ascii_case(b"<!doctype");
    let at = if doctype {
        html.iter().position(|&b| b == b'>').map_or(0, |at| at + 1)
    } else {
        0
    };
    let mut out = Vec::with_capacity(html.len() + MARK.len() + 1);
    out.extend_from_slice(&html[..at]);
    if at > 0 {
        out.push(b'\n');
    }
    out.extend_from_slice(MARK.as_bytes());
    out.extend_from_slice(&html[at..]);
    out
}

/// `path` (`/`-separated, from a request) under `root`; `None` if it would
/// leave it.
fn under(root: &Path, path: &str) -> Option<PathBuf> {
    let path = Path::new(path.trim_start_matches('/'));
    path.components()
        .all(|c| matches!(c, Component::Normal(_)))
        .then(|| root.join(path))
}

/// `file` as it really is, links followed, if that's still under `root`
/// (itself as it really is): a link out of the folders served isn't
/// followed out of them.
fn inside(root: &Path, file: &Path) -> Option<PathBuf> {
    file.canonicalize()
        .ok()
        .filter(|real| real.starts_with(root))
}

/// Why to warn, if `address` is reached from beyond this machine.
pub fn exposed(address: SocketAddr) -> Option<String> {
    (!address.ip().is_loopback()).then(|| {
        format!(
            "zgx serve: listening on {address}, beyond this machine: the site and the app's files \
             are readable from the network"
        )
    })
}

/// A request's path with its `%XX`s decoded; `None` if it isn't UTF-8.
fn decoded(path: &str) -> Option<String> {
    let bytes = path.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        let hex = bytes
            .get(i + 1..i + 3)
            .and_then(|h| std::str::from_utf8(h).ok())
            .and_then(|h| u8::from_str_radix(h, 16).ok());
        match (bytes[i], hex) {
            (b'%', Some(byte)) => {
                out.push(byte);
                i += 3;
            }
            (byte, _) => {
                out.push(byte);
                i += 1;
            }
        }
    }
    String::from_utf8(out).ok()
}

/// A file's type, by its name.
fn type_of(name: &str) -> &'static str {
    let ext = name.rsplit_once('.').map_or("", |(_, ext)| ext);
    match ext.to_ascii_lowercase().as_str() {
        "html" | "htm" => "text/html; charset=utf-8",
        "js" | "mjs" => "text/javascript; charset=utf-8",
        "wasm" => "application/wasm",
        "css" => "text/css; charset=utf-8",
        "json" => "application/json",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "svg" => "image/svg+xml",
        "wav" => "audio/wav",
        "webm" => "video/webm",
        "mp4" => "video/mp4",
        "txt" | "luau" | "lua" | "md" => "text/plain; charset=utf-8",
        _ => "application/octet-stream",
    }
}

/// Whether a file of the app's folder goes to the page: not one whose name
/// starts with `.`, nor an Odin source.
fn goes_to_page(path: &Path) -> bool {
    let name = path
        .file_name()
        .map_or_else(Default::default, |n| n.to_string_lossy());
    !name.starts_with('.') && !name.ends_with(".odin")
}

/// A path as the page is told it: no `\\?\` before it (Windows').
fn shown(path: &Path) -> String {
    let path = path.to_string_lossy();
    path.strip_prefix(r"\\?\").unwrap_or(&path).to_owned()
}

/// A file as last seen: its length and when it was written.
type Seen = BTreeMap<String, (u64, Option<SystemTime>)>;

/// Each file of `app` that goes to the page, by its `/`-separated path in
/// it, and each folder (`app` too) that may hold one.
fn walk(app: &Path) -> (Seen, Vec<PathBuf>) {
    let (mut seen, mut dirs) = (Seen::new(), vec![app.to_owned()]);
    let mut next = 0;
    while let Some(dir) = dirs.get(next).cloned() {
        next += 1;
        for entry in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
            let path = entry.path();
            let Ok(meta) = std::fs::metadata(&path) else {
                continue;
            };
            // Nor a link out of the folder (or back up into it).
            if !goes_to_page(&path) || inside(app, &path).is_none_or(|real| real != path) {
                continue;
            }
            if meta.is_dir() {
                dirs.push(path);
            } else if let Ok(name) = path.strip_prefix(app) {
                let name = name.components().map(|c| c.as_os_str().to_string_lossy());
                let name = name.collect::<Vec<_>>().join("/");
                seen.insert(name, (meta.len(), meta.modified().ok()));
            }
        }
    }
    (seen, dirs)
}

/// Follows `app` on a thread of its own, telling each listener what
/// changed.
fn follow(app: PathBuf, shared: Arc<Shared>) -> io::Result<()> {
    let root = shown(&app);
    // Made on its thread, which it stays on: whether it could be, back.
    let (made, could) = mpsc::sync_channel(1);
    thread::spawn(move || {
        let Some(mut events) = FileEvents::new() else {
            let _ = made.send(false);
            return;
        };
        let mut seen: Option<Seen> = None;
        loop {
            // Watched, then looked at: a change after that is heard, and one
            // before it is seen.
            let (listed, dirs) = walk(&app);
            let files = listed.keys().map(|name| app.join(name)).collect();
            events.watch(files, dirs, true);
            let now = walk(&app).0;
            match &seen {
                Some(seen) => tell(&shared, &root, seen, &now),
                None => drop(made.send(true)),
            }
            seen = Some(now);
            if block_on(events.changed(), None) != Some(true) {
                return;
            }
            // Once the writes stop.
            loop {
                match block_on(events.changed(), Some(SETTLE)) {
                    Some(true) => {}
                    Some(false) => return,
                    None => break,
                }
            }
        }
    });
    match could.recv() {
        Ok(true) => Ok(()),
        _ => Err(io::Error::other(
            "the system doesn't say when files change here",
        )),
    }
}

/// What changed from `seen` to `now`, told to each listener, if anything did.
fn tell(shared: &Shared, root: &str, seen: &Seen, now: &Seen) {
    let changed: Vec<&String> = (now.iter())
        .filter(|(name, at)| seen.get(*name) != Some(at))
        .map(|(name, _)| name)
        .collect();
    let removed: Vec<&String> = seen
        .keys()
        .filter(|name| !now.contains_key(*name))
        .collect();
    if changed.is_empty() && removed.is_empty() {
        return;
    }
    let message = serde_json::json!({ "root": root, "changed": changed, "removed": removed });
    let message = message.to_string();
    eprintln!("zgx serve: {message}");
    let mut listeners = shared
        .listeners
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    listeners.retain(|tell| tell.send(message.clone()).is_ok());
}

/// `future`'s output, this thread waiting for it: `None` if `timeout` goes
/// by first.
fn block_on<F: Future>(future: F, timeout: Option<Duration>) -> Option<F::Output> {
    struct Unpark(thread::Thread);
    impl Wake for Unpark {
        fn wake(self: Arc<Self>) {
            self.0.unpark();
        }
    }
    let waker = Arc::new(Unpark(thread::current())).into();
    let mut cx = Context::from_waker(&waker);
    let mut future = std::pin::pin!(future);
    let end = timeout.map(|timeout| Instant::now() + timeout);
    loop {
        if let Poll::Ready(output) = future.as_mut().poll(&mut cx) {
            return Some(output);
        }
        match end {
            None => thread::park(),
            Some(end) => {
                let now = Instant::now();
                if now >= end {
                    return None;
                }
                thread::park_timeout(end - now);
            }
        }
    }
}
