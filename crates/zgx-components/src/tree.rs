//! A tree view: items in a hierarchy, opened and closed, as WAI-ARIA's tree
//! and Finder's sidebar. The tree is one Tab stop and keeps focus, its
//! current item the active descendant: Up and Down move, Right opens an
//! item and then enters it, Left closes it and then goes to its parent
//! (mirrored right to left), Home and End go to the ends, typing goes to
//! the next item starting with it, Enter activates; the choice follows the
//! current item. Children come from the app as each item opens (loaded
//! then, if it likes: "loading" until they come); the rows are virtual, so
//! a tree of thousands builds only what shows.
use std::{
    cell::{Cell, RefCell},
    collections::{HashMap, HashSet},
    rc::Rc,
    time::{Duration, Instant},
};
use zgx::{
    compose::{Context, NodeHandle, View, component, div, text, text_signal, virtual_list},
    input::{EventPhase, InputEvent, Key, PointerButton},
    reactive::{Effect, Signal, WeakRuntime},
    scene::{Color, Direction},
    semantics::Role,
    style::{Styled, Styles},
    theme::tok,
};

/// An item of a [`tree`]: its id (unique in the tree), what it shows, and
/// whether it has children (shown with a chevron, which opens it).
#[derive(Clone, Debug, PartialEq)]
pub struct TreeItem {
    /// Unique in the tree.
    pub id: String,
    /// What it shows.
    pub label: String,
    /// It opens: its children come from `children` as it does.
    pub parent: bool,
}
impl TreeItem {
    /// A leaf showing `label`.
    pub fn leaf(id: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            parent: false,
        }
    }
    /// An item with children.
    pub fn parent(id: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            parent: true,
        }
    }
}

/// What `children` answers for an item: its children, or not yet (they
/// are loading: the tree shows "Loading…" until it answers again).
pub enum TreeChildren {
    /// These, in order.
    Ready(Vec<TreeItem>),
    /// Still coming.
    Loading,
}

/// A row of the tree as it shows.
#[derive(Clone, Debug, PartialEq)]
struct Row {
    item: TreeItem,
    /// 1 at the roots.
    level: usize,
    open: bool,
    /// Its place among its siblings, from 1, and how many there are.
    position: usize,
    siblings: usize,
    parent: Option<String>,
    /// A "Loading…" row standing for children still coming.
    loading: bool,
}

/// The rows showing: the roots, and the children of each open item.
#[derive(Default)]
struct TreeRows {
    rows: Vec<Row>,
    indices: HashMap<String, usize>,
}

impl TreeRows {
    fn index(&self, id: &str) -> Option<usize> {
        self.indices.get(id).copied()
    }

    fn children_of(&self, parent: Option<&str>) -> Option<(std::ops::Range<usize>, usize)> {
        let Some(id) = parent else {
            return Some((0..self.rows.len(), 1));
        };
        let index = self.index(id)?;
        let row = &self.rows[index];
        if !row.open {
            return None;
        }
        let start = index + 1;
        let end = start
            + self.rows[start..]
                .iter()
                .take_while(|r| r.level > row.level)
                .count();
        Some((start..end, row.level + 1))
    }

    fn replace(
        &mut self,
        range: std::ops::Range<usize>,
        rows: Vec<Row>,
        watches: &mut HashMap<String, Effect>,
    ) {
        let start = range.start;
        let removed = range.len();
        let added = rows.len();
        for row in &self.rows[range.clone()] {
            self.indices.remove(&row.item.id);
            if row.open {
                watches.remove(&row.item.id);
            }
        }
        drop(self.rows.splice(range, rows));
        let end = start + added;
        for (i, row) in self.rows[start..end].iter().enumerate() {
            self.indices.insert(row.item.id.clone(), start + i);
        }
        if added != removed {
            for (i, row) in self.rows[end..].iter().enumerate() {
                *self.indices.get_mut(&row.item.id).unwrap() = end + i;
            }
        }
    }
}

type Children = dyn Fn(Option<&str>) -> TreeChildren;

struct TreeBranches {
    shown: Signal<TreeRows>,
    children: Rc<Children>,
    reload_roots: Signal<()>,
    initial_children: Cell<Option<TreeChildren>>,
    runtime: WeakRuntime,
    open: RefCell<HashSet<String>>,
    watches: RefCell<HashMap<String, Effect>>,
}

