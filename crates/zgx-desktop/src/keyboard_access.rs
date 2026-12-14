//! macOS's keyboard navigation setting (System Settings, Keyboard:
//! "Keyboard navigation", `AppleKeyboardUIMode`). Off, its default, Tab
//! goes between text fields and lists alone, as in AppKit's windows; on,
//! between every control (`Input::set_tab_reaches_text_only`). Read as a
//! window opens and whenever one comes to the front, as the user changes it
//! in System Settings with the app at the back. Elsewhere Tab reaches every
//! control.

/// Set `ui`'s Tab stops from the system's setting.
pub(crate) fn sync(ui: &zgx::widgets::Ui) {
    #[cfg(target_os = "macos")]
    if let Some(main) = objc2::MainThreadMarker::new() {
        let full =
            objc2_app_kit::NSApplication::sharedApplication(main).isFullKeyboardAccessEnabled();
        ui.input.set_tab_reaches_text_only(!full);
    }
    // A list's page keys, Home and End scroll it, as an NSTableView's do.
    #[cfg(target_os = "macos")]
    ui.input.set_list_keys_scroll(true);
    #[cfg(not(target_os = "macos"))]
    let _ = ui;
}
