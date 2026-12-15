/// This is a simple implementation of support for Windows Dark Mode,
/// which is inspired by the solution in https://github.com/ysc3839/win32-darkmode
use std::{ffi::c_void, ptr};

use crate::utils::Lazy;
use windows_sys::core::PCSTR;
use windows_sys::Win32::Foundation::{BOOL, HWND, NTSTATUS, S_OK};
use windows_sys::Win32::Graphics::Gdi::{GetSysColor, COLOR_WINDOW};
use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryA};
use windows_sys::Win32::System::SystemInformation::OSVERSIONINFOW;
use windows_sys::Win32::UI::Accessibility::{HCF_HIGHCONTRASTON, HIGHCONTRASTA};
use windows_sys::Win32::UI::Controls::SetWindowTheme;
use windows_sys::Win32::UI::WindowsAndMessaging::{SystemParametersInfoA, SPI_GETHIGHCONTRAST};

use crate::window::Theme;

use super::util;

static WIN10_BUILD_VERSION: Lazy<Option<u32>> = Lazy::new(|| {
    type RtlGetVersion = unsafe extern "system" fn(*mut OSVERSIONINFOW) -> NTSTATUS;
    let handle = get_function!("ntdll.dll", RtlGetVersion);

    if let Some(rtl_get_version) = handle {
        unsafe {
            let mut vi = OSVERSIONINFOW {
                dwOSVersionInfoSize: 0,
                dwMajorVersion: 0,
                dwMinorVersion: 0,
                dwBuildNumber: 0,
                dwPlatformId: 0,
                szCSDVersion: [0; 128],
            };

            let status = (rtl_get_version)(&mut vi);

            if status >= 0 && vi.dwMajorVersion == 10 && vi.dwMinorVersion == 0 {
                Some(vi.dwBuildNumber)
            } else {
                None
            }
        }
    } else {
        None
    }
});

static DARK_MODE_SUPPORTED: Lazy<bool> = Lazy::new(|| {
    // We won't try to do anything for windows versions < 17763
    // (Windows 10 October 2018 update)
    match *WIN10_BUILD_VERSION {
        Some(v) => v >= 17763,
        None => false,
    }
});

static DARK_THEME_NAME: Lazy<Vec<u16>> = Lazy::new(|| util::encode_wide("DarkMode_Explorer"));
static LIGHT_THEME_NAME: Lazy<Vec<u16>> = Lazy::new(|| util::encode_wide(""));

/// Attempt to set a theme on a window, if necessary.
/// Returns the theme that was picked
pub fn try_theme(hwnd: HWND, preferred_theme: Option<Theme>) -> Theme {
    if *DARK_MODE_SUPPORTED {
        let is_dark_mode = match preferred_theme {
            Some(theme) => theme == Theme::Dark,
            None => should_use_dark_mode(),
        };

        let theme = if is_dark_mode { Theme::Dark } else { Theme::Light };
        let theme_name = match theme {
            Theme::Dark => DARK_THEME_NAME.as_ptr(),
            Theme::Light => LIGHT_THEME_NAME.as_ptr(),
        };

        let status = unsafe { SetWindowTheme(hwnd, theme_name, ptr::null()) };

        if status == S_OK && set_dark_mode_for_window(hwnd, is_dark_mode) {
            return theme;
        }
    }

    Theme::Light
}

fn set_dark_mode_for_window(hwnd: HWND, is_dark_mode: bool) -> bool {
    // Uses Windows undocumented API SetWindowCompositionAttribute,
    // as seen in win32-darkmode example linked at top of file.

    type SetWindowCompositionAttribute =
        unsafe extern "system" fn(HWND, *mut WINDOWCOMPOSITIONATTRIBDATA) -> BOOL;

    #[allow(clippy::upper_case_acronyms)]
    type WINDOWCOMPOSITIONATTRIB = u32;
    const WCA_USEDARKMODECOLORS: WINDOWCOMPOSITIONATTRIB = 26;

    #[allow(non_snake_case)]
    #[allow(clippy::upper_case_acronyms)]
    #[repr(C)]
    struct WINDOWCOMPOSITIONATTRIBDATA {
        Attrib: WINDOWCOMPOSITIONATTRIB,
        pvData: *mut c_void,
        cbData: usize,
    }

    static SET_WINDOW_COMPOSITION_ATTRIBUTE: Lazy<Option<SetWindowCompositionAttribute>> =
        Lazy::new(|| get_function!("user32.dll", SetWindowCompositionAttribute));

    if let Some(set_window_composition_attribute) = *SET_WINDOW_COMPOSITION_ATTRIBUTE {
        unsafe {
            // SetWindowCompositionAttribute needs a bigbool (i32), not bool.
            let mut is_dark_mode_bigbool = BOOL::from(is_dark_mode);

            let mut data = WINDOWCOMPOSITIONATTRIBDATA {
                Attrib: WCA_USEDARKMODECOLORS,
                pvData: &mut is_dark_mode_bigbool as *mut _ as _,
                cbData: std::mem::size_of_val(&is_dark_mode_bigbool) as _,
            };

            let status = set_window_composition_attribute(hwnd, &mut data);

            status != false.into()
        }
    } else {
        false
    }
}

