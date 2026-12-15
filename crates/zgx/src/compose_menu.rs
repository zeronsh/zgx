//! Retained menu keyboard navigation and trigger metadata.
use crate::{
    input::{EventPhase, InputEvent, Key, PointerButton},
    reactive::Signal,
    scene::NodeId,
    semantics::{PopupKind, Role},
    widgets::Ui,
};
use std::{
    cell::{Cell, RefCell},
    rc::{Rc, Weak},
    time::Duration,
};
pub(crate) struct MenuContext {
    pub open: Signal<bool>,
    pub parent: Option<Rc<MenuContext>>,
    pub panel: Cell<Option<NodeId>>,
    overlay: Cell<Option<NodeId>>,
    trigger: Option<NodeId>,
    submenu: bool,
    children: RefCell<Vec<Weak<MenuContext>>>,
    /// What the pointer resting on an item will do (`hover_item`): dropped
    /// as it moves off the item, which cancels it.
    hover: RefCell<Option<crate::compose::TaskToken>>,
    /// The task runner its items were given, which times them.
    runner: RefCell<Option<Rc<crate::compose::TaskRunner>>>,
    /// The last two places the pointer moved to over its items, the latest
    /// first: where it came from as it enters another (`aiming`).
    trail: Cell<[Option<(f32, f32)>; 2]>,
}
impl MenuContext {
    pub(crate) fn new(
        open: Signal<bool>,
        parent: Option<Rc<MenuContext>>,
        trigger: Option<NodeId>,
        submenu: bool,
    ) -> Rc<Self> {
        let context = Rc::new(Self {
            open,
            parent,
            panel: Cell::new(None),
            overlay: Cell::new(None),
            trigger,
            submenu,
            children: RefCell::new(Vec::new()),
            hover: RefCell::new(None),
            runner: RefCell::new(None),
            trail: Cell::new([None; 2]),
        });
        if let Some(parent) = &context.parent {
            let mut children = parent.children.borrow_mut();
            children.retain(|child| child.strong_count() > 0);
            children.push(Rc::downgrade(&context));
        }
        context
    }
    /// Close this menu's open submenus but `keep` (the one the pointer
    /// moved onto), as moving over another item does.
    pub(crate) fn close_children(&self, keep: Option<&Signal<bool>>) {
        let children: Vec<Rc<MenuContext>> = self
            .children
            .borrow()
            .iter()
            .filter_map(Weak::upgrade)
            .collect();
        for child in children {
            if keep.is_none_or(|keep| !keep.same(&child.open)) && child.open.with_untracked(|o| *o)
            {
                child.open.set(false);
            }
        }
    }
    /// The task runner that times what resting on its items does.
    pub(crate) fn set_runner(&self, runner: &Rc<crate::compose::TaskRunner>) {
        let mut current = self.runner.borrow_mut();
        if current.is_none() {
            *current = Some(runner.clone());
        }
    }
    /// The pointer moved to `at` over one of its items.
    pub(crate) fn pointer_moved(&self, at: (f32, f32)) {
        let [last, _] = self.trail.get();
        if last != Some(at) {
            self.trail.set([Some(at), last]);
        }
    }
    /// The pointer (`by_key`: the keyboard) moved onto an item of this menu
    /// (`trigger`: the submenu it opens, if it does): its other submenus
    /// close and its own opens, each at once or as long after as the
    /// platform's menus wait (`hover_plan`). Moving off it first cancels
    /// what hasn't happened yet (`leave_item`); with no task runner it all
    /// happens at once.
    pub(crate) fn hover_item(
        self: &Rc<Self>,
        ui: &Ui,
        trigger: Option<&Signal<bool>>,
        by_key: bool,
    ) {
        let pending = self.hover.borrow_mut().take();
        drop(pending);
        let open_other = self
            .children
            .borrow()
            .iter()
            .filter_map(Weak::upgrade)
            .find(|child| {
                trigger.is_none_or(|trigger| !trigger.same(&child.open))
                    && child.open.with_untracked(|o| *o)
            });
        let opens = trigger.is_some_and(|trigger| !trigger.with_untracked(|o| *o));
        if open_other.is_none() && !opens {
            return;
        }
        let aiming = !by_key
            && cfg!(target_os = "macos")
            && open_other
                .as_ref()
                .is_some_and(|other| self.aiming(ui, other));
        let plan = hover_plan(open_other.is_some(), aiming);
        let menu = Rc::downgrade(self);
        let keep = trigger.cloned();
        let close = move || {
            if let Some(menu) = menu.upgrade() {
                menu.close_children(keep.as_ref());
            }
        };
        let open = trigger.filter(|_| opens).cloned();
        // Opened under the keyboard's highlight, focus stays on the item
        // until Right goes in, as AppKit's highlight does.
        let (weak, item) = (ui.downgrade(), by_key.then(|| ui.input.focused()).flatten());
        let open = open.map(|open| {
            move || {
                open.set(true);
                if let Some(item) = item
                    && let Some(ui) = weak.upgrade()
                {
                    ui.input.focus(&ui.scene, Some(item));
                }
            }
        });
        let runner = self.runner.borrow().clone();
        let Some(runner) = runner.filter(|_| !plan.close.is_zero() || !plan.open.is_zero()) else {
            close();
            if let Some(open) = open {
                open();
            }
            return;
        };
        if plan.close.is_zero() {
            close();
        }
        let task = runner.spawn(Box::pin(async move {
            if !plan.close.is_zero() {
                crate::timer::sleep(plan.close).await;
                close();
            }
            if let Some(open) = open {
                crate::timer::sleep(plan.open.saturating_sub(plan.close)).await;
                open();
            }
        }));
        *self.hover.borrow_mut() = Some(task);
    }
    /// Whether the pointer is heading for the open submenu `other`: where it
    /// is now lies in the triangle between where it came from and the
    /// submenu's nearer side, as AppKit's menus tell a pointer aiming at a
    /// submenu across its siblings from one moving on.
    fn aiming(&self, ui: &Ui, other: &MenuContext) -> bool {
        let (Some(now), Some(panel)) = (ui.input.pointer(), other.panel.get()) else {
            return false;
        };
        let from = match self.trail.get() {
            [Some(last), previous] if last == now => previous,
            [last, _] => last,
        };
        let Some(from) = from else { return false };
        let b = {
            let scene = ui.scene.borrow();
            if !scene.contains(panel) {
                return false;
            }
            scene.bounds(panel)
        };
        let side = if b.x >= from.0 { b.x } else { b.x + b.width };
        in_triangle(now, from, (side, b.y), (side, b.y + b.height))
    }
    /// The pointer moved off an item: what resting on it would do is not.
    pub(crate) fn leave_item(&self) {
        let pending = self.hover.borrow_mut().take();
        drop(pending);
    }
    /// Focus the first enabled item of this menu's open submenu `open`.
    pub(crate) fn focus_submenu(&self, ui: &Ui, open: &Signal<bool>) {
        let panel = self
            .children
            .borrow()
            .iter()
            .filter_map(Weak::upgrade)
            .find(|child| child.open.same(open))
            .and_then(|child| child.panel.get());
        if let Some(first) = panel.and_then(|panel| items(ui, panel).first().copied()) {
            ui.input.focus(&ui.scene, Some(first));
        }
    }
    pub(crate) fn close_chain(&self) {
        self.open.set(false);
        if let Some(parent) = &self.parent {
            parent.close_chain();
        }
    }
}
/// When an item the pointer moved onto (or the keyboard, on macOS) closes
/// another open submenu (`close`, with `others_open`) and opens its own
/// (`open`), from the moment it got there.
#[derive(Clone, Copy)]
struct HoverPlan {
    close: Duration,
    open: Duration,
}
/// The platform's menus' timing:
/// - Windows' wait the system's menu show delay, 400 ms unless changed
///   (`SPI_GETMENUSHOWDELAY`; WPF's `MenuItem` waits `MenuShowDelay` to
///   open a submenu and to close a sibling's).
/// - GTK's open a submenu at once but wait 80 ms while another is open
///   (`gtkmodelbutton.c`, `OPEN_TIMEOUT`), so a pointer crossing an item on
///   its way into the open one keeps it.
/// - AppKit's (measured: `scripts/macos_menu_survey.py`) open a submenu
///   200 ms after its item is highlighted; an open one closes at once as
///   the pointer moves on, unless it is `aiming` at it, when the item it
///   crosses takes over only after those 200 ms (and its own submenu opens
///   200 ms later).
fn hover_plan(others_open: bool, aiming: bool) -> HoverPlan {
    let ms = Duration::from_millis;
    if cfg!(windows) {
        HoverPlan {
            close: ms(400),
            open: ms(400),
        }
    } else if cfg!(target_os = "macos") {
        let close = if aiming { ms(200) } else { Duration::ZERO };
        HoverPlan {
            close,
            open: close + ms(200),
        }
    } else if others_open {
        HoverPlan {
            close: ms(80),
            open: ms(80),
        }
    } else {
        HoverPlan {
            close: Duration::ZERO,
            open: Duration::ZERO,
        }
    }
}
/// Whether `p` lies in the triangle `a`, `b`, `c` (its edges included).
fn in_triangle(p: (f32, f32), a: (f32, f32), b: (f32, f32), c: (f32, f32)) -> bool {
    let side = |u: (f32, f32), v: (f32, f32)| (v.0 - u.0) * (p.1 - u.1) - (v.1 - u.1) * (p.0 - u.0);
    let (ab, bc, ca) = (side(a, b), side(b, c), side(c, a));
    (ab >= 0. && bc >= 0. && ca >= 0.) || (ab <= 0. && bc <= 0. && ca <= 0.)
}
/// Of a menu's `items`, those whose mnemonic is `typed` (either case).
fn keyed_items(ui: &Ui, items: &[NodeId], typed: &str) -> Vec<NodeId> {
    let mut chars = typed.chars();
    let Some(typed) = chars.next().filter(|_| chars.next().is_none()) else {
        return Vec::new();
    };
    let semantics = ui.semantics.borrow();
    items
        .iter()
        .copied()
        .filter(|item| {
            semantics
                .get(*item)
                .and_then(|node| node.access_key)
                .is_some_and(|key| key.to_lowercase().eq(typed.to_lowercase()))
        })
        .collect()
}
/// A menu panel's enabled items, in order.
fn items(ui: &Ui, panel: NodeId) -> Vec<NodeId> {
    let scene = ui.scene.borrow();
    let semantics = ui.semantics.borrow();
    let mut pending = scene
        .children(panel)
        .iter()
        .rev()
        .copied()
        .collect::<Vec<_>>();
    let mut items = Vec::new();
    while let Some(node) = pending.pop() {
        if semantics
            .get(node)
            .is_some_and(|node| node.role == Role::MenuItem)
            && ui.input.is_enabled(&scene, node)
        {
            items.push(node);
        }
        pending.extend(scene.children(node).iter().rev().copied());
    }
    items
}
pub(crate) fn mount(
    ui: &mut Ui,
    panel: NodeId,
    menu: Rc<MenuContext>,
    anchor: NodeId,
    overlay: NodeId,
    dismiss_backdrop: bool,
) {
    menu.overlay.set(Some(overlay));
    if menu.submenu {
        let current = menu.clone();
        ui.bind(panel, move || {
            if !current.open.get() {
                return;
            }
            let siblings = current
                .parent
                .as_ref()
                .map(|parent| {
                    parent
                        .children
                        .borrow()
                        .iter()
                        .filter_map(Weak::upgrade)
                        .filter(|child| !Rc::ptr_eq(child, &current))
                        .collect::<Vec<_>>()
                })
                .unwrap_or_default();
            for sibling in siblings {
                sibling.open.set(false);
            }
        });
    }
    // The keyboard working the menus (`Ui::keyboard_cues`): from the first
    // opening from the keyboard until it closes, or goes.
    if !menu.submenu {
        struct Done(Signal<bool>);
        impl Drop for Done {
            fn drop(&mut self) {
                if self.0.with_untracked(|cues| *cues) {
                    self.0.set(false);
                }
            }
        }
        let (open, cues, input) = (menu.open.clone(), ui.keyboard_cues(), ui.input.clone());
        ui.bind(panel, move || {
            let keyboard = open.get() && input.focus_visible_now();
            if cues.with_untracked(|cues| *cues) != keyboard {
                cues.set(keyboard);
            }
        });
        ui.retain(panel, Done(ui.keyboard_cues()));
    }
    let search = Rc::new(RefCell::new(crate::typeahead::Typeahead::default()));
    let reset = search.clone();
    let open = menu.open.clone();
    let semantics = ui.semantics.clone();
    ui.bind(panel, move || {
        let expanded = open.get();
        reset.borrow_mut().reset();
        semantics.borrow_mut().update(anchor, |node| {
            node.has_popup = Some(PopupKind::Menu);
            node.expanded = Some(expanded);
        });
    });
    let weak = ui.downgrade();
    ui.on_event(overlay, false, move |cx| {
        if cx.phase == EventPhase::Capture || cx.default_prevented() {
            return;
        }
        if cx.phase == EventPhase::Target
            && cx.target == overlay
            && let InputEvent::PointerDown {
                x,
                y,
                button: PointerButton::Primary,
            } = cx.event
        {
            if let Some(ui) = weak.upgrade() {
                let mut ancestor = menu.parent.clone();
                let mut destination = None;
                while let Some(parent) = ancestor {
                    if parent.open.get()
                        && let Some(panel) = parent.panel.get()
                    {
                        let scene = ui.scene.borrow();
                        if scene.contains(panel) {
                            let bounds = scene.bounds(panel);
                            if x >= bounds.x
                                && y >= bounds.y
                                && x < bounds.x + bounds.width
                                && y < bounds.y + bounds.height
                            {
                                destination = Some(parent.clone());
                                break;
                            }
                        }
                    }
                    ancestor = parent.parent.clone();
                }
                if destination.is_none() && !dismiss_backdrop {
                    cx.prevent_default();
                    cx.stop_propagation();
                    return;
                }
                let mut closing = Some(menu.clone());
                while let Some(current) = closing {
                    if destination
                        .as_ref()
                        .is_some_and(|target| Rc::ptr_eq(target, &current))
                    {
                        break;
                    }
                    current.open.set(false);
                    if let Some(overlay) = current.overlay.get() {
                        crate::compose_modal::deactivate(&ui, overlay);
                    }
                    closing = current.parent.clone();
                }
                if let Some(parent) = destination
                    && parent.open.get()
                    && parent.overlay.get() == ui.input.focus_scope()
                    && parent
                        .panel
                        .get()
                        .is_some_and(|panel| ui.scene.borrow().contains(panel))
                {
                    ui.input.dispatch(&ui.scene, cx.event.clone());
                }
            }
            cx.prevent_default();
            cx.stop_propagation();
            return;
        }
        let InputEvent::KeyDown { key, modifiers, .. } = &cx.event else {
            return;
        };
        if *key == Key::Tab {
            menu.close_chain();
            cx.stop_propagation();
            return;
        }
        let Some(ui) = weak.upgrade() else {
            return;
        };
        let cues = ui.keyboard_cues();
        if !cues.with_untracked(|cues| *cues) {
            cues.set(true);
        }
        // Escape in a submenu: on Linux and macOS every menu of the chain
        // closes, as GTK's popover menus cascade (`cascade_popdown`, focus
        // back where the first opened from) and AppKit's close (measured):
        // the submenus here, then the first as its own Escape does. On
        // Windows the submenu alone, as Win32's and WPF's (the overlay's
        // own Escape).
        if *key == Key::Escape && menu.submenu && !cfg!(windows) {
            let mut closing = Some(menu.clone());
            while let Some(current) = closing {
                if current.parent.is_none() {
                    break;
                }
                current.open.set(false);
                if let Some(overlay) = current.overlay.get() {
                    crate::compose_modal::deactivate(&ui, overlay);
                }
                closing = current.parent.clone();
            }
            cx.prevent_default();
            cx.stop_propagation();
            ui.input.dispatch(&ui.scene, cx.event.clone());
            return;
        }
        if cx.target != panel
            && cx.target != overlay
            && !ui
                .semantics
                .borrow()
                .get(cx.target)
                .is_some_and(|node| node.role == Role::MenuItem)
        {
            return;
        }
        // A submenu opens towards the line's end: right to left, the left.
        // The panels are in an overlay; the menu's own trigger says which
        // way its text runs.
        let root = {
            let mut root = menu.clone();
            while let Some(parent) = root.parent.clone() {
                root = parent;
            }
            root
        };
        let rtl = {
            let scene = ui.scene.borrow();
            root.trigger
                .filter(|t| scene.contains(*t))
                .is_some_and(|t| scene.direction(t) == crate::scene::Direction::Rtl)
        };
        let (back, into) = if rtl {
            (Key::ArrowRight, Key::ArrowLeft)
        } else {
            (Key::ArrowLeft, Key::ArrowRight)
        };
        // In a menu bar's menu, the arrows away from a submenu go to the
        // bar's next menu, opened, as Win32's, GTK's and AppKit's do.
        let to_neighbour = |forward: bool| {
            let trigger = root.trigger?;
            let next = bar_neighbour(&ui, trigger, forward)?;
            menu.close_chain();
            ui.input.focus(&ui.scene, Some(next));
            ui.input.dispatch_to(&ui.scene, next, InputEvent::Activate);
            Some(())
        };
        if *key == back && !menu.submenu {
            if to_neighbour(false).is_some() {
                cx.prevent_default();
                cx.stop_propagation();
            }
            return;
        }
        if *key == back && menu.submenu {
            menu.open.set(false);
            if let Some(trigger) = menu.trigger {
                ui.input.focus(&ui.scene, Some(trigger));
            }
            cx.prevent_default();
            cx.stop_propagation();
            return;
        }
        if *key == into {
            let child = menu
                .children
                .borrow()
                .iter()
                .filter_map(Weak::upgrade)
                .find(|child| child.submenu && child.trigger == Some(cx.target));
            if let Some(child) = child {
                // Open already (AppKit's, under the keyboard's highlight),
                // focus goes in, as opening it does.
                if child.open.with_untracked(|open| *open) {
                    menu.focus_submenu(&ui, &child.open);
                }
                child.open.set(true);
                cx.prevent_default();
                cx.stop_propagation();
            } else if to_neighbour(true).is_some() {
                cx.prevent_default();
                cx.stop_propagation();
            }
            return;
        }
        let items = items(&ui, panel);
        if items.is_empty() {
            return;
        }
        let current = items
            .iter()
            .position(|node| Some(*node) == ui.input.focused());
        // A mnemonic typed off macOS (with Alt too): its one item chosen (a
        // submenu's opened), or of several sharing it the next, as Win32's
        // (`WM_MENUCHAR`), WPF's (`AccessKeyManager`'s `IsMultiple`) and
        // GTK's do. None has it: typeahead finds one, Alt and a letter
        // nothing.
        if !cfg!(target_os = "macos")
            && let Key::Character(text) = key
            && !modifiers.control
            && !modifiers.meta
        {
            let keyed = keyed_items(&ui, &items, text);
            match keyed.as_slice() {
                // Alt and a menu bar's item's: that menu, opened, as
                // Win32's and GTK's bars go over to it.
                [] if modifiers.alt => {
                    let other = root.trigger.and_then(|trigger| {
                        let bar = bar_items(&ui, trigger);
                        keyed_items(&ui, &bar, text)
                            .into_iter()
                            .find(|item| *item != trigger)
                    });
                    if let Some(other) = other {
                        menu.close_chain();
                        ui.input.focus(&ui.scene, Some(other));
                        ui.input.dispatch_to(&ui.scene, other, InputEvent::Activate);
                        cx.prevent_default();
                        cx.stop_propagation();
                    }
                    return;
                }
                [] => {}
                [only] => {
                    let only = *only;
                    ui.input.focus(&ui.scene, Some(only));
                    cx.prevent_default();
                    cx.stop_propagation();
                    ui.input.dispatch_to(&ui.scene, only, InputEvent::Activate);
                    return;
                }
                many => {
                    let next = many
                        .iter()
                        .copied()
                        .find(|node| {
                            let index = items.iter().position(|i| i == node);
                            current.is_some_and(|c| index > Some(c))
                        })
                        .unwrap_or(many[0]);
                    ui.input.focus(&ui.scene, Some(next));
                    cx.prevent_default();
                    cx.stop_propagation();
                    return;
                }
            }
        }
        let target = match key {
            Key::ArrowDown => Some(items[current.map_or(0, |index| (index + 1) % items.len())]),
            Key::ArrowUp => Some(
                items[current.map_or(items.len() - 1, |index| {
                    (index + items.len() - 1) % items.len()
                })],
            ),
            Key::Home => Some(items[0]),
            Key::End => items.last().copied(),
            Key::Character(text) if !modifiers.control && !modifiers.alt && !modifiers.meta => {
                if crate::typeahead::bounded_prefix(text).is_none() {
                    return;
                }
                let semantics = ui.semantics.borrow();
                let found = search
                    .borrow_mut()
                    .find(text, items.len(), current, |index| {
                        semantics
                            .get(items[index])
                            .map(|node| node.label.as_str().to_owned())
                    });
                found.map(|index| items[index])
            }
            _ => return,
        };
        if let Some(target) = target {
            ui.input.focus(&ui.scene, Some(target));
            // AppKit's menus open an item's submenu the keyboard moved onto
            // after the wait the pointer's does (and close another at once).
            if cfg!(target_os = "macos") {
                let trigger = menu
                    .children
                    .borrow()
                    .iter()
                    .filter_map(Weak::upgrade)
                    .find(|child| child.trigger == Some(target))
                    .map(|child| child.open.clone());
                menu.hover_item(&ui, trigger.as_ref(), true);
            }
        }
        cx.prevent_default();
        cx.stop_propagation();
    });
}

