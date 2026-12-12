//! Luau in the browser (wasm32, under zgx-dom): its C++ is built against
//! wasi-libc (`crates/zgx-dom/luau-env.sh`), whose system calls are answered
//! here, in the module (a browser has no WASI host): no environment, no
//! files, stdio writes dropped, the clock the browser's. And C++'s static
//! constructors (Luau's flags) run once, before the first VM: a library on
//! wasm32-unknown-unknown has no start function that would run them.
use crate::time::{Instant, SystemTime};
use std::sync::{Once, OnceLock};

unsafe extern "C" {
    fn __wasm_call_ctors();
}

/// Run C++'s static constructors, once.
pub(crate) fn start() {
    static STARTED: Once = Once::new();
    // SAFETY: called once, before any Luau code runs.
    STARTED.call_once(|| unsafe { __wasm_call_ctors() });
}

/// When the module started, for the monotonic clock.
fn origin() -> Instant {
    static ORIGIN: OnceLock<Instant> = OnceLock::new();
    *ORIGIN.get_or_init(Instant::now)
}

/// libc's `clock()`, for `os.clock`: microseconds (wasi-libc's
/// `CLOCKS_PER_SEC`) since the module started.
#[unsafe(no_mangle)]
extern "C" fn clock() -> i64 {
    origin().elapsed().as_micros() as i64
}

/// WASI's errors, as wasi-libc reads them.
const BADF: i32 = 8;
const SPIPE: i32 = 70;

#[unsafe(no_mangle)]
extern "C" fn __imported_wasi_snapshot_preview1_environ_get(_: i32, _: i32) -> i32 {
    0
}
/// No environment: no variables, no bytes.
///
/// # Safety
/// wasi-libc passes two writable `u32`s.
#[unsafe(no_mangle)]
unsafe extern "C" fn __imported_wasi_snapshot_preview1_environ_sizes_get(
    count: *mut u32,
    size: *mut u32,
) -> i32 {
    // SAFETY: as the caller promises.
    unsafe {
        *count = 0;
        *size = 0;
    }
    0
}
/// Nanoseconds: wall time for the realtime clock (0), else since start.
///
/// # Safety
/// wasi-libc passes a writable `u64`.
#[unsafe(no_mangle)]
unsafe extern "C" fn __imported_wasi_snapshot_preview1_clock_time_get(
    id: i32,
    _: i64,
    out: *mut u64,
) -> i32 {
    let nanos = if id == 0 {
        SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos() as u64)
    } else {
        origin().elapsed().as_nanos() as u64
    };
    // SAFETY: as the caller promises.
    unsafe { *out = nanos };
    0
}
#[unsafe(no_mangle)]
extern "C" fn __imported_wasi_snapshot_preview1_fd_close(_: i32) -> i32 {
    BADF
}
#[unsafe(no_mangle)]
extern "C" fn __imported_wasi_snapshot_preview1_fd_fdstat_get(_: i32, _: i32) -> i32 {
    BADF
}
#[unsafe(no_mangle)]
extern "C" fn __imported_wasi_snapshot_preview1_fd_seek(_: i32, _: i64, _: i32, _: i32) -> i32 {
    SPIPE
}
/// Writes to stdout and stderr, dropped (all of them written).
///
/// # Safety
/// wasi-libc passes `n` (pointer, length) pairs and a writable `u32`.
#[unsafe(no_mangle)]
unsafe extern "C" fn __imported_wasi_snapshot_preview1_fd_write(
    _: i32,
    iovs: *const [u32; 2],
    n: usize,
    written: *mut u32,
) -> i32 {
    // SAFETY: as the caller promises.
    unsafe {
        *written = (0..n).map(|i| (*iovs.add(i))[1]).sum();
    }
    0
}
#[unsafe(no_mangle)]
extern "C" fn __imported_wasi_snapshot_preview1_proc_exit(_: i32) -> ! {
    std::process::abort()
}

/// A page's app file as it changed: its bytes, or `None` if it's gone.
pub type PageFile = (String, Option<Vec<u8>>);

/// A file's last change: the change's number, and what it is now.
type Changed = (u64, Option<Vec<u8>>);

/// What changed of the page's app files (`page_files_changed`): how many
/// changes there have been, each file's last change (the change's number,
/// its root, what it is now), and the watches waiting for the next.
#[derive(Default)]
struct PageFiles {
    changes: u64,
    files: std::collections::BTreeMap<(String, String), Changed>,
    waiting: Vec<std::task::Waker>,
}
thread_local! {
    static PAGE_FILES: std::cell::RefCell<PageFiles> = std::cell::RefCell::default();
    /// Whether anything tells the page's changes (`follow_page_files`).
    static FOLLOWED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// The page's app files will be told as they change (zgx-dom says so,
/// once `zgx serve` serves the page): watching hosts of files in memory
/// follow them from now on, where they'd otherwise end at once, as a
/// bundle's do.
#[doc(hidden)]
pub fn follow_page_files() {
    FOLLOWED.set(true);
}

/// Whether the page's app files are told as they change.
pub(crate) fn page_followed() -> bool {
    FOLLOWED.get()
}

/// The page's app files changed (zgx-dom says so, as `zgx serve` tells
/// the page): `files` are those under `root` that did, each by its
/// `/`-separated path from there and its bytes (`None` if it's gone). Each
/// watching host (`ScriptHost::watch`) whose scripts are files in memory
/// at `root`, or in a folder under it, takes them over its own, as a
/// reload on the desktop takes what was saved.
#[doc(hidden)]
pub fn page_files_changed(root: &str, files: Vec<PageFile>) {
    let root = root.trim_end_matches('/');
    let waiting = PAGE_FILES.with(|page| {
        let mut page = page.borrow_mut();
        page.changes += 1;
        let at = page.changes;
        for (path, bytes) in files {
            page.files.insert((root.to_owned(), path), (at, bytes));
        }
        std::mem::take(&mut page.waiting)
    });
    for waker in waiting {
        waker.wake();
    }
}

/// How many times the page's app files have changed.
pub(crate) fn page_changes() -> u64 {
    PAGE_FILES.with(|page| page.borrow().changes)
}

/// The page's app files under `root` (a host's, which may be a folder
/// under the page's) that changed after the first `seen` changes, once
/// some have, each by its path from `root`; and how many changes there
/// have been.
pub(crate) async fn page_files_after(root: &str, seen: u64) -> (u64, Vec<PageFile>) {
    std::future::poll_fn(|cx| {
        PAGE_FILES.with(|page| {
            let mut page = page.borrow_mut();
            let changed: Vec<PageFile> = (page.files.iter())
                .filter(|(_, (at, _))| *at > seen)
                .filter_map(|((at, path), (_, bytes))| {
                    let full = format!("{at}/{path}");
                    let name = full.strip_prefix(root)?.strip_prefix('/')?;
                    Some((name.to_owned(), bytes.clone()))
                })
                .collect();
            if changed.is_empty() {
                page.waiting.push(cx.waker().clone());
                std::task::Poll::Pending
            } else {
                std::task::Poll::Ready((page.changes, changed))
            }
        })
    })
    .await
}
