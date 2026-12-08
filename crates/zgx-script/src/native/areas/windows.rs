//! Windows: several, their title bars, popups, drags between them, tray and app menus, native host views.
//!
//! Kinds `10 * kind::AREA..`, properties `0xF000 + 10 * 0x100..`: this
//! area's own, so it grows without touching another's.
//!
//! Windows themselves are zgx-c's (`crates/zgx-c/src/windows.rs`): what
//! is made here is what shows in a tree, a view the host made in Rust
//! (`ui.host_view`, the app's rendered menu bar among them).
use super::{Area, Made, first_extra, first_kind};
use crate::native::{RawNode, RawProp, Tree, str_of, tag};
use zgx::compose::View;

/// This area's number.
pub const AREA_NUMBER: u16 = 10;

pub(super) const AREA: Area = Area {
    name: "windows",
    number: AREA_NUMBER,
    kinds: &[
        ("HOST_VIEW", kind::HOST_VIEW),
        ("NATIVE_SURFACE", kind::NATIVE_SURFACE),
    ],
    extras: &[
        ("HOST_VIEW_NAME", extra::HOST_VIEW_NAME),
        ("SURFACE", extra::SURFACE),
    ],
};

/// This area's kinds.
pub mod kind {
    use super::{AREA_NUMBER, first_kind};
    const AT: u16 = first_kind(AREA_NUMBER);
    /// A view the host made in Rust, registered by its `HOST_VIEW_NAME`
    /// (`zgx_script::host_view`): laid out, clipped and stacked as the
    /// tree's own, under its popups. Nothing registered: empty.
    pub const HOST_VIEW: u16 = AT;
    /// A CoreVideo frame shown as it is, its pixels never copied
    /// (`zgx::compose::native_surface`; macOS): its `SURFACE`, its
    /// accessible name `crate::native::extra::LABEL`. Elsewhere, or for a
    /// frame zgx can't show (not BGRA or full-range NV12, not
    /// IOSurface-backed), empty.
    pub const NATIVE_SURFACE: u16 = AT + 1;
}
/// This area's properties.
pub mod extra {
    use super::{AREA_NUMBER, first_extra};
    const AT: u16 = first_extra(AREA_NUMBER);
    /// What a host view is registered as (text).
    pub const HOST_VIEW_NAME: u16 = AT;
    /// A native surface's frame: `a` a `CVPixelBufferRef` (`tag::INDEX`),
    /// retained as long as it shows, or a whole-number state holding one
    /// (`tag::STATE_INT`), followed as it is set (a frame it can't show
    /// leaves the last).
    pub const SURFACE: u16 = AT + 1;
}

/// The view of a node of one of this area's kinds.
///
/// # Safety
/// As [`crate::native::build`]'s.
pub(super) unsafe fn made<const COMPOSED: bool>(
    _tree: &Tree,
    _at: usize,
    raw: &RawNode,
    own: &[RawProp],
) -> Option<Made> {
    match raw.kind {
        kind::HOST_VIEW => {
            let name = own
                .iter()
                .find(|p| p.prop == extra::HOST_VIEW_NAME && p.tag == tag::STR)
                // SAFETY: the caller's.
                .map_or("", |p| unsafe { str_of(p) });
            Some(Made {
                view: crate::host_views::view(name),
                kids_made: false,
            })
        }
        kind::NATIVE_SURFACE => Some(Made {
            // SAFETY: the caller's.
            view: unsafe { surface(own) }?,
            kids_made: false,
        }),
        _ => None,
    }
}

/// A native surface's view, from its `SURFACE` and label.
///
/// # Safety
/// As [`crate::native::build`]'s: a buffer given is live for the call, a
/// state as long as the view.
#[cfg(target_os = "macos")]
unsafe fn surface(own: &[RawProp]) -> Option<View> {
    use std::rc::Rc;
    use zgx::native_surface::NativeSurface;
    let mut label = "";
    let mut source = None;
    for p in own {
        match (p.prop, p.tag) {
            // SAFETY: the caller's.
            (crate::native::extra::LABEL, tag::STR) => label = unsafe { str_of(p) },
            (extra::SURFACE, tag::INDEX | tag::STATE_INT) => source = Some(*p),
            _ => {}
        }
    }
    let source = source?;
    // SAFETY (each): the caller's: a live buffer.
    let adopt = |raw: i64| unsafe { NativeSurface::from_raw(raw as usize as *mut _) }.ok();
    if source.tag == tag::INDEX {
        let made = Rc::new(adopt(source.a as i64)?);
        return Some(zgx::compose::native_surface(label, made));
    }
    // SAFETY: the caller's.
    let state = unsafe { crate::native::held::<i64>(source.a) };
    let mut last = Rc::new(state.with_untracked(|raw| adopt(*raw))?);
    let mut adopted = state.with_untracked(|raw| *raw);
    Some(zgx::compose::native_surface_signal(label, move || {
        let raw = state.get();
        if raw != adopted
            && let Some(made) = adopt(raw)
        {
            (last, adopted) = (Rc::new(made), raw);
        }
        last.clone()
    }))
}
#[cfg(not(target_os = "macos"))]
unsafe fn surface(_: &[RawProp]) -> Option<View> {
    None
}

/// `view` given this area's properties among its node's (`own`).
///
/// # Safety
/// As [`crate::native::build`]'s.
pub(super) unsafe fn apply(view: View, _own: &[RawProp]) -> View {
    view
}
