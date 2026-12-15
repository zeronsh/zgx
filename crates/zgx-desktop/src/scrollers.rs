//! The system's scrolling settings: overlay scrollbars, hidden until a view
//! scrolls (`Ui::set_overlay_scrollbars`), where the user has them, and on
//! Windows how far a wheel notch scrolls, and (read with them) when
//! tooltips show.

#[cfg(windows)]
use std::sync::atomic::{AtomicU32, Ordering};

/// Whether the system draws overlay scrollbars: macOS's "Show scroll bars"
/// (automatic follows the pointing device: a trackpad's overlay, a mouse's
/// legacy); Windows' "Always show scrollbars" off (Accessibility, Visual
/// effects; Windows 10 2004 on); GNOME's `overlay-scrolling` through the
/// settings portal, and on X11 the session's XSETTINGS
/// `Gtk/OverlayScrolling` ahead of it, as GTK takes it there. `None` where
/// zgx does not read it (KDE, whose Breeze has none), and scrollbars always
/// show.
fn overlay() -> Option<bool> {
    #[cfg(target_os = "macos")]
    {
        use objc2_app_kit::{NSScroller, NSScrollerStyle};
        let main = objc2::MainThreadMarker::new()?;
        Some(NSScroller::preferredScrollerStyle(main) == NSScrollerStyle::Overlay)
    }
    #[cfg(windows)]
    {
        use windows::UI::ViewManagement::UISettings;
        UISettings::new()
            .and_then(|settings| settings.AutoHideScrollBars())
            .ok()
    }
    #[cfg(target_os = "linux")]
    {
        crate::x11_settings::current()
            .overlay_scrolling
            .or(crate::linux_appearance::current().overlay_scrolling)
    }
    #[cfg(not(any(target_os = "macos", windows, target_os = "linux")))]
    {
        None
    }
}

/// Windows' wheel settings (Mouse: lines to scroll at a time, and the
/// characters across for a tilted wheel), as last read.
#[cfg(windows)]
static WHEEL_LINES: AtomicU32 = AtomicU32::new(3);
#[cfg(windows)]
static WHEEL_CHARS: AtomicU32 = AtomicU32::new(3);

#[cfg(windows)]
fn read_wheel() {
    use windows::Win32::UI::WindowsAndMessaging::{
        SPI_GETWHEELSCROLLCHARS, SPI_GETWHEELSCROLLLINES, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS,
        SystemParametersInfoW,
    };
    for (action, setting) in [
        (SPI_GETWHEELSCROLLLINES, &WHEEL_LINES),
        (SPI_GETWHEELSCROLLCHARS, &WHEEL_CHARS),
    ] {
        let mut value = 0u32;
        // SAFETY: fills one UINT.
        let read = unsafe {
            SystemParametersInfoW(
                action,
                0,
                Some(&mut value as *mut _ as *mut _),
                SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
            )
        };
        if read.is_ok() {
            setting.store(value, Ordering::Relaxed);
        }
    }
}

/// How far a wheel's step scrolls one way, in logical pixels, given the
/// view's `page` that way: a line, an `NSScrollView`'s on macOS, elsewhere a
/// browser's, 40 (Chromium's and WebKit's line step). Windows reports notches, not
/// lines: a notch is the user's lines (3 by default) at a twentieth of the
/// view's page each, as WinUI's ScrollViewer scrolls (measured: 69 a notch
/// in a 461-pixel view, 112 in a 749-pixel one, 23 and 37 at a line a
/// notch, 138 and 225 at six), and "one screen at a time" a page less an
/// eighth, as Chromium pages.
fn step(lines: Option<u32>, page: f32) -> f32 {
    match lines {
        // A line of an `NSScrollView` (its `verticalLineScroll`, 10 unless a
        // view sets its own), against which macOS reports a notch's lines:
        // 3 lines, 30 points, measured, where a browser's 40 moved 120.
        None if cfg!(target_os = "macos") => 10.,
        None => 40.,
        Some(u32::MAX) => page * 0.875,
        Some(lines) => lines as f32 * page / 20.,
    }
}

/// Desktops whose apps are GTK's (`XDG_CURRENT_DESKTOP`).
#[cfg(target_os = "linux")]
const GTK_DESKTOPS: [&str; 9] = [
    "GNOME",
    "Unity",
    "XFCE",
    "MATE",
    "X-Cinnamon",
    "Cinnamon",
    "Budgie",
    "Pantheon",
    "LXDE",
];

