# zgx patches to winit 0.30.13

Vendored from crates.io `winit` 0.30.13 (Apache-2.0, `LICENSE`) and applied
through `[patch.crates-io]` in the workspace `Cargo.toml`. Changes are marked
"zgx patch" in the source. Its examples, tests and docs are left out.

## Why

On Wayland a popup past the window's edge is an `xdg_popup`, made with
`xdg_surface.get_popup(parent, positioner)`: its parent is the window's
`xdg_surface`. winit exposes the window's `xdg_toplevel`, from which the
protocol has no way back to the `xdg_surface`, and a second `xdg_surface` on
the window's `wl_surface` is a protocol error (`already_constructed`). The
positioner's rectangles are relative to the window geometry, which starts
above the surface by the title bar winit draws where the compositor draws
none (Weston): zgx must know where.

## What

1. `WindowExtWayland::xdg_surface`, beside `xdg_toplevel`
   (`src/platform/wayland.rs`; `src/platform_impl/linux/wayland/window/mod.rs`).
2. `WindowExtWayland::xdg_window_geometry_origin`: where
   `set_window_geometry` puts the geometry on the surface (the frame's
   location, `(0, 0)` without one; `window/state.rs`).

Drop these when a winit release exposes the same (its popup work, 0.31).

## X11: `_NET_WM_SYNC_REQUEST`

A window manager resizing a window (dragging its border) resized it as fast
as the pointer moved, ahead of the frames drawn for each size, which then
lag and show garbage at the edges under a compositor. GTK, Chromium and Qt
take part in `_NET_WM_SYNC_REQUEST`: the window manager waits, before its
next resize, for the window to say it drew the last.

3. A window gets a SYNC counter (`_NET_WM_SYNC_REQUEST_COUNTER`) and names
   the protocol in `WM_PROTOCOLS` (`window.rs`; x11rb's `sync` feature,
   `Cargo.toml`). The counter goes with the window (`mod.rs`).
4. The window manager's request (a `WM_PROTOCOLS` client message) is kept
   (`event_processor.rs`), and the counter set to its value at the next
   `Window::pre_present_notify`, which zgx calls as it presents a frame,
   or at once when the configure that follows brings no new size (no frame
   follows it).

## X11: `_NET_WM_USER_TIME`

Window managers weigh a new window against focus stealing by the time of
the user's last input in its app (EWMH's `_NET_WM_USER_TIME`), which GTK
sets on its windows: one the app opens on its own, long after the user
turned to another app, need not take the focus. winit set none.

5. The connection keeps the last key or button press's time (`xdisplay.rs`,
   from `event_processor.rs`), and each press sets it on its window.
6. A new window carries it before it maps (`window.rs`); before any press,
   none, so an app's first window is focused as it launches.

## Windows: a wake without a second message round

