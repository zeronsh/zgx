//! The C functions of zgx's `containers` area (`zgx_script::native::areas::containers`):
//! declared in `include/zgx_containers.h`, called from `bindings/odin/zgx/containers.odin`.

/// Makes the `containers` area's kinds and properties work: called before an app
/// first builds one (the Odin bindings' containers.odin does). An app that
/// never calls it doesn't link the area.
#[unsafe(no_mangle)]
pub extern "C" fn zgx_area_containers() {
    zgx_script::native::areas::containers::enable();
}

use std::{ffi::c_void, rc::Rc, time::Duration};
use zgx::compose::{ScrollbarEase, ScrollbarStyle};

/// A scrollbar's own look and timing (`zgx_scrollbar_style_new`), each
/// over the platform's where set: a length NaN, a duration (ms) NaN, a
/// tri-state below 0, an `ease` 0, and a state null leave the platform's.
#[repr(C)]
pub struct RawScrollbarStyle {
    /// Over the platform's look (1) or zgx's own everywhere (0).
    pub platform: i8,
    pub thickness: f32,
    pub active_thickness: f32,
    pub strip: f32,
    pub side: f32,
    pub ends: f32,
    pub inset: f32,
    pub min_thumb: f32,
    pub linger: f64,
    pub fade: f64,
    pub fade_in: i8,
    /// 1 linear, 2 out quad, 3 out cubic.
    pub ease: u8,
    /// Its track's length from the view's start: a number state, followed.
    pub track: *const c_void,
    /// Shown while this boolean state holds.
    pub hint: *const c_void,
    pub active_color: i8,
    pub track_fill: i8,
    /// A press beside the thumb brings its middle there (1), or pages (0).
    pub press_jumps: i8,
    /// Let go, it lingers from the last scroll (1), or from then (0).
    pub linger_from_scroll: i8,
    pub focusable: i8,
    pub always_overlay: i8,
    pub accessible: i8,
}

/// A scrollbar style, for the containers area's `SCROLLBAR_STYLE` on a
/// scroll view, list or text area: what `style` says, read once (its
/// states kept). Let go of with `zgx_scrollbar_style_release` once no tree
/// being made uses it; built elements keep their own.
///
/// # Safety
/// `style` is live for the call; its states (if any) are live handles.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_scrollbar_style_new(style: *const RawScrollbarStyle) -> *const c_void {
    // SAFETY: the caller's.
    let r = unsafe { &*style };
    let len = |v: f32| (!v.is_nan()).then_some(v);
    let ms = |v: f64| (v.is_finite() && v >= 0.).then(|| Duration::from_secs_f64(v / 1000.));
    let yes = |v: i8| (v >= 0).then_some(v != 0);
    let track = (!r.track.is_null()).then(|| {
        // SAFETY: the caller's: a live number state, counted once more.
        let state =
            zgx::reactive::Signal::clone(&*unsafe { zgx_script::native::lent::<f64>(r.track) });
        Rc::new(move || state.get() as f32) as Rc<dyn Fn() -> f32>
    });
    let hint = (!r.hint.is_null()).then(|| {
        // SAFETY: the caller's: a live boolean state, counted once more.
        let state =
            zgx::reactive::Signal::clone(&*unsafe { zgx_script::native::lent::<bool>(r.hint) });
        Rc::new(move || state.get()) as Rc<dyn Fn() -> bool>
    });
    let style = ScrollbarStyle {
        platform: yes(r.platform),
        thickness: len(r.thickness),
        active_thickness: len(r.active_thickness),
        strip: len(r.strip),
        side: len(r.side),
        ends: len(r.ends),
        inset: len(r.inset),
        min_thumb: len(r.min_thumb),
        linger: ms(r.linger),
        fade: ms(r.fade),
        fade_in: yes(r.fade_in),
        ease: match r.ease {
            1 => Some(ScrollbarEase::Linear),
            2 => Some(ScrollbarEase::OutQuad),
            3 => Some(ScrollbarEase::OutCubic),
            _ => None,
        },
        track,
        hint,
        active_color: yes(r.active_color),
        track_fill: yes(r.track_fill),
        press_jumps: yes(r.press_jumps),
        linger_from_scroll: yes(r.linger_from_scroll),
        focusable: yes(r.focusable),
        always_overlay: yes(r.always_overlay),
        accessible: yes(r.accessible),
    };
    Rc::into_raw(Rc::new(style)).cast()
}

