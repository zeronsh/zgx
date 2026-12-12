//! A page's videos: scripts and sounds among the app's files, and a player
//! that previews a composition live as its own view (zgx-video's
//! `Preview`). A page has no GPU to draw frames with nor a thread to draw
//! them on, so its player draws none: what the frame drives is placed
//! exactly at each one, and what moves on the clock moves on the app's.
use super::*;
use zgx::reactive::Runtime;
use zgx_video::{Preview, preview::Event};

/// A script among the app's files (`path` a file, or a folder holding
/// `video.luau`).
pub(super) fn script_at(path: &str) -> Result<Script, String> {
    let (root, files, entry) = crate::page::script_files(path)?;
    Ok(Script::Files {
        root,
        files: files.into(),
        entry,
    })
}

/// The file the script at `path` among the app's files starts at, to `f`:
/// `path` if a file, else the folder's `video.luau`, `app.luau`,
/// `main.luau` or `init.luau`. False, and why to `error`, with none.
///
/// # Safety
/// `path` is live for the call; `f` and `error` are called during it.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_video_entry_of(
    path: RawStr,
    f: TextFn,
    error: Option<TextFn>,
    data: *mut c_void,
    user: *mut c_void,
) -> bool {
    // SAFETY: the caller's.
    match entry_of(&unsafe { string(path) }) {
        Ok(entry) => {
            // SAFETY: the caller's.
            unsafe { f(data, user, entry.as_ptr(), entry.len()) };
            true
        }
        Err(why) => {
            tell(error, data, user, &why);
            false
        }
    }
}
/// What `zgx_video_entry_of` tells, among the app's files.
fn entry_of(path: &str) -> Result<String, String> {
    if crate::page::has_file(path)? {
        return Ok(path.to_owned());
    }
    for name in zgx_video::script::ENTRIES {
        let file = Path::new(path).join(name).to_string_lossy().into_owned();
        if crate::page::has_file(&file)? {
            return Ok(file);
        }
    }
    Err(format!("{path} has no video.luau or app.luau to start at"))
}

/// A composition previewed live (zgx-video's `Preview`), shown by the host
/// view it's registered as.
pub struct VideoPlayer {
    preview: Rc<Preview>,
    name: String,
}
fn tell_event(f: EventFn, data: usize, user: usize, event: &Event) {
    let mut raw = RawPlayerEvent {
        kind: 0,
        frame: 0,
        width: 0,
        height: 0,
        pixels: std::ptr::null(),
        pixels_len: 0,
        text: lend(""),
    };
    match event {
        Event::Frame(frame) => raw.frame = *frame,
        Event::Opened(composition) => {
            raw.kind = 1;
            raw.text = lend(&composition.id);
        }
        Event::Tracks(_) => raw.kind = 2,
        Event::Stopped => raw.kind = 3,
        Event::Error(error) => {
            raw.kind = 4;
            raw.text = lend(error);
        }
    }
    // SAFETY: the caller's: live while the player is heard.
    unsafe { f(data as *mut c_void, user as *mut c_void, &raw) };
}
thread_local! {
    static PLAYERS: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}
