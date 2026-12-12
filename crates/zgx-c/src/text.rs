//! The C functions of zgx's `text` area (`zgx_script::native::areas::text`):
//! declared in `include/zgx_text.h`, called from `bindings/odin/zgx/text.odin`.
//!
//! Text laid out with no window (a drawing made into a picture, a text
//! measured before it shows) is shaped in the system's fonts and those the
//! app loaded. In a browser the page shapes and measures text, as Luau's
//! there: no fonts of the app's own, and a picture's text is the page's.
#[cfg(not(target_arch = "wasm32"))]
use std::sync::{Arc, Mutex};
use std::{cell::RefCell, rc::Rc};

/// The fonts the app loaded, each a file's bytes.
#[cfg(not(target_arch = "wasm32"))]
static FONTS: Mutex<Vec<Arc<[u8]>>> = Mutex::new(Vec::new());

#[cfg(not(target_arch = "wasm32"))]
fn fonts() -> Vec<Arc<[u8]>> {
    FONTS.lock().unwrap_or_else(|e| e.into_inner()).clone()
}
#[cfg(not(target_arch = "wasm32"))]
fn same(a: &[Arc<[u8]>], b: &[Arc<[u8]>]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(a, b)| Arc::ptr_eq(a, b))
}
#[cfg(not(target_arch = "wasm32"))]
fn each_font(fonts: &[Arc<[u8]>], mut install: impl FnMut(&zgx_gpu::text::FontData)) {
    for bytes in fonts {
        if let Ok(font) = zgx_gpu::text::FontData::new(bytes.clone()) {
            install(&font);
        }
    }
}

/// A scene in the fonts it was made with.
#[cfg(not(target_arch = "wasm32"))]
type Measuring = Option<(Vec<Arc<[u8]>>, Rc<RefCell<zgx::scene::Scene>>)>;
#[cfg(not(target_arch = "wasm32"))]
thread_local! {
    /// What text is measured in with no window: a scene with text
    /// services and nothing in it, made again as the app's fonts change.
    static MEASURING: RefCell<Measuring> = const { RefCell::new(None) };
}
/// A scene to measure text in with no window: in a browser one with no
/// text services, as Luau's there (the page measures what it mounts).
#[cfg(target_arch = "wasm32")]
pub(crate) fn measuring() -> Rc<RefCell<zgx::scene::Scene>> {
    Rc::new(RefCell::new(zgx::scene::Scene::new(1., 1.)))
}
/// A scene to measure text in with no window, in the app's fonts.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn measuring() -> Rc<RefCell<zgx::scene::Scene>> {
    let fonts = fonts();
    MEASURING.with_borrow_mut(|slot| {
        if let Some((had, scene)) = &*slot
            && same(had, &fonts)
        {
            return scene.clone();
        }
        let services = zgx_gpu::TextServices::new();
        each_font(&fonts, |font| {
            font.install(&mut services.text_system().borrow_mut())
        });
        let mut scene = zgx::scene::Scene::new(1., 1.);
        services.install(&mut scene);
        let scene = Rc::new(RefCell::new(scene));
        *slot = Some((fonts, scene.clone()));
        scene
    })
}

/// The text rasterizer pictures made with no window draw with, kept
/// between them with the fonts it has: taken for a picture and given back
/// after, never held while one draws, so pictures made on several threads
/// draw at once. A picture that finds none in its fonts makes its own; one
/// is kept.
#[cfg(not(target_arch = "wasm32"))]
type Raster = Option<(Vec<Arc<[u8]>>, zgx_gpu::text::CpuTextRaster)>;
#[cfg(not(target_arch = "wasm32"))]
static RASTER: Mutex<Raster> = Mutex::new(None);
/// `f` given a rasterizer, in the system's and the app's fonts.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn with_raster<R>(f: impl FnOnce(&mut zgx_gpu::text::CpuTextRaster) -> R) -> R {
    let fonts = fonts();
    // Taken, not locked while `f` draws: locked, a big picture (seconds)
    // kept every other thread's waiting.
    let kept = RASTER
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .take_if(|(had, _)| same(had, &fonts));
    let (fonts, mut text) = kept.unwrap_or_else(|| {
        let mut text = zgx_gpu::text::CpuTextRaster::default();
        each_font(&fonts, |font| text.register_font(font));
        (fonts, text)
    });
    let made = f(&mut text);
    // Given back, over one in other fonts (the app's changed) or one
    // another picture gave back meanwhile.
    *RASTER.lock().unwrap_or_else(|e| e.into_inner()) = Some((fonts, text));
    made
}

