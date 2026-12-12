//! HTTP requests (Luau's `ui.fetch`): zgx-run's transport, built here as
//! this crate's own (feature `fetch`, on by default), over HTTP and HTTPS
//! with rustls and Mozilla's roots, each request on a thread of its own so
//! the window never waits for the network. The body is told as it arrives
//! (in whole characters, and as server-sent events) or kept whole for the
//! answer, which is told once on the interface's thread; a cancelled
//! request closes its connection at once. In a browser the page's `fetch`
//! makes it, as it does Luau's there (zgx-dom's), under the page's origin
//! rules.
use super::RawStr;
use crate::{Runtime, bytes, text};
use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    ffi::c_void,
    future::Future,
    pin::Pin,
    rc::Rc,
    task::{Poll, Waker},
};
use zgx_script::{
    Body, Part, Request, Response, TextStream, Upload, native::areas::reactive::spawn, with_upload,
};

#[cfg(not(target_arch = "wasm32"))]
#[path = "../../../zgx-run/src/fetch.rs"]
mod transport;
#[cfg(target_arch = "wasm32")]
mod transport {
    pub(super) use zgx_dom::__fetch as start;
}

/// A request: its URL; its method (empty: GET); its headers, `header_count`
/// pairs of name and value in order; its body, if `has_body`, or a file
/// sent as the body (its path; empty for none), or `part_count` fields of
/// a form sent as `multipart/form-data`, the files read off the window's
/// thread. Each lent for the call.
#[repr(C)]
pub struct RawRequest {
    pub url: RawStr,
    pub method: RawStr,
    pub headers: *const RawStr,
    pub header_count: usize,
    pub body: RawStr,
    pub has_body: bool,
    pub file: RawStr,
    pub parts: *const RawFormPart,
    pub part_count: usize,
}

/// A field of a multipart form: its name, and its text, or the path of a
/// file sent (`is_file`), its type the file's.
#[repr(C)]
pub struct RawFormPart {
    pub name: RawStr,
    pub value: RawStr,
    pub is_file: bool,
}

/// An answer, lent for the call: its status (0: none came, `error` saying
/// why), its headers (`header_count` pairs, names in lower case), its body
/// (empty when it was told as it arrived) and the error, if any.
#[repr(C)]
pub struct RawResponse {
    pub status: u16,
    pub headers: *const RawStr,
    pub header_count: usize,
    pub body: RawStr,
    pub error: RawStr,
}

/// A server-sent event, lent for the call: its name (`message` unless
/// named), its `data` lines joined by line breaks, and its id if `has_id`.
#[repr(C)]
pub struct RawServerEvent {
    pub event: RawStr,
    pub data: RawStr,
    pub id: RawStr,
    pub has_id: bool,
}

/// The answer, told once (a cancelled request's too, its error
/// `cancelled`).
pub type FetchedFn =
    unsafe extern "C" fn(data: *mut c_void, user: *mut c_void, response: *const RawResponse);
/// The body's text as it arrives, in whole characters.
pub type ChunkFn = unsafe extern "C" fn(data: *mut c_void, user: *mut c_void, text: RawStr);
/// Each server-sent event as it ends.
pub type ServerEventFn =
    unsafe extern "C" fn(data: *mut c_void, user: *mut c_void, event: *const RawServerEvent);
/// How much of the request's body has gone out: `sent` of `total` bytes.
pub type ProgressFn =
    unsafe extern "C" fn(data: *mut c_void, user: *mut c_void, sent: u64, total: u64);

/// What hears a request, each with `data` and `user`: `done` the answer;
/// `chunk` and `event` (either makes the body told as it arrives rather
/// than kept for `done`); `progress` the request's body going out.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct RawFetchCalls {
    pub done: Option<FetchedFn>,
    pub chunk: Option<ChunkFn>,
    pub event: Option<ServerEventFn>,
    pub progress: Option<ProgressFn>,
    pub data: *mut c_void,
    pub user: *mut c_void,
}

fn raw(s: &str) -> RawStr {
    RawStr {
        at: s.as_ptr(),
        len: s.len(),
    }
}

/// A request still going: cancelled, its task stops at once.
#[derive(Default)]
struct Going {
    cancelled: Cell<bool>,
    waker: RefCell<Option<Waker>>,
    body: RefCell<Option<Body>>,
}

