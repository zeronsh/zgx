//! The windows a page's scripts declare (`ui.window`, `ui.windows`), shown
//! as panels over the page (`show_panel`), as a desktop opens each in a
//! window of its own.
use crate::mount::{Mounted, Panel, open_panel};
use std::{cell::RefCell, collections::HashMap, rc::Rc};
use zgx::reactive::Effect;
use zgx_script::{ScriptHost, Value};

/// Shows the windows `host`'s scripts declare as panels over the page,
/// beside `view` (the script's, mounted) and in its scope, while what this
/// gives lives: each open while its `open` state is true, closed as it
/// turns false or its item goes, and its state set false as the person
/// closes it. Its content is `host.window_view(id)`, its title and size the
/// declaration's. Its own state (`win.shown`, `win.size`) says it shows, at
/// its size. None once `view` is unmounted.
#[doc(hidden)]
pub fn show_windows(view: &Mounted, host: &ScriptHost) -> Option<Effect> {
    let (scope, root) = view.panel_host()?;
    let runtime = scope.runtime().clone();
    let open: Rc<RefCell<HashMap<String, Panel>>> = Rc::default();
    let (list, host) = (host.windows(), host.clone());
    let quiet = runtime.clone();
    Some(runtime.effect(move || {
        let windows = list.get();
        // Gone from the list (an item's window, its item let go): closed.
        let gone: Vec<String> = (open.borrow().keys())
            .filter(|id| !windows.iter().any(|w| &w.id == *id))
            .cloned()
            .collect();
        for id in gone {
            if let Some(panel) = open.borrow_mut().remove(&id) {
                quiet.untracked(|| panel.close());
            }
        }
        for window in windows {
            let wanted = window.open.get().truthy();
            let shown = (open.borrow().get(&window.id)).is_some_and(Panel::is_open);
            if wanted && !shown {
                let (view_host, id) = (host.clone(), window.id.clone());
                let (width, height) = (window.width as f32, window.height as f32);
                let own = host.window_extras(&window.id).state;
                let panel = quiet.untracked(|| {
                    open_panel(&scope, root, window.title.clone(), width, height, |_| {
                        view_host.window_view(&id)
                    })
                });
                if let Some(own) = own {
                    own.shown.set(Value::Bool(true));
                    own.size.set(zgx_script::window_size_value(width, height));
                }
                let state = window.open.clone();
                panel.on_closed(move || {
                    if state.with_untracked(Value::truthy) {
                        state.set(Value::Bool(false));
                    }
                });
                open.borrow_mut().insert(window.id.clone(), panel);
            } else if !wanted
                && shown
                && let Some(panel) = open.borrow_mut().remove(&window.id)
            {
                quiet.untracked(|| panel.close());
            }
        }
    }))
}
