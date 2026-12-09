//! Ready-made effects through the C interface (`zgx_fx_*`): made by name,
//! a preset and parameters over it, or told why not; drawn by an element's
//! `FX` property, a handle or a function's; a one-shot fired by its handle.
use std::ffi::c_void;
use zgx::widgets::Ui;
use zgx_c::media::fx::*;
use zgx_script::native::areas::media::FxFn;
use zgx_script::native::{RawNode, RawProp, RawTree, areas::media::extra, kind, prop_names, tag};

unsafe extern "C" fn told(data: *mut c_void, _: *mut c_void, at: *const u8, len: usize) {
    // SAFETY: the library's: `len` bytes lent for the call.
    let text = unsafe { std::slice::from_raw_parts(at, len) };
    // SAFETY: the test's: a String.
    unsafe { &mut *data.cast::<String>() }.push_str(&String::from_utf8_lossy(text));
}
fn field(name: &'static str, kind: u32, number: f32, rgba: u32) -> RawFxField {
    RawFxField {
        name: name.as_ptr(),
        name_len: name.len(),
        kind,
        number,
        rgba,
        text: std::ptr::null(),
        text_len: 0,
    }
}
/// The effect `name`, from `preset`, with `fields`: its handle, and why not.
fn make(name: &str, preset: &str, fields: &[RawFxField]) -> (*const c_void, String) {
    let mut why = String::new();
    // SAFETY: texts and fields as long as they say, live for the call.
    let fx = unsafe {
        zgx_fx_new(
            name.as_ptr(),
            name.len(),
            preset.as_ptr(),
            preset.len(),
            fields.as_ptr(),
            fields.len(),
            Some(told),
            (&raw mut why).cast(),
            std::ptr::null_mut(),
        )
    };
    (fx, why)
}
fn info(fx: *const c_void) -> RawFxInfo {
    let mut out = RawFxInfo::default();
    // SAFETY: a live effect.
    unsafe { zgx_fx_info(fx, &mut out) };
    out
}
/// A 100-point square drawing `fx` (a prop of `extra::FX`'s), shown: whether
/// its node has a layer shader.
fn shows(fx: RawProp) -> bool {
    let size = |name: &str| RawProp {
        prop: prop_names().position(|n| n == name).unwrap() as u16,
        tag: tag::NUM,
        slot: 0,
        word: 0,
        a: 100f64.to_bits(),
        b: 0,
        c: 0,
    };
    let props = [size("w"), size("h"), fx];
    let nodes = [
        RawNode {
            kind: kind::DIV,
            flags: zgx_script::native::flag::AREA,
            props: 0,
            props_len: 3,
            kids: 0,
            kids_len: 0,
        },
        RawNode {
            kind: kind::COLUMN,
            flags: 0,
            props: 3,
            props_len: 0,
            kids: 0,
            kids_len: 1,
        },
    ];
    let kids = [0u32];
    let raw = RawTree {
        nodes: nodes.as_ptr(),
        nodes_len: nodes.len(),
        props: props.as_ptr(),
        props_len: props.len(),
        kids: kids.as_ptr(),
        kids_len: kids.len(),
    };
    let mut ui = Ui::new(300., 300.);
    // SAFETY: a whole tree, live through the call.
    ui.mount(unsafe { zgx_script::native::build(&raw) });
    ui.prepare_frame();
    let scene = ui.scene.borrow();
    let mut stack = vec![scene.root()];
    while let Some(at) = stack.pop() {
        if scene.layer_shader(at).is_some_and(|l| l.shader.is_some()) {
            return true;
        }
        stack.extend(scene.children(at).iter().copied());
    }
    false
}
fn handle_prop(fx: *const c_void) -> RawProp {
    RawProp {
        prop: extra::FX,
        tag: 0,
        slot: 0,
        word: 0,
        a: fx as u64,
        b: 0,
        c: 0,
    }
}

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

unsafe extern "C" fn neon(_: *mut c_void, _: *mut c_void) -> *const c_void {
    make("glow", "neon", &[]).0
}
#[test]
fn a_function_gives_the_element_its_effect() {
    let made = RawProp {
        prop: extra::FX,
        tag: tag::FN,
        slot: 0,
        word: 0,
        a: neon as FxFn as usize as u64,
        b: 0,
        c: 0,
    };
    assert!(shows(made));
    // No effect: none drawn, nothing else hurt.
    assert!(!shows(handle_prop(std::ptr::null())));
}