thread_local! {
    static GOING: RefCell<HashMap<u64, Rc<Going>>> = RefCell::default();
    static LAST: Cell<u64> = const { Cell::new(0) };
}

/// The text a stream ends, to `chunk` and as events to `event`, in one
/// batch.
fn tell(runtime: &Runtime, calls: RawFetchCalls, stream: &RefCell<TextStream>, text: &str) {
    if text.is_empty() {
        return;
    }
    let events = match calls.event {
        Some(_) => stream.borrow_mut().events(text),
        None => Vec::new(),
    };
    runtime.batch(|| {
        if let Some(f) = calls.chunk {
            // SAFETY: zgx_fetch's caller's.
            unsafe { f(calls.data, calls.user, raw(text)) };
        }
        if let Some(f) = calls.event {
            for e in &events {
                let e = RawServerEvent {
                    event: raw(&e.event),
                    data: raw(&e.data),
                    id: raw(e.id.as_deref().unwrap_or("")),
                    has_id: e.id.is_some(),
                };
                // SAFETY: zgx_fetch's caller's.
                unsafe { f(calls.data, calls.user, &e) };
            }
        }
    });
}

/// The request `request` describes, as zgx's transport takes it, and the
/// file or form its body is read from.
///
/// # Safety
/// As [`zgx_fetch`]'s.
unsafe fn request_of(r: &RawRequest) -> Result<(Request, Option<Upload>), String> {
    // SAFETY: the caller's, as each below.
    let url = unsafe { text(r.url.at, r.url.len) }.ok_or("the URL isn't UTF-8")?;
    let method = match unsafe { text(r.method.at, r.method.len) } {
        Some("") => "GET",
        Some(method) => method,
        None => return Err("the method isn't UTF-8".into()),
    };
    let mut headers = Vec::with_capacity(r.header_count);
    if r.header_count > 0 {
        let pairs = unsafe { std::slice::from_raw_parts(r.headers, r.header_count * 2) };
        for [name, value] in pairs.as_chunks::<2>().0 {
            let name = unsafe { text(name.at, name.len) };
            let value = unsafe { text(value.at, value.len) };
            let (Some(name), Some(value)) = (name, value) else {
                return Err("a header isn't UTF-8".into());
            };
            headers.push((name.to_owned(), value.to_owned()));
        }
    }
    let upload = match (r.file.len, r.part_count) {
        (0, 0) => None,
        (_, 0) => Some(Upload::File(
            unsafe { text(r.file.at, r.file.len) }
                .ok_or("the file's path isn't UTF-8")?
                .into(),
        )),
        (0, n) => {
            let raw = unsafe { std::slice::from_raw_parts(r.parts, n) };
            let mut parts = Vec::with_capacity(n);
            for part in raw {
                let name = unsafe { text(part.name.at, part.name.len) };
                let value = unsafe { text(part.value.at, part.value.len) };
                let (Some(name), Some(value)) = (name, value) else {
                    return Err("a form's field isn't UTF-8".into());
                };
                let value = match part.is_file {
                    true => Part::File(value.into()),
                    false => Part::Text(value.to_owned()),
                };
                parts.push((name.to_owned(), value));
            }
            Some(Upload::Multipart(parts))
        }
        _ => return Err("a body is one of `body`, `file` and `multipart`".into()),
    };
    if upload.is_some() && r.has_body {
        return Err("a body is one of `body`, `file` and `multipart`".into());
    }
    let request = Request {
        url: url.to_owned(),
        method: method.to_ascii_uppercase(),
        headers,
        body: r
            .has_body
            .then(|| unsafe { bytes(r.body.at, r.body.len) }.to_vec()),
    };
    Ok((request, upload))
}

