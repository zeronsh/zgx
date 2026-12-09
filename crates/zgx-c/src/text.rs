//! The C functions of zgx's `text` area (`zgx_script::native::areas::text`):
//! declared in `include/zgx_text.h`, called from `bindings/odin/zgx/text.odin`.
//!
//! Text laid out with no window (a drawing made into a picture, a text
//! measured before it shows) is shaped in the system's fonts and those the
//! app loaded.
use std::{
    cell::RefCell,
    rc::Rc,
    sync::{Arc, Mutex},
};

/// The fonts the app loaded, each a file's bytes.
static FONTS: Mutex<Vec<Arc<[u8]>>> = Mutex::new(Vec::new());

fn fonts() -> Vec<Arc<[u8]>> {
    FONTS.lock().unwrap_or_else(|e| e.into_inner()).clone()
}
fn same(a: &[Arc<[u8]>], b: &[Arc<[u8]>]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(a, b)| Arc::ptr_eq(a, b))
}
fn each_font(fonts: &[Arc<[u8]>], mut install: impl FnMut(&zgx_gpu::text::FontData)) {
    for bytes in fonts {
        if let Ok(font) = zgx_gpu::text::FontData::new(bytes.clone()) {
            install(&font);
        }
    }
}

/// A scene in the fonts it was made with.
type Measuring = Option<(Vec<Arc<[u8]>>, Rc<RefCell<zgx::scene::Scene>>)>;
thread_local! {
    /// What text is measured in with no window: a scene with text
    /// services and nothing in it, made again as the app's fonts change.
    static MEASURING: RefCell<Measuring> = const { RefCell::new(None) };
}
/// A scene to measure text in with no window, in the app's fonts.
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

/// The text rasterizer pictures made with no window share.
type Raster = Option<(Vec<Arc<[u8]>>, zgx_gpu::text::CpuTextRaster)>;
static RASTER: Mutex<Raster> = Mutex::new(None);
/// `f` given the rasterizer, in the system's and the app's fonts.
pub(crate) fn with_raster<R>(f: impl FnOnce(&mut zgx_gpu::text::CpuTextRaster) -> R) -> R {
    let fonts = fonts();
    let mut held = RASTER.lock().unwrap_or_else(|e| e.into_inner());
    if !held.as_ref().is_some_and(|(had, _)| same(had, &fonts)) {
        let mut text = zgx_gpu::text::CpuTextRaster::default();
        each_font(&fonts, |font| text.register_font(font));
        *held = Some((fonts, text));
    }
    f(&mut held.as_mut().expect("made just now").1)
}

/// The largest font file `zgx_load_font` takes: what `FontData` reads.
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
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_load_font(
    bytes: *const u8,
    len: usize,
    family: Option<crate::platform::TextFn>,
    why: Option<crate::platform::TextFn>,
    data: *mut std::ffi::c_void,
    user: *mut std::ffi::c_void,
) -> bool {
    // SAFETY: the caller's (each).
    let fail = |e: &str| unsafe {
        crate::media::told(why, data, user, &format!("ui.load_font: {e}"));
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
    if let Some(platform) = zgx_script::native::areas::reactive::platform()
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
