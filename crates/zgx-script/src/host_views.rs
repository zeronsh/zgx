//! Views the host makes in Rust, shown where a script puts `ui.host_view { name = "..." }`: in the script's
//! tree, so they lay out, clip and stack like its own elements, under its popups and dialogs.
use std::{cell::RefCell, collections::HashMap, rc::Rc};
use zgx::compose::{View, prelude::*};

type Factory = Rc<dyn Fn() -> View>;

/// Kept by the node a host's view mounts as: what is in it is the host's,
/// not the script's that shows it (`controls`).
pub(crate) struct HostView;

thread_local! {
    static VIEWS: RefCell<HashMap<String, Factory>> = RefCell::default();
}

/// The name a wrap's `el` has (`ui.contribute { wrap }`): no host's view,
/// the element the wrap holds (`Original`).
pub(crate) const ORIGINAL: &str = "\0original";
/// What a wrap's `el` lowers to: the element as the layers beneath leave
/// it, provided around the wrap's node.
pub(crate) struct Original(pub Factory);
/// Registers what `ui.host_view { name = name }` shows: `make` runs each time such an element mounts.
pub fn host_view(name: impl Into<String>, make: impl Fn() -> View + 'static) {
    VIEWS.with(|views| views.borrow_mut().insert(name.into(), Rc::new(make)));
}

pub(crate) fn view(name: &str) -> View {
    if name == ORIGINAL {
        return component(|cx| match cx.try_service::<Original>() {
            Some(original) => (original.0)(),
            None => div(),
        });
    }
    let make = VIEWS.with(|views| views.borrow().get(name).cloned());
    match make {
        Some(make) => make().on_mount(|handle| handle.retain(HostView)),
        None => div(),
    }
}
