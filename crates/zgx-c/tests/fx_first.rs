//! An app's first effect given by a function (`zgx_fx_fn`, Odin's
//! `fx_with`): in a process of its own, so no effect was made before it.
//! zgx-c reads `FX` only once an app has made an effect (an app that makes
//! none links none of zgx-fx), and a function's effect is made only as
//! the function runs: the element drew none, unless another effect had
//! been made first (`fx.rs`'s other tests, racing it: 1 run in 40).
use std::ffi::c_void;
use zgx_c::media::fx::zgx_fx_release;
use zgx_script::native::{RawProp, areas::media::FxFn, areas::media::extra, tag};

#[path = "fx/common.rs"]
#[allow(dead_code)]
mod common;
use common::*;

/// How often `neon` ran, and the handles it gave.
static CALLS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

unsafe extern "C" fn neon(_: *mut c_void, _: *mut c_void) -> *const c_void {
    CALLS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    make("glow", "neon", &[]).0
}

#[test]
fn a_function_gives_the_element_its_effect_though_none_was_made_before() {
    let made = RawProp {
        prop: extra::FX,
        tag: tag::FN,
        slot: 0,
        word: 0,
        a: neon as FxFn as usize as u64,
        b: 0,
        c: 0,
    };
    assert!(
        shows(made),
        "the app's first effect, a function's, never drew"
    );
    assert!(CALLS.load(std::sync::atomic::Ordering::Relaxed) >= 1);
    // No effect: none drawn, nothing else hurt.
    assert!(!shows(handle_prop(std::ptr::null())));
    // An effect made by hand after: still drawn.
    let (glow, why) = make("glow", "neon", &[]);
    assert!(!glow.is_null(), "{why}");
    assert!(shows(handle_prop(glow)));
    // SAFETY: the caller's; the view held its own.
    unsafe { zgx_fx_release(glow) };
}
