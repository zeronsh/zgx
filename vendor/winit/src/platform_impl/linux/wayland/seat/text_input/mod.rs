use std::ops::Deref;
use std::sync::atomic::{AtomicU32, Ordering};

use sctk::globals::GlobalData;
use sctk::reexports::client::{Connection, Proxy, QueueHandle};

use sctk::reexports::client::globals::{BindError, GlobalList};
use sctk::reexports::client::protocol::wl_surface::WlSurface;
use sctk::reexports::client::{delegate_dispatch, Dispatch};
use sctk::reexports::protocols::wp::text_input::zv3::client::zwp_text_input_manager_v3::ZwpTextInputManagerV3;
use sctk::reexports::protocols::wp::text_input::zv3::client::zwp_text_input_v3::{
    ContentHint, ContentPurpose, Event as TextInputEvent, ZwpTextInputV3,
};

use crate::event::{Ime, WindowEvent};
use crate::platform_impl::wayland;
use crate::platform_impl::wayland::state::WinitState;
use crate::window::ImePurpose;

pub struct TextInputState {
    text_input_manager: ZwpTextInputManagerV3,
}

impl TextInputState {
    pub fn new(
        globals: &GlobalList,
        queue_handle: &QueueHandle<WinitState>,
    ) -> Result<Self, BindError> {
        let text_input_manager = globals.bind(queue_handle, 1..=1, GlobalData)?;
        Ok(Self { text_input_manager })
    }
}

impl Deref for TextInputState {
    type Target = ZwpTextInputManagerV3;

    fn deref(&self) -> &Self::Target {
        &self.text_input_manager
    }
}

impl Dispatch<ZwpTextInputManagerV3, GlobalData, WinitState> for TextInputState {
    fn event(
        _state: &mut WinitState,
        _proxy: &ZwpTextInputManagerV3,
        _event: <ZwpTextInputManagerV3 as Proxy>::Event,
        _data: &GlobalData,
        _conn: &Connection,
        _qhandle: &QueueHandle<WinitState>,
    ) {
    }
}

impl Dispatch<ZwpTextInputV3, TextInputData, WinitState> for TextInputState {
    fn event(
        state: &mut WinitState,
        text_input: &ZwpTextInputV3,
        event: <ZwpTextInputV3 as Proxy>::Event,
        data: &TextInputData,
        _conn: &Connection,
        _qhandle: &QueueHandle<WinitState>,
    ) {
        let windows = state.windows.get_mut();
        let mut text_input_data = data.inner.lock().unwrap();
        match event {
            TextInputEvent::Enter { surface } => {
                let window_id = wayland::make_wid(&surface);
                text_input_data.surface = Some(surface);

                let mut window = match windows.get(&window_id) {
                    Some(window) => window.lock().unwrap(),
                    None => return,
                };

                if window.ime_allowed() {
                    text_input.enable();
                    // zgx patch: and all the state else (an enable resets
                    // what the input method was told).
                    window.send_ime_state(text_input);
                    text_input.commit_state();
                    state.events_sink.push_window_event(WindowEvent::Ime(Ime::Enabled), window_id);
                }

                window.text_input_entered(text_input);
            },
            TextInputEvent::Leave { surface } => {
                text_input_data.surface = None;

                // Always issue a disable.
                text_input.disable();
                text_input.commit_state();

                let window_id = wayland::make_wid(&surface);

                // XXX this check is essential, because `leave` could have a
                // reference to nil surface...
                let mut window = match windows.get(&window_id) {
                    Some(window) => window.lock().unwrap(),
                    None => return,
                };

                window.text_input_left(text_input);

                state.events_sink.push_window_event(WindowEvent::Ime(Ime::Disabled), window_id);
            },
            TextInputEvent::PreeditString { text, cursor_begin, cursor_end } => {
                let text = text.unwrap_or_default();
                let cursor_begin = usize::try_from(cursor_begin)
                    .ok()
                    .and_then(|idx| text.is_char_boundary(idx).then_some(idx));
                let cursor_end = usize::try_from(cursor_end)
                    .ok()
                    .and_then(|idx| text.is_char_boundary(idx).then_some(idx));

                text_input_data.pending_preedit = Some(Preedit { text, cursor_begin, cursor_end })
            },
            TextInputEvent::CommitString { text } => {
                text_input_data.pending_preedit = None;
                text_input_data.pending_commit = text;
            },
            // zgx patch: deleted around the caret on `done`, before the commit.
            TextInputEvent::DeleteSurroundingText { before_length, after_length } => {
                text_input_data.pending_delete = Some((before_length as usize, after_length as usize));
            },
            TextInputEvent::Done { serial } => {
                let window_id = match text_input_data.surface.as_ref() {
                    Some(surface) => wayland::make_wid(surface),
                    None => return,
                };

                // zgx patch: a `done` that commits, deletes or changes the
                // preedit's text is answered at once with the state it
                // leaves, as GTK answers it, if it answers the last state
                // committed: an older one's answer would move the serial past
                // updates in flight.
                let preedit = text_input_data
                    .pending_preedit
                    .as_ref()
                    .map(|preedit| preedit.text.clone())
                    .unwrap_or_default();
                let changed = text_input_data.pending_commit.is_some()
                    || text_input_data.pending_delete.is_some()
                    || preedit != text_input_data.preedit_text;
                text_input_data.preedit_text = preedit;
                if changed && serial == data.commits.load(Ordering::Relaxed) {
                    if let Some(window) = windows.get(&window_id) {
                        window.lock().unwrap().answer_ime_done(
                            text_input_data.pending_delete,
                            text_input_data.pending_commit.as_deref(),
                        );
                    }
                }

                // Clear preedit, unless all we'll be doing next is sending a new preedit.
                if text_input_data.pending_commit.is_some()
                    || text_input_data.pending_delete.is_some()
                    || text_input_data.pending_preedit.is_none()
                {
                    state.events_sink.push_window_event(
                        WindowEvent::Ime(Ime::Preedit(String::new(), None)),
                        window_id,
                    );
                }

                // zgx patch: deleting first, as the protocol orders it.
                if let Some((before_bytes, after_bytes)) = text_input_data.pending_delete.take() {
                    state.events_sink.push_window_event(
                        WindowEvent::Ime(Ime::DeleteSurrounding { before_bytes, after_bytes }),
                        window_id,
                    );
                }

                // Send `Commit`.
                if let Some(text) = text_input_data.pending_commit.take() {
                    state
                        .events_sink
                        .push_window_event(WindowEvent::Ime(Ime::Commit(text)), window_id);
                }

                // Send preedit.
                if let Some(preedit) = text_input_data.pending_preedit.take() {
                    let cursor_range =
                        preedit.cursor_begin.map(|b| (b, preedit.cursor_end.unwrap_or(b)));

                    state.events_sink.push_window_event(
                        WindowEvent::Ime(Ime::Preedit(preedit.text, cursor_range)),
                        window_id,
                    );
                }
            },
            _ => {},
        }
    }
}

