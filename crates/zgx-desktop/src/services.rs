//! macOS's Services menu on a window's selection (winit's view answers it,
//! `winit::platform::macos::set_selection_services`): a service takes the
//! selected text, a field's or selectable text's, and one that returns
//! text puts it in place of a field's selection, as in AppKit's text views.
//! The same views answer an input method from the focused field's text
//! (`text_store`, as Windows' does): its selection, the composition's
//! range, the text around them and where it shows.
use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    ops::Range,
};
use winit::window::WindowId;

use crate::text_store::TextStore;

/// A window's interface, and the view's logical points per point of it
/// (its zoom), as its IME area was last given (`set_scale`).
struct Shown {
    ui: zgx::widgets::WeakUi,
    scale: Cell<(f64, f64)>,
}

thread_local! {
    /// The windows' interfaces, by their winit window.
    static WINDOWS: RefCell<HashMap<WindowId, Shown>> = RefCell::default();
}

/// `window` shows `ui`: the Services menu acts on its selection. The first
/// also hands the views their answers and registers the text the app sends
/// and takes.
pub(crate) fn add(window: WindowId, ui: &zgx::widgets::Ui) {
    let first = WINDOWS.with(|windows| {
        let mut windows = windows.borrow_mut();
        windows.insert(
            window,
            Shown {
                ui: ui.downgrade(),
                scale: Cell::new((1., 1.)),
            },
        );
        windows.len() == 1
    });
    if first {
        winit::platform::macos::set_selection_services(Some(std::rc::Rc::new(Windows)));
        register_types();
    }
}

/// `window` closed.
pub(crate) fn remove(window: WindowId) {
    WINDOWS.with(|windows| windows.borrow_mut().remove(&window));
}

/// `window`'s view has `scale` logical points per point of its interface.
pub(crate) fn set_scale(window: WindowId, scale: (f64, f64)) {
    WINDOWS.with(|windows| {
        if let Some(shown) = windows.borrow().get(&window) {
            shown.scale.set(scale);
        }
    });
}

fn ui(window: WindowId) -> Option<zgx::widgets::Ui> {
    WINDOWS.with(|windows| windows.borrow().get(&window)?.ui.upgrade())
}

/// The focused field's text as an input method reads it: none for a
/// password's, whose text never leaves it.
fn store(window: WindowId) -> Option<TextStore> {
    let editor = ui(window)?.focused_editor().filter(|e| !e.is_secure())?;
    let mut store = TextStore::new();
    store.focus(Some(editor));
    Some(store)
}

fn scale(window: WindowId) -> (f64, f64) {
    WINDOWS.with(|windows| {
        windows
            .borrow()
            .get(&window)
            .map_or((1., 1.), |s| s.scale.get())
    })
}

struct Windows;
impl winit::platform::macos::SelectionServices for Windows {
    fn selected_text(&self, window: WindowId) -> Option<String> {
        let ui = ui(window)?;
        // A password's `copy` is empty: its text never leaves it.
        let text = match ui.focused_editor() {
            Some(editor) => editor.copy(),
            None if ui.has_text_selection() => ui.selected_text(),
            None => String::new(),
        };
        (!text.is_empty()).then_some(text)
    }
    fn selection_editable(&self, window: WindowId) -> bool {
        ui(window)
            .and_then(|ui| ui.focused_editor())
            .is_some_and(|editor| !editor.is_read_only() && !editor.copy().is_empty())
    }
    fn replace_selection(&self, window: WindowId, text: &str) -> bool {
        let Some(editor) = ui(window).and_then(|ui| ui.focused_editor()) else {
            return false;
        };
        if editor.is_read_only() || editor.copy().is_empty() {
            return false;
        }
        editor.paste(text);
        true
    }
    /// The focused field's selection and composition in its text as an
    /// input method reads it (`text_store`), as NSTextView answers
    /// `selectedRange` and `markedRange`: with them, Pinyin reads the
    /// character before the caret and asks where each it composes shows.
    fn input_ranges(&self, window: WindowId) -> Option<(Range<usize>, Option<Range<usize>>)> {
        let store = store(window)?;
        let (start, end, _) = store.selection();
        Some((start..end, store.marked()))
    }
    fn input_text(&self, window: WindowId, range: Range<usize>) -> Option<(String, Range<usize>)> {
        let store = store(window)?;
        let end = range.end.min(store.len());
        let start = range.start.min(end);
        Some((
            String::from_utf16_lossy(&store.text(start, end)),
            start..end,
        ))
    }
    /// Where `range` shows: the box of its characters, as NSTextView
    /// answers an input method (Kotoeri asks for the clause it converts,
    /// which stays put as it is typed; Pinyin for the character before the
    /// caret). Before, every range was the IME area, which follows the
    /// caret: the candidates moved a character a key.
    fn input_area(&self, window: WindowId, range: Range<usize>) -> Option<(f64, f64, f64, f64)> {
        let area = store(window)?.area(range.start, range.end)?;
        let (sx, sy) = scale(window);
        Some((
            f64::from(area.x) * sx,
            f64::from(area.y) * sy,
            f64::from(area.width) * sx,
            f64::from(area.height) * sy,
        ))
    }
    fn replace_input_range(&self, window: WindowId, range: Range<usize>, text: &str) -> bool {
        let Some(mut store) = store(window).filter(|store| store.editable()) else {
            return false;
        };
        let text: Vec<u16> = text.encode_utf16().collect();
        store.replace(range.start, range.end, &text).is_some()
    }
    fn select_input_range(&self, window: WindowId, range: Range<usize>) -> bool {
        let Some(mut store) = store(window).filter(|store| store.editable()) else {
            return false;
        };
        store.set_selection(range.start, range.end, false);
        true
    }
}