/// Lets go of a scrollbar style.
///
/// # Safety
/// `style` came from `zgx_scrollbar_style_new`, let go of once.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_scrollbar_style_release(style: *const c_void) {
    // SAFETY: the caller's.
    drop(unsafe { Rc::from_raw(style.cast::<ScrollbarStyle>()) });
}

/// A token's value in a subtree's theme (`zgx_theme_new`): its token
/// (`zgx_token_new`'s, or a built-in's number) and a theme expression
/// (`"#e5484d"`, `"{surface.raised}"`), `len` bytes.
#[repr(C)]
pub struct RawThemeToken {
    pub token: u32,
    pub expr: *const u8,
    pub len: usize,
}

/// A subtree's theme, for the containers area's `THEME`: the theme named
/// `name` (`len` bytes; none, the window's, if empty), the `count` tokens
/// given these values over it, and its font sizes kept whatever the
/// system's text size if `fixed_text_size`. Null if a token is no token or
/// its expression no value of it. Let go of with `zgx_theme_release` once
/// no tree being built names it (an element keeps its own).
///
/// # Safety
/// `name` is `len` bytes and `tokens` `count` tokens, each with its
/// expression, live for the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_theme_new(
    name: *const u8,
    len: usize,
    tokens: *const RawThemeToken,
    count: usize,
    fixed_text_size: bool,
) -> *const c_void {
    let mut over = zgx::theme::ThemeOverride::new();
    // SAFETY: the caller's.
    match unsafe { crate::text(name, len) } {
        None | Some("") => {}
        Some(name) => over = over.theme(name),
    }
    let tokens = match count {
        0 => &[][..],
        // SAFETY: the caller's.
        _ => unsafe { std::slice::from_raw_parts(tokens, count) },
    };
    for token in tokens {
        // SAFETY: the caller's.
        let (Some(id), Some(expr)) = (zgx::theme::TokenId::from_raw(token.token), unsafe {
            crate::text(token.expr, token.len)
        }) else {
            return std::ptr::null();
        };
        match over.with_expr(id, expr) {
            Ok(with) => over = with,
            Err(_) => return std::ptr::null(),
        }
    }
    if fixed_text_size {
        over = over.fixed_text_size();
    }
    Rc::into_raw(Rc::new(over)).cast()
}

/// Lets go of a subtree's theme.
///
/// # Safety
/// `theme` came from `zgx_theme_new`, let go of once.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_theme_release(theme: *const c_void) {
    // SAFETY: the caller's.
    drop(unsafe { Rc::from_raw(theme.cast::<zgx::theme::ThemeOverride>()) });
}

/// A focus hold, for the containers area's `SWITCH_KEEP_FOCUS`: a switch
/// given it finds focus again where `zgx_focus_hold_take` took it, not as
/// it switches. Freed with `zgx_focus_hold_free`; switches keep their own.
#[unsafe(no_mangle)]
pub extern "C" fn zgx_focus_hold_new() -> *const c_void {
    Box::into_raw(Box::new(zgx::compose::FocusHold::default())).cast()
}

/// Takes where focus is in the branch its switch shows, for the next
/// switch to find again; what moves focus meanwhile doesn't count.
///
/// # Safety
/// `hold` is live.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_focus_hold_take(hold: *const c_void) {
    // SAFETY: the caller's.
    unsafe { &*hold.cast::<zgx::compose::FocusHold>() }.take();
}

/// Forgets what was taken: the next switch takes focus as it switches.
///
/// # Safety
/// `hold` is live.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_focus_hold_forget(hold: *const c_void) {
    // SAFETY: the caller's.
    unsafe { &*hold.cast::<zgx::compose::FocusHold>() }.release();
}

/// Lets go of the caller's hold.
///
/// # Safety
/// `hold` came from `zgx_focus_hold_new`, freed once.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_focus_hold_free(hold: *const c_void) {
    // SAFETY: the caller's.
    drop(unsafe { Box::from_raw(hold.cast_mut().cast::<zgx::compose::FocusHold>()) });
}
