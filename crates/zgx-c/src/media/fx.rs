//! Ready-made effects (zgx-fx's, `view.fx(Glow::neon())` in Rust, `fx.luau`
//! in Luau): made by name, with a preset and parameters over it, as the
//! Luau module's are, and drawn on an element by its `FX` property.
//!
//! An effect crosses as a counted handle (`Rc::into_raw`): the caller's
//! until it lets go, every view drawing one holding its own clone (which
//! shares a one-shot's shots, so firing the caller's fires the view's).
//! zgx-c reads `FX` only once an app makes an effect: one that makes none
//! links none of zgx-fx. An app whose first effect is a function's has
//! zgx-script run the function once, which makes one.
use super::told;
use crate::platform::TextFn;
use std::{ffi::c_void, rc::Rc};
use zgx::compose::View;
use zgx_fx::{Fx, FxExt, FxKind, FxValue};
use zgx_script::native::{
    RawProp,
    areas::media::{FxFn, set_fx},
    tag,
};

/// A parameter by name: `kind` 0 a number (`number`), 1 a colour
/// (`rgba`, 0xRRGGBBAA), 2 a choice by name (`text`), 3 yes or no
/// (`number` not 0).
#[repr(C)]
pub struct RawFxField {
    pub name: *const u8,
    pub name_len: usize,
    pub kind: u32,
    pub number: f32,
    pub rgba: u32,
    pub text: *const u8,
    pub text_len: usize,
}

/// What an effect is, as it is now.
#[repr(C)]
#[derive(Default)]
pub struct RawFxInfo {
    /// 0 a layer shader (through its node's layer), 1 a shader fill.
    pub kind: u32,
    /// How far past the box it paints, in points.
    pub bleed: f32,
    /// How far past the box and bleed it reads what's behind it.
    pub reach: f32,
    /// How wide a backdrop blur it draws over.
    pub frost: f32,
    /// At most this many steps a second; 0, every frame.
    pub rate: f32,
    /// It changes with time.
    pub animated: bool,
    /// It draws nothing as it is.
    pub idle: bool,
    /// It's fired (`zgx_fx_fire`).
    pub one_shot: bool,
}

/// The effect `name` (as the Luau module has it: `"glow"`), from `preset`
/// if `preset_len` isn't 0, with `fields` set over that; null, and `why`
/// told, if any is wrong.
///
/// # Safety
/// Each text is its length's bytes and `fields` `len` fields, live for the
/// call; `why` may be called with `data` and `user` during it.
#[unsafe(no_mangle)]
#[allow(clippy::too_many_arguments)]
pub unsafe extern "C" fn zgx_fx_new(
    name: *const u8,
    name_len: usize,
    preset: *const u8,
    preset_len: usize,
    fields: *const RawFxField,
    len: usize,
    why: Option<TextFn>,
    data: *mut c_void,
    user: *mut c_void,
) -> *const c_void {
    set_fx(wrap, release);
    // SAFETY (each): the caller's.
    let name = unsafe { crate::text(name, name_len) }.unwrap_or_default();
    let preset = (preset_len > 0)
        .then(|| unsafe { crate::text(preset, preset_len) })
        .flatten();
    let fields = match len {
        0 => &[][..],
        _ => unsafe { std::slice::from_raw_parts(fields, len) },
    };
    let values = fields.iter().map(|f| {
        let name = unsafe { crate::text(f.name, f.name_len) }.unwrap_or_default();
        let value = match f.kind {
            1 => {
                let [r, g, b, a] = f.rgba.to_be_bytes();
                FxValue::Color(zgx::scene::Color(r, g, b, a))
            }
            2 => FxValue::Text(unsafe { crate::text(f.text, f.text_len) }.unwrap_or_default()),
            3 => FxValue::Bool(f.number != 0.),
            _ => FxValue::Number(f.number),
        };
        (name, value)
    });
    match Fx::build(name, preset, values) {
        Ok(fx) => Rc::into_raw(Rc::new(fx)).cast(),
        Err(e) => {
            // SAFETY: the caller's.
            unsafe { told(why, data, user, &e) };
            std::ptr::null()
        }
    }
}

