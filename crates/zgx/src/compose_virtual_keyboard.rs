//! Bounded keyboard navigation over the currently mounted virtual-list rows.
use crate::{
    input::{EventPhase, InputEvent, Key},
    reactive::Signal,
    scene::{Layout, NodeId, NodeKind, QuadStyle},
    semantics::{Role, SemanticNode},
    widgets::Ui,
};
use std::{cell::RefCell, rc::Rc};
#[derive(Default)]
struct Rows {
    length: usize,
    /// Each mounted row: its index, its slot, and the item focus goes to
    /// (the slot, or the app's row when that takes focus itself).
    visible: Vec<(usize, NodeId, NodeId)>,
}
pub(crate) struct Navigation {
    pub request: Signal<(u64, usize)>,
    rows: Rc<RefCell<Rows>>,
}
enum Geometry {
    Fixed(f32),
    Variable(crate::compose::VariableHeights),
}
impl Navigation {
    pub fn new(
        ui: &mut Ui,
        root: NodeId,
        offset: Signal<f32>,
        size: Signal<(f32, f32)>,
        row_height: f32,
    ) -> Self {
        Self::with_geometry(ui, root, offset, size, Geometry::Fixed(row_height))
    }
    pub fn new_variable(
        ui: &mut Ui,
        root: NodeId,
        offset: Signal<f32>,
        size: Signal<(f32, f32)>,
        heights: crate::compose::VariableHeights,
    ) -> Self {
        Self::with_geometry(ui, root, offset, size, Geometry::Variable(heights))
    }
    fn with_geometry(
        ui: &mut Ui,
        root: NodeId,
        offset: Signal<f32>,
        size: Signal<(f32, f32)>,
        geometry: Geometry,
    ) -> Self {
        // Its rows are one Tab stop: the row last focused, while mounted.
        ui.input.set_tab_stop_group(root);
        let request = ui.signal((0_u64, 0_usize));
        let write = request.clone();
        let rows = Rc::new(RefCell::new(Rows::default()));
        let state = rows.clone();
        let typed = RefCell::new(crate::typeahead::Typeahead::default());
        // The row focused when a page key scrolled it away, the list keeping
        // focus (`set_list_keys_scroll`): the arrows go on from it.
        let left = std::cell::Cell::new(None::<usize>);
        let weak = ui.downgrade();
        ui.on_event(root, true, move |cx| {
            if cx.phase == EventPhase::Capture || cx.default_prevented() {
                return;
            }
            let InputEvent::KeyDown { key, modifiers, .. } = &cx.event else {
                return;
            };
            let rows = state.borrow();
            let current = rows
                .visible
                .iter()
                .find(|(_, slot, item)| *slot == cx.target || *item == cx.target)
                .map(|(index, _, _)| *index);
            // Interactive descendants keep their own editing/control key behavior.
            if cx.target != root && current.is_none() {
                return;
            }
            if rows.length == 0 {
                return;
            }
            // Where each row lies down the list, and the rows the view
            // shows whole.
            let top = |index: usize| match &geometry {
                Geometry::Fixed(row_height) => index as f32 * row_height,
                Geometry::Variable(heights) => heights.row_offset(index),
            };
            let bottom = |index: usize| match &geometry {
                Geometry::Fixed(row_height) => (index + 1) as f32 * row_height,
                Geometry::Variable(heights) => {
                    heights.row_offset(index) + heights.row_height(index).unwrap_or(0.)
                }
            };
            let row_at = |y: f32| {
                match &geometry {
                    Geometry::Fixed(row_height) => {
                        (y.max(0.) as f64 / *row_height as f64).floor() as usize
                    }
                    Geometry::Variable(heights) => heights.row_at(y.max(0.)).unwrap_or(0),
                }
                .min(rows.length - 1)
            };
            let viewport = size.get().1.max(0.);
            // The first and last rows showing whole with the view's top at
            // `from` (half a pixel's slack); a row taller than the view is
            // both.
            let whole = |from: f32| {
                let mut first = row_at(from);
                if top(first) < from - 0.5 && first + 1 < rows.length {
                    first += 1;
                }
                let mut last = row_at(from + viewport);
                while last > first && bottom(last) > from + viewport + 0.5 {
                    last -= 1;
                }
                (first, last)
            };
            let (first_whole, last_whole) = whole(offset.get());
            let visible_start = row_at(offset.get());
            // Where the host says (macOS), a list's page keys, Home and End
            // scroll it and leave the row focused and chosen where it is, as
            // an NSTableView's do.
            if matches!(key, Key::PageDown | Key::PageUp | Key::Home | Key::End)
                && weak.upgrade().is_some_and(|ui| ui.input.list_keys_scroll())
            {
                let end = (bottom(rows.length - 1) - viewport).max(0.);
                let to = match key {
                    Key::PageDown => (offset.get() + viewport).min(end),
                    Key::PageUp => (offset.get() - viewport).max(0.),
                    Key::Home => 0.,
                    _ => end,
                };
                // Unborrowed: the rows placed anew as it scrolls.
                drop(rows);
                // The list keeps focus, as an NSTableView is first
                // responder, while its row may scroll away.
                if let Some(index) = current {
                    left.set(Some(index));
                    cx.focus();
                }
                offset.set(to);
                cx.prevent_default();
                cx.stop_propagation();
                return;
            }
            // A page key goes to the last (first) row showing whole, and from
            // there a page on: the view moved to put the row at its top
            // (bottom), the last (first) row it then shows whole, as a Win32
            // list view's, a WPF list's and a GTK4 list view's do.
            let next_page = match current {
                Some(index) if index >= last_whole => whole(top(index)).1.max(index + 1),
                _ => last_whole,
            };
            let previous_page = match current {
                Some(index) if index <= first_whole => whole((bottom(index) - viewport).max(0.))
                    .0
                    .min(index.saturating_sub(1)),
                _ => first_whole,
            };
            let target = match key {
                Key::Home => 0,
                Key::End => rows.length - 1,
                Key::ArrowDown => current
                    .or(left.take())
                    .map_or(visible_start, |index| index.saturating_add(1)),
                Key::ArrowUp => current
                    .or(left.take())
                    .map_or(visible_start, |index| index.saturating_sub(1)),
                Key::PageDown => next_page,
                Key::PageUp => previous_page,
                // Typing jumps to the next row whose text starts with it,
                // as a browser's list box and AppKit's tables do: rows not
                // mounted by their `row_text`, mounted ones by their name.
                Key::Character(text) if !modifiers.control && !modifiers.alt && !modifiers.meta => {
                    let Some(ui) = weak.upgrade() else {
                        return;
                    };
                    let provided = crate::selection::list_row_text(&ui, root);
                    let semantics = ui.semantics.borrow();
                    let found = typed
                        .borrow_mut()
                        .find(text, rows.length, current, |index| {
                            provided
                                .as_ref()
                                .and_then(|text| text.text(index))
                                .or_else(|| {
                                    let (_, _, item) =
                                        rows.visible.iter().find(|(i, ..)| *i == index)?;
                                    Some(semantics.get(*item)?.label.as_str().to_owned())
                                })
                        });
                    match found {
                        Some(index) => index,
                        None => return,
                    }
                }
                _ => return,
            }
            .min(rows.length - 1);
            drop(rows);
            let serial = write.get().0.wrapping_add(1);
            write.set((serial, target));
            cx.prevent_default();
            cx.stop_propagation();
        });
        Self { request, rows }
    }
    pub fn mount_row(&self, ui: &mut Ui, row: NodeId, _row_height: f32) {
        let theme = ui.theme_scope();
        let marker = ui.scene.borrow_mut().append(
            row,
            NodeKind::Rect(theme.color_untracked(crate::theme::tok::ACCENT)),
            crate::scene::Style {
                width: Some(2.),
                height_percent: Some(1.),
                absolute: true,
                ..Default::default()
            },
        );
        ui.scene.borrow_mut().set_effects(
            marker,
            crate::scene::Effects {
                opacity: 0.,
                ..Default::default()
            },
        );
        let scene = ui.scene.clone();
        ui.on_event(row, true, move |cx| {
            if cx.phase != EventPhase::Target {
                return;
            }
            match cx.event {
                InputEvent::Focus => {
                    scene
                        .borrow_mut()
                        .set_effects(marker, crate::scene::Effects::default());
                    scene.borrow_mut().set_kind(
                        row,
                        NodeKind::Panel {
                            layout: Layout::Overlay,
                            quad: QuadStyle {
                                fill: theme.color_untracked(crate::theme::tok::BUTTON_HOVER),
                                ..Default::default()
                            },
                        },
                    );
                }
                InputEvent::Blur => {
                    scene.borrow_mut().set_effects(
                        marker,
                        crate::scene::Effects {
                            opacity: 0.,
                            ..Default::default()
                        },
                    );
                    scene
                        .borrow_mut()
                        .set_kind(row, NodeKind::Container(Layout::Overlay));
                }
                _ => {}
            }
        });
    }
    pub fn update(&self, ui: &Ui, root: NodeId, length: usize, visible: Vec<(usize, NodeId)>) {
        let mut semantics = ui.semantics.borrow_mut();
        semantics.update(root, |node| node.size_of_set = Some(length));
        let mut rows = Vec::with_capacity(visible.len());
        for (index, slot) in visible {
            // An app's row that says it is the item (`role` option or list
            // item) and takes focus is the item: focus goes to it, and it
            // says where it is. Other controls keep their own keys.
            let own = ui
                .scene
                .borrow()
                .children(slot)
                .first()
                .copied()
                .filter(|row| {
                    ui.input.options(*row).is_some_and(|o| o.focusable)
                        && semantics
                            .get(*row)
                            .is_some_and(|n| matches!(n.role, Role::ListBoxOption | Role::ListItem))
                });
            let (position, size) = (Some(index.saturating_add(1)), Some(length));
            match own {
                Some(row) => {
                    if let Some(options) = ui.input.options(slot).filter(|o| o.focusable) {
                        ui.input.set_options(
                            slot,
                            crate::input::NodeInput {
                                focusable: false,
                                ..options
                            },
                        );
                    }
                    semantics.remove(slot);
                    semantics.update(row, |node| {
                        node.position_in_set = position;
                        node.size_of_set = size;
                    });
                }
                None => {
                    let mut semantic = SemanticNode::new(Role::ListItem, "");
                    semantic.position_in_set = position;
                    semantic.size_of_set = size;
                    semantics.set(slot, semantic);
                }
            }
            rows.push((index, slot, own.unwrap_or(slot)));
        }
        *self.rows.borrow_mut() = Rows {
            length,
            visible: rows,
        };
    }
    /// Where focus goes for the row in `slot`.
    pub fn item(&self, slot: NodeId) -> NodeId {
        self.rows
            .borrow()
            .visible
            .iter()
            .find(|(_, s, _)| *s == slot)
            .map_or(slot, |(_, _, item)| *item)
    }
}