impl TreeBranches {
    fn watch_roots(self: &Rc<Self>) -> Effect {
        let branches = Rc::downgrade(self);
        self.runtime.upgrade().unwrap().effect(move || {
            if let Some(branches) = branches.upgrade() {
                branches.reload_roots.get();
                let children = (branches.children)(None);
                branches.replace_children(None, children);
            }
        })
    }

    // Read once inside the new subscription. The caller folds these first
    // children into the same splice as their parent. Later reads update
    // just this branch.
    fn subscribe(self: &Rc<Self>, id: String) -> (Effect, TreeChildren) {
        let weak = Rc::downgrade(self);
        let mut first = true;
        let effect = self.runtime.upgrade().unwrap().effect_now(move || {
            if let Some(branches) = weak.upgrade() {
                let children = (branches.children)(Some(&id));
                if std::mem::take(&mut first) {
                    branches.initial_children.set(Some(children));
                } else {
                    branches.replace_children(Some(&id), children);
                }
            }
        });
        (effect, self.initial_children.take().unwrap())
    }

    fn set_open(self: &Rc<Self>, next: HashSet<String>) {
        let previous = self.open.replace(next);
        let open = self.open.borrow();
        self.shown.mutate(|shown| {
            let mut changed = false;
            let mut watches = self.watches.borrow_mut();
            for id in previous.difference(&open) {
                if let Some((range, _)) = shown.children_of(Some(id)) {
                    let index = range.start - 1;
                    shown.rows[index].open = false;
                    watches.remove(id);
                    shown.replace(range, Vec::new(), &mut watches);
                    changed = true;
                }
            }
            changed
        });
        for id in open.difference(&previous) {
            if self.shown.mutate(|shown| {
                let Some(i) = shown.index(id) else {
                    return false;
                };
                let row = &mut shown.rows[i];
                if !row.item.parent || row.open {
                    return false;
                }
                row.open = true;
                true
            }) {
                let (effect, children) = self.subscribe(id.clone());
                self.watches.borrow_mut().insert(id.clone(), effect);
                self.replace_children(Some(id), children);
            }
        }
    }

    fn replace_children(self: &Rc<Self>, parent: Option<&str>, children: TreeChildren) {
        let Some((range, level)) = self.shown.with_untracked(|shown| shown.children_of(parent))
        else {
            return;
        };
        let mut rows = Vec::new();
        let mut subscriptions = Vec::new();
        self.flatten(parent, level, children, &mut rows, &mut subscriptions);
        let moved = parent.is_some()
            && self.shown.with_untracked(|shown| {
                rows.iter()
                    .any(|r| shown.index(&r.item.id).is_some_and(|i| !range.contains(&i)))
            });
        if moved {
            // The destination ran before the old parent. Reconcile moves
            // (including swaps) against a single snapshot of the roots.
            self.reload_roots.mutate(|_| true);
            return;
        }
        self.shown.mutate(|shown| {
            let mut watches = self.watches.borrow_mut();
            shown.replace(range, rows, &mut watches);
            watches.extend(subscriptions);
            true
        });
    }

    fn flatten(
        self: &Rc<Self>,
        parent: Option<&str>,
        level: usize,
        children: TreeChildren,
        rows: &mut Vec<Row>,
        watches: &mut Vec<(String, Effect)>,
    ) {
        let TreeChildren::Ready(items) = children else {
            rows.push(Row {
                item: TreeItem::leaf(format!("{}\u{0}loading", parent.unwrap_or("")), "Loading…"),
                level,
                open: false,
                position: 1,
                siblings: 1,
                parent: parent.map(str::to_owned),
                loading: true,
            });
            return;
        };
        let siblings = items.len();
        for (i, item) in items.into_iter().enumerate() {
            let open = item.parent && self.open.borrow().contains(&item.id);
            let branch = open.then(|| item.id.clone());
            rows.push(Row {
                item,
                level,
                open,
                position: i + 1,
                siblings,
                parent: parent.map(str::to_owned),
                loading: false,
            });
            if let Some(id) = branch {
                let (effect, children) = self.subscribe(id.clone());
                self.flatten(Some(&id), level + 1, children, rows, watches);
                watches.push((id, effect));
            }
        }
    }
}

