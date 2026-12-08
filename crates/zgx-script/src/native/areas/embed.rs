//! What zgx embeds: web views, terminals, 3D scenes, video and audio.
//!
//! Kinds `12 * kind::AREA..`, properties `0xF000 + 12 * 0x100..`: this
//! area's own, so it grows without touching another's.
use super::{Area, Made, first_extra, first_kind};
use crate::native::{RawNode, RawProp, Tree, str_of, tag};
use zgx::compose::View;

/// This area's number.
pub const AREA_NUMBER: u16 = 12;

pub(super) const AREA: Area = Area {
    name: "embed",
    number: AREA_NUMBER,
    kinds: &[("TERMINAL", kind::TERMINAL), ("WEB_VIEW", kind::WEB_VIEW)],
    extras: &[
        ("TERM", extra::TERM),
        ("WEB", extra::WEB),
        ("WEB_SRC", extra::WEB_SRC),
        ("SOUND", extra::SOUND),
    ],
};

/// This area's kinds.
pub mod kind {
    use super::{AREA_NUMBER, first_kind};
    const AT: u16 = first_kind(AREA_NUMBER);
    /// A terminal session shown, its `TERM`: the platform's terminal
    /// (Ghostty on macOS) drawing it, its shell started as it first shows.
    /// None: empty.
    pub const TERMINAL: u16 = AT;
    /// A page shown, its `WEB`: the platform's web view (WKWebView,
    /// WebView2, WebKitGTK) drawing it, at `WEB_SRC` if given. None: empty.
    pub const WEB_VIEW: u16 = AT + 1;
}
/// This area's properties.
pub mod extra {
    use super::{AREA_NUMBER, first_extra};
    const AT: u16 = first_extra(AREA_NUMBER);
    /// A terminal's session: `tag::INDEX`, `a` a `zgx::terminal::Terminal`
    /// (zgx-c's `zgx_term_terminal`), live through the build.
    pub const TERM: u16 = AT;
    /// A web view's page: `tag::INDEX`, `a` a `zgx::web_view::WebView`
    /// (zgx-c's `zgx_web_view`), live through the build.
    pub const WEB: u16 = AT + 1;
    /// Where a web view's page is: `tag::STR`, or `tag::STATE_STR` followed
    /// as it changes.
    pub const WEB_SRC: u16 = AT + 2;
    /// What plays as the node is activated (a press, Enter or Space,
    /// assistive technology's), before its click handler: `tag::FN`, `a` a
    /// `crate::native::Callback` told `b` and `c`, live as long as the view
    /// (zgx-c's `zgx_sound_activate`, or the app's choosing one).
    pub const SOUND: u16 = AT + 3;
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
        kind::TERMINAL => {
            let term = own
                .iter()
                .find(|p| p.prop == extra::TERM && p.tag == tag::INDEX && p.a != 0)?;
            // SAFETY: the caller's: a live terminal.
            let term = unsafe { &*(term.a as usize as *const zgx::terminal::Terminal) };
            Some(Made {
                view: zgx::terminal::terminal(term),
                kids_made: false,
            })
        }
        kind::WEB_VIEW => {
            use zgx::web_view::{WebView, web_view, web_view_src};
            let web = own
                .iter()
                .find(|p| p.prop == extra::WEB && p.tag == tag::INDEX && p.a != 0)?;
            // SAFETY: the caller's: a live web view.
            let web = unsafe { &*(web.a as usize as *const WebView) };
            let src = own.iter().find(|p| p.prop == extra::WEB_SRC);
            let view = match src {
                Some(p) if p.tag == tag::STATE_STR => {
                    // SAFETY: the caller's: a live state of a text.
                    let src = unsafe { crate::native::held::<String>(p.a) };
                    web_view_src(web, move || src.get())
                }
                Some(p) if p.tag == tag::STR => {
                    // SAFETY: the caller's: text as long as it says.
                    let src = unsafe { str_of(p) }.to_string();
                    web_view_src(web, move || src.clone())
                }
                _ => web_view(web),
            };
            Some(Made {
                view,
                kids_made: false,
            })
        }
        _ => None,
    }
}

/// `view` given this area's properties among its node's (`own`).
///
/// # Safety
/// As [`crate::native::build`]'s.
pub(super) unsafe fn apply(mut view: View, own: &[RawProp]) -> View {
    for p in own {
        if p.prop == extra::SOUND && p.tag == tag::FN && p.a != 0 {
            // SAFETY: the caller's: a function of this type, as wide as `usize`.
            let f: crate::native::Callback = unsafe { std::mem::transmute(p.a as usize) };
            let (data, user) = (
                p.b as usize as *mut std::ffi::c_void,
                p.c as usize as *mut _,
            );
            // SAFETY: the caller's: live as long as the view.
            view = view.before_click(move || unsafe { f(data, user) });
        }
    }
    view
}