/// Makes a request on the interface's tasks (once it shows), the window
/// waking only as its answer arrives; its id, for [`zgx_fetch_cancel`].
/// `calls`' `done` is told the answer once, as are the others as it
/// goes, each on this thread.
///
/// # Safety
/// `runtime` is live; `request`'s texts are as long as they say, live for
/// the call; `calls`' functions may be called with its words until `done`
/// is.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_fetch(
    runtime: *const Runtime,
    request: *const RawRequest,
    calls: *const RawFetchCalls,
) -> u64 {
    // SAFETY: the caller's.
    let (runtime, calls) = unsafe { ((*runtime).clone(), *calls) };
    // SAFETY: the caller's.
    let request = unsafe { request_of(&*request) };
    let stream: Rc<RefCell<TextStream>> = Rc::default();
    let streamed = calls.chunk.is_some() || calls.event.is_some();
    let sink = streamed.then(|| {
        let (runtime, stream) = (runtime.clone(), stream.clone());
        Box::new(move |bytes: &[u8]| {
            let text = stream.borrow_mut().text(bytes);
            tell(&runtime, calls, &stream, &text);
        }) as Box<dyn FnMut(&[u8])>
    });
    let progress = calls.progress.map(|f| {
        // SAFETY: the caller's.
        Box::new(move |sent, total| unsafe { f(calls.data, calls.user, sent, total) })
            as Box<dyn FnMut(u64, u64)>
    });
    let body = Body::streaming(sink, progress);
    let id = LAST.with(|last| {
        last.set(last.get() + 1);
        last.get()
    });
    let going = Rc::new(Going {
        body: RefCell::new(Some(body.clone())),
        ..Going::default()
    });
    GOING.with(|g| g.borrow_mut().insert(id, going.clone()));
    spawn(async move {
        let result = match request {
            Ok((request, upload)) => {
                // A file's or a form's body read first, cancelled as the
                // request is.
                let total = Cell::new(0);
                let fetching = async {
                    let request = match upload {
                        Some(upload) => with_upload(request, upload).await?,
                        None => request,
                    };
                    total.set(request.body.as_ref().map_or(0, |b| b.len() as u64));
                    transport::start(request, body.clone()).await
                };
                let result = until_cancelled(&going, fetching).await;
                let total = total.get();
                if result.is_ok() {
                    if streamed {
                        let rest = stream.borrow_mut().end();
                        tell(&runtime, calls, &stream, &rest);
                    }
                    if !body.told() {
                        body.sent(total, total);
                    }
                }
                result
            }
            Err(error) => Err(error),
        };
        GOING.with(|g| g.borrow_mut().remove(&id));
        going.body.borrow_mut().take();
        let Some(done) = calls.done else { return };
        let (response, error) = match result {
            Ok(Response {
                status,
                headers,
                body: rest,
            }) => (
                Response {
                    status,
                    headers: headers
                        .into_iter()
                        .map(|(name, value)| (name.to_ascii_lowercase(), value))
                        .collect(),
                    body: body.take_whole(rest),
                },
                String::new(),
            ),
            Err(error) => (Response::default(), error),
        };
        let headers: Vec<RawStr> = response
            .headers
            .iter()
            .flat_map(|(name, value)| [raw(name), raw(value)])
            .collect();
        let answer = RawResponse {
            status: response.status,
            headers: headers.as_ptr(),
            header_count: response.headers.len(),
            body: RawStr {
                at: response.body.as_ptr(),
                len: response.body.len(),
            },
            error: raw(&error),
        };
        // SAFETY: the caller's.
        runtime.batch(|| unsafe { done(calls.data, calls.user, &answer) });
    });
    id
}

/// `fetch`'s answer, or `cancelled` as soon as [`zgx_fetch_cancel`] is
/// called: the transport's future dropped, its connection closed.
async fn until_cancelled(
    going: &Going,
    fetch: impl Future<Output = Result<Response, String>>,
) -> Result<Response, String> {
    let mut fetch = Some(Box::pin(fetch));
    std::future::poll_fn(move |cx| {
        if going.cancelled.get() {
            fetch = None;
            return Poll::Ready(Err("cancelled".to_owned()));
        }
        *going.waker.borrow_mut() = Some(cx.waker().clone());
        match fetch.as_mut().map(|f| Pin::as_mut(f).poll(cx)) {
            Some(Poll::Ready(result)) => {
                fetch = None;
                Poll::Ready(result)
            }
            _ => Poll::Pending,
        }
    })
    .await
}

/// Stops request `id`, if it is still going: its connection closes, and
/// its `done` is told `cancelled` (nothing else after).
#[unsafe(no_mangle)]
pub extern "C" fn zgx_fetch_cancel(id: u64) {
    let Some(going) = GOING.with(|g| g.borrow().get(&id).cloned()) else {
        return;
    };
    going.cancelled.set(true);
    if let Some(body) = going.body.borrow().as_ref() {
        body.cancel();
    }
    if let Some(waker) = going.waker.borrow_mut().take() {
        waker.wake();
    }
}