/// The largest font file `zgx_load_font` takes: what `FontData` reads.
#[cfg(not(target_arch = "wasm32"))]
const FONT_LIMIT: usize = 64 << 20;

/// A TrueType or OpenType file's bytes (`len`, copied) shaping text from
/// now on (`ui.load_font`): in every window of the app, and in what is
/// measured and drawn with no window. Each family it holds told to
/// `family`, as `font` then names it; false, and `why` told, if it isn't a
/// font.
///
/// # Safety
/// `bytes` is `len` bytes, live for the call; `family` and `why` may be
/// called with `data` and `user` during it.
#[cfg(not(target_arch = "wasm32"))]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_load_font(
    bytes: *const u8,
    len: usize,
    family: Option<crate::platform::TextFn>,
    why: Option<crate::platform::TextFn>,
    data: *mut std::ffi::c_void,
    user: *mut std::ffi::c_void,
) -> bool {
    // SAFETY: the caller's.
    unsafe { load_font(bytes, len, false, family, why, data, user) }
}

/// [`zgx_load_font`], its families shaped with it in place of the font
/// they had (a bundled one loaded before, or the system's): every window's
/// text measures, lays out and draws again. A family not had before is
/// added, as `zgx_load_font` adds it.
///
/// # Safety
/// As [`zgx_load_font`]'s.
#[cfg(not(target_arch = "wasm32"))]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_replace_font(
    bytes: *const u8,
    len: usize,
    family: Option<crate::platform::TextFn>,
    why: Option<crate::platform::TextFn>,
    data: *mut std::ffi::c_void,
    user: *mut std::ffi::c_void,
) -> bool {
    // SAFETY: the caller's.
    unsafe { load_font(bytes, len, true, family, why, data, user) }
}

/// A font loaded, or in place of the families it holds (`replace`).
///
/// # Safety
/// As [`zgx_load_font`]'s.
#[cfg(not(target_arch = "wasm32"))]
unsafe fn load_font(
    bytes: *const u8,
    len: usize,
    replace: bool,
    family: Option<crate::platform::TextFn>,
    why: Option<crate::platform::TextFn>,
    data: *mut std::ffi::c_void,
    user: *mut std::ffi::c_void,
) -> bool {
    // SAFETY: the caller's (each).
    let fail = |e: &str| unsafe {
        let call = if replace { "replace_font" } else { "load_font" };
        crate::media::told(why, data, user, &format!("ui.{call}: {e}"));
        false
    };
    if bytes.is_null() || len == 0 {
        return fail("no bytes");
    }
    if len > FONT_LIMIT {
        return fail("a font file is at most 64 MiB");
    }
    // SAFETY: the caller's.
    let bytes: Arc<[u8]> = Arc::from(unsafe { std::slice::from_raw_parts(bytes, len) });
    let font = match zgx_gpu::text::FontData::new(bytes.clone()) {
        Ok(font) => font,
        Err(e) => return fail(e),
    };
    {
        let mut fonts = FONTS.lock().unwrap_or_else(|e| e.into_inner());
        if !fonts.iter().any(|held| **held == *bytes) {
            fonts.push(bytes.clone());
        }
    }
    // The app's windows', where one runs.
    if replace && let Some((factory, _)) = crate::windows::factory() {
        if let Err(e) = factory.replace_font(font.clone()) {
            return fail(e);
        }
    } else if let Some(platform) = zgx_script::native::areas::reactive::platform()
        && let Err(e) = platform.0.add_font(bytes)
        && e != "no fonts are added here"
    {
        return fail(&e);
    }
    for name in font.families() {
        if let Some(f) = family {
            // SAFETY: the caller's.
            unsafe { f(data, user, name.as_ptr(), name.len()) };
        }
    }
    true
}