/// The item of the menu bar holding `trigger` before or after it (`forward`),
/// round its ends; none if it isn't in a menu bar of two or more.
fn bar_neighbour(ui: &Ui, trigger: NodeId, forward: bool) -> Option<NodeId> {
    let items = bar_items(ui, trigger);
    let at = items.iter().position(|node| *node == trigger)?;
    if items.len() < 2 {
        return None;
    }
    let next = if forward {
        (at + 1) % items.len()
    } else {
        (at + items.len() - 1) % items.len()
    };
    Some(items[next])
}
/// The enabled items of the menu bar holding `trigger`; none if it isn't
/// in one.
fn bar_items(ui: &Ui, trigger: NodeId) -> Vec<NodeId> {
    let scene = ui.scene.borrow();
    if !scene.contains(trigger) {
        return Vec::new();
    }
    let semantics = ui.semantics.borrow();
    let bar = scene.ancestors(trigger).find(|node| {
        semantics
            .get(*node)
            .is_some_and(|n| n.role == Role::MenuBar)
    });
    let Some(bar) = bar else {
        return Vec::new();
    };
    let mut pending = vec![bar];
    let mut items = Vec::new();
    while let Some(node) = pending.pop() {
        // Not `is_enabled`: the open menu's focus scope holds the bar out.
        if let Some(n) = semantics.get(node)
            && n.role == Role::MenuItem
        {
            if !n.disabled {
                items.push(node);
            }
            continue;
        }
        pending.extend(scene.children(node).iter().rev().copied());
    }
    items
}
/// A chosen item flashes off and on, then its menu closes and `then` (its
/// action) runs, as AppKit's menus confirm a choice (where menus are windows
/// of their own, but on Windows, whose menus close at once). Choosing again
/// meanwhile does nothing.
pub(crate) fn flash(
    ui: &Ui,
    runner: &crate::compose::TaskRunner,
    menu: Rc<MenuContext>,
    item: NodeId,
    then: impl FnOnce() + 'static,
) {
    thread_local! {
        /// Whether a flash runs (one at most), and its task, kept until the
        /// next.
        static FLASHING: Cell<bool> = const { Cell::new(false) };
        static TASK: RefCell<Option<crate::compose::TaskToken>> = const { RefCell::new(None) };
    }
    if FLASHING.replace(true) {
        return;
    }
    // Off: neither focused nor hovered.
    if let Some(panel) = menu.panel.get() {
        ui.input.focus(&ui.scene, Some(panel));
    }
    ui.input.clear_hover(&ui.scene);
    /// Ends the flash however its task does (dropped with its window too).
    struct Done;
    impl Drop for Done {
        fn drop(&mut self) {
            FLASHING.set(false);
        }
    }
    let weak = ui.downgrade();
    let task = runner.spawn(Box::pin(async move {
        let _done = Done;
        let step = Duration::from_millis(50);
        crate::timer::sleep(step).await;
        if let Some(ui) = weak.upgrade() {
            ui.input.focus(&ui.scene, Some(item));
        }
        crate::timer::sleep(step).await;
        drop(_done);
        menu.close_chain();
        then();
    }));
    TASK.with(|slot| *slot.borrow_mut() = Some(task));
}
/// A menu's trigger opens it as it is pressed, as AppKit's pop-up and
/// pull-down buttons do: dragged on to an item and released there, that
/// item is chosen; released over the trigger (a click), the menu stays open
/// to click in; dragged away and released elsewhere, it closes. A press on
/// the trigger of an open menu lands on its backdrop, which closes it. Only
/// a trigger listening already (a button) is one: a bare anchor (a context
/// menu's point) stays out of hit testing.
pub(crate) fn mount_press(
    ui: &mut Ui,
    anchor: NodeId,
    overlay: NodeId,
    panel: NodeId,
    open: Signal<bool>,
) {
    if !ui.input.has_listeners(anchor) {
        return;
    }
    // Where the press opening the menu was, while it is held. The menu's
    // focus scope cancels the press on the trigger, so its overlay (inside
    // the scope, over the window and holding the items) follows it.
    let pressed = Rc::new(Cell::new(None::<(f32, f32)>));
    let (start, close) = (pressed.clone(), open.clone());
    let binding = ui.input.listen(anchor, move |cx| {
        if cx.phase == EventPhase::Capture || cx.default_prevented() {
            return;
        }
        match cx.event {
            InputEvent::PointerDown {
                x,
                y,
                button: PointerButton::Primary,
            } if !open.with_untracked(|open| *open) => {
                // The press opens the menu, focus going into it, rather
                // than to the trigger.
                cx.prevent_default();
                start.set(Some((x, y)));
                open.set(true);
            }
            // Released before the menu showed (a click in one batch of
            // input): on the trigger, it stays open.
            InputEvent::PointerUp {
                button: PointerButton::Primary,
                ..
            } => start.set(None),
            _ => {}
        }
    });
    ui.retain(anchor, binding);
    let weak = ui.downgrade();
    let binding = ui.input.listen(overlay, move |cx| {
        // Before what is under the pointer hears it (or as the backdrop).
        if cx.phase == EventPhase::Bubble || pressed.get().is_none() {
            return;
        }
        let Some(ui) = weak.upgrade() else {
            return;
        };
        match cx.event {
            // A new press: the one that opened the menu has ended unheard.
            InputEvent::PointerDown { .. } => pressed.set(None),
            InputEvent::PointerMove { x, y } => {
                if let Some(item) = item_at(&ui, panel, x, y)
                    && ui.input.focused() != Some(item)
                {
                    ui.input.focus(&ui.scene, Some(item));
                }
            }
            InputEvent::PointerUp {
                x,
                y,
                button: PointerButton::Primary,
            } => {
                let (px, py) = pressed.take().expect("checked above");
                cx.prevent_default();
                cx.stop_propagation();
                // A click (no drag): it stays open to click in, though an
                // item opened under the pointer (a pop-up button's,
                // `open_over`), as AppKit's does.
                let clicked =
                    !crate::input::past_drag_threshold(x - px, y - py, cx.drag_threshold());
                if clicked {
                    return;
                }
                if let Some(item) = item_at(&ui, panel, x, y) {
                    ui.input.dispatch_to(&ui.scene, item, InputEvent::Activate);
                    return;
                }
                let trigger = ui.scene.borrow().bounds(anchor);
                let on_trigger = x >= trigger.x
                    && y >= trigger.y
                    && x < trigger.x + trigger.width
                    && y < trigger.y + trigger.height;
                if !on_trigger {
                    close.set(false);
                }
            }
            _ => {}
        }
    });
    ui.retain(anchor, binding);
}
/// The enabled item of the menu `panel` at window point `(x, y)`.
fn item_at(ui: &Ui, panel: NodeId, x: f32, y: f32) -> Option<NodeId> {
    let scene = ui.scene.borrow();
    if !scene.contains(panel) {
        return None;
    }
    let semantics = ui.semantics.borrow();
    let hit = scene.hit_test(x, y)?;
    std::iter::once(hit)
        .chain(scene.ancestors(hit))
        .take_while(|node| *node != panel)
        .find(|node| {
            semantics
                .get(*node)
                .is_some_and(|semantic| semantic.role == Role::MenuItem)
                && ui.input.is_enabled(&scene, *node)
        })
        .filter(|item| scene.is_within(*item, panel))
}