/// Whether `desktops` (`XDG_CURRENT_DESKTOP`, colon-separated) names a
/// desktop whose apps are GTK's.
#[cfg(target_os = "linux")]
fn gtk_desktop(desktops: &str) -> bool {
    desktops
        .split(':')
        .any(|d| GTK_DESKTOPS.iter().any(|gtk| d.eq_ignore_ascii_case(gtk)))
}

/// Whether the wheel scrolls as GTK 4's does here: on a desktop whose apps
/// are GTK's, a notch steps by its view's page (`gtk_step`) and moves at
/// once, uneased. Elsewhere (KDE, which sets its lines; no desktop named) a
/// browser's: 40 eased.
#[cfg(target_os = "linux")]
pub(crate) fn gtk_wheel() -> bool {
    static GTK: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *GTK.get_or_init(|| std::env::var("XDG_CURRENT_DESKTOP").is_ok_and(|d| gtk_desktop(&d)))
}

/// GTK 4's wheel notch for a view `page` logical pixels long that way:
/// pow(page, 2/3) (`get_wheel_detent_scroll_step`, gtkscrolledwindow.c),
/// 62 for a 488-pixel view, 86 for an 800-pixel one.
#[cfg(target_os = "linux")]
pub(crate) fn gtk_step(page: f32) -> f32 {
    if page.is_finite() && page > 0. {
        page.powf(2. / 3.)
    } else {
        0.
    }
}

/// A precision touchpad's step on Windows, which reports its motion as
/// fractions of a notch (`continuous_lines`): the user's lines at a third of
/// 100 each, as Chromium scrolls it. WinUI's page share is a notch's; WinUI
/// takes a touchpad's motion through DirectManipulation instead.
#[cfg(windows)]
pub(crate) fn touchpad_step() -> (f32, f32) {
    let line = |lines: &AtomicU32| lines.load(Ordering::Relaxed) as f32 * 100. / 3.;
    (line(&WHEEL_CHARS), line(&WHEEL_LINES))
}

/// How long a notch eases out (`ScrollResampler::set_wheel_ease_out`): on
/// Windows WinUI's 250 ms; elsewhere the exponential ease's.
pub(crate) fn wheel_ease_out() -> Option<std::time::Duration> {
    cfg!(windows).then_some(std::time::Duration::from_millis(250))
}

/// Whether a wheel's notches ease (`ScrollResampler::set_wheel_eases`): not
/// on macOS, as an `NSScrollView`'s don't, nor on a GTK desktop
/// (`gtk_wheel`); elsewhere they do, as Chromium's.
pub(crate) fn wheel_eases() -> bool {
    #[cfg(target_os = "linux")]
    if gtk_wheel() {
        return false;
    }
    cfg!(not(target_os = "macos"))
}

/// The wheel's steps across and down, in logical pixels, for a window of
/// `viewport` logical size.
pub(crate) fn wheel_step(viewport: (f32, f32)) -> (f32, f32) {
    #[cfg(windows)]
    let (across, down) = (
        Some(WHEEL_CHARS.load(Ordering::Relaxed)),
        Some(WHEEL_LINES.load(Ordering::Relaxed)),
    );
    #[cfg(not(windows))]
    let (across, down) = (None, None);
    // KDE's wheel lines ("Scroll by", 3 by default) scale a browser's
    // line as Windows' do: 40 is three lines.
    #[cfg(target_os = "linux")]
    if let Some(lines) = crate::linux_appearance::current().wheel_lines {
        let line = 40. * lines as f32 / 3.;
        return (line, line);
    }
    (step(across, viewport.0), step(down, viewport.1))
}

/// Read the system's settings again and give them to `ui`: at startup,
/// when the window comes to the front (the user may have changed them
/// meanwhile), and on Windows when the system's settings change.
pub(crate) fn sync(ui: &zgx::widgets::Ui) {
    if let Some(overlay) = overlay() {
        ui.set_overlay_scrollbars(overlay);
    }
    #[cfg(windows)]
    {
        read_wheel();
        // Read with them: when tooltips show, from the mouse hover time.
        zgx::compose::set_tooltip_timing(windows_tooltip_timing(hover_time()));
    }
}

