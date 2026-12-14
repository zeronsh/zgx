use zgx::{
    compose::prelude::*,
    input::{EventPhase, InputEvent},
    widgets::Ui,
};

#[test]
fn accessible_selection_clamps_unicode_preserves_direction_and_cancels_preedit() {
    let mut ui = Ui::new(300., 200.);
    let value = ui.signal("a\u{301}🙂z".to_owned());
    let editor = ui.text_input(ui.root(), "Editor", value.clone(), 180., true);
    ui.prepare_frame();
    ui.input.focus(&ui.scene, Some(editor.node));
    assert!(ui.set_accessible_text_selection(editor.node, 3, 7));
    ui.dispatch(InputEvent::ImePreedit {
        text: "候補".into(),
        cursor: Some((0, 3)),
    });
    assert!(editor.editor.borrow().preedit().is_some());
    assert!(ui.set_accessible_text_selection(editor.node, usize::MAX, 2));
    ui.prepare_frame();
    assert!(editor.editor.borrow().preedit().is_none());
    let selection = editor.editor.borrow().selection();
    assert_eq!((selection.anchor, selection.focus), (8, 0));
    assert_eq!(value.get(), "a\u{301}🙂z");
    let semantics = ui.semantics.borrow();
    let node = semantics.get(editor.node).unwrap();
    assert_eq!(node.value.as_deref(), Some("a\u{301}🙂z"));
    assert_eq!(node.text_selection, Some((8, 0)));
    let revision = semantics.revision();
    drop(semantics);
    assert!(ui.set_accessible_text_selection(editor.node, 8, 0));
    assert_eq!(ui.semantics.borrow().revision(), revision);
}

#[test]
fn accessible_selection_obeys_cancellation_disability_modal_scope_and_disposal() {
    let mut ui = Ui::new(400., 300.);
    let cancel = ui.signal(true);
    let read = cancel.clone();
    let value = ui.signal("abcdef".to_owned());
    let mounted = ui.mount(
        column().children([
            text_input("Editor", value)
                .id("editor")
                .on_event(move |cx| {
                    if cx.phase == EventPhase::Target
                        && read.get()
                        && matches!(cx.event, InputEvent::SetTextSelection { .. })
                    {
                        cx.prevent_default();
                    }
                }),
            column().id("scope").child(button().child(text("Scoped"))),
        ]),
    );
    ui.prepare_frame();
    let node = mounted.find("editor").unwrap();
    ui.input.focus(&ui.scene, Some(node));
    let editor = ui.focused_editor().unwrap();
    let initial = editor.editor.borrow().selection();
    ui.set_accessible_text_selection(node, 1, 4);
    assert_eq!(editor.editor.borrow().selection(), initial);
    cancel.set(false);
    assert!(ui.set_accessible_text_selection(node, 1, 4));
    ui.set_disabled(node, true);
    assert!(!ui.set_accessible_text_selection(node, 0, 0));
    assert_eq!(editor.editor.borrow().selection().focus, 4);
    ui.set_disabled(node, false);
    let scope = mounted.find("scope").unwrap();
    assert!(ui.input.push_focus_scope(&ui.scene, scope));
    assert!(!ui.set_accessible_text_selection(node, 0, 0));
    assert_eq!(editor.editor.borrow().selection().focus, 4);
    mounted.unmount();
    assert!(!ui.set_accessible_text_selection(node, 0, 0));
}

#[test]
fn selection_action_reveals_wrapped_caret_and_updates_committed_metadata() {
    let mut ui = Ui::new(200., 150.);
    let value = ui.signal("abcdefghij".repeat(30));
    let mounted = ui.mount(
        text_area("Editor", value.clone())
            .size(100., 60.)
            .text_wrap(true)
            .id("editor"),
    );
    ui.prepare_frame();
    let node = mounted.find("editor").unwrap();
    ui.input.focus(&ui.scene, Some(node));
    let editor = ui.focused_editor().unwrap();
    assert!(ui.set_accessible_text_selection(node, value.get().len(), value.get().len()));
    ui.prepare_frame();
    let scene = ui.scene.borrow();
    let bounds = scene.bounds(node);
    let caret = scene.bounds(editor.caret);
    assert!(caret.y >= bounds.y && caret.y + caret.height <= bounds.y + bounds.height);
    drop(scene);
    assert_eq!(
        ui.semantics.borrow().get(node).unwrap().text_selection,
        Some((300, 300))
    );
}