/// The app sends and takes plain text through Services.
fn register_types() {
    use objc2_app_kit::{NSApplication, NSPasteboardTypeString};
    let Some(mtm) = objc2::MainThreadMarker::new() else {
        return;
    };
    // SAFETY: AppKit's pasteboard type constant, on the main thread.
    let types = objc2_foundation::NSArray::from_slice(&[unsafe { NSPasteboardTypeString }]);
    NSApplication::sharedApplication(mtm).registerServicesMenuSendTypes_returnTypes(&types, &types);
}

#[cfg(test)]
mod tests {
    use super::*;
    use winit::platform::macos::SelectionServices;
    use zgx::compose::prelude::*;

    #[test]
    fn services_take_the_selection_and_put_their_text_in_a_fields_place() {
        let mut ui = zgx::widgets::Ui::new(400., 300.);
        let value = ui.signal(String::from("make this plain"));
        let secret = ui.signal(String::from("hunter2"));
        let view = ui.mount(
            column()
                .child(
                    text_input("Name", value.clone())
                        .id("field")
                        .size(200., 30.),
                )
                .child(
                    text_input("Password", secret)
                        .secure(true)
                        .id("secret")
                        .size(200., 30.),
                )
                .child(column().selectable(true).child(text("Display text"))),
        );
        ui.prepare_frame();
        // A placeholder id, never a window's.
        let window = WindowId::dummy();
        WINDOWS.with(|windows| {
            windows.borrow_mut().insert(
                window,
                Shown {
                    ui: ui.downgrade(),
                    scale: Cell::new((1., 1.)),
                },
            )
        });
        let services = Windows;
        assert_eq!(services.selected_text(window), None, "nothing selected");
        // A field's selection: sent, and replaced by what returns.
        let field = view.find("field").unwrap();
        ui.input.focus(&ui.scene, Some(field));
        ui.editor(field).unwrap().set_selection(5, 9);
        assert_eq!(services.selected_text(window).as_deref(), Some("this"));
        assert!(services.selection_editable(window));
        assert!(services.replace_selection(window, "it"));
        assert_eq!(value.get(), "make it plain");
        // A password's: never sent.
        let secret = view.find("secret").unwrap();
        ui.input.focus(&ui.scene, Some(secret));
        ui.editor(secret).unwrap().set_selection(0, 7);
        assert_eq!(services.selected_text(window), None);
        assert!(!services.selection_editable(window));
        // Selected display text: sent, not replaced.
        ui.input.focus(&ui.scene, None);
        let label = {
            let scene = ui.scene.borrow();
            let mut stack = vec![scene.root()];
            let mut found = None;
            while let Some(node) = stack.pop() {
                if matches!(scene.kind(node), zgx::scene::NodeKind::Text { text, .. } if &**text == "Display text")
                {
                    found = Some(node);
                }
                stack.extend(scene.children(node).iter().copied());
            }
            found.unwrap()
        };
        assert!(ui.select_text(
            zgx::selection::TextPoint {
                node: label,
                offset: 0
            },
            zgx::selection::TextPoint {
                node: label,
                offset: 7
            },
        ));
        assert_eq!(services.selected_text(window).as_deref(), Some("Display"));
        assert!(!services.selection_editable(window));
        assert!(!services.replace_selection(window, "x"));
        remove(window);
        assert_eq!(services.selected_text(window), None, "closed");
    }

    /// A window with a field holding `text`, focused, as the services see
    /// it.
    fn field_window(
        text: &str,
    ) -> (
        zgx::widgets::Ui,
        zgx::widgets::EditorHandle,
        zgx::reactive::Signal<String>,
        WindowId,
    ) {
        let mut ui = zgx::widgets::Ui::new(400., 300.);
        let value = ui.signal(String::from(text));
        let view = ui.mount(
            column().child(
                text_input("Name", value.clone())
                    .id("field")
                    .size(300., 30.),
            ),
        );
        ui.prepare_frame();
        let window = WindowId::dummy();
        WINDOWS.with(|windows| {
            windows.borrow_mut().insert(
                window,
                Shown {
                    ui: ui.downgrade(),
                    scale: Cell::new((1., 1.)),
                },
            )
        });
        let field = view.find("field").unwrap();
        ui.input.focus(&ui.scene, Some(field));
        let editor = ui.editor(field).unwrap();
        (ui, editor, value, window)
    }

