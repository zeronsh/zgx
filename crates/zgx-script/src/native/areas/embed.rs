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
    kinds: &[
        ("TERMINAL", kind::TERMINAL),
        ("WEB_VIEW", kind::WEB_VIEW),
        ("SCENE3D", kind::SCENE3D),
    ],
    extras: &[
        ("TERM", extra::TERM),
        ("WEB", extra::WEB),
        ("WEB_SRC", extra::WEB_SRC),
        ("SOUND", extra::SOUND),
        ("SCENE", extra::SCENE),
        ("SCENE_LABEL", extra::SCENE_LABEL),
        ("SCENE_ORBIT", extra::SCENE_ORBIT),
        ("SCENE_AUTO_ROTATE", extra::SCENE_AUTO_ROTATE),
        ("SCENE_TARGET", extra::SCENE_TARGET),
        ("SCENE_ON_CLICK", extra::SCENE_ON_CLICK),
        ("SCENE_ON_HOVER", extra::SCENE_ON_HOVER),
        ("WEB_HTML", extra::WEB_HTML),
        ("WEB_BASE_URL", extra::WEB_BASE_URL),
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
    /// WebView2, WebKitGTK) drawing it, at `WEB_SRC` if given. None: a page
    /// of its own, made as it builds and closed as it goes, at `WEB_SRC` or
    /// showing `WEB_HTML`.
    pub const WEB_VIEW: u16 = AT + 1;
    /// A 3D world shown, its `SCENE` (zgx-3d's, through a GPU view): its
    /// camera the world's own, or its orbit's (`SCENE_ORBIT`). Without
    /// zgx-script's `scene3d` feature, or a world: empty.
    pub const SCENE3D: u16 = AT + 2;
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
    /// A scene's world: `tag::INDEX`, `a` a `zgx_3d::World` (zgx-c's
    /// `zgx_scene_new`, whose first field it is), live through the build; the view holds its own.
    pub const SCENE: u16 = AT + 4;
    /// A scene's accessible name: `tag::STR` ("3D scene" unsaid).
    pub const SCENE_LABEL: u16 = AT + 5;
    /// A scene's camera orbits its target, as a model viewer's: dragged,
    /// keyed, coasting. `tag::BOOL`, `word` bits: 1 it orbits, 2 not
    /// zooming, 4 not panning.
    pub const SCENE_ORBIT: u16 = AT + 6;
    /// Degrees a second an orbiting camera turns on its own: `tag::NUM`, or
    /// `tag::STATE_NUM` followed.
    pub const SCENE_AUTO_ROTATE: u16 = AT + 7;
    /// Where an orbiting camera looks, followed: `tag::FN`, `a` a
    /// [`SceneVecFn`] told `b` and `c`, run in an effect (what it reads
    /// moves the orbit's target; a pan stays until it does).
    pub const SCENE_TARGET: u16 = AT + 8;
    /// A click on a scene's object (a press let go where it began):
    /// `tag::FN`, `a` a [`SceneHitFn`] told `b`, `c`, the object hit and
    /// where (x, y, z in the world, and its distance from the camera).
    pub const SCENE_ON_CLICK: u16 = AT + 9;
    /// The object under the pointer as it changes (0 as it leaves them
    /// all): `tag::FN`, `a` a [`SceneHoverFn`] told `b`, `c` and it. Unsaid,
    /// nothing is picked as the pointer moves.
    pub const SCENE_ON_HOVER: u16 = AT + 10;
    /// What a web view without a `WEB` of its own shows: `tag::STR`, HTML,
    /// its relative URLs against `WEB_BASE_URL` (`tag::STR`).
    pub const WEB_HTML: u16 = AT + 11;
    /// `WEB_HTML`'s base URL: `tag::STR`.
    pub const WEB_BASE_URL: u16 = AT + 12;

    /// `SCENE_TARGET`'s: writes x, y, z to `out`.
    pub type SceneVecFn = unsafe extern "C" fn(
        data: *mut std::ffi::c_void,
        user: *mut std::ffi::c_void,
        out: *mut [f32; 3],
    );
    /// `SCENE_ON_CLICK`'s: the object (`zgx_3d::ObjectId::to_bits`) and the
    /// hit's x, y, z and distance.
    pub type SceneHitFn = unsafe extern "C" fn(
        data: *mut std::ffi::c_void,
        user: *mut std::ffi::c_void,
        object: u64,
        hit: *const [f32; 4],
    );
    /// `SCENE_ON_HOVER`'s: the object, or 0.
    pub type SceneHoverFn =
        unsafe extern "C" fn(data: *mut std::ffi::c_void, user: *mut std::ffi::c_void, object: u64);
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
            let src: Option<Box<dyn FnMut() -> String>> =
                match own.iter().find(|p| p.prop == extra::WEB_SRC) {
                    Some(p) if p.tag == tag::STATE_STR => {
                        // SAFETY: the caller's: a live state of a text.
                        let src = unsafe { crate::native::held::<String>(p.a) };
                        Some(Box::new(move || src.get()))
                    }
                    Some(p) if p.tag == tag::STR => {
                        // SAFETY: the caller's: text as long as it says.
                        let src = unsafe { str_of(p) }.to_string();
                        Some(Box::new(move || src.clone()))
                    }
                    _ => None,
                };
            let shown = move |web: &WebView| match src {
                Some(src) => web_view_src(web, src),
                None => web_view(web),
            };
            let given = own
                .iter()
                .find(|p| p.prop == extra::WEB && p.tag == tag::INDEX && p.a != 0);
            let view = match given {
                Some(web) => {
                    // SAFETY: the caller's: a live web view.
                    shown(unsafe { &*(web.a as usize as *const WebView) })
                }
                // A page of its own, as Luau's `ui.webview` makes without
                // `web`: its view holds it, so it closes as the view goes.
                None => {
                    let text = |prop| {
                        own.iter()
                            .find(|p| p.prop == prop && p.tag == tag::STR)
                            // SAFETY: the caller's: text as long as it says.
                            .map(|p| unsafe { str_of(p) }.to_string())
                    };
                    let (html, base_url) = (text(extra::WEB_HTML), text(extra::WEB_BASE_URL));
                    zgx::compose::component(move |cx| {
                        let web = WebView::new(&cx.runtime(), Default::default());
                        if let Some(html) = html {
                            web.load_html(html, base_url.as_deref());
                        }
                        shown(&web)
                    })
                }
            };
            Some(Made {
                view,
                kids_made: false,
            })
        }
        #[cfg(feature = "scene3d")]
        // SAFETY: the caller's.
        kind::SCENE3D => unsafe { scene3d(own) }.map(|view| Made {
            view,
            kids_made: false,
        }),
        _ => None,
    }
}