The event loop's message-only window asked itself for an internal
`WM_PAINT` (`RedrawWindow(RDW_INTERNALPAINT)`) on every message it got,
a leftover of loops that learned their queue was empty from that paint.
0.30's loop learns it from `PeekMessage` (`dispatch_peeked_messages`), and
the window's `WM_PAINT` only validates and passes on. So each user event
(zgx's animation frame wakes, one a refresh) paid a `RedrawWindow` call and
a second message round (`PeekMessage`, `DispatchMessage`, `DefWindowProc`)
for nothing.

7. `thread_event_target_callback` no longer calls `RedrawWindow`
   (`src/platform_impl/windows/event_loop.rs`). zgx's `animation_workload`
   draws a frame in 2.43 million cycles where it took 2.67 (GPUI 2.69);
   the Windows pacing, latency, resize, drag, popup, window, desktop and
   touch probes pass as before.

## Windows: user events woken for by an event while the loop waits

A user event sent from another thread (`EventLoopProxy::send_event`) woke
the loop with a posted message: the sending thread paid a `PostMessageW`,
and the loop a `PeekMessageW` and a dispatch to take it. zgx's compositor
clock sends one each refresh, so an animating window paid them every
frame (2.3% and 4.3% of its CPU in `NtUserPostMessage` and
`NtUserPeekMessage`).

8. The event loop waits on an event of its own beside its message queue
   (`ProxyWake` in `src/platform_impl/windows/event_loop.rs`). A proxy
   sets it instead of posting while the loop is parked in its wait, and
   counts the user events it stands for; the loop, woken by it, hands the
   runner that many placeholders, as the messages would have. Away from
   the wait (handling events, or inside the system's modal loops: a live
   resize, a menu, `DoDragDrop`, which pump messages but never wait on the
   event), proxies post as before. A send racing the loop out of its wait
   may wake it both ways; a placeholder that then finds the channel empty
   does nothing, where it panicked (or, in `pump_events`, blocked).
   `animation_workload`: 2.400 million cycles a frame where it took 2.495
   (medians of 6 alternating runs); the pacing, latency, drag (62 frames
   in the second Windows had the drag) and resize probes as before. Tested
   by `crates/zgx-desktop/tests/proxy_wake.rs`: 2000 user events from
   another thread, in bursts and pauses, each arrives once and in order.

## Windows: the app mode read afresh when it changes

A window that follows the system's light or dark mode re-reads it on
`WM_SETTINGCHANGE` (`try_theme`, uxtheme's `ShouldAppsUseDarkMode`). uxtheme
answers that from the mode it read when the process first asked, until
`RefreshImmersiveColorPolicyState` reads it again, which nothing called: a
window switched in Settings while running kept its title bar and never
heard `ThemeChanged`, so its content kept its mode too.

9. `WM_SETTINGCHANGE` calls `RefreshImmersiveColorPolicyState` (uxtheme
   ordinal 104, `dark_mode::refresh_color_policy`) before `try_theme`
   (`src/platform_impl/windows/{event_loop,dark_mode}.rs`). Checked by
   `scripts/windows_settings_smoke.py --both`: switched both ways while
   the window runs, its title bar and its content follow within a second.

Under a contrast theme winit said light whatever the theme, Night sky's
black window included, where Chrome takes `prefers-color-scheme` from the
theme's window colour; and it asked for high contrast with a structure of
no size.

10. Under a contrast theme `should_use_dark_mode` is the theme's own: dark
    where its window colour (`COLOR_WINDOW`) has a relative luminance under
    0.33, as Chrome's `NativeThemeWin::CalculatePreferredColorScheme`
    decides (`dark_mode::is_dark_window`); `SPI_GETHIGHCONTRAST` is given
    `HIGHCONTRASTA`'s size (`src/platform_impl/windows/dark_mode.rs`).
    Switched on or off, `WM_SETTINGCHANGE` reads it again as before.
    Checked by `dark_mode::tests::a_contrast_theme_is_dark_by_its_window_colour`
    and `a_contrast_theme_switched_on_is_dark_by_its_window` (CI's
    windows job).

## Windows: `WindowEvent::Occluded`

Windows has no event for a window being covered, and winit sent none, so a
covered window went on drawing: 2.4–9.2 points of one core and all of its GPU
use, against a minimized one (WING-PC, medians of 4 rotated rounds).

10. `src/platform_impl/windows/occlusion.rs` finds a window occluded when it
    is cloaked (another virtual desktop) or when windows above it known to be
    opaque leave none of it. The rectangles' sums and when to
    check are in `src/occlusion_area.rs`, built everywhere for its tests.
    Whatever might show what's behind it covers nothing: layered,
    click-through, tool and `WS_EX_NOREDIRECTIONBITMAP` windows, an acrylic
    backdrop (Mica shows the wallpaper, no window), a shaped region, the window's own owned ones, and the corners a
    framed window rounds. Two checks in a row must agree before it stops.
    It says hidden only of a window whole on one monitor, under covers whole
    on that monitor, among monitors of one scale at positive coordinates;
    anything else keeps drawing. That's by construction, unit tested on
    made-up layouts: no multi-monitor machine has run it.
    A window checks from `pre_present_notify`, twice a second, so an idle one
    does nothing; an occluded one has a `SetWinEventHook` hook and looks each
    second for what no event reports. `scripts/windows_occlusion_smoke.py`.

    A window translucent by the undocumented accent API isn't recognised, and
    a window being captured while covered stops like any other.

## Windows: a window's DPI read without a DC kept

`hwnd_dpi` took the window's DC (`GetDC`) on every call, used it only on
systems without `GetDpiForWindow` or `GetDpiForMonitor`, and never released
it. The occlusion check above calls it twice a second while a window draws
and each second while it's covered (an idle one not at all), so a process used up
GDI's 10,000 handles in an hour or two and `GetDC`'s null panicked. The DC
is taken only where it's read and released (`ReleaseDC`); a null reads as 96
DPI (`dpi.rs`, tested by `hwnd_dpi_keeps_no_gdi_handles`).

## X11: no waiting on an input method that has gone

libX11 learns that an input method's server went (ibus-x11 killed or
crashed) from its window's `DestroyNotify`, which only filtering an event
handles, and winit hears of it then (`xim_destroy_callback`). A synchronous
call in between, `XSetICFocus` (which reaches `XGetICValues`) or the preedit
spot's `XSetICValues`, waits in `_XimRead` for a reply that never comes, and
the event loop with it: on CI, native-ime's app hung as its window closed,
ibus-x11 gone (zgx#564). Before focusing, unfocusing or moving the spot, the
input method's server is asked for by its selection (`@server=name`, the
X server answers): owned by no one, the input method counts as destroyed,
as the callback would have it (`ime/mod.rs`, `InputMethod::server_name` in
`ime/input_method.rs`).

## X11: a wheel button counts on its press

XInput2 reports a pointer's wheel buttons (4 to 7) as presses and releases;
winit made a `MouseWheel` of each, so a pointer with no scroll valuators
(XTEST's, a remote desktop's) scrolled two lines a notch and Control with
the wheel zoomed two levels (zgx's zoom smoke). A wheel button's release is
dropped (`xinput2_button_input` in `x11/event_processor.rs`); an evdev
wheel's buttons are emulated and skipped as before, its valuators scroll.

## macOS: the Services menu on a window's selection

AppKit offers a view's selection to the Services menu (a translator, Make
New Sticky Note, Search With…) only if the view answers
`validRequestorForSendType:returnType:` and writes the selection on
`writeSelectionToPasteboard:types:`, and puts a returned text in its place on
`readSelectionFromPasteboard:`. winit's view did none, so Services never
acted on zgx's text.

10. `platform::macos::SelectionServices` and `set_selection_services`: an
    app's answers (the selected text, whether it can be replaced, replacing
    it), kept on the main thread; winit's view answers the three messages
    from it for plain text, and passes any other request to `NSView`
    (`view.rs`).

