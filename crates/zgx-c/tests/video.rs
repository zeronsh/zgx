//! Videos through the C interface (the `video` feature): the app's own
//! easing maps as zgx-video's would, a zero in the options is a default,
//! and a still names what was wrong.
#![cfg(feature = "video")]
use std::ffi::c_void;
use zgx_c::embed::video::*;
use zgx_c::platform::RawStr;

fn lend(s: &str) -> RawStr {
    RawStr {
        at: s.as_ptr(),
        len: s.len(),
    }
}
unsafe extern "C" fn told(data: *mut c_void, _: *mut c_void, at: *const u8, len: usize) {
    // SAFETY: the library's: `len` bytes lent for the call.
    let text = unsafe { std::slice::from_raw_parts(at, len) };
    // SAFETY: the test's: a String.
    unsafe { &mut *data.cast::<String>() }.push_str(&String::from_utf8_lossy(text));
}
unsafe extern "C" fn squared(_: *mut c_void, x: f64) -> f64 {
    x * x
}

#[test]
fn the_apps_easing_maps_as_zgx_videos_own() {
    let (input, output) = ([0., 10., 20.], [0., 100., 300.]);
    for x in [-5., 0., 2.5, 10., 15., 25.] {
        for clamp in [true, false] {
            // SAFETY: three points each; the easing is called during it.
            let own = unsafe {
                zgx_video_interpolate(
                    x,
                    input.as_ptr(),
                    output.as_ptr(),
                    3,
                    0,
                    Some(squared),
                    std::ptr::null_mut(),
                    clamp,
                )
            };
            // SAFETY: as above.
            let stock = unsafe {
                zgx_video_interpolate(
                    x,
                    input.as_ptr(),
                    output.as_ptr(),
                    3,
                    1,
                    None,
                    std::ptr::null_mut(),
                    clamp,
                )
            };
            assert_eq!(own, stock, "at {x}, clamp {clamp}");
        }
    }
    // Fewer than two points: `x` itself.
    // SAFETY: one point each.
    assert_eq!(
        unsafe {
            zgx_video_interpolate(
                7.,
                input.as_ptr(),
                output.as_ptr(),
                1,
                0,
                None,
                std::ptr::null_mut(),
                true,
            )
        },
        7.
    );
}

#[test]
fn a_zero_in_the_timing_is_its_default() {
    let ticks = zgx_video_ticks(30., 0., 0, 0.);
    assert_eq!(
        (ticks.output_fps, ticks.per_frame, ticks.samples),
        (30., 1, 1)
    );
    // Four samples over half a frame's time: eight ticks a frame.
    let blurred = zgx_video_ticks(30., 60., 4, 0.);
    assert_eq!(
        (blurred.output_fps, blurred.per_frame, blurred.samples),
        (60., 8, 4)
    );
    // SAFETY: texts live for the call.
    unsafe {
        assert_eq!(zgx_video_format_named(lend("webm")), 4);
        assert_eq!(zgx_video_format_of_path(lend("a/b.mov")), 3);
        assert_eq!(zgx_video_format_of_path(lend("a/b.txt")), 0);
    }
    assert!(zgx_video_format_is(7, 0) && !zgx_video_format_is(7, 1));
}

#[test]
fn a_still_of_no_script_says_why() {
    let mut why = String::new();
    let options = RawRenderOptions {
        output: lend(""),
        script: lend("/no/such/composition"),
        composition: lend(""),
        props: lend("{not json"),
        format: 0,
        scale: 0.,
        fps: 0.,
        ranged: false,
        first: 0,
        last: 0,
        transparent: false,
        quality: 0,
        samples: 0,
        shutter: 0.,
        mute: false,
        hold_timeout: 0.,
        concurrency: 0,
        every_nth: 0,
    };
    // SAFETY: the options' texts live for the call.
    let still = unsafe {
        zgx_video_render_still(
            &options,
            0,
            0,
            Some(told),
            (&raw mut why).cast(),
            std::ptr::null_mut(),
        )
    };
    assert!(still.is_null());
    assert!(why.starts_with("props:"), "{why}");
}
