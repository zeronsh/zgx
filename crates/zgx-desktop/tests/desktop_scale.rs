//! An X11 desktop's scale from GTK's window scale and font DPI, as Chrome
//! takes them: the arithmetic of the zgx patch to winit
//! (`vendor/winit/src/platform_impl/linux/x11/util/desktop_scale.rs`), which
//! has no X11 in it, runs here on every platform.
//! `scripts/fractional_scale_smoke.py` checks the same against Chrome on X11.
#![allow(dead_code)]

#[path = "../../../vendor/winit/src/platform_impl/linux/x11/util/desktop_scale.rs"]
mod scale;