/// In a browser, as Luau's `ui.load_font` there: the page's platform adds
/// it, or says why not (it adds none yet).
///
/// # Safety
/// As the desktop's.
#[cfg(target_arch = "wasm32")]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_load_font(
    bytes: *const u8,
    len: usize,
    family: Option<crate::platform::TextFn>,
    why: Option<crate::platform::TextFn>,
    data: *mut std::ffi::c_void,
    user: *mut std::ffi::c_void,
) -> bool {
    // SAFETY: the caller's.
    unsafe { web_font("load_font", bytes, len, family, why, data, user) }
}

/// In a browser, as `zgx_load_font` there: nothing it replaces is shaped
/// yet.
///
/// # Safety
/// As the desktop's.
#[cfg(target_arch = "wasm32")]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_replace_font(
    bytes: *const u8,
    len: usize,
    family: Option<crate::platform::TextFn>,
    why: Option<crate::platform::TextFn>,
    data: *mut std::ffi::c_void,
    user: *mut std::ffi::c_void,
) -> bool {
    // SAFETY: the caller's.
    unsafe { web_font("replace_font", bytes, len, family, why, data, user) }
}

/// A font the page's platform adds, as `ui.<call>` asks.
///
/// # Safety
/// As [`zgx_load_font`]'s.
#[cfg(target_arch = "wasm32")]
unsafe fn web_font(
    call: &str,
    bytes: *const u8,
    len: usize,
    family: Option<crate::platform::TextFn>,
    why: Option<crate::platform::TextFn>,
    data: *mut std::ffi::c_void,
    user: *mut std::ffi::c_void,
) -> bool {
    // SAFETY: the caller's (each).
    let fail = |e: &str| unsafe {
        crate::media::told(why, data, user, &format!("ui.{call}: {e}"));
        false
    };
    if bytes.is_null() || len == 0 {
        return fail("no bytes");
    }
    // SAFETY: the caller's.
    let bytes: std::sync::Arc<[u8]> =
        std::sync::Arc::from(unsafe { std::slice::from_raw_parts(bytes, len) });
    let Some(platform) = zgx_script::native::areas::reactive::platform() else {
        return fail("no fonts are added here");
    };
    match platform.0.add_font(bytes) {
        Ok(families) => {
            for name in families {
                if let Some(f) = family {
                    // SAFETY: the caller's.
                    unsafe { f(data, user, name.as_ptr(), name.len()) };
                }
            }
            true
        }
        Err(e) => fail(&e),
    }
}

/// Now, as a span's `fade_in` starts are written: milliseconds since the
/// Unix epoch, on zgx's clock (a virtual one's while it runs).
#[unsafe(no_mangle)]
pub extern "C" fn zgx_fade_now() -> f64 {
    zgx::compose::fade_now()
}

/// `n` formatted as Luau's `ui.number` formats it, lent to `f` (with `data`
/// and `user`) for the call: `decimals` digits after the point (negative:
/// none for whole numbers, else 2); `flags` 1 a percent (`n` a fraction:
/// 0.05 is 5%), 2 compact (1.2K, 3.4M), 4 no thousands separators; `sign` 0
/// as the number has it, 1 always, 2 but on zero, 3 never; `currency` a
/// symbol before the number, after its sign (none if empty).
///
/// # Safety
/// `currency` is `currency_len` bytes, live for the call; `f` is called
/// with `data` and `user` during it.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_number(
    n: f64,
    decimals: i32,
    flags: u32,
    sign: u32,
    currency: *const u8,
    currency_len: usize,
    f: crate::platform::TextFn,
    data: *mut std::ffi::c_void,
    user: *mut std::ffi::c_void,
) {
    // SAFETY: the caller's.
    let currency = unsafe { crate::text(currency, currency_len) }.filter(|c| !c.is_empty());
    let sign = ["auto", "always", "except_zero", "never"]
        .get(sign as usize)
        .copied();
    let text = zgx_script::native::format_number(
        n,
        usize::try_from(decimals).ok(),
        flags & 1 != 0,
        flags & 2 != 0,
        sign,
        flags & 4 == 0,
        currency,
    );
    // SAFETY: the caller's.
    unsafe { f(data, user, text.as_ptr(), text.len()) };
}

