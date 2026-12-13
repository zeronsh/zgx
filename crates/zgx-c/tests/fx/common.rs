//! What the effect tests share (`fx.rs`, `fx_first.rs`): an effect made
//! through the C interface, and a square drawing one, shown.
use std::ffi::c_void;
use zgx::widgets::Ui;
use zgx_c::media::fx::*;
use zgx_script::native::{RawNode, RawProp, RawTree, areas::media::extra, kind, prop_names, tag};

pub(crate) unsafe extern "C" fn told(data: *mut c_void, _: *mut c_void, at: *const u8, len: usize) {
    // SAFETY: the library's: `len` bytes lent for the call.
    let text = unsafe { std::slice::from_raw_parts(at, len) };
    // SAFETY: the test's: a String.
    unsafe { &mut *data.cast::<String>() }.push_str(&String::from_utf8_lossy(text));
}
pub(crate) fn field(name: &'static str, kind: u32, number: f32, rgba: u32) -> RawFxField {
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
pub(crate) fn make(name: &str, preset: &str, fields: &[RawFxField]) -> (*const c_void, String) {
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
pub(crate) fn info(fx: *const c_void) -> RawFxInfo {
    let mut out = RawFxInfo::default();
    // SAFETY: a live effect.
    unsafe { zgx_fx_info(fx, &mut out) };
    out
}
/// A 100-point square drawing `fx` (a prop of `extra::FX`'s), shown: whether
/// its node has a layer shader.
pub(crate) fn shows(fx: RawProp) -> bool {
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
pub(crate) fn handle_prop(fx: *const c_void) -> RawProp {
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
