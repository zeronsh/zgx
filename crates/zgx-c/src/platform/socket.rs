//! WebSockets (Luau's `ui.socket`): zgx-script's socket (its status, its
//! waits before opening again, what is sent queued while it isn't open)
//! over zgx-run's transport, built here as this crate's own (feature
//! `socket`, on by default): `ws://` and `wss://`, each connection on a
//! thread of its own that sleeps until the network or the app has
//! something for it, its handlers called on the interface's thread.
use super::RawStr;
use crate::{Runtime, bytes, compose::FreeFn};
use std::{cell::RefCell, ffi::c_void, future::Future, pin::Pin, rc::Rc};
use zgx::reactive::Signal;
use zgx_script::{
    Message, OpenSocket, Socket, SocketHandlers, SocketOptions, SocketRequest, Transport,
    native::areas::reactive::spawn,
};

#[path = "../../../zgx-run/src/socket.rs"]
#[allow(dead_code)]
mod transport;

/// How a socket connects (`zgx_socket_open`): its URL; the subprotocols it
/// asks for (`protocol_count` names); whether it opens again after it ends
/// or fails (`reconnect`), waiting `min` ms after the first failure,
/// `factor` times longer each attempt after, at most `max`, give or take
/// `jitter` of it, for at most `attempts`; and the bytes it queues at most
/// (`max_buffered`, 0 or less: 16 MB). Each lent for the call. With
/// `url_of`, the URL is what it writes to `out` (lent until it returns),
/// called with the socket's `data` and `user` and followed: a state it
/// reads changing opens the socket again at once; `url` is then unread.
#[repr(C)]
pub struct RawSocketOptions {
    pub url: RawStr,
    pub protocols: *const RawStr,
    pub protocol_count: usize,
    pub reconnect: bool,
    pub min: f64,
    pub max: f64,
    pub factor: f64,
    pub jitter: f64,
    pub attempts: f64,
    pub max_buffered: f64,
    pub url_of: Option<UrlFn>,
}

/// A socket's URL, written to `out` (`RawSocketOptions::url_of`).
pub type UrlFn = unsafe extern "C" fn(data: *mut c_void, user: *mut c_void, out: *mut RawStr);

/// What a socket's handler hears: `kind` 0 it opened, 1 a text message, 2
/// a binary message, 3 it ended (`bytes` why if it failed, else empty);
/// `bytes` lent for the call.
pub type SocketFn = unsafe extern "C" fn(
    data: *mut c_void,
    user: *mut c_void,
    kind: u32,
    at: *const u8,
    len: usize,
);

/// An app's socket: zgx-script's, and its states' handles lent out.
pub struct RawSocket {
    socket: OpenSocket,
    /// `status`, `attempt`, `retry_in` and `buffered`, as handles.
    states: [*const c_void; 4],
}

/// The app's handler, and its data let go of as the socket is.
struct Called {
    f: SocketFn,
    data: *mut c_void,
    user: *mut c_void,
    free: Option<FreeFn>,
}
impl Called {
    fn tell(&self, kind: u32, at: &[u8]) {
        // SAFETY: the app's handler, live until the socket is released.
        unsafe { (self.f)(self.data, self.user, kind, at.as_ptr(), at.len()) };
    }
}
impl Drop for Called {
    fn drop(&mut self) {
        if let Some(free) = self.free {
            // SAFETY: the app's, called once.
            unsafe { free(self.data, self.user) };
        }
    }
}
impl SocketHandlers for Called {
    fn opened(&self) {
        self.tell(0, &[]);
    }
    fn receive(&self, message: Message) {
        match message {
            Message::Text(text) => self.tell(1, text.as_bytes()),
            Message::Binary(bytes) => self.tell(2, &bytes),
        }
    }
    fn closed(&self, error: Option<&str>) {
        self.tell(3, error.unwrap_or("").as_bytes());
    }
}

thread_local! {
    /// A transport in place of the network's (`zgx_headless_sockets`).
    static STAND_IN: RefCell<Option<Transport>> = const { RefCell::new(None) };
}

/// A peer answering each message with itself, for headless tests: the
/// text "end" ends the connection, "fail" fails it, "url" is answered with
/// the URL it was opened to.
async fn echo(url: String, socket: Socket) -> Result<(), String> {
    socket.opened();
    while let Some(message) = socket.next().await {
        match &message {
            Message::Text(t) if t == "end" => return Ok(()),
            Message::Text(t) if t == "fail" => return Err("the peer failed".into()),
            Message::Text(t) if t == "url" => socket.receive(Message::Text(url.clone())),
            _ => socket.receive(message),
        }
    }
    Ok(())
}

/// Sockets opened from now on reach a peer that answers each message with
/// itself (`echo`: the text "end" ends the connection, "fail" fails it,
/// "url" is answered with its URL), not the network; false: the network
/// again.
///
/// # Safety
/// `headless` is live.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_headless_sockets(_headless: *mut crate::Headless, echoing: bool) {
    let transport: Option<Transport> = echoing.then(|| {
        Rc::new(|request: SocketRequest, socket: Socket| {
            Box::pin(echo(request.url, socket)) as Pin<Box<dyn Future<Output = Result<(), String>>>>
        }) as Transport
    });
    STAND_IN.set(transport);
}

