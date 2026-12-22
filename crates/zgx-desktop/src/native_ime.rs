//! Route composition only to the editor owning the current native IME session.
use winit::event::Ime;
use zgx::{
    input::InputEvent,
    scene::NodeId,
    text_edit::ClauseStyle,
    widgets::{LayoutFeedbackError, Ui},
};

/// Winit clears its marked-text buffer on disable, but macOS also retains
/// dead-key/candidate state in NSTextInputContext. Reset that native state before
/// enabling composition for another retained editor sharing the same NSView.
pub(crate) fn discard_native_composition(window: &winit::window::Window) {
    #[cfg(target_os = "macos")]
    {
        use objc2::{MainThreadMarker, rc::autoreleasepool};
        use objc2_app_kit::NSView;
        use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
        let Some(_main_thread) = MainThreadMarker::new() else {
            return;
        };
        let Ok(handle) = window.window_handle() else {
            return;
        };
        let RawWindowHandle::AppKit(handle) = handle.as_raw() else {
            return;
        };
        autoreleasepool(|_| {
            // SAFETY: The borrowed winit Window/handle keep the NSView alive;
            // winit hands out an AppKit handle only on the main thread.
            let view = unsafe { handle.ns_view.cast::<NSView>().as_ref() };
            if let Some(context) = view.inputContext() {
                context.discardMarkedText();
            }
        });
    }
    #[cfg(not(target_os = "macos"))]
    let _ = window;
}

/// Native composition permission follows editability, not logical focus.
/// The editor an input method composes into: focused, editable, and not a
/// password's. A password field takes no input method, as browsers' don't
/// (Chrome turns it off there on every platform): its keys type their
/// characters, nothing composes them where a candidate window shows them.
pub(crate) fn editable_editor(ui: &Ui, native_focused: bool) -> Option<zgx::widgets::EditorHandle> {
    native_focused
        .then(|| ui.focused_editor())
        .flatten()
        .filter(|editor| !editor.is_read_only() && !editor.is_secure())
}

/// Tell the window's input context its characters moved, as AppKit's text
/// view does when its selection or marked text changes (`sync_ime_area`):
/// an input method asks again where they are (`firstRectForCharacterRange:`).
#[cfg(target_os = "macos")]
pub(crate) fn invalidate_character_coordinates(window: &winit::window::Window) {
    use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
    let Ok(handle) = window.window_handle() else {
        return;
    };
    let RawWindowHandle::AppKit(handle) = handle.as_raw() else {
        return;
    };
    // SAFETY: winit's content view, alive while its window is (borrowed
    // here); winit hands out an AppKit handle only on the main thread.
    let view = unsafe { handle.ns_view.cast::<objc2_app_kit::NSView>().as_ref() };
    if let Some(context) = view.inputContext() {
        context.invalidateCharacterCoordinates();
    }
}

/// Where an IMM32 input method's candidates go (winit's cursor area), in
/// the window's points: the clause it converts; while a composition shows
/// with none, the composition's start, where a Win32 edit and WPF's text
/// box keep them as the caret moves through it; else the caret.
#[cfg(any(windows, test))]
pub(crate) fn candidate_area(editor: &zgx::widgets::EditorHandle) -> zgx::scene::Rect {
    if editor.composition_area().is_none() {
        let start = {
            let e = editor.editor.borrow();
            e.preedit().map(|_| e.selection().range().start)
        };
        if let Some(at) = start.and_then(|start| editor.text_area(start..start)) {
            return at;
        }
    }
    editor.input_method_area()
}

/// What an input method is told an editor takes (winit's `ImePurpose`, a
/// Wayland text-input-v3 content purpose) for its `InputMode`. Wayland has
/// no search purpose or one with no on-screen keyboard: those are normal.
/// The purposes past `Normal` are the vendored winit's (`zgx_winit_patched`);
/// with crates.io's, every field is normal.
#[cfg(not(zgx_winit_patched))]
pub(crate) fn ime_purpose(_: zgx::text_edit::InputMode) -> winit::window::ImePurpose {
    winit::window::ImePurpose::Normal
}
/// What an input method is told an editor takes (winit's `ImePurpose`, a
/// Wayland text-input-v3 content purpose) for its `InputMode`. Wayland has
/// no search purpose or one with no on-screen keyboard: those are normal.
#[cfg(zgx_winit_patched)]
pub(crate) fn ime_purpose(mode: zgx::text_edit::InputMode) -> winit::window::ImePurpose {
    use winit::window::ImePurpose;
    use zgx::text_edit::InputMode;
    match mode {
        InputMode::Text | InputMode::Search | InputMode::None => ImePurpose::Normal,
        InputMode::Email => ImePurpose::Email,
        InputMode::Url => ImePurpose::Url,
        InputMode::Decimal => ImePurpose::Number,
        InputMode::Numeric => ImePurpose::Digits,
        InputMode::Tel => ImePurpose::Phone,
    }
}