/// Windows' mouse hover time (`SPI_GETMOUSEHOVERTIME`; 400 ms, its
/// default, if it can't be read).
#[cfg(windows)]
fn hover_time() -> std::time::Duration {
    use windows::Win32::UI::WindowsAndMessaging::{
        SPI_GETMOUSEHOVERTIME, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, SystemParametersInfoW,
    };
    let mut value = 0u32;
    // SAFETY: fills one UINT.
    let read = unsafe {
        SystemParametersInfoW(
            SPI_GETMOUSEHOVERTIME,
            0,
            Some(&mut value as *mut _ as *mut _),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
    };
    let ms = if read.is_ok() && value > 0 {
        value
    } else {
        400
    };
    std::time::Duration::from_millis(ms.into())
}

/// When tooltips show on Windows, as WinUI's `ToolTipService` times them
/// for the mouse: after twice the hover time, and within 200 ms of another
/// opening after the hover time (its one and a half times, in integers,
/// truncates to one).
#[cfg_attr(not(windows), allow(dead_code))]
fn windows_tooltip_timing(hover: std::time::Duration) -> zgx::compose::TooltipTiming {
    zgx::compose::TooltipTiming {
        delay: hover * 2,
        reshow_within: std::time::Duration::from_millis(200),
        reshow_delay: hover,
        reshow_from_open: true,
    }
}

/// macOS's scroll bar style changed since the last call ("Show scroll bars",
/// or a mouse plugged in under "Automatically"): the host syncs every window
/// then. The first call starts listening.
pub(crate) fn style_changed() -> bool {
    #[cfg(target_os = "macos")]
    {
        use std::sync::atomic::{AtomicBool, Ordering};
        static CHANGED: AtomicBool = AtomicBool::new(false);
        static LISTENING: std::sync::Once = std::sync::Once::new();
        LISTENING.call_once(|| {
            let center = objc2_foundation::NSNotificationCenter::defaultCenter();
            let block =
                block2::RcBlock::new(|_: std::ptr::NonNull<objc2_foundation::NSNotification>| {
                    CHANGED.store(true, Ordering::Relaxed);
                });
            // SAFETY: a notification name, no sender filter, delivered on the
            // posting (main) thread; the block only sets a flag. The
            // observer lives as long as the app.
            let observer = unsafe {
                center.addObserverForName_object_queue_usingBlock(
                    Some(objc2_app_kit::NSPreferredScrollerStyleDidChangeNotification),
                    None,
                    None,
                    &block,
                )
            };
            std::mem::forget(observer);
        });
        CHANGED.swap(false, Ordering::Relaxed)
    }
    #[cfg(not(target_os = "macos"))]
    {
        false
    }
}

#[cfg(test)]
mod tests {
    use super::step;

    #[test]
    fn a_wheel_step_is_a_browsers_line_or_the_users_lines_or_a_page() {
        // macOS: an `NSScrollView`'s line; elsewhere a browser's.
        let line = if cfg!(target_os = "macos") { 10. } else { 40. };
        assert_eq!(step(None, 600.), line);
        // Windows: three lines a notch, the default, scroll 15% of the page,
        // as WinUI's ScrollViewer does.
        assert_eq!(step(Some(3), 600.), 90.);
        assert_eq!(step(Some(6), 600.), 180.);
        assert_eq!(step(Some(1), 460.), 23.);
        assert_eq!(step(Some(0), 600.), 0.);
        // "One screen at a time" (WHEEL_PAGESCROLL).
        assert_eq!(step(Some(u32::MAX), 600.), 525.);
    }
}

#[cfg(all(test, target_os = "linux"))]
mod gtk_tests {
    use super::{gtk_desktop, gtk_step};

    #[test]
    fn on_a_gtk_desktop_a_notch_is_its_views_page_to_the_two_thirds() {
        assert!(gtk_desktop("GNOME"));
        assert!(gtk_desktop("ubuntu:GNOME"));
        assert!(gtk_desktop("X-Cinnamon"));
        assert!(gtk_desktop("xfce"));
        assert!(!gtk_desktop("KDE"));
        assert!(!gtk_desktop("sway"));
        assert!(!gtk_desktop(""));
        // GTK 4.22 measured 62 a notch in a view 488 pixels tall.
        assert_eq!(gtk_step(488.).round(), 62.);
        assert_eq!(gtk_step(800.).round(), 86.);
        assert_eq!(gtk_step(0.), 0.);
        assert_eq!(gtk_step(f32::NAN), 0.);
    }
}

#[cfg(test)]
mod tooltip_timing_tests {
    use super::windows_tooltip_timing;
    use std::time::Duration;
    #[test]
    fn windows_tooltips_wait_twice_the_hover_time_and_reshow_sooner() {
        let timing = windows_tooltip_timing(Duration::from_millis(400));
        assert_eq!(timing.delay, Duration::from_millis(800));
        assert_eq!(timing.reshow_within, Duration::from_millis(200));
        assert_eq!(timing.reshow_delay, Duration::from_millis(400));
        assert!(timing.reshow_from_open);
    }
}