/// `id` and every item under it whose children are there now, added to
/// `open`: a subtree opened (WPF's `ExpandSubtree`); one still loading
/// opens alone. At most a few thousand, as a huge tree is never opened
/// whole by one key.
fn open_all(children: &dyn Fn(Option<&str>) -> TreeChildren, id: &str, open: &mut Vec<String>) {
    let mut pending = vec![id.to_owned()];
    let mut budget = 4096_usize;
    while let Some(id) = pending.pop() {
        if !open.contains(&id) {
            open.push(id.clone());
        }
        budget = budget.saturating_sub(1);
        if budget == 0 {
            break;
        }
        if let TreeChildren::Ready(items) = children(Some(&id)) {
            pending.extend(items.into_iter().filter(|i| i.parent).map(|i| i.id).rev());
        }
    }
}

/// A row's height, and how far each level indents.
const ROW: f32 = 26.;
const INDENT: f32 = 16.;

enum TreeAction {
    Select(String),
    SetOpen(String, bool),
    /// It and every item under it opened (`*` on Windows).
    OpenAll(String),
    Activate(String),
    Keep,
}

impl TreeRows {
    fn key_action(
        &self,
        key: &Key,
        selected: Option<&str>,
        direction: Direction,
        search: &RefCell<(String, Instant)>,
        typeahead: bool,
        view: (f32, f32),
    ) -> Option<TreeAction> {
        let rows = &self.rows;
        if rows.is_empty() {
            return None;
        }
        let at = selected.and_then(|id| self.index(id));
        let current = at.map(|i| &rows[i]);
        let select = |i: usize| TreeAction::Select(rows[i].item.id.clone());
        let (open, close) = if direction == Direction::Rtl {
            (Key::ArrowLeft, Key::ArrowRight)
        } else {
            (Key::ArrowRight, Key::ArrowLeft)
        };
        let action = match key {
            Key::ArrowDown => select(at.map_or(0, |i| (i + 1).min(rows.len() - 1))),
            Key::ArrowUp => select(at.map_or(0, |i| i.saturating_sub(1))),
            Key::Home => select(0),
            Key::End => select(rows.len() - 1),
            // A page off macOS, as Win32's, WPF's and GTK's trees and zgx's
            // lists: first to the last (first) row showing whole, then on
            // by what shows less one. AppKit's outline only scrolls.
            Key::PageDown | Key::PageUp if !cfg!(target_os = "macos") => {
                let (offset, height) = view;
                let whole = ((height / ROW).floor() as usize).max(1);
                let first = ((offset / ROW).ceil() as usize).min(rows.len() - 1);
                let last = (first + whole - 1).min(rows.len() - 1);
                let i = at.unwrap_or(first);
                select(if *key == Key::PageDown {
                    if i < last {
                        last
                    } else {
                        (i + whole - 1).min(rows.len() - 1)
                    }
                } else if i > first {
                    first
                } else {
                    i.saturating_sub(whole - 1)
                })
            }
            // + opens, - closes, as GTK's, WPF's and Win32's trees (AppKit's
            // outline takes neither); * opens all under it on Windows, as
            // WPF's `ExpandSubtree` and Win32's, and it alone on Linux, as
            // GTK's `listitem.expand`.
            Key::Character(c)
                if !cfg!(target_os = "macos")
                    && typeahead
                    && matches!(c.as_str(), "+" | "-" | "*") =>
            {
                match current {
                    Some(r) if r.item.parent => {
                        let id = r.item.id.clone();
                        match c.as_str() {
                            "-" => TreeAction::SetOpen(id, false),
                            "*" if cfg!(windows) => TreeAction::OpenAll(id),
                            _ => TreeAction::SetOpen(id, true),
                        }
                    }
                    _ => TreeAction::Keep,
                }
            }
            k if *k == open => match current {
                Some(r) if r.item.parent && !r.open => TreeAction::SetOpen(r.item.id.clone(), true),
                Some(r) if r.item.parent => at
                    .filter(|i| i + 1 < rows.len())
                    .map_or(TreeAction::Keep, |i| select(i + 1)),
                _ => TreeAction::Keep,
            },
            k if *k == close => match current {
                Some(r) if r.item.parent && r.open => TreeAction::SetOpen(r.item.id.clone(), false),
                Some(r) => r
                    .parent
                    .as_deref()
                    .and_then(|id| self.index(id))
                    .map_or(TreeAction::Keep, select),
                None => TreeAction::Keep,
            },
            Key::Enter => current
                .filter(|r| !r.loading)
                .map_or(TreeAction::Keep, |r| {
                    TreeAction::Activate(r.item.id.clone())
                }),
            Key::Character(typed) if typeahead => {
                let mut search = search.borrow_mut();
                let now = Instant::now();
                if now.duration_since(search.1) > Duration::from_millis(750) {
                    search.0.clear();
                }
                search.0.push_str(&typed.to_lowercase());
                search.1 = now;
                // One letter again and again goes through its items, as
                // zgx's lists and Win32's and AppKit's do.
                let mut letters = search.0.chars();
                let first = letters.next();
                let cycling = letters.all(|c| Some(c) == first);
                let prefix = if cycling {
                    first.map(String::from).unwrap_or_default()
                } else {
                    search.0.clone()
                };
                let start = at.map_or(0, |i| i + usize::from(cycling));
                let n = rows.len();
                (0..n)
                    .map(|i| (start + i) % n)
                    .find(|&i| {
                        let row = &rows[i];
                        !row.loading && row.item.label.to_lowercase().starts_with(&prefix)
                    })
                    .map_or(TreeAction::Keep, select)
            }
            _ => return None,
        };
        Some(action)
    }
}