/// Whether the input method may check and correct the spelling of what it
/// composes into: an editor whose own is checked or corrected
/// (`View::spellcheck`, `View::autocorrect`), as Chrome's text-input-v3
/// says a field's is (its spellcheck content hint; the vendored winit's
/// `WindowExtWayland::set_ime_spellcheck`). Nothing elsewhere.
#[cfg(all(target_os = "linux", zgx_winit_patched))]
pub(crate) fn set_ime_spellcheck(window: &winit::window::Window, spellcheck: bool) {
    use winit::platform::wayland::WindowExtWayland;
    window.set_ime_spellcheck(spellcheck);
}
#[cfg(not(all(target_os = "linux", zgx_winit_patched)))]
pub(crate) fn set_ime_spellcheck(_: &winit::window::Window, _: bool) {}

/// Whether a password field has the keyboard: on macOS the host turns on
/// secure keyboard entry meanwhile (`secure_input`), as Chrome and AppKit's
/// secure text fields do, so no other process reads what it types.
pub(crate) fn password_focused(ui: &Ui, native_focused: bool) -> bool {
    native_focused
        && ui
            .focused_editor()
            .is_some_and(|editor| editor.is_secure() && !editor.is_read_only())
}

/// macOS's secure keyboard entry (`EnableSecureEventInput`), on or off: on
/// while a password field has the keyboard. HIToolbox has the functions and
/// AppKit has loaded it already, so they're looked up rather than linked
/// (no framework loaded at startup for them).
#[cfg(target_os = "macos")]
pub(crate) fn secure_input(on: bool) {
    use std::ffi::{c_char, c_void};
    unsafe extern "C" {
        fn dlsym(handle: *mut c_void, symbol: *const c_char) -> *mut c_void;
    }
    // RTLD_DEFAULT on Apple's platforms.
    let default = -2isize as *mut c_void;
    let name: &[u8] = match on {
        true => b"EnableSecureEventInput\0",
        false => b"DisableSecureEventInput\0",
    };
    // SAFETY: a lookup by a nul-terminated name; the function, when found,
    // takes nothing and returns an OSStatus.
    unsafe {
        let function = dlsym(default, name.as_ptr().cast());
        if !function.is_null() {
            let function: extern "C" fn() -> i32 = std::mem::transmute(function);
            function();
        }
    }
}

/// A reset must cross both native context notifications before accepting text.
/// Winit's X11 and Wayland backends emit these when IME is toggled; macOS
/// emits Disabled on cancellation and Enabled at the next marked-text session.
/// This filters events queued before the reset boundary, not a protocol epoch:
/// winit's Wayland notifications are local and its Done handling does not expose
/// a serial. A delayed server commit arriving after Enabled cannot be identified
/// here without backend support. Do not require preedit before the next commit:
/// input methods may legitimately commit without sending marked text first.
#[derive(Default)]
pub(crate) enum RestartBarrier {
    #[default]
    Open,
    AwaitDisabled,
    AwaitEnabled,
}
impl RestartBarrier {
    pub(crate) fn target_changed(
        &mut self,
        previous: Option<NodeId>,
        next: Option<NodeId>,
        composing: bool,
    ) {
        if composing && previous.is_some() && previous != next {
            *self = Self::AwaitDisabled;
        }
        // macOS emits no Disabled when no marked-text session existed. Do not
        // introduce a barrier in that case. Re-enabling preserves a pending reset.
    }
    pub(crate) fn accepts(&mut self, event: &Ime) -> bool {
        match self {
            Self::Open => true,
            Self::AwaitDisabled => {
                if matches!(event, Ime::Disabled) {
                    *self = Self::AwaitEnabled;
                }
                false
            }
            Self::AwaitEnabled => {
                if matches!(event, Ime::Enabled) {
                    *self = Self::Open;
                }
                false
            }
        }
    }
}

/// Tracks explicit editor cancellation independently of native preedit lifecycle.
/// Empty native preedit and successful commit do not change this revision.
#[derive(Default)]
pub(crate) struct CancellationTracker {
    observed: Option<(NodeId, u64)>,
}
impl CancellationTracker {
    pub(crate) fn sync(
        &mut self,
        ui: &Ui,
        native_focused: bool,
        session_target: Option<NodeId>,
        barrier: &mut RestartBarrier,
        active: &mut bool,
    ) -> bool {
        let current = editable_editor(ui, true).map(|editor| {
            (
                editor.node,
                editor.editor.borrow().composition_cancel_revision(),
            )
        });
        if current.is_none() {
            *active = false;
        }
        let previous = std::mem::replace(&mut self.observed, current);
        let cancelled = native_focused
            && current.is_some_and(|(node, revision)| {
                session_target == Some(node)
                    && previous
                        .is_some_and(|(old, old_revision)| old == node && old_revision != revision)
            });
        if cancelled {
            *active = false;
            *barrier = RestartBarrier::AwaitDisabled;
        }
        cancelled
    }
}

pub(crate) fn composition_target(ui: &Ui) -> Option<NodeId> {
    editable_editor(ui, true).and_then(|editor| {
        editor
            .editor
            .borrow()
            .preedit()
            .is_some()
            .then_some(editor.node)
    })
}