/// zgx patch: read the app mode afresh. uxtheme answers
/// `ShouldAppsUseDarkMode` from the mode it read when the process first asked,
/// until `RefreshImmersiveColorPolicyState` (ordinal 104) reads it again: a
/// window switched to light or dark in Settings while running kept its old
/// mode, its title bar and `ThemeChanged` with it.
pub fn refresh_color_policy() {
    type RefreshImmersiveColorPolicyState = unsafe extern "system" fn();
    static REFRESH: Lazy<Option<RefreshImmersiveColorPolicyState>> = Lazy::new(|| unsafe {
        if !*DARK_MODE_SUPPORTED {
            return None;
        }
        let module = LoadLibraryA("uxtheme.dll\0".as_ptr().cast());
        if module == 0 {
            return None;
        }
        GetProcAddress(module, 104 as PCSTR).map(|handle| std::mem::transmute(handle))
    });
    if let Some(refresh) = *REFRESH {
        unsafe { refresh() };
    }
}

pub fn should_use_dark_mode() -> bool {
    // zgx patch: under a contrast theme, the theme's own light or dark (its
    // window colour's), as Chrome takes `prefers-color-scheme` there; winit
    // said light under any, Night sky's black included.
    match high_contrast_window() {
        Some(window) => is_dark_window(window),
        None => should_apps_use_dark_mode(),
    }
}

