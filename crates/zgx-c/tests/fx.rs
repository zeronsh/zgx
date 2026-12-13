//! Ready-made effects through the C interface (`zgx_fx_*`): made by name,
//! a preset and parameters over it, or told why not; drawn by an element's
//! `FX` property, a handle (a function's: `fx_first.rs`); a one-shot fired
//! by its handle.
use zgx_c::media::fx::*;

#[path = "fx/common.rs"]
mod common;
use common::*;

#[test]
fn an_effect_is_made_by_name_or_says_why_not() {
    let (glow, why) = make("glow", "neon", &[field("radius", 0, 20., 0)]);
    assert!(!glow.is_null(), "{why}");
    let glow_info = info(glow);
    assert_eq!(glow_info.kind, 0);
    assert!(glow_info.bleed > 0. && !glow_info.one_shot);
    let mut texts = String::new();
    // SAFETY: a live effect; `told` takes a String.
    unsafe {
        zgx_fx_source(
            glow,
            Some(told),
            (&raw mut texts).cast(),
            std::ptr::null_mut(),
        )
    };
    assert!(texts.starts_with("glow") && texts.contains("fn layer("));

    let (fill, why) = make("mesh_gradient", "", &[field("drift", 0, 0.5, 0)]);
    assert!(!fill.is_null(), "{why}");
    assert_eq!(info(fill).kind, 1);

    let (none, why) = make("nope", "", &[]);
    assert!(none.is_null() && why.contains("no effect `nope`"), "{why}");
    let (none, why) = make("glow", "loud", &[]);
    assert!(none.is_null() && why.contains("no preset `loud`"), "{why}");
    let (none, why) = make("glow", "", &[field("radius", 1, 0., 0xff0000ff)]);
    assert!(none.is_null() && why.contains("`radius`"), "{why}");

    let mut names = Vec::new();
    for at in 0.. {
        let mut name = String::new();
        // SAFETY: `told` takes a String.
        if !unsafe { zgx_fx_name(at, Some(told), (&raw mut name).cast(), std::ptr::null_mut()) } {
            break;
        }
        names.push(name);
    }
    assert_eq!(names, zgx_fx::NAMES);
    // SAFETY: each the caller's, let go once.
    unsafe {
        zgx_fx_release(glow);
        zgx_fx_release(fill);
    }
}

#[test]
fn an_element_draws_its_effect_and_a_one_shot_fires_by_its_handle() {
    let (glow, _) = make("glow", "neon", &[]);
    assert!(shows(handle_prop(glow)));
    // SAFETY: the caller's; the view held its own.
    unsafe { zgx_fx_release(glow) };

    // A one-shot draws nothing until fired.
    let (ripple, _) = make("ripple", "", &[]);
    assert!(info(ripple).one_shot && info(ripple).idle);
    // SAFETY: a live effect.
    unsafe { zgx_fx_fire(ripple, 10., 10.) };
    assert!(!info(ripple).idle);
    // SAFETY: the caller's.
    unsafe { zgx_fx_release(ripple) };
}