/// Returns a new composing state only when an event belonged to this session.
/// Native focus loss keeps logical focus for restoration, so checking the
/// focused editor alone would admit late input from a deactivated native window.
pub(crate) fn dispatch(
    ui: &mut Ui,
    native_focused: bool,
    session_target: Option<NodeId>,
    event: Ime,
) -> Result<Option<bool>, LayoutFeedbackError> {
    // How an X input method marks the composition (XIM feedback), as clauses.
    let clauses = match &event {
        Ime::Preedit(text, _) => xim_clauses(text),
        _ => None,
    };
    dispatch_marked(ui, native_focused, session_target, event, clauses)
}

/// `dispatch`, a preedit marked with `clauses` as its input method marks it
/// (none: the composition's own underline).
pub(crate) fn dispatch_marked(
    ui: &mut Ui,
    native_focused: bool,
    session_target: Option<NodeId>,
    event: Ime,
    clauses: Option<Vec<(std::ops::Range<usize>, ClauseStyle)>>,
) -> Result<Option<bool>, LayoutFeedbackError> {
    if !native_focused
        || session_target.is_none()
        || session_target != editable_editor(ui, true).map(|editor| editor.node)
    {
        return Ok(None);
    }
    let styled = match (&event, clauses) {
        (Ime::Preedit(text, cursor), Some(clauses)) => {
            Some((text.clone(), preedit_cursor(text, *cursor), clauses))
        }
        _ => None,
    };
    let event = match event {
        Ime::Enabled => return Ok(None),
        Ime::Disabled => InputEvent::ImePreedit {
            text: String::new(),
            cursor: None,
        },
        Ime::Preedit(text, cursor) => InputEvent::ImePreedit {
            cursor: preedit_cursor(&text, cursor),
            text,
        },
        Ime::Commit(text) => InputEvent::ImeCommit(text),
        #[cfg(zgx_winit_patched)]
        Ime::DeleteSurrounding {
            before_bytes,
            after_bytes,
        } => {
            delete_surrounding(&*ui, before_bytes, after_bytes);
            return Ok(Some(composition_target(ui) == session_target));
        }
    };
    let result = ui.try_dispatch(event)?;
    // The composition the editor took, marked as the input method marks it.
    if let Some((text, cursor, clauses)) = styled
        && let Some(editor) = editable_editor(ui, true)
        && editor
            .editor
            .borrow()
            .preedit()
            .is_some_and(|preedit| preedit.text == text)
    {
        editor.set_composition(&text, cursor, &clauses);
    }
    // Custom handlers may reject or replace preedit. Keyboard suppression must
    // follow the editor's actual state, not the text of the incoming event.
    Ok(Some(
        !result.focus_changed && composition_target(ui) == session_target,
    ))
}

/// The clauses an X input method (XIM) marks `text` with, the preedit being
/// handled: its reversed or highlighted run (`XIMReverse`, `XIMHighlight`:
/// fcitx5's highlight, IBus's background) is the clause being converted,
/// drawn with the thick underline, and an underlined run (`XIMUnderline`) a
/// thin one, as GTK's XIM context underlines it; a run with neither, none.
/// `None` where nothing is reversed or highlighted: the composition's own
/// underline, as before.
#[cfg(all(target_os = "linux", zgx_winit_patched))]
fn xim_clauses(text: &str) -> Option<Vec<(std::ops::Range<usize>, ClauseStyle)>> {
    clauses_of_feedback(text, winit::platform::x11::ime_preedit_feedback())
}
#[cfg(not(all(target_os = "linux", zgx_winit_patched)))]
fn xim_clauses(_: &str) -> Option<Vec<(std::ops::Range<usize>, ClauseStyle)>> {
    None
}

/// `xim_clauses` of `runs`, each `XIMFeedback` over a byte range of `text`.
#[cfg_attr(not(all(target_os = "linux", zgx_winit_patched)), allow(dead_code))]
pub(crate) fn clauses_of_feedback(
    text: &str,
    runs: Vec<(std::ops::Range<usize>, u32)>,
) -> Option<Vec<(std::ops::Range<usize>, ClauseStyle)>> {
    const REVERSE: u32 = 1;
    const UNDERLINE: u32 = 2;
    const HIGHLIGHT: u32 = 4;
    let marked = runs
        .iter()
        .any(|(_, bits)| bits & (REVERSE | HIGHLIGHT) != 0);
    let whole = runs.last().map(|(range, _)| range.end) == Some(text.len());
    (marked && whole).then(|| {
        runs.into_iter()
            .filter_map(|(range, bits)| match bits {
                bits if bits & (REVERSE | HIGHLIGHT) != 0 => Some((range, ClauseStyle::Target)),
                bits if bits & UNDERLINE != 0 => Some((range, ClauseStyle::Input)),
                _ => None,
            })
            .collect()
    })
}

/// The most of a line Wayland's input method is told (text-input-v3's
/// limit on `set_surrounding_text`, in bytes).
#[cfg_attr(not(all(target_os = "linux", zgx_winit_patched)), allow(dead_code))]
const SURROUNDING_BYTES: usize = 4000;