/// Fires a one-shot effect at `x`, `y` (points from its box's top left),
/// on every view drawing it. Nothing on one that isn't.
///
/// # Safety
/// `fx` came from [`zgx_fx_new`], not let go of.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_fx_fire(fx: *const c_void, x: f32, y: f32) {
    // SAFETY: the caller's.
    if let Some(fx) = unsafe { fx.cast::<Fx>().as_ref() } {
        fx.fire(x, y);
    }
}

/// What `fx` is, into `out`.
///
/// # Safety
/// `fx` came from [`zgx_fx_new`], not let go of; `out` is writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_fx_info(fx: *const c_void, out: *mut RawFxInfo) {
    // SAFETY: the caller's.
    let (Some(fx), Some(out)) = (unsafe { fx.cast::<Fx>().as_ref() }, unsafe { out.as_mut() })
    else {
        return;
    };
    *out = RawFxInfo {
        kind: u32::from(fx.kind() == FxKind::Fill),
        bleed: fx.bleed(),
        reach: fx.reach(),
        frost: fx.frost(),
        rate: fx.rate().unwrap_or(0.),
        animated: fx.is_animated(),
        idle: fx.is_idle(),
        one_shot: fx.shots().is_some(),
    };
}

/// `fx`'s name and its shader's WGSL source, lent to `f` in turn (with
/// `data` and `user`), during the call.
///
/// # Safety
/// `fx` came from [`zgx_fx_new`], not let go of.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_fx_source(
    fx: *const c_void,
    f: Option<TextFn>,
    data: *mut c_void,
    user: *mut c_void,
) {
    // SAFETY: the caller's.
    if let Some(fx) = unsafe { fx.cast::<Fx>().as_ref() } {
        // SAFETY: the caller's.
        unsafe {
            told(f, data, user, fx.name());
            told(f, data, user, fx.source());
        }
    }
}

/// The `at`th effect's name (from 0), lent to `f` (with `data` and
/// `user`); false past the last.
///
/// # Safety
/// `f` may be called with `data` and `user` during the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_fx_name(
    at: usize,
    f: Option<TextFn>,
    data: *mut c_void,
    user: *mut c_void,
) -> bool {
    let Some(name) = zgx_fx::NAMES.get(at) else {
        return false;
    };
    // SAFETY: the caller's.
    unsafe { told(f, data, user, name) };
    true
}

/// Lets go of the caller's count of an effect.
///
/// # Safety
/// `fx` came from [`zgx_fx_new`], let go once.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_fx_release(fx: *const c_void) {
    if !fx.is_null() {
        // SAFETY: the caller's.
        drop(unsafe { Rc::from_raw(fx.cast::<Fx>()) });
    }
}

/// Lets go of a handle a function gave (zgx-script's, as it reads an app's
/// first effect through the function making it).
///
/// # Safety
/// As [`zgx_fx_release`]'s.
unsafe fn release(fx: *const c_void) {
    // SAFETY: the caller's.
    unsafe { zgx_fx_release(fx) };
}

/// An element's `FX`: `view` drawing its effect.
///
/// # Safety
/// As `zgx_script::native::build`'s: a handle `a` is live for the call, a
/// function's `b` and `c` for as long as the view.
unsafe fn wrap(view: View, p: &RawProp) -> View {
    if p.tag != tag::FN {
        // SAFETY: the caller's.
        return match unsafe { (p.a as usize as *const Fx).as_ref() } {
            Some(fx) => view.fx(fx.clone()),
            None => view,
        };
    }
    if p.a == 0 {
        return view;
    }
    // SAFETY: an `FxFn`, the caller's.
    let f: FxFn = unsafe { std::mem::transmute::<usize, FxFn>(p.a as usize) };
    let (data, user) = (p.b as usize as *mut c_void, p.c as usize as *mut c_void);
    let mut last: Option<Fx> = None;
    view.fx_with(move || {
        // SAFETY: the caller's; a handle it gives is the view's.
        let made = unsafe { f(data, user) };
        if !made.is_null() {
            // SAFETY: from `zgx_fx_new`, its count given.
            let made = unsafe { Rc::from_raw(made.cast::<Fx>()) };
            last = Some(Rc::unwrap_or_clone(made));
        }
        last.get_or_insert_with(|| {
            Fx::build("glow", None, [("intensity", FxValue::Number(0.))]).expect("glow")
        })
        .clone()
    })
}