/// Keys (`"cmd+shift+s"`) as this platform's menus show them (⇧⌘S on
/// macOS, Ctrl+Shift+S elsewhere), lent to `f` (with `data` and `user`)
/// for the call: Luau's `ui.shortcut_text`.
///
/// # Safety
/// `keys` is `len` bytes, live for the call; `f` is called with `data` and
/// `user` during it.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_shortcut_text(
    keys: *const u8,
    len: usize,
    f: crate::platform::TextFn,
    data: *mut std::ffi::c_void,
    user: *mut std::ffi::c_void,
) {
    // SAFETY: the caller's.
    let text = zgx_script::native::shortcut_text(unsafe { crate::text(keys, len) }.unwrap_or(""));
    // SAFETY: the caller's.
    unsafe { f(data, user, text.as_ptr(), text.len()) };
}

// Localized messages (`zgx::i18n`), as Luau's `ui.i18n`, `ui.t` and
// `ui.locale` give them: one catalog a thread, as one a script host.

thread_local! {
    /// The catalog `zgx_i18n_load` loaded, and where the runtime it was
    /// loaded on is (`forget_i18n`).
    static I18N: RefCell<Option<(usize, zgx::i18n::I18n)>> = const { RefCell::new(None) };
}
fn i18n() -> Option<zgx::i18n::I18n> {
    I18N.with_borrow(|loaded| loaded.as_ref().map(|(_, i18n)| i18n.clone()))
}
/// Forgets the thread's catalog as the interface whose runtime it was
/// loaded on ends (`runtime`; `None`: whichever, as an app ends). A
/// catalog holds its runtime: kept, it would keep the runtime, and every
/// state, effect and owner on it, after its interface ended, and a thread's
/// next interface would be built as if those owners were its.
pub(crate) fn forget_i18n(runtime: Option<*const zgx::reactive::Runtime>) {
    let gone = I18N.with_borrow_mut(|loaded| {
        let ends = loaded
            .as_ref()
            .is_some_and(|(at, _)| runtime.is_none_or(|r| r as usize == *at));
        if ends { loaded.take() } else { None }
    });
    // Dropped out of the borrow: what its runtime drops may read it.
    drop(gone);
}

/// Loads the locale files in `dir` (`en.json`, `pt-BR.json`: each named by
/// its locale, ICU MessageFormat messages, nested keys dotted), their keys
/// written in `source` (`"en"` if empty), as the thread's catalog: messages
/// made from now on (`zgx_t`) read it. A message that doesn't parse, a key
/// no locale has, an argument not given and a locale asked for that the
/// app lacks are told once each on stderr. False, `why` told, if `dir`
/// can't be read.
///
/// # Safety
/// `runtime` is live; `dir` and `source` are as long as they say, live for
/// the call; `why` is called with `data` and `user` during it.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_i18n_load(
    runtime: *const zgx::reactive::Runtime,
    dir: *const u8,
    dir_len: usize,
    source: *const u8,
    source_len: usize,
    why: Option<crate::platform::TextFn>,
    data: *mut std::ffi::c_void,
    user: *mut std::ffi::c_void,
) -> bool {
    // SAFETY: the caller's (each).
    let (runtime, dir) = unsafe { (&*runtime, crate::text(dir, dir_len).unwrap_or("")) };
    let source = unsafe { crate::text(source, source_len) }.filter(|s| !s.is_empty());
    match load_i18n(runtime, dir, source.unwrap_or("en")) {
        Ok(i18n) => {
            i18n.on_issue(|issue| {
                eprintln!(
                    "zgx: {:?} in {} {}: {}",
                    issue.kind, issue.locale, issue.key, issue.detail
                )
            });
            I18N.set(Some((
                runtime as *const zgx::reactive::Runtime as usize,
                i18n,
            )));
            true
        }
        Err(e) => {
            // SAFETY: the caller's.
            unsafe { crate::media::told(why, data, user, &format!("ui.i18n: {dir}: {e}")) };
            false
        }
    }
}