#[test]
fn a_password_tells_assistive_technology_bullets_never_its_text() {
    let mut ui = Ui::new(300., 200.);
    let value = ui.signal("hunter2é".to_owned());
    let editor = ui.text_input(ui.root(), "Password", value.clone(), 180., false);
    editor.set_secure(true);
    ui.prepare_frame();
    ui.input.focus(&ui.scene, Some(editor.node));
    let bullet = '\u{2022}'.len_utf8();
    {
        let semantics = ui.semantics.borrow();
        let node = semantics.get(editor.node).unwrap();
        assert_eq!(node.value.as_deref(), Some("\u{2022}".repeat(8).as_str()));
        assert!(!format!("{node:?}").contains("hunter2"), "{node:?}");
    }
    // Its selection counts bullets both ways: a reader's selection of the
    // last two lands on the text's last two characters.
    assert!(ui.set_accessible_text_selection(editor.node, 6 * bullet, 8 * bullet));
    ui.prepare_frame();
    let selection = editor.editor.borrow().selection();
    assert_eq!((selection.anchor, selection.focus), (6, 9));
    let told = ui
        .semantics
        .borrow()
        .get(editor.node)
        .unwrap()
        .text_selection;
    assert_eq!(told, Some((6 * bullet, 8 * bullet)));
    // Shown again, it tells its text.
    editor.set_secure(false);
    value.set("hunter3".into());
    ui.prepare_frame();
    let semantics = ui.semantics.borrow();
    assert_eq!(
        semantics.get(editor.node).unwrap().value.as_deref(),
        Some("hunter3")
    );
}

/// While an input method composes, a text field tells the composition in
/// its text, and the input method's selection in it, on macOS, as
/// NSTextField's and NSTextView's value and selected range do (VoiceOver
/// reads the marked text there), and on Windows through the Text Services
/// Framework, as RichEdit's and WPF's TextBox's UI Automation value and
/// selection do; through IMM32, and on Linux, the committed text alone, as a
/// Win32 edit and a GtkEntry tell. A reader's selection in that text lands
/// in the committed text, and the commit is told on every platform.
#[test]
fn a_composition_is_in_the_text_told_on_macos_and_through_windows_text_services() {
    if cfg!(windows) {
        for framework in [true, false] {
            zgx::widgets::tell_compositions(framework);
            composition_told(framework);
        }
        zgx::widgets::tell_compositions(false);
    } else {
        composition_told(cfg!(target_os = "macos"));
    }
}

fn composition_told(in_text: bool) {
    fn told(ui: &Ui, node: zgx::scene::NodeId) -> (String, (usize, usize)) {
        let semantics = ui.semantics.borrow();
        let node = semantics.get(node).unwrap();
        (node.value.clone().unwrap(), node.text_selection.unwrap())
    }
    let mut ui = Ui::new(300., 200.);
    let value = ui.signal("Hello world".to_owned());
    let editor = ui.text_input(ui.root(), "Editor", value.clone(), 180., true);
    ui.prepare_frame();
    ui.input.focus(&ui.scene, Some(editor.node));
    assert!(ui.set_accessible_text_selection(editor.node, 6, 6));
    let compose = |ui: &mut Ui| {
        ui.dispatch(InputEvent::ImePreedit {
            text: "日本".into(),
            cursor: Some((3, 3)),
        });
        ui.prepare_frame();
    };
    compose(&mut ui);
    if in_text {
        assert_eq!(told(&ui, editor.node), ("Hello 日本world".into(), (9, 9)));
    } else {
        assert_eq!(told(&ui, editor.node), ("Hello world".into(), (6, 6)));
    }
    ui.dispatch(InputEvent::ImeCommit("日本".into()));
    ui.prepare_frame();
    assert_eq!(value.get(), "Hello 日本world");
    assert_eq!(told(&ui, editor.node), ("Hello 日本world".into(), (12, 12)));
    // A reader's caret after the composition: "Hello 日本日本w|orld" is
    // "Hello 日本w|orld" committed.
    compose(&mut ui);
    let after = if in_text { 19 } else { 13 };
    assert!(ui.set_accessible_text_selection(editor.node, after, after));
    ui.prepare_frame();
    assert!(editor.editor.borrow().preedit().is_none());
    assert_eq!(editor.editor.borrow().selection().focus, 13);
    assert_eq!(told(&ui, editor.node), ("Hello 日本world".into(), (13, 13)));
}