/// A scene's view: its world shown, orbited and picked as `own` says.
///
/// # Safety
/// As [`crate::native::build`]'s.
#[cfg(feature = "scene3d")]
unsafe fn scene3d(own: &[RawProp]) -> Option<View> {
    use crate::scene3d::{Orbiting, Picking, Viewing, viewed};
    use std::ffi::c_void;
    let world = own
        .iter()
        .find(|p| p.prop == extra::SCENE && p.tag == tag::INDEX && p.a != 0)?;
    // SAFETY: the caller's: a live world.
    let world = unsafe { &*(world.a as usize as *const zgx_3d::World) }.clone();
    let mut label = "3D scene".to_string();
    let (mut orbits, mut zoom, mut pan) = (false, true, true);
    let mut auto_rotate: Option<Box<dyn Fn() -> f32>> = None;
    let mut target: Option<Box<dyn Fn() -> zgx_3d::Vec3>> = None;
    let (mut click, mut hover) = (None, None);
    let called = |p: &RawProp| (p.b as usize as *mut c_void, p.c as usize as *mut c_void);
    for p in own {
        match (p.prop, p.tag) {
            // SAFETY: the caller's: text as long as it says.
            (extra::SCENE_LABEL, tag::STR) => label = unsafe { str_of(p) }.to_string(),
            (extra::SCENE_ORBIT, tag::BOOL) => {
                orbits = p.word & 1 != 0;
                zoom = p.word & 2 == 0;
                pan = p.word & 4 == 0;
            }
            (extra::SCENE_AUTO_ROTATE, tag::NUM) => {
                let rate = f64::from_bits(p.a) as f32;
                auto_rotate = Some(Box::new(move || rate));
            }
            (extra::SCENE_AUTO_ROTATE, tag::STATE_NUM) => {
                // SAFETY: the caller's: a live state of a number.
                let rate = unsafe { crate::native::held::<f64>(p.a) };
                auto_rotate = Some(Box::new(move || rate.get() as f32));
            }
            (extra::SCENE_TARGET, tag::FN) if p.a != 0 => {
                // SAFETY: the caller's: a function of this type.
                let f: extra::SceneVecFn = unsafe { std::mem::transmute(p.a as usize) };
                let (data, user) = called(p);
                target = Some(Box::new(move || {
                    let mut out = [0.; 3];
                    // SAFETY: the caller's: live as long as the view.
                    unsafe { f(data, user, &mut out) };
                    zgx_3d::Vec3::from(out)
                }));
            }
            (extra::SCENE_ON_CLICK, tag::FN) if p.a != 0 => {
                // SAFETY: the caller's: a function of this type.
                let f: extra::SceneHitFn = unsafe { std::mem::transmute(p.a as usize) };
                click = Some((f, called(p)));
            }
            (extra::SCENE_ON_HOVER, tag::FN) if p.a != 0 => {
                // SAFETY: the caller's: a function of this type.
                let f: extra::SceneHoverFn = unsafe { std::mem::transmute(p.a as usize) };
                hover = Some((f, called(p)));
            }
            _ => {}
        }
    }
    let picking = (click.is_some() || hover.is_some()).then(|| Picking {
        hovering: hover.is_some(),
        click: Box::new(move |hit: zgx_3d::Hit| {
            if let Some((f, (data, user))) = click {
                let at = [hit.point.x, hit.point.y, hit.point.z, hit.distance];
                // SAFETY: the caller's: live as long as the view.
                unsafe { f(data, user, hit.object.to_bits(), &at) };
            }
        }),
        hover: Box::new(move |object: Option<zgx_3d::ObjectId>| {
            if let Some((f, (data, user))) = hover {
                // SAFETY: the caller's: live as long as the view.
                unsafe { f(data, user, object.map_or(0, zgx_3d::ObjectId::to_bits)) };
            }
        }),
    });
    Some(zgx::compose::component(move |cx| {
        let base = world.camera();
        viewed(
            &world,
            Viewing {
                label,
                base,
                fov: None,
                position: None,
                target,
                orbit: orbits.then_some(Orbiting {
                    auto_rotate,
                    zoom,
                    pan,
                }),
                picking,
            },
            cx,
        )
    }))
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