/// A tree of what `children` gives for each item (`None`: the roots), its
/// open items' ids in `open` and the chosen one in `selected`, both
/// two-way. `activate` runs on Enter or a double click. `children` is read
/// as the tree shows, and followed (a signal it reads changing shows the
/// change); `label` names it.
pub fn tree(
    label: impl Into<String>,
    children: impl Fn(Option<&str>) -> TreeChildren + 'static,
    open: Signal<Vec<String>>,
    selected: Signal<Option<String>>,
    activate: impl Fn(&str) + 'static,
) -> View {
    let label = label.into();
    let (children, activate) = (Rc::new(children), Rc::new(activate));
    component(move |cx| {
        // A label that changes (a translation, a state), where the caller
        // gave one (`FollowedLabel::around`).
        let followed = zgx::compose::FollowedLabel::take(cx);
        let runtime = cx.runtime();
        let shown = runtime.signal(TreeRows::default());
        {
            let branches = Rc::new(TreeBranches {
                shown: shown.clone(),
                children: children.clone(),
                reload_roots: runtime.signal(()),
                initial_children: Cell::new(None),
                runtime: runtime.downgrade(),
                open: RefCell::default(),
                watches: RefCell::default(),
            });
            let open = open.clone();
            let state = branches.clone();
            cx.retain(runtime.effect_now(move || {
                state.set_open(open.get().into_iter().collect());
            }));
            cx.retain(branches.watch_roots());
        }
        let offset = runtime.signal(0_f32);
        let tree_node: Rc<RefCell<Option<NodeHandle>>> = Rc::default();
        let row_nodes: Rc<RefCell<HashMap<String, NodeHandle>>> = Rc::default();
        let mounted = runtime.signal(0u64);
        let search: Rc<RefCell<(String, Instant)>> =
            Rc::new(RefCell::new((String::new(), Instant::now())));

        let toggle = {
            let open = open.clone();
            Rc::new(move |id: &str, to: Option<bool>| {
                let mut list = open.with_untracked(Clone::clone);
                let is = list.iter().any(|o| o == id);
                let want = to.unwrap_or(!is);
                if want && !is {
                    list.push(id.to_owned());
                } else if !want && is {
                    list.retain(|o| o != id);
                } else {
                    return;
                }
                open.set(list);
            })
        };
        // The current item: in view, and the tree's active descendant.
        {
            let (selected, shown, offset, tree_node, row_nodes, mounted) = (
                selected.clone(),
                shown.clone(),
                offset.clone(),
                tree_node.clone(),
                row_nodes.clone(),
                mounted.clone(),
            );
            cx.retain(runtime.effect(move || {
                let id = selected.get();
                mounted.with(|_| ());
                let index = id.as_ref().and_then(|id| shown.with(|rows| rows.index(id)));
                let Some(handle) = tree_node.borrow().clone() else {
                    return;
                };
                // Not laid out yet (a mount reads it again once it is): no
                // view to bring the row into.
                if let Some(i) = index
                    && let Some(scene) = handle.scene()
                    && let height = scene.borrow().bounds(handle.node()).height
                    && height > 0.
                {
                    let height = height.max(ROW);
                    let top = i as f32 * ROW;
                    let now = offset.with_untracked(|o| *o);
                    if top < now {
                        offset.set(top);
                    } else if top + ROW > now + height {
                        offset.set(top + ROW - height);
                    }
                }
                let target = id.and_then(|id| {
                    row_nodes
                        .borrow()
                        .get(&id)
                        .filter(|n| n.is_mounted())
                        .map(NodeHandle::node)
                });
                handle.update_semantics(|node| node.active_descendant = target);
                // Each row's place: its level, and where among its siblings.
                shown.with(|shown| {
                    row_nodes.borrow_mut().retain(|id, handle| {
                        if !handle.is_mounted() {
                            return false;
                        }
                        if let Some(i) = shown.index(id) {
                            let row = &shown.rows[i];
                            handle.update_semantics(|node| {
                                node.level = Some(row.level);
                                node.position_in_set = Some(row.position);
                                node.size_of_set = Some(row.siblings);
                            });
                        }
                        true
                    });
                });
            }));
        }

        let row_view = {
            let (shown, selected, toggle, activate, row_nodes, mounted) = (
                shown.clone(),
                selected.clone(),
                toggle.clone(),
                activate.clone(),
                row_nodes.clone(),
                mounted.clone(),
            );
            move |index: Signal<usize>, key: String, _: &mut Context| {
                let row = {
                    let (shown, index) = (shown.clone(), index.clone());
                    move || shown.with(|rows| rows.rows.get(index.get()).cloned())
                };
                let current = row().unwrap_or_else(|| Row {
                    item: TreeItem::leaf(key.clone(), ""),
                    level: 1,
                    open: false,
                    position: 1,
                    siblings: 1,
                    parent: None,
                    loading: false,
                });
                let id = current.item.id.clone();
                let (chosen, styled) = (selected.clone(), selected.clone());
                let (id_chosen, id_styled) = (id.clone(), id.clone());
                let (label_row, chevron_row, expanded_row) =
                    (row.clone(), row.clone(), row.clone());
                let mut view = zgx::compose::row()
                    .role(Role::TreeItem)
                    .accessible_label(current.item.label.clone())
                    .selected_when(move || chosen.with(|s| s.as_deref() == Some(&*id_chosen)))
                    .h(ROW)
                    .pr(8.)
                    .gap(4.)
                    .items_center()
                    .rounded(5.)
                    .reactive_style(move || {
                        if styled.with(|s| s.as_deref() == Some(&*id_styled)) {
                            Styles::new().bg(tok::SELECTION_ITEM)
                        } else {
                            Styles::new().bg(Color(0, 0, 0, 0))
                        }
                    })
                    .on_mount({
                        let (row_nodes, mounted, id) =
                            (row_nodes.clone(), mounted.clone(), id.clone());
                        move |handle| {
                            row_nodes.borrow_mut().insert(id, handle);
                            mounted.set(mounted.with_untracked(|m| m + 1));
                        }
                    })
                    .child(div().shrink_0().reactive_style(move || {
                        let level = label_row().map_or(1, |r| r.level);
                        Styles::new().w((level - 1) as f32 * INDENT)
                    }));
                if current.item.parent {
                    view = view.expanded_when(move || expanded_row().is_some_and(|r| r.open));
                }
                let (toggle_click, id_toggle) = (toggle.clone(), id.clone());
                let (select_click, id_select) = (selected.clone(), id.clone());
                let (activate_click, id_activate) = (activate.clone(), id.clone());
                let (toggle_asked, id_asked) = (toggle.clone(), id.clone());
                let (loading, parent) = (current.loading, current.item.parent);
                view.child(
                    text_signal(move || match chevron_row() {
                        Some(r) if r.item.parent && r.open => "▾".into(),
                        Some(r) if r.item.parent => "▸".into(),
                        _ => String::new(),
                    })
                    .w(INDENT)
                    .shrink_0()
                    .text_size(10.)
                    .text_color(tok::TEXT_SECONDARY)
                    .accessible_hidden()
                    .on_event(move |cx| {
                        // The chevron opens and closes, not choosing.
                        if cx.phase != EventPhase::Capture
                            && matches!(
                                cx.event,
                                InputEvent::PointerDown {
                                    button: PointerButton::Primary,
                                    ..
                                }
                            )
                        {
                            toggle_click(&id_toggle, None);
                            cx.prevent_default();
                            cx.stop_propagation();
                        }
                    }),
                )
                .child(text(current.item.label.clone()).truncate().apply(|t| {
                    if loading {
                        t.text_color(tok::TEXT_TERTIARY)
                    } else {
                        t
                    }
                }))
                .on_event(move |cx| {
                    if cx.phase == EventPhase::Capture {
                        return;
                    }
                    // Assistive technology opening or closing a branch
                    // (UIA's ExpandCollapse, macOS's AXDisclosing),
                    // as Right and Left do; not choosing it.
                    if let InputEvent::Action(action) = &cx.event
                        && let Some(&zgx::actions::SetExpanded(open)) = action.downcast_ref()
                    {
                        if parent {
                            toggle_asked(&id_asked, Some(open));
                            cx.prevent_default();
                        }
                        return;
                    }
                    if loading {
                        return;
                    }
                    if let InputEvent::PointerDown {
                        button: PointerButton::Primary,
                        ..
                    } = cx.event
                    {
                        if cx.click_count() >= 2 {
                            activate_click(&id_activate);
                        } else {
                            select_click.set(Some(id_select.clone()));
                        }
                    }
                })
            }
        };

        let key_offset = offset.clone();
        let (count, keys) = (shown.clone(), shown.clone());
        let list = virtual_list(
            offset,
            ROW,
            6,
            move || count.with(|shown| shown.rows.len()),
            move |i| {
                keys.with(|rows| {
                    rows.rows
                        .get(i)
                        .map(|r| r.item.id.clone())
                        .unwrap_or_default()
                })
            },
            row_view,
        );
        let (key_shown, key_selected, key_toggle, key_activate) = (
            shown.clone(),
            selected.clone(),
            toggle.clone(),
            activate.clone(),
        );
        let key_tree = tree_node.clone();
        let (key_open, key_children) = (open.clone(), children.clone());
        div()
            .role(Role::Tree)
            .accessible_label_or(label.clone(), followed.as_ref())
            .focusable(true)
            .h_full()
            .on_mount(move |handle| *tree_node.borrow_mut() = Some(handle))
            .on_event(move |cx| {
                if cx.phase == EventPhase::Capture {
                    return;
                }
                let InputEvent::KeyDown { key, modifiers, .. } = &cx.event else {
                    // Focused with nothing chosen: the first item is current.
                    if matches!(cx.event, InputEvent::Focus)
                        && key_selected.with_untracked(Option::is_none)
                        && let Some(first) = key_shown
                            .with_untracked(|shown| shown.rows.first().map(|r| r.item.id.clone()))
                    {
                        key_selected.set(Some(first));
                    }
                    return;
                };
                let direction = key_tree
                    .borrow()
                    .as_ref()
                    .and_then(NodeHandle::scene)
                    .map_or(Direction::Ltr, |scene| {
                        scene.borrow().direction(cx.current_target)
                    });
                let typeahead = !(modifiers.meta || modifiers.control || modifiers.alt);
                let height = key_tree
                    .borrow()
                    .as_ref()
                    .and_then(|h| h.scene().map(|s| s.borrow().bounds(h.node()).height))
                    .unwrap_or(0.);
                let view = (key_offset.with_untracked(|o| *o), height);
                let action = key_selected.with_untracked(|selected| {
                    key_shown.with_untracked(|shown| {
                        shown.key_action(
                            key,
                            selected.as_deref(),
                            direction,
                            &search,
                            typeahead,
                            view,
                        )
                    })
                });
                match action {
                    Some(TreeAction::Select(id)) => {
                        key_selected.set(Some(id));
                    }
                    Some(TreeAction::SetOpen(id, open)) => key_toggle(&id, Some(open)),
                    Some(TreeAction::OpenAll(id)) => {
                        let mut list = key_open.with_untracked(Clone::clone);
                        open_all(&*key_children, &id, &mut list);
                        key_open.set(list);
                    }
                    Some(TreeAction::Activate(id)) => key_activate(&id),
                    Some(TreeAction::Keep) => {}
                    None => return,
                }
                cx.prevent_default();
                cx.stop_propagation();
            })
            .child(list.h_full())
    })
}