/// A player of the script at `path` among the app's files (a file, or a
/// folder holding `video.luau`) in `runtime`, shown `scale` times a
/// composition's size, showing nothing until `zgx_video_player_open`. Its
/// picture is the host view `zgx_video_player_name` names. Null, and why
/// to `error`, if there's no script there.
///
/// # Safety
/// `runtime` is live; `path` is live for the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_video_player_new(
    runtime: *const Runtime,
    path: RawStr,
    scale: f32,
    error: Option<TextFn>,
    data: *mut c_void,
    user: *mut c_void,
) -> *mut VideoPlayer {
    // SAFETY: the caller's.
    let (runtime, path) = unsafe { (&*runtime, string(path)) };
    let script = match script_at(&path) {
        Ok(script) => script,
        Err(message) => {
            tell(error, data, user, &message);
            return std::ptr::null_mut();
        }
    };
    let preview = Rc::new(Preview::new(runtime, script, scale));
    let n = PLAYERS.with(|n| {
        n.set(n.get() + 1);
        n.get()
    });
    let name = format!("zgx.video.player.{n}");
    let weak = Rc::downgrade(&preview);
    zgx_script::host_view(name.clone(), move || match weak.upgrade() {
        Some(preview) => preview.view(),
        None => zgx::compose::div(),
    });
    Box::into_raw(Box::new(VideoPlayer { preview, name }))
}
/// # Safety
/// `p` is live.
unsafe fn played<'a>(p: *const VideoPlayer) -> &'a Preview {
    // SAFETY: the caller's.
    unsafe { &(*p).preview }
}
/// The host view showing it (`ui.host_view`), lent while it lives.
///
/// # Safety
/// `p` is live; `len` points to one.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_video_player_name(
    p: *const VideoPlayer,
    len: *mut usize,
) -> *const u8 {
    // SAFETY: the caller's.
    let name = &unsafe { &*p }.name;
    // SAFETY: the caller's.
    unsafe { *len = name.len() };
    name.as_ptr()
}
/// Hears what it tells (null: nothing).
///
/// # Safety
/// `p` is live; `f` may be called with `data` and `user` while it lives.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_video_player_listen(
    p: *const VideoPlayer,
    f: Option<EventFn>,
    data: *mut c_void,
    user: *mut c_void,
) {
    // SAFETY: the caller's.
    let preview = unsafe { played(p) };
    let (data, user) = (data as usize, user as usize);
    match f {
        Some(f) => preview.listen(move |event| tell_event(f, data, user, event)),
        None => preview.listen(|_| {}),
    }
}
/// Shows composition `id` with `props` (JSON, empty none) over its
/// defaults, at `frame`; false, and why to `error`, if `props` isn't JSON.
///
/// # Safety
/// `p` is live; the texts are live for the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_video_player_open(
    p: *const VideoPlayer,
    id: RawStr,
    props: RawStr,
    frame: u64,
    error: Option<TextFn>,
    data: *mut c_void,
    user: *mut c_void,
) -> bool {
    // SAFETY: the caller's.
    let (preview, id, props) = unsafe { (played(p), string(id), string(props)) };
    match json(&props) {
        Ok(props) => {
            preview.open(&id, props, frame);
            true
        }
        Err(message) => {
            tell(error, data, user, &message);
            false
        }
    }
}
/// Shows `frame`.
///
/// # Safety
/// `p` is live.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_video_player_seek(p: *const VideoPlayer, frame: u64) {
    // SAFETY: the caller's.
    unsafe { played(p) }.seek(frame);
}
/// `which` 0: plays at the composition's rate, or stops; 1: plays again
/// from its start at its end (on to begin with), or stops there; 2: whether
/// what it shows is seen, which a page's player needn't know (it draws
/// nothing unseen).
///
/// # Safety
/// `p` is live.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_video_player_set(p: *const VideoPlayer, which: u32, on: bool) {
    // SAFETY: the caller's.
    let preview = unsafe { played(p) };
    match which {
        0 => preview.play(on),
        1 => preview.looping(on),
        _ => {}
    }
}
/// Loads the script again (it changed), staying at the frame it shows.
///
/// # Safety
/// `p` is live.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_video_player_reload(p: *const VideoPlayer) {
    // SAFETY: the caller's.
    unsafe { played(p) }.reload();
}
/// The frame it shows, and (into `playing`) whether it plays: followed
/// where read.
///
/// # Safety
/// `p` is live; `playing` is null or points to one.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_video_player_frame(p: *const VideoPlayer, playing: *mut bool) -> u64 {
    // SAFETY: the caller's.
    let preview = unsafe { played(p) };
    if !playing.is_null() {
        // SAFETY: the caller's.
        unsafe { *playing = preview.playing.get() };
    }
    preview.frame.get()
}
/// Why it couldn't go on, to `f`, until it can: false if nothing is wrong.
/// Followed where read.
///
/// # Safety
/// `p` is live.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_video_player_error(
    p: *const VideoPlayer,
    f: TextFn,
    data: *mut c_void,
    user: *mut c_void,
) -> bool {
    // SAFETY: the caller's.
    unsafe { played(p) }.error.with(|error| match error {
        Some(error) => {
            // SAFETY: the caller's.
            unsafe { f(data, user, error.as_ptr(), error.len()) };
            true
        }
        None => false,
    })
}
/// What it opened, to `f`, as `zgx_video_compositions` tells one: false
/// before it opens one. Followed where read.
///
/// # Safety
/// `p` is live.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_video_player_composition(
    p: *const VideoPlayer,
    f: CompositionFn,
    data: *mut c_void,
    user: *mut c_void,
) -> bool {
    // SAFETY: the caller's.
    unsafe { played(p) }.composition.with(|c| {
        c.as_ref()
            .map(|c| tell_composition(f, data, user, c))
            .is_some()
    })
}
/// The sequences shown so far, each to `f`. Followed where read.
///
/// # Safety
/// `p` is live.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_video_player_tracks(
    p: *const VideoPlayer,
    f: TrackFn,
    data: *mut c_void,
    user: *mut c_void,
) {
    // SAFETY: the caller's.
    unsafe { played(p) }.tracks.with(|tracks| {
        for t in tracks {
            let duration = t.duration.map_or(-1, |d| d as i64);
            // SAFETY: the caller's.
            unsafe { f(data, user, t.name.as_ptr(), t.name.len(), t.from, duration) };
        }
    });
}
/// Lets go of the player: it stops, and a view made of it later shows
/// nothing.
///
/// # Safety
/// `p` came from `zgx_video_player_new`, let go once.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_video_player_release(p: *mut VideoPlayer) {
    if !p.is_null() {
        // SAFETY: the caller's.
        let player = unsafe { Box::from_raw(p) };
        player.preview.play(false);
    }
}