/// The catalog of the locale files in `dir`, from the disk.
#[cfg(not(target_arch = "wasm32"))]
fn load_i18n(
    runtime: &zgx::reactive::Runtime,
    dir: &str,
    source: &str,
) -> Result<zgx::i18n::I18n, String> {
    zgx::i18n::I18n::load_dir(runtime, dir, source).map_err(|e| e.to_string())
}

/// The catalog of the locale files in the page's folder `dir` (the app's
/// folder, as `web/build.sh` put it in).
#[cfg(target_arch = "wasm32")]
fn load_i18n(
    runtime: &zgx::reactive::Runtime,
    dir: &str,
    source: &str,
) -> Result<zgx::i18n::I18n, String> {
    let files = crate::page::files_in(dir)?;
    let i18n = zgx::i18n::I18n::new(runtime, source);
    let mut any = false;
    for (name, bytes) in &files {
        if let Some(locale) = name.strip_suffix(".json") {
            any = true;
            // Its errors are issues, as from the disk.
            let _ = i18n.insert(locale, &String::from_utf8_lossy(bytes));
        }
    }
    if !any {
        return Err("no locale files (<locale>.json) in the page's".into());
    }
    Ok(i18n)
}

/// A message's argument (`zgx_t`): its name, and a number (`tag::NUM`, `a`
/// its `f64`'s bits), text (`tag::STR`, `a` its bytes, `b` how many) or a
/// state read as it formats (`tag::STATE_INT`, `STATE_NUM`, `STATE_STR`,
/// `a` its handle).
#[repr(C)]
pub struct RawMessageArg {
    pub name: crate::platform::RawStr,
    pub tag: u8,
    pub a: u64,
    pub b: u64,
}

/// The text of message `key` (Luau's `ui.t(key, args)`): a text state, as
/// a computed value is one (shown, read and released as they are), kept
/// current as its locale, its locale file and the states its arguments
/// read change, and only then. With no catalog loaded it shows its key,
/// and says so on stderr. It lives until `zgx_computed_release`, or its
/// runtime ends.
///
/// # Safety
/// `runtime` is live; `key` and `args` (`len` of them, with their texts
/// and states) are live for the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_t(
    runtime: *const zgx::reactive::Runtime,
    key: *const u8,
    key_len: usize,
    args: *const RawMessageArg,
    len: usize,
) -> *const std::ffi::c_void {
    use zgx::i18n::ArgValue;
    use zgx_script::native::{lent, tag};
    // SAFETY: the caller's (each).
    let (runtime, key) = unsafe { (&*runtime, crate::text(key, key_len).unwrap_or("")) };
    let args = if len == 0 || args.is_null() {
        &[][..]
    } else {
        // SAFETY: the caller's.
        unsafe { std::slice::from_raw_parts(args, len) }
    };
    let out = runtime.signal(String::new());
    let set = out.clone();
    let show: Box<dyn FnMut()> = match i18n() {
        Some(i18n) => {
            let mut message = i18n.t(key);
            for arg in args {
                // SAFETY: the caller's.
                let name = unsafe { crate::text(arg.name.at, arg.name.len) }.unwrap_or("");
                message = match arg.tag {
                    tag::NUM => message.arg(name, f64::from_bits(arg.a)),
                    // SAFETY (each): the caller's: its text, or a live state.
                    tag::STR => message.arg(
                        name,
                        unsafe { crate::text(arg.a as *const u8, arg.b as usize) }.unwrap_or(""),
                    ),
                    tag::STATE_INT => {
                        let s = (*unsafe { lent::<i64>(arg.a as *const _) }).clone();
                        message.arg_with(name, move || ArgValue::Number(s.get() as f64))
                    }
                    tag::STATE_NUM => {
                        let s = (*unsafe { lent::<f64>(arg.a as *const _) }).clone();
                        message.arg_with(name, move || ArgValue::Number(s.get()))
                    }
                    tag::STATE_STR => {
                        let s = (*unsafe { lent::<String>(arg.a as *const _) }).clone();
                        message
                            .arg_with(name, move || ArgValue::Text(s.with(|t| t.as_str().into())))
                    }
                    _ => message,
                };
            }
            Box::new(move || {
                set.set(message.get());
            })
        }
        None => {
            eprintln!("zgx: message {key:?} before a catalog (ui.i18n): it shows its key");
            let key = key.to_string();
            Box::new(move || {
                set.set(key.clone());
            })
        }
    };
    // Its text is there as soon as it is made, as a computed value's.
    let effect = runtime.effect_now(show);
    let handle = out.into_raw();
    crate::computing(
        handle as usize,
        crate::Computing {
            runtime: runtime.downgrade(),
            effect,
            release: Box::new(move || {
                // SAFETY: the caller's handle, given back once.
                drop(unsafe { zgx::reactive::Signal::<String>::from_raw(handle) });
            }),
            key: Some(key.into()),
        },
    );
    handle.cast()
}

