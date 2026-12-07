//! The GPU's time for a heavy frame drawn whole, offscreen: dense text in
//! cards with rounded corners (per corner), borders, shadows and rounded
//! clips, under translucent rounded panels that cover most of the target,
//! so the quad shader runs many times a pixel. For comparing a change to
//! the quad shader before and after, repeated.
//!
//! Prints the median, p10 and p90 of a frame in microseconds: the Metal
//! command buffer's GPU time where frames are drawn with Metal directly
//! (macOS), otherwise the wall time of the render and a readback waiting
//! for it (the readback's copy is the same before and after a change).
//!
//! Run: cargo run --release -p zgx-gpu --example gpu_frame_time [frames]
use std::time::Instant;
use zgx::compose::prelude::*;
use zgx::decoration::Corners;
use zgx::scene::{BoxShadow, Color, Rect, Transform};
use zgx::widgets::Ui;
use zgx_gpu::GpuRenderer;

const GEIST: &[u8] = include_bytes!("../../zgx-desktop/examples/support/fonts/GeistVariable.ttf");
const W: f32 = 1280.;
const H: f32 = 800.;
const SCALE: f32 = 2.;

fn shadow(blur: f32, alpha: u8) -> BoxShadow {
    BoxShadow {
        color: Color(0, 0, 0, alpha),
        offset: Transform { x: 0., y: 4. },
        blur_radius: blur / 2.,
        spread: 0.,
    }
}

fn card(i: usize) -> View {
    let lines = (0..4).map(move |l| {
        text(format!("Row {i}.{l}: 48,213 requests, p99 12.7 ms"))
            .font_family("Geist")
            .text_size(12.)
            .text_color(Color(24, 24, 27, 255))
    });
    div()
        .w(150.)
        .h(84.)
        .p(8.)
        .bg(Color(255, 255, 255, 255))
        .rounded_corners(Corners {
            top_left: 14.,
            top_right: 4.,
            bottom_right: 14.,
            bottom_left: 4.,
        })
        .border(1.)
        .border_color(Color(209, 213, 219, 255))
        .shadow(shadow(16., 50))
        .overflow_hidden()
        .flex_col()
        .children(lines)
}

fn scene() -> View {
    let grid = div()
        .absolute()
        .left(0.)
        .top(0.)
        .w(W)
        .h(H)
        .p(8.)
        .flex_row()
        .flex_wrap()
        .gap(6.)
        .children((0..56).map(card));
    let panels = (0..12).map(|i| {
        let inset = 20. + i as f32 * 14.;
        div()
            .absolute()
            .left(inset)
            .top(inset * 0.6)
            .w(W - 2. * inset)
            .h(H - 1.2 * inset)
            .bg(Color(37, 99, 235, 10))
            .rounded(24.)
            .border(2.)
            .border_color(Color(37, 99, 235, 30))
            .shadow(shadow(40., 20))
    });
    div()
        .w(W)
        .h(H)
        .bg(Color(243, 244, 246, 255))
        .child(grid)
        .children(panels)
}

/// Whether its frames are drawn with Metal directly (macOS).
#[cfg(target_os = "macos")]
fn drawn_with_metal(gpu: &GpuRenderer) -> bool {
    gpu.debug_metal_frames() > 0
}
#[cfg(not(target_os = "macos"))]
fn drawn_with_metal(_: &GpuRenderer) -> bool {
    false
}

/// The GPU time of the frame just drawn, where Metal measured it.
#[cfg(target_os = "macos")]
fn gpu_time(gpu: &mut GpuRenderer, metal: bool) -> Option<f64> {
    metal.then(|| gpu.debug_take_pass_times().iter().map(|(_, us)| us).sum())
}
#[cfg(not(target_os = "macos"))]
fn gpu_time(_: &mut GpuRenderer, _: bool) -> Option<f64> {
    None
}

fn main() {
    let frames: usize = std::env::args()
        .nth(1)
        .map_or(300, |n| n.parse().expect("a frame count"));
    let (w, h) = ((W * SCALE) as u32, (H * SCALE) as u32);
    let mut gpu = GpuRenderer::new(w, h).expect("a GPU adapter");
    gpu.set_scale_factor(SCALE);
    zgx_gpu::text::FontData::new(GEIST)
        .unwrap()
        .install(&mut gpu.text_system().borrow_mut());
    let mut ui = Ui::new(W, H);
    gpu.install_text(&mut ui.scene.borrow_mut());
    let _handle = ui.mount(scene());
    ui.prepare_frame();
    let damage = ui.scene.borrow_mut().flush().damage;
    gpu.render(&ui.scene.borrow(), &damage).unwrap();
    gpu.readback().unwrap();
    let whole = [Rect::new(0., 0., W, H)];
    let metal = drawn_with_metal(&gpu);
    #[cfg(target_os = "macos")]
    gpu.debug_time_passes(metal);
    let mut times = Vec::with_capacity(frames);
    for frame in 0..frames + 30 {
        let start = Instant::now();
        gpu.render(&ui.scene.borrow(), &whole).unwrap();
        let us = gpu_time(&mut gpu, metal).unwrap_or_else(|| {
            gpu.readback().unwrap();
            start.elapsed().as_secs_f64() * 1e6
        });
        if frame >= 30 {
            times.push(us);
        }
    }
    times.sort_by(f64::total_cmp);
    let at = |q: f64| times[((times.len() - 1) as f64 * q) as usize];
    let info = gpu.adapter_info();
    println!(
        "{} {}: median {:.0} us, p10 {:.0}, p90 {:.0} ({} frames, {w}x{h})",
        info.name,
        if metal {
            "Metal GPU time"
        } else {
            "render + readback wall time"
        },
        at(0.5),
        at(0.1),
        at(0.9),
        times.len()
    );
}