    fn compose(ui: &mut zgx::widgets::Ui, text: &str) {
        ui.dispatch(zgx::input::InputEvent::ImePreedit {
            text: text.into(),
            cursor: Some((text.len(), text.len())),
        });
        ui.prepare_frame();
    }

    /// An input method reads the field's text as NSTextView's: its
    /// selection and the composition in UTF-16 units of the committed text
    /// with the composition in place of the selection, and any range of
    /// it. Pinyin asked where its characters were at a composition's first
    /// key only while the view answered nothing (`{NSNotFound, 0}`, nil).
    #[test]
    fn an_input_method_reads_the_fields_text_around_the_composition() {
        let (mut ui, editor, _value, window) = field_window("Hello 😀 world");
        let services = Windows;
        editor.set_selection(6, 6);
        assert_eq!(
            services.input_ranges(window),
            Some((6..6, None)),
            "the caret"
        );
        editor.set_selection(11, 5);
        assert_eq!(
            services.input_ranges(window),
            Some((5..9, None)),
            "a selection, 😀 two units"
        );
        editor.set_selection(6, 6);
        compose(&mut ui, "日本");
        assert_eq!(
            services.input_ranges(window),
            Some((8..8, Some(6..8))),
            "the caret at the composition's end"
        );
        assert_eq!(
            services.input_text(window, 5..7),
            Some((" 日".into(), 5..7))
        );
        assert_eq!(
            services.input_text(window, 7..99),
            Some(("本😀 world".into(), 7..16)),
            "cut to the text"
        );
        // A password's text never leaves it.
        let mut ui2 = zgx::widgets::Ui::new(400., 300.);
        let secret = ui2.signal(String::from("hunter2"));
        let view = ui2.mount(
            column().child(
                text_input("Password", secret)
                    .secure(true)
                    .id("secret")
                    .size(200., 30.),
            ),
        );
        ui2.prepare_frame();
        let other = WindowId::from(1);
        WINDOWS.with(|windows| {
            windows.borrow_mut().insert(
                other,
                Shown {
                    ui: ui2.downgrade(),
                    scale: Cell::new((1., 1.)),
                },
            )
        });
        ui2.input.focus(&ui2.scene, view.find("secret"));
        assert_eq!(services.input_ranges(other), None);
        assert_eq!(services.input_text(other, 0..3), None);
        remove(other);
        remove(window);
        drop(ui);
    }

    /// With nothing composed, an input method puts text in place of
    /// committed text (Pinyin turning the "." after a digit into "。" and
    /// back), and selects committed text to compose in its place
    /// (reconversion).
    #[test]
    fn an_input_method_replaces_and_reconverts_committed_text() {
        let (mut ui, editor, value, window) = field_window("pi 1.");
        let services = Windows;
        editor.set_selection(5, 5);
        assert!(services.replace_input_range(window, 4..5, "。"));
        assert_eq!(value.get(), "pi 1。");
        assert_eq!(
            services.input_ranges(window),
            Some((5..5, None)),
            "the caret after it"
        );
        assert!(services.select_input_range(window, 0..2));
        assert_eq!(services.input_ranges(window), Some((0..2, None)));
        compose(&mut ui, "π");
        assert_eq!(services.input_ranges(window), Some((1..1, Some(0..1))));
        assert_eq!(
            services.input_text(window, 0..9),
            Some(("π 1。".into(), 0..4))
        );
        remove(window);
    }

    /// An input method asking where a range of the text is gets the box of
    /// those characters, in the view's points, as NSTextView answers: a
    /// clause stays where it is as more is typed after it.
    #[test]
    fn an_input_method_asking_where_composed_characters_are_gets_their_box() {
        let (mut ui, editor, _value, window) = field_window("Hello world");
        let services = Windows;
        editor.set_selection(6, 6);
        compose(&mut ui, "日本");
        let second = services.input_area(window, 7..8).unwrap();
        let shown = editor.text_area(9..12).unwrap();
        assert_eq!(
            second,
            (
                f64::from(shown.x),
                f64::from(shown.y),
                f64::from(shown.width),
                f64::from(shown.height)
            )
        );
        assert!(
            second.2 > 1.,
            "a character's width, not a caret's: {second:?}"
        );
        // More typed after it: the same character is where it was, while
        // the caret (the IME area) moved on.
        compose(&mut ui, "日本語");
        assert_eq!(services.input_area(window, 7..8), Some(second));
        let caret = editor.input_method_area();
        assert!(
            f64::from(caret.x) > second.0 + second.2,
            "{caret:?} {second:?}"
        );
        // Past the end: the end.
        let end = services.input_area(window, 99..99).unwrap();
        assert!(end.0 >= second.0 + second.2);
        // At twice the scale, twice the points.
        set_scale(window, (2., 2.));
        let scaled = services.input_area(window, 7..8).unwrap();
        assert_eq!(
            scaled,
            (second.0 * 2., second.1 * 2., second.2 * 2., second.3 * 2.)
        );
        remove(window);
    }
}
