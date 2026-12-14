//! Windows' system caret at the focused editor's caret, never shown: what
//! a Win32 edit's and a WPF text box's window has while they have focus,
//! and what tools that follow the text cursor from outside the app read
//! (`GetGUIThreadInfo`, the caret's `EVENT_OBJECT_LOCATIONCHANGE`: the
//! Magnifier, input methods placing their windows by it). zgx draws its own
//! caret, so this one stays hidden.

use windows::Win32::{
    Foundation::HWND,
    UI::WindowsAndMessaging::{CreateCaret, DestroyCaret, SetCaretPos},
};

/// The caret this window made: one a thread, so made while its window has
/// focus and destroyed as it loses it.
#[derive(Default)]
pub(crate) struct SystemCaret {
    /// The height it was made with, while it exists.
    made: Option<i32>,
    /// Where it was put last, in the window's client pixels.
    at: Option<(i32, i32)>,
}

impl SystemCaret {
    /// The caret at `caret` (left, top, height in client pixels), made or
    /// moved; with `None` (no editor focused, the window not focused), gone.
    pub(crate) fn place(&mut self, hwnd: HWND, caret: Option<(i32, i32, i32)>) {
        let Some((x, y, height)) = caret else {
            self.hide();
            return;
        };
        let height = height.max(1);
        // SAFETY: the window is this thread's; no bitmap is a solid caret
        // of the size given, never shown.
        unsafe {
            if self.made != Some(height) {
                let _ = CreateCaret(hwnd, None, 1, height);
                self.made = Some(height);
                self.at = None;
            }
            if self.at != Some((x, y)) {
                let _ = SetCaretPos(x, y);
                self.at = Some((x, y));
            }
        }
    }

    /// Gone, if it was made: the thread's other windows may make theirs.
    pub(crate) fn hide(&mut self) {
        if self.made.take().is_some() {
            self.at = None;
            // SAFETY: destroys the thread's caret, this window's.
            let _ = unsafe { DestroyCaret() };
        }
    }
}

/// winit's `window`'s handle.
pub(crate) fn hwnd_of(window: &winit::window::Window) -> Option<HWND> {
    use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
    let RawWindowHandle::Win32(handle) = window.window_handle().ok()?.as_raw() else {
        return None;
    };
    Some(HWND(handle.hwnd.get() as *mut _))
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DestroyWindow, GUITHREADINFO, GetGUIThreadInfo, WINDOW_EX_STYLE,
        WS_OVERLAPPEDWINDOW,
    };

    /// The thread's caret: its window and box, as a tool outside reads it.
    fn thread_caret() -> (HWND, [i32; 4]) {
        let mut info = GUITHREADINFO {
            cbSize: size_of::<GUITHREADINFO>() as u32,
            ..Default::default()
        };
        // SAFETY: this thread's state, into a local of the size given.
        unsafe {
            let thread = windows::Win32::System::Threading::GetCurrentThreadId();
            GetGUIThreadInfo(thread, &mut info).unwrap();
        }
        let r = info.rcCaret;
        (info.hwndCaret, [r.left, r.top, r.right, r.bottom])
    }

    /// Placed, the thread has a caret in the window at the editor's caret,
    /// moved with it and remade when its height changes; hidden, none.
    #[test]
    fn the_system_caret_is_where_the_editors_is() {
        // SAFETY: a plain window of a system class, never shown.
        let hwnd = unsafe {
            CreateWindowExW(
                WINDOW_EX_STYLE(0),
                windows::core::w!("STATIC"),
                windows::core::w!(""),
                WS_OVERLAPPEDWINDOW,
                0,
                0,
                200,
                100,
                None,
                None,
                None,
                None,
            )
        }
        .unwrap();
        let mut caret = SystemCaret::default();
        caret.place(hwnd, Some((30, 40, 16)));
        assert_eq!(thread_caret(), (hwnd, [30, 40, 31, 56]));
        caret.place(hwnd, Some((52, 40, 16)));
        assert_eq!(thread_caret(), (hwnd, [52, 40, 53, 56]));
        caret.place(hwnd, Some((52, 80, 20)));
        assert_eq!(thread_caret(), (hwnd, [52, 80, 53, 100]));
        caret.place(hwnd, None);
        assert_eq!(thread_caret().0, HWND::default(), "gone");
        // Made again after another window's took the thread's.
        caret.place(hwnd, Some((10, 10, 16)));
        assert_eq!(thread_caret(), (hwnd, [10, 10, 11, 26]));
        caret.hide();
        // SAFETY: the window made above.
        let _ = unsafe { DestroyWindow(hwnd) };
    }
}
