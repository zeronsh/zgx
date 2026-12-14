//! zgx patch: an X11 desktop's scale from GTK's settings, as Chrome takes
//! them. No X11 in it: zgx-desktop's `tests/desktop_scale.rs` includes it.

/// The scale of a desktop whose GTK window scale is `window_scale`
/// (`GDK_SCALE` or XSETTINGS' `Gdk/WindowScalingFactor`) and whose font DPI
/// is `dpi` (`Gdk/UnscaledDPI`, else `Xft/DPI`, else `Xft.dpi`): their
/// product over 96, in 64ths, as Chrome's device scale on X11 (Xft.dpi 110
/// is 73/64, not 110/96); 1 where that isn't a scale.
pub fn desktop_scale(window_scale: u32, dpi: f64) -> f64 {
    let scale = (window_scale as f64 * dpi / 96. * 64.).round() / 64.;
    if scale.is_normal() && scale.is_sign_positive() {
        scale
    } else {
        1.
    }
}

#[cfg(test)]
mod tests {
    use super::desktop_scale;

    // Chrome 158's `devicePixelRatio` under each, in Xvfb with xrdb and
    // xsettingsd (`scripts/fractional_scale_smoke.py --explore`).
    #[test]
    fn as_chrome_scales() {
        for (scale, dpi, chrome) in [
            (1, 96., 1.),
            (1, 120., 1.25),
            (1, 144., 1.5),
            (1, 132., 1.375),
            (1, 110., 1.140625),
            (1, 100., 1.046875),
            (2, 96., 2.),
            (2, 120., 2.5),
            (2, 192., 4.),
        ] {
            assert_eq!(desktop_scale(scale, dpi), chrome, "{scale} x {dpi} dpi");
        }
    }

    #[test]
    fn nothing_is_one() {
        assert_eq!(desktop_scale(1, 0.), 1.);
        assert_eq!(desktop_scale(1, f64::NAN), 1.);
        assert_eq!(desktop_scale(1, -96.), 1.);
    }
}
