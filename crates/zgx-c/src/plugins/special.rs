//! Structs whose words mean what a tag in them says (a property, an
//! animation's value, a message's argument): converted by what the tag, and
//! for a property its id, say a word is. The rest of the edge is
//! `imports.rs`'s, written from the headers.

use std::ffi::c_void;

use zgx_script::native::areas::{
    anim, components, containers, controls, embed, events, media, reactive, windows,
};
use zgx_script::native::{extra, tag};

use super::imports::*;
use super::{Calls, Edge, packed};

/// A plugin's property, its pointers and handles this process's, its
/// function one zgx calls through the plugin.
///
/// # Safety
/// `at` holds a property in the plugin's memory, and what it points at is
/// Whether `tag` says a word is a state (each a handle in a plugin).
fn is_state(tag: u8) -> bool {
    matches!(
        tag,
        tag::STATE_INT
            | tag::STATE_NUM
            | tag::STATE_F32
            | tag::STATE_BOOL
            | tag::STATE_STR
            | tag::STATE_TEXT
    )
}

/// there too.
pub(super) unsafe fn g_zgx_prop(e: &mut Edge, at: u32) -> H_zgx_prop {
    // SAFETY: the caller's.
    let mut p: H_zgx_prop = unsafe { e.rd(at) };
    let (a, b, c) = (p.a as u32, p.b as u32, p.c as u32);
    let handle = |e: &Edge, w: u32| e.handle(w) as u64;
    match p.prop {
        extra::VARIANT
        | containers::extra::SCROLLBAR_STYLE
        | containers::extra::SWITCH_KEEP_FOCUS
        | containers::extra::EACH_LIST
        | controls::extra::TABS_ITEMS
        | reactive::extra::REF
        | media::extra::MASK
        | media::extra::BG_SHADER
        | media::extra::LAYER_SHADER
        | media::extra::GPU_VIEW
        | embed::extra::TERM
        | embed::extra::WEB
        | embed::extra::SCENE
        | windows::extra::SURFACE
            if p.tag != tag::STATE_INT =>
        {
            p.a = handle(e, a)
        }
        containers::extra::THEME | media::extra::FX | media::extra::SRC
            if !matches!(p.tag, tag::FN | tag::STR | tag::STATE_STR) =>
        {
            p.a = handle(e, a)
        }
        events::extra::KEYMAP => {
            let (size, n) = (S_zgx_key_binding, p.b as usize);
            p.a = e.array(a, n, size, |e, at| unsafe { g_zgx_key_binding(e, at) }) as u64
        }
        controls::extra::FIELD => {
            // SAFETY: a form field, as the property says.
            let field = unsafe { g_zgx_form_field(e, a) };
            p.a = if a == 0 { 0 } else { e.keep(field) as u64 }
        }
        components::extra::COLUMNS => {
            let n = p.b as usize;
            p.a = e.array(a, n, S_zgx_grid_column, |e, at| unsafe {
                g_zgx_grid_column(e, at)
            }) as u64
        }
        components::extra::COMMANDS => {
            let n = p.b as usize;
            p.a = e.array(a, n, S_zgx_palette_command, |e, at| unsafe {
                g_zgx_palette_command(e, at)
            }) as u64
        }
        reactive::extra::PROVIDE => p.b = e.ptr(b) as u64,
        reactive::extra::MAP => {
            p.a = handle(e, a);
            if p.word & 1 << 17 != 0 {
                p.b = handle(e, b);
            }
            if p.word & 1 << 18 != 0 {
                p.c = handle(e, c);
            }
            e.cx.data_mut().map_word = p.word;
        }
        reactive::extra::MAP_TO => {
            let word = e.cx.data().map_word;
            if word & 1 << 19 != 0 {
                p.a = handle(e, a);
            }
            if word & 1 << 20 != 0 {
                p.b = handle(e, b);
            }
        }
        anim::extra::ANIM => {
            if is_state(p.tag) {
                p.a = handle(e, a);
            }
            p.b = handle(e, b);
        }
        _ => unsafe { by_tag(e, &mut p, a, b, c) },
    }
    p
}

