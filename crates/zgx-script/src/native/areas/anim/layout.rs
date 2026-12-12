//! Layout animations for an app's interface, as a script's (Luau's
//! `layout`, `layout_id`; `crate::motion`): a box whose size eases to its
//! content's, a node whose moves ease, a shared element moving from where
//! the last with its id showed. On the compositor: no layout pass and no
//! app code a frame, the engine asking for frames only while one moves.
use super::extra;
use crate::{
    element::Element,
    motion::{LayoutIds, Mover, Timing, track},
    native::{RawProp, str_of, tag},
    node::LayoutAnim,
};
use std::rc::Rc;
use zgx::compose::View;

thread_local! {
    /// The app's mounted `layout_id` nodes (a script's are its VM's).
    static IDS: LayoutIds = LayoutIds::default();
}
/// `f` on the app's mounted `layout_id`s.
pub(crate) fn with_ids<R>(f: impl FnOnce(&LayoutIds) -> R) -> R {
    IDS.with(f)
}

/// Whether `prop` is one of the layout animation's.
pub(super) fn is_layout(prop: u16) -> bool {
    (extra::LAYOUT..=extra::LAYOUT_ID).contains(&prop)
}

/// The node's layout animation, made as its first option is read: any of
/// them alone animates its height, as Luau's do.
fn given(layout: &mut Option<LayoutAnim>) -> &mut LayoutAnim {
    layout.get_or_insert(LayoutAnim {
        width: false,
        height: true,
        position: false,
        duration: None,
        ease: None,
        enter: false,
        clip: false,
        hit: false,
    })
}

/// `view` animating its layout as its node's properties (`own`) say.
///
/// # Safety
/// `own`'s texts are live for the call.
pub(super) unsafe fn apply(view: View, own: &[RawProp]) -> View {
    let mut layout: Option<LayoutAnim> = None;
    let mut id: Option<Rc<str>> = None;
    for p in own {
        match p.prop {
            extra::LAYOUT => {
                let l = given(&mut layout);
                (l.width, l.height, l.position) = match p.word {
                    1 => (false, true, false),
                    2 => (true, false, false),
                    3 => (true, true, false),
                    4 => (false, false, true),
                    _ => (false, false, false),
                };
            }
            extra::LAYOUT_DURATION => {
                let ms = f64::from_bits(p.a);
                if p.tag == tag::NUM && ms.is_finite() && ms >= 0. {
                    given(&mut layout).duration = Some(ms);
                }
            }
            extra::LAYOUT_EASE if p.tag == tag::STR => {
                // SAFETY: the caller's.
                match crate::anime::ease::Ease::parse(unsafe { str_of(p) }) {
                    Ok(ease) => given(&mut layout).ease = Some(ease),
                    Err(why) => eprintln!("zgx: layout_ease: {why}"),
                }
            }
            extra::LAYOUT_ENTER => given(&mut layout).enter = p.word != 0,
            extra::LAYOUT_CLIP => given(&mut layout).clip = p.word != 0,
            // SAFETY: the caller's.
            extra::LAYOUT_ID if p.tag == tag::STR => id = Some(Rc::from(unsafe { str_of(p) })),
            _ => {}
        }
    }
    // Built as it mounts: an app's tree is built before its interface
    // shows, so the runtime its element lives in is the component's.
    zgx::compose::component(move |cx| {
        let runtime = cx.runtime();
        // The engine its moves play on, made as it mounts: made at its
        // first move instead, the trees built before it would be built
        // again then (`anime::engine`), this one with them, its move lost.
        if let Err(why) = super::anime::engine() {
            eprintln!("zgx: layout: {why}");
        }
        animated(view, layout, id, &runtime)
    })
}

/// `view` with its layout animation, in `runtime`.
fn animated(
    mut view: View,
    layout: Option<LayoutAnim>,
    id: Option<Rc<str>>,
    runtime: &zgx::reactive::Runtime,
) -> View {
    let sizes = layout.as_ref().is_some_and(|l| l.width || l.height);
    if id.is_some() || layout.as_ref().is_some_and(|l| l.position) {
        // Moves animate through an element the app can't name, on the node
        // itself; a size box's are measured against the box's parent.
        let element = Element::new(runtime, None, Rc::new([]), "layout");
        let styled = element.clone();
        let timing = Timing {
            ease: layout.as_ref().and_then(|l| l.ease.clone()),
            duration: layout.as_ref().and_then(|l| l.duration),
        };
        let depth = if sizes { 2 } else { 0 };
        view = view
            .reactive_style(move || crate::lower::with_animated(&styled, Vec::new()))
            .on_mount(move |handle| {
                element.attach(handle.clone());
                track(&element, &handle, id, timing, depth, Mover::App);
            });
    }
    match layout {
        Some(layout) if sizes => crate::lower::layout_box(view, &layout, Mover::App, runtime, None),
        _ => view,
    }
}