## Text dragged in from other apps

A browser's or an editor's selection dragged over a window carries text, and
an app's text fields take it where it is let go. winit hears only drags
carrying files (`WindowEvent::DroppedFile`): with no position while one
moves, and no way to say whether the window takes it there, so the pointer
shows no copy badge and every release would look taken.

11. `platform::text_drop::TextDrops` and `set_text_drops`: an app's answers,
    kept on the main thread, to a drag carrying text and no files: whether
    it would drop at a point (physical pixels in the content, as
    `CursorMoved`'s), that it left, and its text let go of at a point,
    whether it was taken. The answer is the platform's: the pointer's badge,
    and whether a release drops at all. The text is read once, as it drops.
    - macOS (`window_delegate.rs`): the window also registers
      `NSPasteboardTypeString`; `draggingEntered:` and a new
      `draggingUpdated:` answer a copy where the app would take the text,
      `performDragOperation:` hands it over, `draggingExited:` says it
      left. A drag of the app's own (it has a `draggingSource`) is the
      app's already, and is refused.
    - X11 (`dnd.rs`, `event_processor.rs`): XDND's `text/plain;charset=utf-8`,
      `UTF8_STRING` or `text/plain` (in that order) when no `text/uri-list`
      is offered: each `XdndPosition`, translated to the window, is asked
      and answered in `XdndStatus` (`XdndActionCopy`), not reset when
      refused; the text is converted once accepted, and `XdndDrop` drops
      it once it arrives (or as it does), `XdndFinished` saying whether it
      was taken.
    - Windows (`drop_handler.rs`): a data object with `CF_UNICODETEXT` and
      no `CF_HDROP`: `DragEnter` and `DragOver` answer `DROPEFFECT_COPY`
      where the app would take it (the point through `ScreenToClient`),
      `Drop` reads the text (`GlobalLock`, `Win32_System_Memory`) and
      answers whether it was taken, `DragLeave` says it left. The point
      `DragEnter`, `DragOver` and `Drop` get is a `POINTL` by value, as COM
      passes it (`definitions.rs` declared a pointer, never read before).
    Wayland's drags reach zgx's own data device, not winit.
12. `TextDrops::dropped_with_html`: the same drop with the text as HTML too,
    where the source offers it (a browser's selection), for a rich
    destination; by default `dropped` with the text alone.
    - macOS: the pasteboard's `NSPasteboardTypeHTML` (`public.html`).
    - X11: `text/html` (atom `TextHtml`), converted after the text arrives
      (one conversion at a time through `XdndSelection`), the drop waiting
      for both (`Dnd::text_complete`); UTF-16 after a byte order mark reads
      as UTF-16.
    - Windows: the registered `HTML Format` (`CF_HTML`,
      `RegisterClipboardFormatW`, `Win32_System_DataExchange`), the fragment
      its header's `StartFragment`/`EndFragment` byte offsets mark.

## Where dragged files are (macOS, Windows, X11)

A drag holds the pointer: while files from Finder, Explorer or a file
manager are over a window, the window hears no mouse moves, only the drag's
own calls, and winit's `HoveredFile` and `DroppedFile` carry no position. An
app placing them at the pointer's last place dropped them on whatever it was
last over before the drag came in.

12. `window_delegate.rs`: a drag carrying files sends `CursorMoved`, at the
    drag's point in the content, as it enters (before `HoveredFile`), as it
    moves to a new place (`draggingUpdated:`), and as it drops (before
    `DroppedFile`), and `CursorLeft` as it leaves (after
    `HoveredFileCancelled`). `scripts/macos_native_checks_probe.py` drops
    two files on a box with the pointer last elsewhere.
    - Windows (`drop_handler.rs`): the same, from `IDropTarget`'s
      `DragEnter`, `DragOver` (when the point moved) and `Drop`, whose
      `POINTL` is in the screen's pixels (`ScreenToClient`), and
      `CursorLeft` after `DragLeave`'s `HoveredFileCancelled`. An OLE drag
      from Explorer sends the window no `WM_MOUSEMOVE` at all.
    - X11 (`event_processor.rs`, `dnd.rs`): each `XdndPosition` of a drag
      carrying files, translated to the window, sends `CursorMoved` when it
      moved (before the first `HoveredFile`, which waits for the data), and
      `XdndLeave` `CursorLeft` after `HoveredFileCancelled`; `XdndDrop`
      carries no point, so files drop at the last position's.
      `scripts/file_drop_smoke.py` drops with the pointer last over a card,
      at scale 1 and 1.5 (`file-drop-scaled`).
    Wayland's drags reach zgx's own data device, whose drop carries its
    point.

## X11: a closing window, or an ending app, waits on no input method

An input method's server that is alive but answers nothing (ibus-x11 hung,
or stopped) held an app's close forever. A window being hidden for its close
lost the focus, or took a FocusIn queued before, and `XSetICFocus` and
`XUnsetICFocus` reach `XGetICValues`, a round trip. Then the event loop's end
destroyed every context (`XDestroyIC` waits for its reply) and closed the
input method (zgx#564). A hidden window (`Visibility::No`, or gone) now takes
and gives up no input context focus (`EventProcessor::hidden` in
`event_processor.rs`). `Ime`'s drop no longer destroys contexts or closes the
input method: its connection closes with the event loop, and the server frees
them then (`ime/mod.rs`). zgx's `ime-server-stopped` probe stops ibus-x11 as
the app closes its focused window; the app exits.

## A native view's unhandled keys reach the app (macOS)

A web page that leaves a key alone hands it back: WebKit runs the key's
command up the responder chain (`doCommandBySelector:`) and, if it reaches
the end unperformed, re-sends the key to the app (`-[NSApplication
sendEvent:]`), which offers it to the menus and then sends it to the first
responder, whose responder chain passes it up. A page inside winit's view
never got its keys back: the view's `doCommandBySelector:`, an input
method's callback for its own keys, took every command coming up the chain
and performed nothing, so WebKit found each key handled.

13. `view.rs`: `doCommandBySelector:` and `keyDown:` coming up the chain
    from a view inside winit's (`is_first_responder` false) are not the
    view's own keys. The command goes on up the chain (NSResponder's), and
    the key is a `KeyboardInput` with no text and no input method, for the
    app's shortcuts.
14. `platform::macos::key_event_of`: the `KeyEvent` a key `NSEvent` is, as
    the view reports it, for an app asking whether a key a native view
    keeps (a terminal's) is one of its shortcuts.

`scripts/macos_key_routing_probe.py` (zgx) presses a menu key, a key the
page takes and a binding in no menu with a page and a terminal focused.

## Wayland: an input method hears what kind of text a field takes

`ImePurpose` had only Normal, Password and Terminal, so text-input-v3's
content purpose could not say email, URL, number, digits or phone (zgx's
`InputMode`, HTML's `inputmode`). `ImePurpose` (`#[non_exhaustive]`) gains
`Email`, `Url`, `Number`, `Digits` and `Phone` (`window.rs`), sent as
those content purposes (`seat/text_input/mod.rs`); other platforms ignore a
purpose, as before. zgx-desktop sets it as an editor takes the input method.

Its content hints were none but a password's `sensitive_data`. Chrome's
text-input-v3 (`ui/ozone/platform/wayland/host/zwp_text_input_v3.cc`) sends
`spellcheck` for a field checked or corrected as it is typed, and Chrome and
GTK (`gtkimcontextwayland.c`) send a password's text as `hidden_text` and
`sensitive_data`. `WindowExtWayland::set_ime_spellcheck`
(`src/platform/wayland.rs`) keeps whether to send `spellcheck` beside the
purpose (`window/state.rs`), sent with it (`seat/text_input/mod.rs`), and a
password sends both. zgx-desktop sets it for an editor's `spellcheck` or
`autocorrect`; `scripts/wayland_ime_smoke.py --content-hints` reads the
hints sent.

## macOS: an input method reads the field's text

The view answers an input method from the focused field's text as
NSTextView does, through `SelectionServices` (each defaulting to none,
winit's answers then), in UTF-16 units of the committed text with any
composition in place of the selection:

- `selectedRange` the selection, the caret in the composition while there
  is one (`input_ranges`; winit answered `{NSNotFound, 0}`), and
  `markedRange` where the composition is in the text (winit: from 0);
- `attributedSubstringForProposedRange:actualRange:` the text of the range,
  cut to the text (`input_text`; winit: nil);
- `firstRectForCharacterRange:actualRange:` where the range shows
  (`input_area`), the range as the actual one; with no answer the IME
  cursor area, as before. Kotoeri asks for the clause it converts, which
  stays put as more is typed: answered with the IME area, which follows the
  caret, its predictions moved a character a key;
- `insertText:replacementRange:` with nothing composed and a replacement
  range puts the text there (`replace_input_range`, Pinyin's "." after a
  digit turned to "。"), a commit: the key types nothing of its own;
- `setMarkedText:selectedRange:replacementRange:` with nothing composed and
  a replacement range selects it first (`select_input_range`), the
  composition then in its place (reconversion).

Answered nothing (`{NSNotFound, 0}`, nil), Pinyin asked where its
characters were at a composition's first key only, and its candidates
stayed there (`view.rs`, `platform/macos.rs`).

## macOS: where an input method asks, logged

With `ZGX_PRESENT_LOG` set, `firstRectForCharacterRange:actualRange:`
writes the range asked and the rect it answers (Cocoa's screen points) to
stderr, a line each, as the IME survey's AppKit reference writes
NSTextView's (`scripts/macos_ime_survey.py`): which places Japanese and
Pinyin ask for, and zgx's answer beside AppKit's (`view.rs`).
`setMarkedText:`, `unmarkText` and `insertText:` write what the input
method sent (`IMECALL` lines), and whether a commit had marked text to
replace; the client's answers (`selectedRange`, `markedRange`,
`attributedSubstringForProposedRange:`, `characterIndexForPoint:`,
`validAttributesForMarkedText`) write `CLIENT` lines.

## Wayland: an input method reads the text around the caret, and deletes there

text-input-v3 lets a client tell an input method the text around the
caret (`set_surrounding_text`, with `set_text_change_cause`: whether the
input method's own edit changed it) and an input method delete there
(`delete_surrounding_text`, applied before its commit in the same `done`).
winit sent neither and dropped the deletion, so an input method could not
predict from the text before the caret nor correct what it had committed,
as it does in GTK and Chrome.

`platform::wayland::WindowExtWayland::set_ime_surrounding_text` (a no-op
on X11) tells it; it is kept and forgotten when the input method is turned
off. Set before the input method is allowed, the enable carries it: wlroots
forwards surrounding text only if the enable's commit had it.
`Ime::DeleteSurrounding { before_bytes, after_bytes }` (`event.rs`) comes
after the `done`'s empty preedit and before its commit
(`seat/text_input/mod.rs`). zgx-desktop tells it the caret's line and
applies the deletion; `scripts/wayland_ime_state_smoke.py` (zgx) checks
both with an input method of its own.

And the state was told in pieces, each its own commit: the area, the
purpose, the text. GTK (`gtkimcontextwayland.c`, `notify_im_change`)
commits all of it each time, and answers each `done` that commits, deletes
or changes its preedit's text with the state that leaves, if that `done`
answers its last commit (a `done` answering an older one would have its
answer move the serial past the input method's updates in flight). zgx
answers those that commit or delete: a preedit leaves the text as it was,
and its answer moves the serial past the preedits the input method sends
as the user types on, which wlroots drops (`im_commit`; Fcitx5 typing
"nihao" in `wayland_ime_smoke.py --burst` showed "n").
`scripts/linux_ime_survey.py` records it under Fcitx5 for GtkEntry and
GtkTextView. Each commit now carries the text around the caret and why it
last changed, the content type and the caret's area (`send_ime_state`,
`commit_ime_state`, `window/state.rs`), counted (`commit_state`); a `done`
such as GTK answers is answered in its handler (`answer_ime_done`, from
`seat/text_input/mod.rs`), the cause input method, its text foreseen as
the app applies the deletion and commit (the selection with the deleted
bytes, then the commit, the caret after it), the app's own telling
following. An answer a frame later, after the app had the events, made
Fcitx5's next updates stale (`wayland-ime-burst` stopped at its first
preedit).

## macOS: a trackpad's swipe between pages

Safari, Finder and Xcode go back and forward on a trackpad's swipe between
pages: two fingers across (the system's default) or three, as System
Settings' Trackpad has it. Three fingers reach a view as `swipeWithEvent:`,
which winit's left to the responder chain; two fingers are scroll events,
which an app hands to AppKit's swipe tracking (`-[NSEvent
trackSwipeEventWithOptions:…]`) when the gesture starts where nothing
scrolls that way, and winit had no way to.

15. `platform::macos::NavigationSwipes` and `set_navigation_swipes`: an
    app's answer, kept on the main thread, to a swipe over a window that
    went back or forward, from where it began (physical pixels in the
    content, as `CursorMoved`'s). `view.rs`: `swipeWithEvent:` reports a
    three-finger swipe by its `deltaX` (to the right, positive: back);
    with no answer, or vertically, it goes up the chain as before.
16. `platform::macos::begin_navigation_swipe`: the gesture scrolling over a
    window swipes from its next scroll, for an app that found the gesture's
    first scroll moved nothing it is over (each scroll view at its edge) and
    something there navigates. As WebKit does once its web process says it
    took no scroll, the view starts AppKit's tracking from that later scroll
    of the gesture (`trackSwipeEventWithOptions` locked to its direction,
    clamped, −1 to 1), the fingers still down and
    `+[NSEvent isSwipeTrackingFromScrollEventsEnabled]` (the system's "Swipe
    between pages" set to two fingers; `swipes_from_scrolls`). The app
    hears its scroll gesture end there (a `MouseWheel` of nothing, phase
    `Ended`); the gesture's remaining scrolls, momentum's too, are the
    swipe's until a new touch or a mouse's wheel; one AppKit reports ended
    (the fingers carried it through) reaches `swiped`, back when it went
    right. A request no gesture takes is forgotten as its gesture ends.
    `wantsScrollEventsForSwipeTrackingOnAxis:` answers yes across while an
    app takes swipes. objc2-app-kit's `block2` feature, for the tracking's
    handler (`Cargo.toml`).

`scripts/macos_swipe_probe.py` (zgx) checks the three-finger path, and the
two-finger one where the system swipes with two fingers.

## Wayland: an input method's candidates open beside the caret

`set_ime_cursor_area` rounded the area's origin and size to whole logical
pixels each, so at a fractional scale the rectangle told the input method
(`set_cursor_rectangle`) ended up to half a pixel inside the caret and its
candidates covered that much of it. It is now the whole pixels enclosing
the area (left and top down, right and bottom up, as Chrome's
`ToEnclosingRect`; `window/state.rs`, `window/mod.rs`). And the rectangle
was told once: a text input entering (an input method started, or the
window first focused) is enabled, which resets it, and candidates opened at
the window's corner until the caret moved. The area is kept and told again
as a text input enters and as the IME is allowed (`send_ime_state`).
`scripts/wayland_ime_caret_smoke.py` (zgx) checks both at scale 1.5.

## Wayland: a window's blur through `ext-background-effect-v1`

`set_blur` (and `with_blur`) asked only KWin's `org_kde_kwin_blur`, so no
other compositor was asked to blur behind a window. The standard
`ext-background-effect-v1` (wayland-protocols' staging, which winit already
builds) is bound where the compositor advertises it
(`types/ext_background_effect.rs`, `state.rs`) and preferred over KWin's:
`set_blur(true)` makes the surface an `ext_background_effect_surface_v1`
whose blur region is the whole surface, from its next commit, and
`set_blur(false)` destroys it (`window/state.rs`). Where neither protocol is
advertised (sway, GNOME, Weston) nothing is sent, as before; X11's
`set_blur` stays a no-op. zgx-desktop asks for it for a window with glass,
and again as `WindowHandle::set_glass` changes it.
`scripts/linux_glass_blur_smoke.py` (zgx) reads the client's Wayland
requests: sent where the compositor has the protocol, none where it hasn't.

## Windows: `set_theme` is what `theme()` answers

`Window::set_theme` set the window's dark mode (`try_theme`) and nothing else:
`theme()` went on answering the system's, and a system change put the window
back to it (`WM_SETTINGCHANGE` follows the system unless `preferred_theme` is
set). So a window asked to be light on a dark system had light Mica and
zgx's caption glyphs, which read `theme()`, white: unseen. It now sets
`preferred_theme` and `current_theme`, as making a window with a theme does
(`platform_impl/windows/window.rs`). `scripts/windows_caption_smoke.py` (zgx)
checks the window, with its buttons drawn.

## Windows: a timed wait arms its timer once per deadline

A turn that waits with `ControlFlow::WaitUntil` set the high-resolution
timer (`SetWaitableTimer`) again on every turn, even for the deadline it was
already armed for. Under a burst of input (a 1000 Hz mouse: a turn a move)
that is a kernel call a move for nothing: 9,938 in 10 s of a bare window
under one deadline on WING-PC, none with this. (Its CPU time is below what
Windows' 15.6 ms accounting can tell apart; a zgx window waiting with no
deadline, as one idle under the pointer does, never arms it.) The timer now keeps the deadline it is armed for and is armed only
for a new one; a wait that reaches its deadline (the timer's signal, which
the wait consumes, or the wait's own timeout, which can beat the timer by a
tick), or a failed wait, leaves it unarmed (`event_loop.rs`, `HighResolutionTimer`,
tested by `a_deadline_already_armed_isnt_armed_again`).

## Windows: an exit asked for as the loop goes idle ends it without a wait

`wait_for_messages` delivers what comes before a wait (`prepare_wait`: on the
loop's first turn `NewEvents(Init)` and `Resumed`, on every turn
`AboutToWait`), then waited in `MsgWaitForMultipleObjectsEx` before the loop
read the exit code. An exit asked for in `resumed` or `about_to_wait` waited
for a message to come first: CI's runner always had one coming, but on an
idle desktop (WING-PC) none came, and zgx-desktop's
`a_turns_pointer_moves_come_as_its_last_on_windows` hung for good. The wait is
now skipped once an exit has been asked for (`event_loop.rs`,
`wait_for_messages`; tested by zgx-desktop's `tests/loop_exit.rs`). X11 and
Wayland check for an exit before they poll, and macOS posts itself an event
as it stops, so neither has the gap.

## X11: a choice of device events applies at once

`EventLoop::listen_device_events` only stored the choice, which took effect
at a window's next focus change. The loop selects XInput2's raw events on the
root as it starts, as though focused, so until then (and for good, for a
window that never took focus) the app heard every pointer move on the
screen, in or out of its windows. A choice other than `WhenFocused`, which
needs the focus, is now selected when it is made
(`platform_impl/linux/x11/mod.rs`). zgx asks for none.

## Windows: a mouse message's Shift and Control are the message's

Every mouse message's `wParam` says whether Shift and Control were down when
it was made (`MK_SHIFT`, `MK_CONTROL`), but winit read them from the
thread's key state (`GetKeyState`) instead. The keyboard updates only the
focused thread's, so over a window behind another (Windows sends the wheel to
the window under the pointer) Shift with the wheel read as no Shift, and zgx
scrolled down where browsers scroll across. Moves, buttons and both wheels now
take Shift and Control from `wParam` (`update_mouse_modifiers` in
`platform_impl/windows/event_loop.rs`; Alt and the Windows key are not in it,
and are read as before). `a_wheel_and_a_press_are_read_from_their_messages`
posts a wheel with `MK_SHIFT` to a hidden window.

## Windows: a press is where its message says

A button message carries its own position (`lParam`), but winit sent
`MouseInput` alone, so an app pressed where the last `WM_MOUSEMOVE` had put
the pointer. Windows makes `WM_MOUSEMOVE` lazily, when the queue is read, so
a press queued after the cursor moved (`SetCursorPos` and synthesized input,
as assistive tools and test drivers click, or a posted message) can come
before any move: the UI Automation survey's click on zgx's password field
focused the text view clicked before it, two runs in five. A button message
whose position isn't the last one told now sends a `CursorMoved` there
first (`send_button_position` in `platform_impl/windows/event_loop.rs`), as
Win32's controls take a press's position from the message.
`a_wheel_and_a_press_are_read_from_their_messages` then posts a press and release to the
same hidden window with no move before them (one test: winit allows one
event loop a process).


## X11: a pointer event's unchanged modifiers aren't worked out again

Every XInput2 pointer event (each move of a 1000 Hz mouse) carries the
keyboard's modifiers and group, which winit gave `xkb_state_update_mask`
each time. That call sets the state from its masks alone, so the same masks
again change nothing, yet xkbcommon worked out the effective modifiers and
LEDs anew: about 400 instructions a move. `XkbState` keeps the masks it last
gave and skips the call when they're the same
(`platform_impl/linux/common/xkb/state.rs`).


## Wayland: the loop doesn't sleep on an application's own queue

An application with a queue of its own on winit's connection (zgx's popups:
their `xdg_popup`, and a `wl_pointer` that hears their surfaces) depends on
winit's loop: it reads the socket for all queues, and `poll_events_with_timeout`
goes back to sleep, with no `AboutToWait`, if nothing came for winit's own
windows. A pointer over a popup is on a surface winit doesn't know, so a click
on a menu at rest stayed in zgx's queue until something else woke the loop.
`platform::wayland::wake_for_own_queue` gives the loop a check, asked after a
read when winit has heard nothing else, whose `true` runs a turn. No check, no
cost. `scripts/wayland_popups_smoke.py` clicks a menu at rest.


## macOS: a window asked for at a position is made there, on any screen

`initWithContentRect:styleMask:backing:defer:` reads its rect relative to the
key window's screen and moves a window asked for on another screen onto that
one, its height mirrored. A positioned window (with no fullscreen screen) is
made with `…defer:screen:` on the screen that holds its top left, its rect
relative to that screen. A physical position and size are read at that
screen's scale, not at the key window's screen's. Screens of different scales
overlap in winit's physical space: a 1x screen right of a 2x one starts
inside the 2x one's pixels. Where they overlap, the screen whose origin is
nearest above and left of the point takes it, so `MonitorHandle::position()`
lands on its own screen. The arithmetic is `platform_impl/macos/placement.rs`,
which has no AppKit in it. zgx-desktop's `tests/screen_placement.rs` includes
it and checks screens left, right, above and below of other heights and
scales on every platform. `tests/window_position` checks the real screens.

## macOS: a quit is asked of the app, and one inside the event handler waits for it

`applicationShouldTerminate:` asks a gate (`set_terminate_gate`,
`src/platform/macos.rs`): the app may hold a quit (`Terminate::Cancel`), as
for a save, and exit itself. `applicationWillTerminate:` sends
`LoopExiting`, which panics inside the event handler (`event_handler.rs`), in
an AppKit callback: the process aborted when a handler called `terminate:`,
⌘Q pressed before the menu bar is made among them. There the quit is now
cancelled and sent again from the run loop once the handler has returned
(`terminate_after`); a session's end (`Terminate::EndSession`), never
cancelled, leaves `LoopExiting` out. zgx-desktop's `tests/quit.rs` quits real
processes each way.

## X11: a pointer moving on the screen is a move in a window that moved

winit reported an XInput2 motion as `CursorMoved` only when its place in
the window changed. A window an app moves under the pointer (zgx's tab
drag, `View::drag_moves_window`) has the pointer at the same place in it
after each step it has caught up with, so the next step went unreported and
the window stopped a step short. A motion is now reported when its place on
the screen changed too (`SharedState::cursor_root_pos`,
`xinput2_mouse_motion` in `platform_impl/linux/x11/event_processor.rs`).

## Wayland: a scroll says when the compositor says it happened

A `wl_pointer.axis` event carries the compositor's time (milliseconds,
libinput's `CLOCK_MONOTONIC`), which winit dropped. An app busy drawing, or
descheduled, takes a swipe's events together, so when they arrive says
little of how fast the fingers moved. The event sink keeps each window
event's time beside it (`event_loop/sink.rs`; the pointer's axis sets it,
`seat/pointer/mod.rs`), and the loop sets it while the event's callback runs
(`event_loop/mod.rs`): `winit::platform::wayland::event_time`
(`src/platform/wayland.rs`). zgx-desktop times a paged view's lift by it;
`scripts/paging_smoke.py`'s "flick-taken-late" stops the app during a flick.

## X11: an input context made while its window has the focus has it too

`set_ime_allowed` destroys the window's input context and makes another, of
the style asked for, but focused only the old one (`XSetICFocus` at the
window's `FocusIn`). An app allowing the input method as an editor takes the
focus, in a window that already has it, left the input method with no
context focused until the window lost and regained it: Fcitx 5's XIM server
took its keys with its input method off, and `fcitx5-remote` acted on the
context gone. `Ime` keeps the window whose context has the focus
(`focus`/`unfocus` in `platform_impl/linux/x11/ime/mod.rs`) and focuses the
new context of that window. `scripts/x11_xim_fcitx_smoke.py`.

## X11: a preedit's XIM feedback

An XIM server marks each character of its preedit (`XIMText.feedback`:
`XIMReverse`, `XIMUnderline`, `XIMHighlight`), the clause being converted
apart from the rest, which winit's draw callback dropped. The callback keeps
the marks beside the text (`ImeContextClientData::feedback` in
`platform_impl/linux/x11/ime/context.rs`, a draw with no string changing
only the marks), and each preedit update carries them as byte ranges
(`ImeEvent::Update`). The event processor sets them while the
`Ime::Preedit` callback runs (`platform_impl/linux/x11/ime/mod.rs`,
`event_processor.rs`): `winit::platform::x11::ime_preedit_feedback`
(`src/platform/x11.rs`). zgx-desktop draws the reversed or highlighted run
as the clause converted. `scripts/x11_xim_fcitx_smoke.py --styles`.

## X11: no XIM for an app with its own input method, and its keys' X events

An app talking to IBus over D-Bus, as GTK does, must not have its keys go
through `XFilterEvent` to an XIM server as well.
- `platform::x11::disable_input_method` makes an event loop built after it
  open no input method (`NO_INPUT_METHOD`, `platform_impl/linux/x11/mod.rs`),
  so no `Ime` events come.
- Each `KeyboardInput` made from an X key event carries that event while it
  is handled (`platform::x11::key_event`): its keysym with its modifiers,
  its X keycode, and its X state, which IBus's `ProcessKeyEvent` takes.
  winit's `ModifiersState` has no Lock or NumLock, and no release bit.
  This is set in `xinput_key_input` (`event_processor.rs`).
- `platform::x11::keysym_to_key` names a keysym as winit names a key
  event's, for keys an input method sends back (`ForwardKeyEvent`).

zgx-desktop's `ibus.rs`; `scripts/x11_ibus_smoke.py`.

## X11: a desktop's scale is Chrome's, GTK's window scale included

winit took a monitor's scale from `Xft.dpi` alone (XSETTINGS' `Xft/DPI`,
else the resource) over 96, so a desktop scaled by `GDK_SCALE` or GNOME's
window scale (XSETTINGS' `Gdk/WindowScalingFactor`) drew at 1 where Chrome
and GTK drew at 2. `scale_factor_for` (`util/randr.rs`) now takes, unless
`WINIT_X11_SCALE_FACTOR` says otherwise, `desktop_scale` (`util/desktop_scale.rs`):
the window scale (`GDK_SCALE`, else `Gdk/WindowScalingFactor`, else 1) times
the font DPI (`Gdk/UnscaledDPI` with a window scale from XSETTINGS, which
GNOME sets beside an `Xft/DPI` that already holds it, else `Xft.dpi` as
before; `GDK_SCALE` scales `Xft/DPI` as it is) over 96, rounded to
64ths, as Chrome 158's `devicePixelRatio` under each in Xvfb (110 dpi is
73/64, not 110/96). The monitor's size counts only where none is set, as
before. `xsettings.rs` reads any integer setting (`xsettings_integer`).
A change of XSETTINGS rescales windows as a change of `Xft/DPI` did.

zgx-desktop's `tests/desktop_scale.rs` includes `desktop_scale.rs`;
`scripts/fractional_scale_smoke.py` checks it against Chrome.
