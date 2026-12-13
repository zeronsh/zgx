//! macOS's Services menu on a window's selection (winit's view answers it,
//! `winit::platform::macos::set_selection_services`): a service takes the
//! selected text, a field's or selectable text's, and one that returns
//! text puts it in place of a field's selection, as in AppKit's text views.
//! The same views ask where an input method's composition shows
//! (`firstRectForCharacterRange:`, `marked_text_area`).
use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
};
use winit::window::WindowId;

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
    /// Where `range` (UTF-16, of the composition) shows: the box of its
    /// characters, as NSTextView answers an input method (Kotoeri asks for
    /// the clause it converts, which stays put as it is typed; Pinyin for
    /// the last character). Before, every range was the IME area, which
    /// follows the caret: the candidates moved a character a key.
    fn marked_text_area(
        &self,
        window: WindowId,
        range: std::ops::Range<usize>,
    ) -> Option<(f64, f64, f64, f64)> {
        let editor = ui(window)?.focused_editor()?;
        let shown = {
            let e = editor.editor.borrow();
            let preedit = e.preedit()?;
            let byte = |utf16: usize| {
                let mut units = 0;
                for (at, c) in preedit.text.char_indices() {
                    if units >= utf16 {
                        return at;
                    }
                    units += c.len_utf16();
                }
                preedit.text.len()
            };
            let start = e.selection().range().start;
            start + byte(range.start)..start + byte(range.end)
        };
        let area = editor.text_area(shown)?;
        let (sx, sy) = scale(window);
        Some((
            f64::from(area.x) * sx,
            f64::from(area.y) * sy,
            f64::from(area.width) * sx,
            f64::from(area.height) * sy,
        ))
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

    /// An input method asking where a range of the composition is gets
    /// the box of those characters (UTF-16 offsets into the composition),
    /// in the view's points, as NSTextView answers: a clause stays where it
    /// is as more is typed after it. Nothing composed answers nothing (the
    /// IME area then).
    #[test]
    fn an_input_method_asking_where_composed_characters_are_gets_their_box() {
        let mut ui = zgx::widgets::Ui::new(400., 300.);
        let value = ui.signal(String::from("Hello world"));
        let view = ui.mount(column().child(text_input("Name", value).id("field").size(300., 30.)));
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
        let services = Windows;
        let field = view.find("field").unwrap();
        ui.input.focus(&ui.scene, Some(field));
        let editor = ui.editor(field).unwrap();
        editor.set_selection(6, 6);
        assert_eq!(
            services.marked_text_area(window, 0..1),
            None,
            "nothing composed"
        );
        let compose = |ui: &mut zgx::widgets::Ui, text: &str| {
            ui.dispatch(zgx::input::InputEvent::ImePreedit {
                text: text.into(),
                cursor: Some((text.len(), text.len())),
            });
            ui.prepare_frame();
        };
        compose(&mut ui, "日本");
        let second = services.marked_text_area(window, 1..2).unwrap();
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
        assert_eq!(services.marked_text_area(window, 1..2), Some(second));
        let caret = editor.input_method_area();
        assert!(
            f64::from(caret.x) > second.0 + second.2,
            "{caret:?} {second:?}"
        );
        // Past its end: its end.
        let end = services.marked_text_area(window, 9..9).unwrap();
        assert!(end.0 >= second.0 + second.2);
        // At twice the scale, twice the points.
        set_scale(window, (2., 2.));
        let scaled = services.marked_text_area(window, 1..2).unwrap();
        assert_eq!(
            scaled,
            (second.0 * 2., second.1 * 2., second.2 * 2., second.3 * 2.)
        );
        remove(window);
    }
}