/// The key of message `state` (`zgx_t`), lent to `f` (with `data` and
/// `user`) for the call; false, and `f` not called, if `state` is no
/// message's.
///
/// # Safety
/// `f` is called with `data` and `user` during the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_message_key(
    state: *const std::ffi::c_void,
    f: crate::platform::TextFn,
    data: *mut std::ffi::c_void,
    user: *mut std::ffi::c_void,
) -> bool {
    let at = state as usize;
    let key = crate::COMPUTING.with_borrow(|all| {
        all.iter()
            .find(|(a, _)| *a == at)
            .and_then(|(_, c)| c.key.clone())
    });
    let Some(key) = key else {
        return false;
    };
    // SAFETY: the caller's.
    unsafe { f(data, user, key.as_ptr(), key.len()) };
    true
}

/// Asks for `locale` (`"ar"`, `"pt-BR"`): messages show it, or the nearest
/// the app has (its parents, then the source); null follows the system's
/// preferred languages again. Nothing without a catalog.
///
/// # Safety
/// `locale` is null or `len` bytes, live for the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_locale_set(locale: *const u8, len: usize) {
    // SAFETY: the caller's.
    let locale = (!locale.is_null())
        .then(|| unsafe { crate::text(locale, len) })
        .flatten();
    if let Some(i18n) = i18n() {
        i18n.set_locale(locale);
    }
}

/// The locale asked for, lent to `f` (with `data` and `user`) for the call,
/// followed where `tracked` (an effect or computed reading it runs again as
/// it changes); false, `f` not called, when none was (the system's are
/// followed) or no catalog is loaded.
///
/// # Safety
/// `f` is called with `data` and `user` during the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_locale_get(
    tracked: bool,
    f: crate::platform::TextFn,
    data: *mut std::ffi::c_void,
    user: *mut std::ffi::c_void,
) -> bool {
    let Some(i18n) = i18n() else {
        return false;
    };
    let requested = i18n.requested();
    let locale = if tracked {
        requested.get()
    } else {
        requested.with_untracked(Clone::clone)
    };
    let Some(locale) = locale else {
        return false;
    };
    // SAFETY: the caller's.
    unsafe { f(data, user, locale.as_ptr(), locale.len()) };
    true
}

/// The locale messages show (followed): the one asked for, or preferred,
/// as the app has it, lent to `f` (with `data` and `user`) for the call;
/// false, `f` not called, with no catalog loaded.
///
/// # Safety
/// `f` is called with `data` and `user` during the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_locale_current(
    f: crate::platform::TextFn,
    data: *mut std::ffi::c_void,
    user: *mut std::ffi::c_void,
) -> bool {
    let Some(i18n) = i18n() else {
        return false;
    };
    let locale = i18n.current();
    // SAFETY: the caller's.
    unsafe { f(data, user, locale.as_ptr(), locale.len()) };
    true
}

/// The way the locale shown runs (followed): 1 right to left, 0 left to
/// right, as it is with no catalog loaded.
#[unsafe(no_mangle)]
pub extern "C" fn zgx_locale_direction() -> u32 {
    match i18n().map(|i18n| i18n.direction()) {
        Some(zgx::scene::Direction::Rtl) => 1,
        _ => 0,
    }
}

