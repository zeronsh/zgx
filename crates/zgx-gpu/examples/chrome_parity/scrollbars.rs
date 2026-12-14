//! Scrollbar scenes: scrolled views' overlay scrollbars as they show once
//! scrolled, zgx's after a wheel scroll and Chrome's after a script's
//! (macOS hides both at rest; on Linux and Windows `run.py` asks Chrome
//! for its overlay ones, `cdp.scrollbar_flags`). Chrome's fade once its view stops: its
//! views scroll at 1.9 s, the screenshot at 2 (`run.py`'s virtual time),
//! while they show in full.
use super::{PAPER, Scene, css, scene};
use zgx::compose::prelude::*;
use zgx::input::InputEvent;
use zgx::scene::Color;

/// Scrollers on a light ground: Chrome's measured thumbs' lengths, places
/// and its least, along and across.
const SCROLLERS: [Scroller; 7] = [
    (false, 400., 1., Color(244, 244, 245, 255)),
    (false, 400., 140., Color(244, 244, 245, 255)),
    (false, 400., 280., Color(244, 244, 245, 255)),
    (false, 370., 50., Color(244, 244, 245, 255)),
    (false, 150., 30., Color(244, 244, 245, 255)),
    (false, 1200., 400., Color(244, 244, 245, 255)),
    (true, 400., 140., Color(244, 244, 245, 255)),
];
const W: f32 = 100.;
const H: f32 = 120.;

fn left(i: usize) -> f32 {
    10. + 110. * i as f32
}

/// A scroller: horizontal or not, its content's length, how far it is
/// scrolled, its ground.
type Scroller = (bool, f32, f32, Color);

/// Each of `scrollers` beside the last, scrolled once mounted: in zgx by
/// `scrolled`, in Chrome by a script.
fn scrollers(
    name: &'static str,
    scrollers: &'static [Scroller],
    scrolled: super::AfterMount,
) -> Scene {
    let mut items = Vec::new();
    for (i, &(across, length, _, ground)) in scrollers.iter().enumerate() {
        let x = left(i);
        let (view, inner) = if across {
            (
                component(move |cx| {
                    scroll_x(cx.state(0.))
                        .scrollbar(true)
                        .child(div().w(length).h(80.).flex_shrink(0.))
                }),
                format!("width:{length}px;height:80px"),
            )
        } else {
            (
                component(move |cx| {
                    scroll(cx.state(0.))
                        .scrollbar(true)
                        .child(div().w(80.).h(length).flex_shrink(0.))
                }),
                format!("width:80px;height:{length}px"),
            )
        };
        items.push((
            view.absolute().left(x).top(10.).w(W).h(H).bg(ground),
            format!(
                "<div style=\"position:absolute;left:{x}px;top:10px;width:{W}px;height:{H}px;overflow:auto;background:{}\"><div style=\"{inner}\"></div></div>",
                css(ground)
            ),
        ));
    }
    let offsets: Vec<String> = scrollers.iter().map(|s| s.2.to_string()).collect();
    let script = format!(
        "setTimeout(() => {{ const at = [{}]; document.querySelectorAll('body > div[id], [data-id]').forEach((s, i) => {{ s.scrollTop = at[i]; s.scrollLeft = at[i]; }}); }}, 1900);",
        offsets.join(",")
    );
    super::controls::light(scene(
        name,
        "scrollbars",
        (left(scrollers.len()), 140.),
        PAPER,
        items,
    ))
    .after_mount(scrolled, Box::leak(script.into_boxed_str()))
}

/// Overlay scrollbars (as macOS shows them, and Chrome there: hidden until
/// their view scrolls), or with `overlay` false classic ones, always shown
/// beside their content; then each of `scrollers` wheeled as far as it is
/// scrolled, each its own gesture. (As DOM, the page's script scrolls
/// them, each found by its id.)
fn scrolled(ui: &mut zgx::widgets::Ui, scrollers: &[Scroller], overlay: bool) {
    ui.set_overlay_scrollbars(overlay);
    ui.prepare_frame();
    for (i, &(across, _, by, _)) in scrollers.iter().enumerate() {
        let (x, y) = (left(i) + W / 2., 10. + H / 2.);
        let (delta_x, delta_y) = if across { (by, 0.) } else { (0., by) };
        ui.dispatch(InputEvent::Scroll {
            x,
            y,
            delta_x,
            delta_y,
        });
        ui.input.pause_scrolling();
    }
}

/// On a dark ground: Chrome draws its thumb light there, by the ground's
/// lightness, as zgx does. On Linux and Windows Chrome's overlay thumb is
/// its Fluent one and zgx's the desktop's own (GNOME's, WinUI's): the rest
/// of the gap there is kept on purpose (`docs/validation.md`).
const ON_DARK: [Scroller; 2] = [
    (false, 700., 123., Color(30, 58, 138, 255)),
    (false, 400., 140., Color(17, 24, 39, 255)),
];

/// Classic scrollers: a vertical one part way, a horizontal one, and a
/// long one near its end.
const CLASSIC: [Scroller; 3] = [
    (false, 400., 140., Color(244, 244, 245, 255)),
    (true, 400., 140., Color(244, 244, 245, 255)),
    (false, 1200., 900., Color(244, 244, 245, 255)),
];

/// `scene` with its page asking for classic scrollbars (`run.py` reads
/// the mark: `cdp.CLASSIC_MARK`).
fn classic(scene: Scene) -> Scene {
    Scene {
        html: format!("<!-- zgx-parity: classic scrollbars -->{}", scene.html),
        ..scene
    }
}

pub(super) fn scenes() -> Vec<Scene> {
    vec![
        scrollers("scrollbars_overlay", &SCROLLERS, |ui, _| {
            scrolled(ui, &SCROLLERS, true)
        }),
        scrollers("scrollbars_on_dark", &ON_DARK, |ui, _| {
            scrolled(ui, &ON_DARK, true)
        }),
        // Classic scrollbars, always shown, as Chrome draws its own where
        // the system shows them always (Linux; Windows unless it hides
        // them): zgx's where the system says so (`set_overlay_scrollbars`).
        // On macOS Chrome follows the system's setting, overlay with a
        // trackpad: its page asks `run.py` for classic ones (AppKit's
        // `AppleShowScrollBars` as an argument, `cdp.classic_target`).
        classic(scrollers("scrollbars_classic", &CLASSIC, |ui, _| {
            scrolled(ui, &CLASSIC, false)
        })),
    ]
}