/// What of `line` an input method is told around the caret (`focus`, and
/// the selection's `anchor`, bytes in it): all of it, or the
/// `SURROUNDING_BYTES` about the caret on characters' boundaries; with
/// where the caret and anchor are in that.
#[cfg_attr(not(all(target_os = "linux", zgx_winit_patched)), allow(dead_code))]
pub(crate) fn surrounding(
    line: &str,
    focus: usize,
    anchor: usize,
) -> (std::ops::Range<usize>, usize, usize) {
    if line.len() <= SURROUNDING_BYTES {
        return (0..line.len(), focus, anchor);
    }
    let mut end = (focus + SURROUNDING_BYTES / 2).min(line.len());
    let mut start = end.saturating_sub(SURROUNDING_BYTES);
    while !line.is_char_boundary(start) {
        start += 1;
    }
    while !line.is_char_boundary(end) {
        end -= 1;
    }
    let anchor = anchor.clamp(start, end);
    (start..end, focus - start, anchor - start)
}

/// The editor, text revision and selection an input method was told the
/// text around (`tell_surrounding`).
#[cfg(all(target_os = "linux", zgx_winit_patched))]
pub(crate) type Surrounding = (NodeId, u64, usize, usize);

/// Tell Wayland's input method the text around `editor`'s caret
/// (text-input-v3 `set_surrounding_text`), as GTK and Chrome do: the line
/// the caret is on, at most 4000 bytes of it (`surrounding`), and where the
/// selection lies in it, unless it was `told` that already. An input method
/// reads it to predict and to convert again, and deletes in it
/// (`Ime::DeleteSurrounding`). A composition is left out of it, as GTK
/// leaves it out. Told before the input method is allowed too, so the
/// enable carries it: wlroots forwards only what the enable's commit had.
/// What it was told now.
#[cfg(all(target_os = "linux", zgx_winit_patched))]
pub(crate) fn tell_surrounding(
    window: &winit::window::Window,
    editor: Option<&zgx::widgets::EditorHandle>,
    told: Option<Surrounding>,
) -> Option<Surrounding> {
    use winit::platform::wayland::WindowExtWayland;
    let editor = editor?;
    let model = editor.editor.borrow();
    let selection = model.selection();
    let now = (
        editor.node,
        model.revision(),
        selection.anchor,
        selection.focus,
    );
    if told == Some(now) {
        return told;
    }
    let line = model.line_around(selection.focus);
    let text = model.slice(line.clone());
    let anchor = selection.anchor.clamp(line.start, line.end) - line.start;
    let (range, cursor, anchor) = surrounding(&text, selection.focus - line.start, anchor);
    window.set_ime_surrounding_text(&text[range], cursor, anchor);
    Some(now)
}

/// An input method deletes `before` bytes before the selection and `after`
/// after it (Wayland's `delete_surrounding_text`, before it commits what
/// replaces them), the selection with them: in the line the caret is on,
/// which is what it was told; on characters' boundaries or not at all.
#[cfg(zgx_winit_patched)]
fn delete_surrounding(ui: &Ui, before: usize, after: usize) {
    let Some(editor) = editable_editor(ui, true) else {
        return;
    };
    let range = {
        let model = editor.editor.borrow();
        let selection = model.selection();
        let line = model.line_around(selection.focus);
        let (lo, hi) = (
            line.start.min(selection.range().start),
            line.end.max(selection.range().end),
        );
        let start = selection.range().start.saturating_sub(before).max(lo);
        let end = selection.range().end.saturating_add(after).min(hi);
        let text = model.slice(lo..hi);
        (text.is_char_boundary(start - lo) && text.is_char_boundary(end - lo)).then_some(start..end)
    };
    if let Some(range) = range.filter(|range| !range.is_empty()) {
        editor.replace_text(range, "");
    }
}