/// A property's words as its tag says.
///
/// # Safety
/// As [`g_zgx_prop`]'s.
unsafe fn by_tag(e: &mut Edge, p: &mut H_zgx_prop, a: u32, b: u32, c: u32) {
    match p.tag {
        tag::STR => p.a = e.ptr(a) as u64,
        t if is_state(t) => p.a = e.handle(a) as u64,
        tag::FN if a != 0 => (p.a, p.b, p.c) = packed(e.index(), a, b, c),
        tag::GRADIENT | tag::SHADOWS => p.a = e.ptr(a) as u64,
        tag::RADIAL => {
            p.a = e.ptr(a) as u64;
            p.c = e.ptr(c) as u64;
        }
        tag::LAYERS => {
            let n = p.b as usize;
            p.a = e.array(a, n, S_rs_RawBackgroundLayer, |e, at| unsafe {
                g_rs_RawBackgroundLayer(e, at)
            }) as u64
        }
        _ => {}
    }
}

/// A property for a plugin: its text and handles the plugin's.
///
/// # Safety
/// `at` has room for a property in the plugin's memory.
pub(super) unsafe fn h_zgx_prop(e: &mut Edge, v: &H_zgx_prop, at: u32) {
    let mut p = *v;
    match p.tag {
        tag::STR => p.a = e.out(p.a as usize as *const c_void, p.b as usize, 1) as u64,
        t if is_state(t) => p.a = e.hold(p.a as usize as *const c_void) as u64,
        tag::NUM
        | tag::PERCENT
        | tag::COLOR
        | tag::TOKEN
        | tag::BOOL
        | tag::WORD
        | tag::INDEX
        | tag::PAIR
        | tag::CORNERS => {}
        _ => (p.a, p.b, p.c) = (0, 0, 0),
    }
    // SAFETY: the caller's.
    unsafe { e.wr(at, p) }
}

/// An animation's value: its text, table or function this process's.
///
/// # Safety
/// `at` holds one in the plugin's memory.
pub(super) unsafe fn g_zgx_anime_value(e: &mut Edge, at: u32) -> H_zgx_anime_value {
    let o = O_zgx_anime_value;
    // SAFETY: the caller's.
    unsafe {
        let (tag, num, text, len, ptr, data, user) = (
            e.rd::<u32>(at + o[0]),
            e.rd::<f64>(at + o[1]),
            e.rd::<u32>(at + o[2]),
            e.rd::<u64>(at + o[3]),
            e.rd::<u32>(at + o[4]),
            e.rd::<u32>(at + o[5]),
            e.rd::<u32>(at + o[6]),
        );
        let mut v = H_zgx_anime_value {
            tag,
            num,
            text: e.ptr(text),
            len: len as usize,
            ptr: std::ptr::null_mut(),
            data: std::ptr::null_mut(),
            user: std::ptr::null_mut(),
        };
        let f: Option<*mut c_void> = match tag {
            5 => Some(t_zgx_anime_clip_fn::<0> as *mut c_void),
            6 => Some(t_zgx_anime_num_fn::<0> as *mut c_void),
            7 => Some(t_zgx_anime_target_fn::<0> as *mut c_void),
            16 => Some(t_zgx_draggable_fn::<0> as *mut c_void),
            _ => None,
        };
        match f {
            Some(f) if ptr != 0 => {
                v.ptr = f;
                v.data = Calls::shared(e.plugin(), [ptr, 0, 0, 0, 0, 0, 0, 0], data, user);
            }
            Some(_) => {}
            None => v.ptr = e.handle(ptr),
        }
        v
    }
}

/// A message's argument: its text or state this process's.
///
/// # Safety
/// `at` holds one in the plugin's memory.
pub(super) unsafe fn g_zgx_message_arg(e: &mut Edge, at: u32) -> H_zgx_message_arg {
    let o = O_zgx_message_arg;
    // SAFETY: the caller's.
    unsafe {
        let name = g_zgx_str(e, at + o[0]);
        let tag = e.rd::<u8>(at + o[1]);
        let (a, b) = (e.rd::<u64>(at + o[2]), e.rd::<u64>(at + o[3]));
        let a = match tag {
            tag::STR => e.ptr(a as u32) as u64,
            t if is_state(t) => e.handle(a as u32) as u64,
            _ => a,
        };
        H_zgx_message_arg { name, tag, a, b }
    }
}
