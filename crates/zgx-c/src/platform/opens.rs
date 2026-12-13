//! What the system asks the app to open (`ui.on_open`): files and URLs
//! handed to it (a file opened with the app, a link to it, a second
//! launch's), heard by every handler the app adds. What comes before the
//! first is added waits for it, as the launch's files do in zgx-run.
use super::RawStr;
use std::{cell::RefCell, ffi::c_void};

/// An open's handler: the files' paths and the other URLs, lent for the
/// call.
pub type OpenFn = unsafe extern "C" fn(
    data: *mut c_void,
    user: *mut c_void,
    files: *const RawStr,
    file_count: usize,
    urls: *const RawStr,
    url_count: usize,
);

#[derive(Default)]
struct Opens {
    next: u64,
    handlers: Vec<(u64, OpenFn, *mut c_void, *mut c_void)>,
    waiting: Vec<(Vec<String>, Vec<String>)>,
}
thread_local! {
    static OPENS: RefCell<Opens> = RefCell::default();
}

/// A `file://` URL's path, percent-decoded (`file:///C:/a.txt` on Windows
/// without its first slash); none for other URLs.
fn file_path(url: &str) -> Option<String> {
    let rest = url.strip_prefix("file://")?;
    let rest = rest.strip_prefix("localhost").unwrap_or(rest);
    let mut bytes = Vec::with_capacity(rest.len());
    let mut input = rest.bytes();
    while let Some(b) = input.next() {
        if b == b'%' {
            let hex = |c: u8| (c as char).to_digit(16);
            let (a, b) = (hex(input.next()?)?, hex(input.next()?)?);
            bytes.push((a * 16 + b) as u8);
        } else {
            bytes.push(b);
        }
    }
    let path = String::from_utf8(bytes).ok()?;
    Some(match path.as_bytes() {
        [b'/', drive, b':', ..] if cfg!(windows) && drive.is_ascii_alphabetic() => {
            path[1..].to_owned()
        }
        _ => path,
    })
}

/// `urls` to every handler, file URLs (and plain paths of files) as
/// paths; kept for the first handler while there is none.
pub(crate) fn opened(urls: &[String]) {
    let (mut files, mut others) = (Vec::new(), Vec::new());
    for url in urls {
        match file_path(url) {
            Some(path) => files.push(path),
            None if !url.contains("://") && std::path::Path::new(url).is_file() => {
                files.push(url.clone())
            }
            None => others.push(url.clone()),
        }
    }
    if files.is_empty() && others.is_empty() {
        return;
    }
    let handlers = OPENS.with(|o| {
        let mut o = o.borrow_mut();
        if o.handlers.is_empty() {
            o.waiting.push((files.clone(), others.clone()));
        }
        o.handlers.clone()
    });
    tell(&handlers, &files, &others);
}

fn tell(handlers: &[(u64, OpenFn, *mut c_void, *mut c_void)], files: &[String], urls: &[String]) {
    let lent = |list: &[String]| -> Vec<RawStr> {
        list.iter()
            .map(|s| RawStr {
                at: s.as_ptr(),
                len: s.len(),
            })
            .collect()
    };
    let (files, urls) = (lent(files), lent(urls));
    for &(_, f, data, user) in handlers {
        // SAFETY: the handler's adder's: live until it is let go.
        unsafe {
            f(
                data,
                user,
                files.as_ptr(),
                files.len(),
                urls.as_ptr(),
                urls.len(),
            )
        };
    }
}

/// Adds a handler of what the system asks the app to open (several may
/// listen: a router's beside the app's own); what waited for the first is
/// told to it now. Its id, for `zgx_on_open_release`.
///
/// # Safety
/// `f` may be called with `data` and `user` until it is let go.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_on_open(f: OpenFn, data: *mut c_void, user: *mut c_void) -> u64 {
    let (id, waiting) = OPENS.with(|o| {
        let mut o = o.borrow_mut();
        o.next += 1;
        let id = o.next;
        o.handlers.push((id, f, data, user));
        (id, std::mem::take(&mut o.waiting))
    });
    for (files, urls) in waiting {
        tell(&[(id, f, data, user)], &files, &urls);
    }
    id
}

/// Lets go of a handler `zgx_on_open` added; false if there is none by
/// that id.
#[unsafe(no_mangle)]
pub extern "C" fn zgx_on_open_release(id: u64) -> bool {
    OPENS.with(|o| {
        let mut o = o.borrow_mut();
        let before = o.handlers.len();
        o.handlers.retain(|h| h.0 != id);
        o.handlers.len() != before
    })
}

/// Hands the app's handlers `count` URLs (`file://` ones, or paths of
/// files, as files), as the system does: an app forwarding the files its
/// command line names, as zgx-run does a script's. Kept for the first
/// handler while there is none.
///
/// # Safety
/// `urls` is `count` texts, live for the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_open_urls(urls: *const RawStr, count: usize) {
    let list: Vec<String> = (0..count)
        // SAFETY: the caller's.
        .map(|i| unsafe { *urls.add(i) })
        .map(|s| {
            if s.len == 0 {
                String::new()
            } else {
                // SAFETY: the caller's.
                String::from_utf8_lossy(unsafe { std::slice::from_raw_parts(s.at, s.len) })
                    .into_owned()
            }
        })
        .collect();
    opened(&list);
}