/// zgx patch: whether a contrast theme's window colour (`COLOR_WINDOW`,
/// 0x00BBGGRR) is dark: relative luminance under 0.33, as Chrome decides
/// (`NativeThemeWin::CalculatePreferredColorScheme`).
fn is_dark_window(bgr: u32) -> bool {
    let linear = |channel: u32| {
        let c = (channel & 0xff) as f32 / 255.;
        if c <= 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    let luminance = 0.2126 * linear(bgr) + 0.7152 * linear(bgr >> 8) + 0.0722 * linear(bgr >> 16);
    luminance < 0.33
}

fn should_apps_use_dark_mode() -> bool {
    type ShouldAppsUseDarkMode = unsafe extern "system" fn() -> bool;
    static SHOULD_APPS_USE_DARK_MODE: Lazy<Option<ShouldAppsUseDarkMode>> = Lazy::new(|| unsafe {
        const UXTHEME_SHOULDAPPSUSEDARKMODE_ORDINAL: PCSTR = 132 as PCSTR;

        // We won't try to do anything for windows versions < 17763
        // (Windows 10 October 2018 update)
        if !*DARK_MODE_SUPPORTED {
            return None;
        }

        let module = LoadLibraryA("uxtheme.dll\0".as_ptr().cast());

        if module == 0 {
            return None;
        }

        let handle = GetProcAddress(module, UXTHEME_SHOULDAPPSUSEDARKMODE_ORDINAL);

        handle.map(|handle| std::mem::transmute(handle))
    });

    SHOULD_APPS_USE_DARK_MODE
        .map(|should_apps_use_dark_mode| unsafe { (should_apps_use_dark_mode)() })
        .unwrap_or(false)
}

/// zgx patch: the contrast theme's window colour while one is on. (winit
/// gave the structure no size.)
fn high_contrast_window() -> Option<u32> {
    let mut hc = HIGHCONTRASTA {
        cbSize: std::mem::size_of::<HIGHCONTRASTA>() as u32,
        dwFlags: 0,
        lpszDefaultScheme: ptr::null_mut(),
    };

    let ok = unsafe {
        SystemParametersInfoA(
            SPI_GETHIGHCONTRAST,
            std::mem::size_of_val(&hc) as _,
            &mut hc as *mut _ as _,
            0,
        )
    };

    (ok != false.into() && util::has_flag(hc.dwFlags, HCF_HIGHCONTRASTON))
        .then(|| unsafe { GetSysColor(COLOR_WINDOW) })
}

#[cfg(test)]
mod tests {
    /// Windows 11's contrast themes as Chrome sorts them: Aquatic's, Dusk's
    /// and Night sky's windows are dark, Desert's light.
    #[test]
    fn a_contrast_theme_is_dark_by_its_window_colour() {
        let bgr = |r: u32, g: u32, b: u32| r | g << 8 | b << 16;
        assert!(super::is_dark_window(bgr(0, 0, 0)), "Night sky");
        assert!(super::is_dark_window(bgr(32, 32, 32)), "Aquatic");
        assert!(super::is_dark_window(bgr(45, 50, 54)), "Dusk");
        assert!(!super::is_dark_window(bgr(255, 250, 239)), "Desert");
        assert!(!super::is_dark_window(bgr(255, 255, 255)));
        // Mid grey (luminance 0.22) is dark; 0.33 is where light begins.
        assert!(super::is_dark_window(bgr(128, 128, 128)));
        assert!(!super::is_dark_window(bgr(160, 160, 160)));
    }

    /// A contrast theme switched on as Windows' shortcut switches it
    /// (`SPI_SETHIGHCONTRAST`, High Contrast Black, Windows 11's Night sky)
    /// is dark, read as `WM_SETTINGCHANGE` reads it; switched off, the app
    /// mode is back. It changes the signed-in user's settings and puts them
    /// back: CI's windows job runs it alone, and it does nothing where `CI`
    /// isn't set.
    #[test]
    #[ignore = "changes the user's settings: CI's windows job runs it alone"]
    fn a_contrast_theme_switched_on_is_dark_by_its_window() {
        use std::time::{Duration, Instant};
        use windows_sys::Win32::UI::Accessibility::{HCF_HIGHCONTRASTON, HIGHCONTRASTW};
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            SystemParametersInfoW, SPIF_SENDCHANGE, SPIF_UPDATEINIFILE, SPI_GETHIGHCONTRAST,
            SPI_SETHIGHCONTRAST,
        };
        if std::env::var_os("CI").is_none() {
            eprintln!("skipped: it changes the user's settings, and CI isn't set");
            return;
        }
        let size = std::mem::size_of::<HIGHCONTRASTW>() as u32;
        let mut own = HIGHCONTRASTW {
            cbSize: size,
            dwFlags: 0,
            lpszDefaultScheme: std::ptr::null_mut(),
        };
        // SAFETY: fills `own`, given its size.
        assert_ne!(0, unsafe {
            SystemParametersInfoW(SPI_GETHIGHCONTRAST, size, (&raw mut own).cast(), 0)
        });
        assert_eq!(
            own.dwFlags & HCF_HIGHCONTRASTON,
            0,
            "a contrast theme is on already"
        );
        // Its scheme's name, copied before the system's buffer changes.
        let mut scheme: Vec<u16> = Vec::new();
        if !own.lpszDefaultScheme.is_null() {
            // SAFETY: a NUL-terminated name the system gave.
            unsafe {
                let mut at = own.lpszDefaultScheme;
                while *at != 0 {
                    scheme.push(*at);
                    at = at.add(1);
                }
            }
        }
        scheme.push(0);
        let set = |flags: u32, scheme: &mut [u16]| {
            let mut contrast = HIGHCONTRASTW {
                cbSize: size,
                dwFlags: flags,
                lpszDefaultScheme: scheme.as_mut_ptr(),
            };
            // SAFETY: a structure of its size, its name NUL-terminated.
            unsafe {
                SystemParametersInfoW(
                    SPI_SETHIGHCONTRAST,
                    size,
                    (&raw mut contrast).cast(),
                    SPIF_UPDATEINIFILE | SPIF_SENDCHANGE,
                )
            }
        };
        let within = |done: &dyn Fn() -> bool| {
            let start = Instant::now();
            while !done() && start.elapsed() < Duration::from_secs(20) {
                std::thread::sleep(Duration::from_millis(50));
            }
            done()
        };
        let mut black: Vec<u16> = "High Contrast Black\0".encode_utf16().collect();
        assert_ne!(0, set(own.dwFlags | HCF_HIGHCONTRASTON, &mut black));
        let on = within(&|| super::high_contrast_window().is_some_and(super::is_dark_window));
        let dark = super::should_use_dark_mode();
        let window = super::high_contrast_window();
        set(own.dwFlags, &mut scheme);
        let off = within(&|| super::high_contrast_window().is_none());
        assert!(on, "High Contrast Black's window: {window:x?}");
        assert!(dark, "dark under High Contrast Black");
        assert!(off, "the contrast theme switched off again");
        assert_eq!(
            super::should_use_dark_mode(),
            super::should_apps_use_dark_mode()
        );
    }
}