pub trait ZwpTextInputV3Ext {
    fn set_content_type_by_purpose(&self, purpose: ImePurpose, spellcheck: bool);

    /// zgx patch: commit the state, counted: a `done` answers the commit
    /// its serial counts to.
    fn commit_state(&self);
}

impl ZwpTextInputV3Ext for ZwpTextInputV3 {
    // zgx patch: `spellcheck` (`WindowExtWayland::set_ime_spellcheck`), and a
    // password's text hidden as well as sensitive, as Chrome and GTK say it.
    fn set_content_type_by_purpose(&self, purpose: ImePurpose, spellcheck: bool) {
        let (hint, purpose) = match purpose {
            ImePurpose::Normal => (ContentHint::None, ContentPurpose::Normal),
            ImePurpose::Password => {
                (ContentHint::HiddenText | ContentHint::SensitiveData, ContentPurpose::Password)
            },
            ImePurpose::Terminal => (ContentHint::None, ContentPurpose::Terminal),
            // zgx patch: HTML's input modes (vendor/winit/ZGX_PATCH.md).
            ImePurpose::Email => (ContentHint::None, ContentPurpose::Email),
            ImePurpose::Url => (ContentHint::None, ContentPurpose::Url),
            ImePurpose::Number => (ContentHint::None, ContentPurpose::Number),
            ImePurpose::Digits => (ContentHint::None, ContentPurpose::Digits),
            ImePurpose::Phone => (ContentHint::None, ContentPurpose::Phone),
        };
        let hint = match spellcheck && purpose != ContentPurpose::Password {
            true => hint | ContentHint::Spellcheck,
            false => hint,
        };
        self.set_content_type(hint, purpose);
    }

    fn commit_state(&self) {
        if let Some(data) = self.data::<TextInputData>() {
            data.commits.fetch_add(1, Ordering::Relaxed);
        }
        self.commit();
    }
}

/// The Data associated with the text input.
#[derive(Default)]
pub struct TextInputData {
    inner: std::sync::Mutex<TextInputDataInner>,

    /// zgx patch: the commits made (`commit_state`), which a `done`'s serial
    /// counts.
    commits: AtomicU32,
}

#[derive(Default)]
pub struct TextInputDataInner {
    /// The `WlSurface` we're performing input to.
    surface: Option<WlSurface>,

    /// The commit to submit on `done`.
    pending_commit: Option<String>,

    /// The preedit to submit on `done`.
    pending_preedit: Option<Preedit>,

    /// zgx patch: the bytes to delete before and after the caret on `done`.
    pending_delete: Option<(usize, usize)>,

    /// zgx patch: the preedit's text as the last `done` left it.
    preedit_text: String,
}

/// The state of the preedit.
struct Preedit {
    text: String,
    cursor_begin: Option<usize>,
    cursor_end: Option<usize>,
}

delegate_dispatch!(WinitState: [ZwpTextInputManagerV3: GlobalData] => TextInputState);
delegate_dispatch!(WinitState: [ZwpTextInputV3: TextInputData] => TextInputState);