/// Opens a WebSocket to `options.url` on `runtime`: `f` (with `data` and
/// `user`) hears it open, each message and each end, on the interface's
/// thread; `free` (if given) lets go of them as the socket is released.
/// What is sent while it isn't open waits, and goes in order once it is.
///
/// # Safety
/// `runtime` and `options` are live for the call; `f` may be called with
/// `data` and `user` until `zgx_socket_release`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_socket_open(
    runtime: *const Runtime,
    options: *const RawSocketOptions,
    f: SocketFn,
    data: *mut c_void,
    user: *mut c_void,
    free: Option<FreeFn>,
) -> *mut RawSocket {
    // SAFETY: the caller's.
    let (runtime, o) = unsafe { (&*runtime, &*options) };
    let text = |s: &RawStr| {
        // SAFETY: the caller's.
        String::from_utf8_lossy(unsafe { bytes(s.at, s.len) }).into_owned()
    };
    let protocols = if o.protocols.is_null() {
        &[][..]
    } else {
        // SAFETY: the caller's: `protocol_count` names.
        unsafe { std::slice::from_raw_parts(o.protocols, o.protocol_count) }
    };
    let url_of = o.url_of.map(|url_of| {
        Box::new(move || {
            let mut out = RawStr {
                at: std::ptr::null(),
                len: 0,
            };
            // SAFETY: the app's, with the socket's `data` and `user`, live
            // until it is released, as this (the socket's) is.
            unsafe { url_of(data, user, &mut out) };
            text(&out)
        }) as Box<dyn Fn() -> String>
    });
    let options = SocketOptions {
        url: if url_of.is_some() {
            String::new()
        } else {
            text(&o.url)
        },
        url_of,
        protocols: protocols.iter().map(text).collect(),
        reconnect: o
            .reconnect
            .then_some([o.min, o.max, o.factor, o.jitter, o.attempts]),
        max_buffered: if o.max_buffered > 0. {
            o.max_buffered
        } else {
            16. * 1024. * 1024.
        },
    };
    let transport = STAND_IN.with_borrow(Clone::clone).unwrap_or_else(|| {
        Rc::new(|request: SocketRequest, socket: Socket| {
            Box::pin(transport::start(request, socket))
                as Pin<Box<dyn Future<Output = Result<(), String>>>>
        })
    });
    let handlers = Called {
        f,
        data,
        user,
        free,
    };
    let socket = OpenSocket::open(runtime, options, transport, spawn, Box::new(handlers));
    let states = [
        socket.status.clone().into_raw().cast(),
        socket.attempt.clone().into_raw().cast(),
        socket.retry_in.clone().into_raw().cast(),
        socket.buffered.clone().into_raw().cast(),
    ];
    Box::into_raw(Box::new(RawSocket { socket, states }))
}

/// One of a socket's states, lent while it lives: `which` 0 its status (an
/// int state: 0 connecting, 1 open, 2 reconnecting, 3 closed), 1 its
/// attempts since it was last open (int), 2 the wait before it opens again
/// in ms (num), 3 the bytes sent and not yet taken by the connection (num).
///
/// # Safety
/// `socket` is live.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_socket_state(socket: *const RawSocket, which: u32) -> *const c_void {
    // SAFETY: the caller's.
    let socket = unsafe { &*socket };
    socket
        .states
        .get(which as usize)
        .copied()
        .unwrap_or(std::ptr::null())
}

/// Sends `len` bytes, as text (UTF-8) or a binary message, once it is open:
/// false past its `max_buffered`, or once it is closed for good.
///
/// # Safety
/// `socket` is live; `at` is `len` bytes, live for the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_socket_send(
    socket: *const RawSocket,
    at: *const u8,
    len: usize,
    binary: bool,
) -> bool {
    // SAFETY: the caller's.
    let (socket, b) = unsafe { (&*socket, bytes(at, len)) };
    let message = if binary {
        Message::Binary(b.to_vec())
    } else {
        Message::Text(String::from_utf8_lossy(b).into_owned())
    };
    socket.socket.send(message)
}

/// Closes it until `zgx_socket_reconnect`.
///
/// # Safety
/// `socket` is live.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_socket_close(socket: *const RawSocket) {
    // SAFETY: the caller's.
    unsafe { &*socket }.socket.close();
}

/// Opens it again now: after `zgx_socket_close`, or cutting a wait short.
///
/// # Safety
/// `socket` is live.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_socket_reconnect(socket: *const RawSocket) {
    // SAFETY: the caller's.
    unsafe { &*socket }.socket.reconnect();
}

/// Why it last ended, if it failed, lent to `f` (with `data` and `user`)
/// for the call; false, and `f` not called, if it didn't. Read in a
/// computed value or an effect, followed.
///
/// # Safety
/// `socket` is live; `f` may be called with `data` and `user` during the
/// call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_socket_error(
    socket: *const RawSocket,
    f: super::TextFn,
    data: *mut c_void,
    user: *mut c_void,
) -> bool {
    // SAFETY: the caller's.
    let Some(error) = unsafe { &*socket }.socket.error() else {
        return false;
    };
    // SAFETY: the caller's.
    unsafe { f(data, user, error.as_ptr(), error.len()) };
    true
}

/// Closes the socket and lets go of it: its handler's `free` is called,
/// and its states' handles go.
///
/// # Safety
/// `socket` is live, released once.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_socket_release(socket: *mut RawSocket) {
    // SAFETY: the caller's.
    let socket = unsafe { Box::from_raw(socket) };
    let [status, attempt, retry_in, buffered] = socket.states;
    // SAFETY: the handles made at open, let go once.
    unsafe {
        drop(Signal::<i64>::from_raw(status.cast()));
        drop(Signal::<i64>::from_raw(attempt.cast()));
        drop(Signal::<f64>::from_raw(retry_in.cast()));
        drop(Signal::<f64>::from_raw(buffered.cast()));
    }
    drop(socket);
}
