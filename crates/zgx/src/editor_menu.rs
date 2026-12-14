//! An editor's context menu, as each platform's own text fields have one:
//! Cut, Copy, Paste and Select All (AppKit's NSTextView); with Delete after
//! Paste and Select All apart (GTK's GtkText and GtkTextView); and with
//! Undo above those (Win32's EDIT). Each is disabled where it would do
//! nothing: nothing selected, a read-only or password field, an empty
//! clipboard, nothing to undo.
use crate::{
    compose::menu_item,
    platform::PlatformService,
    text_edit::EditAction,
    widgets::{EditorHandle, TextEdits, WeakUi},
};
use std::rc::Rc;

pub(crate) fn context_menu(
    editor: EditorHandle,
    platform: Option<Rc<PlatformService>>,
    ui: WeakUi,
) -> crate::compose_context_menu::ContextMenuBuilder {
    Box::new(move |_, _| {
        // A password field's text never leaves it: `copy` gives nothing.
        let copyable = !editor.copy().is_empty();
        let editable = !editor.is_read_only();
        let clipboard = platform
            .as_ref()
            .and_then(|platform| platform.0.clipboard_text())
            .filter(|text| !text.is_empty());
        // A copy's atoms, for a text area that takes them.
        let atoms = platform
            .as_ref()
            .filter(|_| editor.takes_atoms())
            .and_then(|platform| platform.0.clipboard_typed(crate::widgets::ATOMS_TYPE));
        // An editor hearing pastes may want one with no text in it (an image).
        let takes = ui.upgrade().is_some_and(|ui| ui.takes_paste(editor.node));
        let (cut, copy, paste, all) = (
            (editor.clone(), platform.clone(), ui.clone()),
            (editor.clone(), platform.clone(), ui.clone()),
            (editor.clone(), ui.clone()),
            editor.clone(),
        );
        // On a misspelled word: the checker's guesses first, as AppKit's
        // and the browsers' menus have them.
        let mut items = platform
            .as_ref()
            .map(|platform| crate::editor_spell::menu_items(&editor, platform))
            .unwrap_or_default();
        // Look Up the selection, where the platform looks words up.
        if copyable && let Some(platform) = platform.clone().filter(|p| p.0.looks_up()) {
            let look = editor.clone();
            items.insert(
                0,
                menu_item(crate::selection::look_up_label(&editor.copy()))
                    .id("editor-look-up")
                    .on_click(move || {
                        look.look_up(&platform);
                    }),
            );
        }
        if !items.is_empty() {
            items.push(separator());
        }
        // Win32's EDIT: Undo, then its own group.
        if cfg!(windows) {
            let undo = editor.clone();
            items.extend([
                menu_item("Undo")
                    .id("editor-undo")
                    .disabled(!(editable && editor.can_undo()))
                    .on_click(move || {
                        undo.undo();
                    }),
                separator(),
            ]);
        }
        // A password's selection is deleted as any other, though never copied.
        let (anchor, focus) = editor.selection();
        let delete = editor.clone();
        let select_all = menu_item("Select All")
            .id("editor-select-all")
            .on_click(move || all.select_all());
        items.extend([
            menu_item("Cut")
                .id("editor-cut")
                .disabled(!(copyable && editable && platform.is_some()))
                .on_click(move || {
                    let (editor, platform, ui) = &cut;
                    if let (Some(platform), Some(ui)) = (platform, ui.upgrade()) {
                        editor.cut_to_clipboard(&ui, platform);
                    }
                }),
            menu_item("Copy")
                .id("editor-copy")
                .disabled(!(copyable && platform.is_some()))
                .on_click(move || {
                    let (editor, platform, ui) = &copy;
                    if let (Some(platform), Some(ui)) = (platform, ui.upgrade()) {
                        editor.copy_to_clipboard(&ui, platform);
                    }
                }),
            menu_item("Paste")
                .id("editor-paste")
                .disabled(!editable || (clipboard.is_none() && !takes))
                .on_click(move || {
                    let (editor, ui) = &paste;
                    if let Some(ui) = ui.upgrade() {
                        ui.paste_into_with(editor, clipboard.as_deref(), atoms.as_deref());
                    }
                }),
        ]);
        // GTK's and Win32's: Delete after Paste, Select All a group apart.
        if cfg!(not(target_os = "macos")) {
            items.extend([
                menu_item("Delete")
                    .id("editor-delete")
                    .disabled(!(editable && anchor != focus))
                    .on_click(move || {
                        delete.edit(EditAction::DeleteForward, false);
                    }),
                separator(),
            ]);
        }
        items.push(select_all);
        items
    })
}

/// A rule between a menu's groups.
fn separator() -> crate::compose::View {
    use crate::style::Styled;
    crate::compose::div()
        .h(1.)
        .my(4.)
        .mx(8.)
        .bg(crate::theme::tok::BORDER_STRONG)
}