/// The locales the app has, the source first, each lent to `f` in turn;
/// false, `f` not called, with no catalog loaded.
///
/// # Safety
/// `f` is called with `data` and `user` during the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_locales(
    f: crate::platform::TextFn,
    data: *mut std::ffi::c_void,
    user: *mut std::ffi::c_void,
) -> bool {
    let Some(i18n) = i18n() else {
        return false;
    };
    for locale in i18n.locales() {
        // SAFETY: the caller's.
        unsafe { f(data, user, locale.as_ptr(), locale.len()) };
    }
    true
}

// Markdown parsed into blocks (Luau's `ui.markdown`), for an app drawing
// them its own way.

/// Options from `flags`: 1 single newlines break lines, 2 repository paths
/// are files, 4 inline HTML's marks style their text, 8 autolink literals
/// are links.
fn markdown_options(flags: u32) -> zgx_script::markdown::Options {
    zgx_script::markdown::Options {
        breaks: flags & 1 != 0,
        paths: flags & 2 != 0,
        html_marks: flags & 4 != 0,
        autolinks: flags & 8 != 0,
        code: None,
    }
}
/// `blocks` as a JSON array, lent to `f` for the call.
///
/// # Safety
/// `f` is called with `data` and `user` during the call.
unsafe fn lend_blocks(
    blocks: &[zgx_script::Value],
    f: crate::platform::TextFn,
    data: *mut std::ffi::c_void,
    user: *mut std::ffi::c_void,
) {
    let mut json = String::from("[");
    for (i, block) in blocks.iter().enumerate() {
        if i > 0 {
            json.push(',');
        }
        json.push_str(&block.to_json());
    }
    json.push(']');
    // SAFETY: the caller's.
    unsafe { f(data, user, json.as_ptr(), json.len()) };
}

/// Makes markdown nodes draw (`zgx_script::native::areas::text`'s
/// `MARKDOWN`): called before an app first builds one (the Odin bindings'
/// `markdown_view` does). An app that never calls it doesn't link the
/// markdown parser, nor relocate its tables as it starts.
#[unsafe(no_mangle)]
pub extern "C" fn zgx_markdown_view_on() {
    zgx_script::native::areas::text::enable_markdown();
}

/// Markdown `text` parsed into blocks as Luau's `ui.markdown` gives them
/// (`docs/reference/text.md`): a JSON array of them lent to `f` (with
/// `data` and `user`) for the call. `flags`: 1 single newlines break lines,
/// 2 repository paths are files, 4 inline HTML's marks style their text,
/// 8 autolink literals are links.
///
/// # Safety
/// `text` is `len` bytes, live for the call; `f` is called with `data` and
/// `user` during it.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_markdown(
    text: *const u8,
    len: usize,
    flags: u32,
    f: crate::platform::TextFn,
    data: *mut std::ffi::c_void,
    user: *mut std::ffi::c_void,
) {
    // SAFETY: the caller's.
    let text = unsafe { crate::text(text, len) }.unwrap_or("");
    let blocks = zgx_script::markdown::parse(text, &markdown_options(flags));
    // SAFETY: the caller's.
    unsafe { lend_blocks(&blocks, f, data, user) };
}

/// A parser for markdown that grows (a reply streaming in), `flags` as
/// `zgx_markdown`'s: each text it is given parses only what an append can
/// have changed. Freed by `zgx_markdown_parser_free`.
#[unsafe(no_mangle)]
pub extern "C" fn zgx_markdown_parser_new(flags: u32) -> *mut zgx_script::markdown::Incremental {
    Box::into_raw(Box::new(zgx_script::markdown::Incremental::new(
        markdown_options(flags),
    )))
}