/// Where the caret sits in a composition. Windows' Korean IME reports the
/// syllable it composes with the cursor at its start (`GCS_CURSORPOS` 0),
/// and zgx drew the caret before it; Windows' own fields, and browsers,
/// show it after the syllable.
fn preedit_cursor(text: &str, cursor: Option<(usize, usize)>) -> Option<(usize, usize)> {
    #[cfg(windows)]
    if cursor == Some((0, 0)) && !text.is_empty() {
        use windows::Win32::UI::Input::KeyboardAndMouse::GetKeyboardLayout;
        // SAFETY: reads this (the UI) thread's keyboard layout.
        let language = unsafe { GetKeyboardLayout(0) }.0 as usize & 0x3ff;
        // LANG_KOREAN: the primary language of the layout's language id.
        if language == 0x12 {
            return Some((text.len(), text.len()));
        }
    }
    let _ = text;
    cursor
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::focus_memory::FocusMemory;

    /// An X input method's feedback marks clauses: reversed or highlighted,
    /// the one converted; underlined, a typed one; neither, none. Without a
    /// reversed run, or not over the whole text, the composition is drawn as
    /// it was.
    #[test]
    fn xim_feedback_marks_clauses() {
        // fcitx5's pinyin, its cursor at the start: "ni" highlighted.
        let text = "ni hao";
        assert_eq!(
            clauses_of_feedback(text, vec![(0..2, 3), (2..6, 2)]),
            Some(vec![
                (0..2, ClauseStyle::Target),
                (2..6, ClauseStyle::Input)
            ])
        );
        assert_eq!(
            clauses_of_feedback("你好", vec![(0..3, 4), (3..6, 0)]),
            Some(vec![(0..3, ClauseStyle::Target)])
        );
        // IBus's libpinyin underlines it all; none marks nothing.
        assert_eq!(clauses_of_feedback(text, vec![(0..6, 2)]), None);
        assert_eq!(clauses_of_feedback(text, vec![(0..6, 0)]), None);
        assert_eq!(clauses_of_feedback(text, Vec::new()), None);
        // Feedback for another text.
        assert_eq!(clauses_of_feedback(text, vec![(0..2, 1)]), None);
    }

    /// IMM32's candidates stay at the composition's start while it is
    /// typed, the caret moving through it, as a Win32 edit's and WPF's text
    /// box's do; at the clause once it converts; at the caret with none.
    #[test]
    fn candidates_stay_at_the_compositions_start_until_a_clause_converts() {
        use zgx::compose::prelude::*;
        let mut ui = Ui::new(500., 200.);
        let value = ui.signal("Hello world".to_owned());
        let view = ui.mount(text_input("Name", value).w(300.));
        ui.prepare_frame();
        ui.input.focus(&ui.scene, Some(view.node()));
        let editor = ui.focused_editor().unwrap();
        editor.set_selection(6, 6);
        ui.prepare_frame();
        let start = candidate_area(&editor);
        assert_eq!(start, editor.input_method_area(), "the caret with none");
        ui.dispatch(InputEvent::ImePreedit {
            text: "にほんご".into(),
            cursor: Some((12, 12)),
        });
        ui.prepare_frame();
        let caret = editor.input_method_area();
        assert!(
            caret.x > start.x + 10.,
            "the caret moved: {caret:?} {start:?}"
        );
        // Where the caret was: its box is its width about the text's
        // position (Windows' caret width, centred), the start's box none.
        let area = candidate_area(&editor);
        assert!(
            (area.x - start.x).abs() <= start.width.max(0.5)
                && area.y == start.y
                && area.height == start.height,
            "at the start: {area:?} {start:?}"
        );
        // Converting: the clause (the first two characters, six bytes).
        ui.dispatch(InputEvent::ImePreedit {
            text: "日本語".into(),
            cursor: Some((0, 6)),
        });
        ui.prepare_frame();
        assert_eq!(Some(candidate_area(&editor)), editor.composition_area());
        ui.dispatch(InputEvent::ImeCommit("日本語".into()));
        ui.prepare_frame();
        assert_eq!(candidate_area(&editor), editor.input_method_area());
        assert!(candidate_area(&editor).x > start.x, "the caret after it");
    }

    /// An input method is told all of a short line, and of a long one the
    /// 4000 bytes about the caret, cut between characters.
    #[test]
    fn surrounding_text_is_the_line_about_the_caret() {
        assert_eq!(surrounding("hello", 4, 1), (0..5, 4, 1));
        let line = "é".repeat(3000);
        let (range, cursor, anchor) = surrounding(&line, 3000, 10);
        assert!(range.len() <= SURROUNDING_BYTES && range.len() >= SURROUNDING_BYTES - 1);
        assert!(line.is_char_boundary(range.start) && line.is_char_boundary(range.end));
        assert_eq!(range.start + cursor, 3000);
        assert_eq!(anchor, 0, "an anchor outside is at the window's edge");
        let (range, cursor, _) = surrounding(&line, line.len(), line.len());
        assert_eq!((range.end, cursor), (line.len(), range.len()));
        let (range, cursor, _) = surrounding(&line, 0, 0);
        assert_eq!((range.start, cursor), (0, 0));
    }

    /// An editor's input mode is what its input method hears it takes:
    /// Wayland's content purposes, the rest normal.
    #[test]
    fn input_modes_are_content_purposes() {
        use winit::window::ImePurpose;
        use zgx::text_edit::InputMode;
        let purposes = [
            InputMode::Text,
            InputMode::Decimal,
            InputMode::Numeric,
            InputMode::Tel,
            InputMode::Search,
            InputMode::Email,
            InputMode::Url,
            InputMode::None,
        ]
        .map(ime_purpose);
        assert_eq!(
            purposes,
            [
                ImePurpose::Normal,
                ImePurpose::Number,
                ImePurpose::Digits,
                ImePurpose::Phone,
                ImePurpose::Normal,
                ImePurpose::Email,
                ImePurpose::Url,
                ImePurpose::Normal,
            ]
        );
    }

    #[test]
    fn rapid_read_only_toggle_keeps_native_reset_boundary() {
        let ui = Ui::new(100., 100.);
        let node = ui.root();
        let mut ordinary = RestartBarrier::default();
        ordinary.target_changed(Some(node), None, false);
        ordinary.target_changed(None, Some(node), false);
        assert!(ordinary.accepts(&Ime::Enabled));
        assert!(ordinary.accepts(&Ime::Preedit("fresh".into(), None)));
        for disabled_before_enable in [false, true] {
            let mut barrier = RestartBarrier::default();
            barrier.target_changed(Some(node), None, true);
            if disabled_before_enable {
                assert!(!barrier.accepts(&Ime::Disabled));
            }
            barrier.target_changed(None, Some(node), false);
            assert!(!barrier.accepts(&Ime::Commit("old".into())));
            if !disabled_before_enable {
                assert!(!barrier.accepts(&Ime::Disabled));
            }
            assert!(!barrier.accepts(&Ime::Commit("old".into())));
            assert!(!barrier.accepts(&Ime::Enabled));
            assert!(barrier.accepts(&Ime::Commit("new".into())));
        }
    }

    #[test]
    fn read_only_editor_rejects_ime_without_losing_logical_focus() {
        let mut ui = Ui::new(400., 200.);
        let value = ui.signal(String::from("Read me"));
        let editor = ui.text_input(ui.root(), "Document", value.clone(), 300., false);
        ui.input.focus(&ui.scene, Some(editor.node));
        let mut tracker = CancellationTracker::default();
        let mut barrier = RestartBarrier::default();
        let mut active = false;
        tracker.sync(&ui, true, Some(editor.node), &mut barrier, &mut active);
        active = dispatch(
            &mut ui,
            true,
            Some(editor.node),
            Ime::Preedit("中".into(), None),
        )
        .unwrap()
        .unwrap();
        assert!(active);
        editor.set_read_only(true);
        tracker.sync(&ui, true, Some(editor.node), &mut barrier, &mut active);
        assert!(!active);
        assert_eq!(ui.input.focused(), Some(editor.node));
        assert!(editable_editor(&ui, true).is_none());
        assert!(editor.editor.borrow().preedit().is_none());
        for event in [Ime::Preedit("旧".into(), None), Ime::Commit("旧".into())] {
            assert_eq!(
                dispatch(&mut ui, true, Some(editor.node), event).unwrap(),
                None
            );
        }
        assert_eq!(value.get(), "Read me");
        editor.set_read_only(false);
        assert_eq!(editable_editor(&ui, true).unwrap().node, editor.node);
        assert!(editable_editor(&ui, false).is_none());
        assert_eq!(
            dispatch(&mut ui, true, Some(editor.node), Ime::Commit("新".into())).unwrap(),
            Some(false)
        );
        assert_eq!(value.get(), "Read me新");
    }

    #[test]
    fn external_model_and_direct_selection_cancellation_restart_observed_session() {
        for model_write in [false, true] {
            let mut ui = Ui::new(300., 200.);
            let value = ui.signal("original".to_owned());
            let editor = ui.text_input(ui.root(), "Editor", value.clone(), 200., false);
            ui.input.focus(&ui.scene, Some(editor.node));
            let mut tracker = CancellationTracker::default();
            let mut barrier = RestartBarrier::default();
            let mut active = false;
            assert!(!tracker.sync(&ui, true, Some(editor.node), &mut barrier, &mut active));
            active = dispatch(
                &mut ui,
                true,
                Some(editor.node),
                Ime::Preedit("旧".into(), None),
            )
            .unwrap()
            .unwrap();
            if model_write {
                value.set("external".into());
            } else {
                editor.editor.borrow_mut().set_selection(0, 0);
                editor.refresh();
            }
            assert!(tracker.sync(&ui, true, Some(editor.node), &mut barrier, &mut active));
            assert!(!active);
            assert!(!barrier.accepts(&Ime::Commit("旧".into())));
            assert!(
                !tracker.sync(&ui, true, Some(editor.node), &mut barrier, &mut active),
                "same revision cannot restart repeatedly"
            );
            assert!(!barrier.accepts(&Ime::Disabled));
            assert!(!barrier.accepts(&Ime::Enabled));
            let fresh = Ime::Commit("新".into());
            assert!(barrier.accepts(&fresh));
            dispatch(&mut ui, true, Some(editor.node), fresh).unwrap();
            assert!(!tracker.sync(&ui, true, Some(editor.node), &mut barrier, &mut active));
            assert!(!value.get().contains('旧'));
            assert!(value.get().contains('新'));
        }
    }

    #[test]
    fn cancellation_revision_does_not_restart_native_empty_preedit_commit_or_new_owner() {
        let mut ui = Ui::new(300., 200.);
        let value = ui.signal("".to_owned());
        let editor = ui.text_input(ui.root(), "Editor", value.clone(), 200., false);
        ui.input.focus(&ui.scene, Some(editor.node));
        let mut tracker = CancellationTracker::default();
        let mut barrier = RestartBarrier::default();
        let mut active = false;
        tracker.sync(&ui, true, Some(editor.node), &mut barrier, &mut active);
        for event in [
            Ime::Preedit("中".into(), None),
            Ime::Preedit("".into(), None),
            Ime::Commit("中".into()),
        ] {
            assert!(barrier.accepts(&event));
            active = dispatch(&mut ui, true, Some(editor.node), event)
                .unwrap()
                .unwrap();
            assert!(!tracker.sync(&ui, true, Some(editor.node), &mut barrier, &mut active));
        }
        assert_eq!(value.get(), "中");
        let other = ui.text_input(ui.root(), "Other", ui.signal("".into()), 200., false);
        ui.input.focus(&ui.scene, Some(other.node));
        assert!(!tracker.sync(&ui, true, Some(editor.node), &mut barrier, &mut active));
        dispatch(
            &mut ui,
            true,
            Some(other.node),
            Ime::Preedit("候".into(), None),
        )
        .unwrap();
        other.editor.borrow_mut().cancel_preedit();
        assert!(
            !tracker.sync(&ui, false, Some(other.node), &mut barrier, &mut active),
            "inactive native window uses focus lifecycle reset"
        );
    }

    #[test]
    fn accessible_selection_restarts_composition_and_rejects_old_native_text() {
        let mut ui = Ui::new(400., 200.);
        let value = ui.signal(String::from("Ada"));
        let editor = ui.text_input(ui.root(), "Name", value.clone(), 200., false);
        ui.input.focus(&ui.scene, Some(editor.node));
        let mut active = dispatch(
            &mut ui,
            true,
            Some(editor.node),
            Ime::Preedit("旧".into(), None),
        )
        .unwrap()
        .unwrap();
        let mut barrier = RestartBarrier::default();
        let mut tracker = CancellationTracker::default();
        tracker.sync(&ui, true, Some(editor.node), &mut barrier, &mut active);
        assert!(ui.set_accessible_text_selection(editor.node, 0, 3));
        assert!(tracker.sync(&ui, true, Some(editor.node), &mut barrier, &mut active));
        assert!(!active, "plain keyboard input must no longer be suppressed");
        for event in [
            Ime::Enabled,
            Ime::Commit("旧".into()),
            Ime::Preedit("旧".into(), None),
        ] {
            assert!(!barrier.accepts(&event));
        }
        assert!(!barrier.accepts(&Ime::Disabled));
        assert!(!barrier.accepts(&Ime::Commit("旧".into())));
        assert!(!barrier.accepts(&Ime::Enabled));
        let fresh = Ime::Preedit("新".into(), None);
        assert!(barrier.accepts(&fresh));
        assert_eq!(
            dispatch(&mut ui, true, Some(editor.node), fresh).unwrap(),
            Some(true)
        );
        // macOS may send an empty preedit immediately before a legitimate commit.
        let empty = Ime::Preedit(String::new(), None);
        assert!(barrier.accepts(&empty));
        assert_eq!(
            dispatch(&mut ui, true, Some(editor.node), empty).unwrap(),
            Some(false)
        );
        let commit = Ime::Commit("新".into());
        assert!(barrier.accepts(&commit));
        assert_eq!(
            dispatch(&mut ui, true, Some(editor.node), commit).unwrap(),
            Some(false)
        );
        assert_eq!(value.get(), "新");
    }

    #[test]
    fn accessible_value_cancellation_uses_same_reset_policy() {
        let mut ui = Ui::new(400., 200.);
        let value = ui.signal(String::from("Ada"));
        let editor = ui.text_input(ui.root(), "Name", value.clone(), 200., false);
        ui.input.focus(&ui.scene, Some(editor.node));
        dispatch(
            &mut ui,
            true,
            Some(editor.node),
            Ime::Preedit("旧".into(), None),
        )
        .unwrap();
        let mut barrier = RestartBarrier::default();
        let mut active = true;
        let mut tracker = CancellationTracker::default();
        tracker.sync(&ui, true, Some(editor.node), &mut barrier, &mut active);
        assert!(ui.set_accessible_value(editor.node, "Grace"));
        assert!(tracker.sync(&ui, true, Some(editor.node), &mut barrier, &mut active));
        assert!(!active);
        assert_eq!(value.get(), "Grace");
        assert!(!barrier.accepts(&Ime::Commit("旧".into())));
        // An ordinary selection outside composition must not require a restart.
        let mut barrier = RestartBarrier::default();
        ui.set_accessible_text_selection(editor.node, 0, 5);
        assert!(!tracker.sync(&ui, true, Some(editor.node), &mut barrier, &mut active));
        assert!(barrier.accepts(&Ime::Commit("new".into())));
    }

    #[test]
    fn prevented_accessible_selection_does_not_restart_composition() {
        let mut ui = Ui::new(400., 200.);
        let value = ui.signal(String::from("Ada"));
        let editor = ui.text_input(ui.root(), "Name", value, 200., false);
        ui.input.focus(&ui.scene, Some(editor.node));
        dispatch(
            &mut ui,
            true,
            Some(editor.node),
            Ime::Preedit("中".into(), None),
        )
        .unwrap();
        let _listener = ui.input.listen_first(editor.node, |cx| {
            if matches!(cx.event, InputEvent::SetTextSelection { .. }) {
                cx.prevent_default();
            }
        });
        let mut barrier = RestartBarrier::default();
        let mut active = true;
        let mut tracker = CancellationTracker::default();
        tracker.sync(&ui, true, Some(editor.node), &mut barrier, &mut active);
        // This bool alone cannot distinguish the editor from a cancelling listener.
        assert!(ui.set_accessible_text_selection(editor.node, 0, 3));
        assert!(!tracker.sync(&ui, true, Some(editor.node), &mut barrier, &mut active));
        assert!(active);
        assert!(barrier.accepts(&Ime::Commit("中".into())));
        assert!(editor.editor.borrow().preedit().is_some());
    }

    #[test]
    fn prevented_preedit_tracks_actual_editor_state() {
        let mut ui = Ui::new(400., 200.);
        let value = ui.signal(String::new());
        let editor = ui.text_input(ui.root(), "Name", value, 200., false);
        ui.input.focus(&ui.scene, Some(editor.node));
        let listener = ui.input.listen_first(editor.node, |cx| {
            if matches!(cx.event, InputEvent::ImePreedit { .. }) {
                cx.prevent_default();
            }
        });
        assert_eq!(
            dispatch(
                &mut ui,
                true,
                Some(editor.node),
                Ime::Preedit("中".into(), None)
            )
            .unwrap(),
            Some(false)
        );
        drop(listener);
        assert_eq!(
            dispatch(
                &mut ui,
                true,
                Some(editor.node),
                Ime::Preedit("中".into(), None)
            )
            .unwrap(),
            Some(true)
        );
        let _listener = ui.input.listen_first(editor.node, |cx| {
            if matches!(cx.event, InputEvent::ImePreedit { .. }) {
                cx.prevent_default();
            }
        });
        assert_eq!(
            dispatch(
                &mut ui,
                true,
                Some(editor.node),
                Ime::Preedit(String::new(), None)
            )
            .unwrap(),
            Some(true)
        );
    }

    #[test]
    fn late_composition_after_native_blur_cannot_edit_remembered_focus() {
        let mut ui = Ui::new(400., 200.);
        let value = ui.signal(String::new());
        let editor = ui.text_input(ui.root(), "First", value.clone(), 200., false);
        ui.input.focus(&ui.scene, Some(editor.node));
        assert_eq!(
            dispatch(
                &mut ui,
                true,
                Some(editor.node),
                Ime::Preedit("中".into(), Some((3, 3)))
            )
            .unwrap(),
            Some(true)
        );
        assert!(editor.editor.borrow().preedit().is_some());
        let mut focus = FocusMemory::default();
        focus.deactivate(&ui);
        assert_eq!(ui.input.focused(), Some(editor.node));
        assert!(editor.editor.borrow().preedit().is_none());
        for event in [
            Ime::Preedit("文".into(), Some((3, 3))),
            Ime::Commit("文".into()),
        ] {
            assert_eq!(
                dispatch(&mut ui, false, Some(editor.node), event).unwrap(),
                None
            );
        }
        assert_eq!(value.get(), "");
        assert!(editor.editor.borrow().preedit().is_none());
        focus.activate(&ui);
        dispatch(&mut ui, true, Some(editor.node), Ime::Commit("新".into())).unwrap();
        assert_eq!(value.get(), "新");
    }

    #[test]
    fn stale_session_cannot_deliver_to_a_different_or_removed_editor() {
        let mut ui = Ui::new(400., 200.);
        let first_value = ui.signal(String::new());
        let second_value = ui.signal(String::new());
        let first = ui.text_input(ui.root(), "First", first_value.clone(), 200., false);
        let second = ui.text_input(ui.root(), "Second", second_value.clone(), 200., false);
        ui.input.focus(&ui.scene, Some(first.node));
        dispatch(
            &mut ui,
            true,
            Some(first.node),
            Ime::Preedit("中".into(), None),
        )
        .unwrap();
        ui.input.focus(&ui.scene, Some(second.node));
        for event in [
            Ime::Preedit("旧".into(), None),
            Ime::Commit("旧".into()),
            Ime::Disabled,
        ] {
            assert_eq!(
                dispatch(&mut ui, true, Some(first.node), event).unwrap(),
                None
            );
        }
        assert_eq!(first_value.get(), "");
        assert_eq!(second_value.get(), "");
        assert!(second.editor.borrow().preedit().is_none());
        dispatch(&mut ui, true, Some(second.node), Ime::Commit("新".into())).unwrap();
        assert_eq!(second_value.get(), "新");
        ui.remove(second.node);
        assert_eq!(
            dispatch(&mut ui, true, Some(second.node), Ime::Commit("旧".into())).unwrap(),
            None
        );
        assert_eq!(second_value.get(), "新");
    }

    /// A password field takes no input method (its keys type their
    /// characters), and counts as having the keyboard for secure input.
    #[test]
    fn a_password_field_takes_no_input_method() {
        let mut ui = Ui::new(400., 200.);
        let value = ui.signal(String::new());
        let editor = ui.text_input(ui.root(), "Password", value, 300., false);
        ui.input.focus(&ui.scene, Some(editor.node));
        assert_eq!(editable_editor(&ui, true).unwrap().node, editor.node);
        assert!(!password_focused(&ui, true));
        editor.set_secure(true);
        assert!(
            editable_editor(&ui, true).is_none(),
            "no input method composes a password"
        );
        assert!(password_focused(&ui, true));
        assert!(
            !password_focused(&ui, false),
            "not while the window doesn't have the keyboard"
        );
        editor.set_read_only(true);
        assert!(!password_focused(&ui, true));
    }
}