/// Gives `parser` the text so far and lends its blocks to `f` (with `data`
/// and `user`) as `zgx_markdown` does. A marker left open at the end
/// (`**bold`, a link's address half there) shows closed until its closer
/// comes, so the text doesn't restyle when it does.
///
/// # Safety
/// `parser` came from `zgx_markdown_parser_new`, not freed; `text` is `len`
/// bytes, live for the call; `f` is called with `data` and `user` during it.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_markdown_parser_set(
    parser: *mut zgx_script::markdown::Incremental,
    text: *const u8,
    len: usize,
    f: crate::platform::TextFn,
    data: *mut std::ffi::c_void,
    user: *mut std::ffi::c_void,
) {
    // SAFETY: the caller's (each).
    let (parser, text) = unsafe { (&mut *parser, crate::text(text, len).unwrap_or("")) };
    parser.set_text(text);
    // SAFETY: the caller's.
    unsafe { lend_blocks(&parser.blocks(), f, data, user) };
}

/// Gives `parser` a text landing whole (a long reply loaded at once), as
/// Luau's `ui.markdown { key, lazy }` does: one of `threshold` bytes or more
/// that isn't an append is only scanned, each block but the last a stand-in
/// `{ t = "pending", hint, lines, from, to }` (what it is by its first
/// token, its lines, its bytes from 1) until `zgx_markdown_parser_step`
/// parses it; a shorter one or an append parses as `zgx_markdown_parser_set`
/// does. Its blocks are lent to `f` as `zgx_markdown`'s.
///
/// # Safety
/// As `zgx_markdown_parser_set`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_markdown_parser_set_lazy(
    parser: *mut zgx_script::markdown::Incremental,
    text: *const u8,
    len: usize,
    threshold: usize,
    f: crate::platform::TextFn,
    data: *mut std::ffi::c_void,
    user: *mut std::ffi::c_void,
) {
    // SAFETY: the caller's (each).
    let (parser, text) = unsafe { (&mut *parser, crate::text(text, len).unwrap_or("")) };
    parser.set_text_lazy(text, threshold);
    // SAFETY: the caller's.
    unsafe { lend_blocks(&parser.blocks(), f, data, user) };
}

/// Parses about `budget` bytes of `parser`'s pending blocks: block `first`
/// (from 0, as the blocks are lent; below 0 none) before the others, then
/// from the end back, as Luau's `lazy` text does each frame with `first`.
/// Its blocks are lent to `f` (with `data` and `user`), and whether any are
/// still pending returned.
///
/// # Safety
/// `parser` came from `zgx_markdown_parser_new`, not freed; `f` is called
/// with `data` and `user` during the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_markdown_parser_step(
    parser: *mut zgx_script::markdown::Incremental,
    budget: usize,
    first: i64,
    f: crate::platform::TextFn,
    data: *mut std::ffi::c_void,
    user: *mut std::ffi::c_void,
) -> bool {
    // SAFETY: the caller's.
    let parser = unsafe { &mut *parser };
    let more = parser.parse_pending(budget, usize::try_from(first).ok());
    // SAFETY: the caller's.
    unsafe { lend_blocks(&parser.blocks(), f, data, user) };
    more
}

/// Frees `parser`.
///
/// # Safety
/// `parser` came from `zgx_markdown_parser_new`, freed once.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_markdown_parser_free(parser: *mut zgx_script::markdown::Incremental) {
    if !parser.is_null() {
        // SAFETY: the caller's.
        drop(unsafe { Box::from_raw(parser) });
    }
}

#[cfg(test)]
mod tests {
    use std::{sync::mpsc, thread, time::Duration};

    #[test]
    fn a_picture_draws_while_another_does() {
        // The rasterizer was locked for the whole of a picture: one made on
        // another thread meanwhile waited for it to end.
        let (entered, drawing) = mpsc::channel();
        let (end, ended) = mpsc::channel::<()>();
        let first = thread::spawn(move || {
            super::with_raster(|_| {
                entered.send(()).unwrap();
                let _ = ended.recv_timeout(Duration::from_secs(10));
            })
        });
        drawing.recv().unwrap();
        let (made, came) = mpsc::channel();
        thread::spawn(move || made.send(super::with_raster(|_| "made")));
        let at_once = came.recv_timeout(Duration::from_secs(5));
        let _ = end.send(());
        first.join().unwrap();
        assert!(at_once.is_ok(), "a picture waited for another to draw");
    }
}
