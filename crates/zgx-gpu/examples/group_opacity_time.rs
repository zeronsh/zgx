//! The GPU's time for frames of translucent cards, offscreen at 2x: 240
//! cards at opacity 0.6, each a filled rounded box holding a label and a
//! badge over it (`overlap`: each a group, as CSS's opacity is), or a clear
//! box holding the two apart (`apart`: each part takes the opacity, no
//! layer). Each frame either redraws the whole target (`whole`), fades every
//! card (`fade`: a new opacity, composited), or changes every card's badge
//! (`badge`: what each holds repaints).
//!
//! Prints the median, p10 and p90 of a frame in microseconds: the Metal
//! command buffer's GPU time where frames are drawn with Metal directly
//! (macOS), and the wall time of the render and a readback waiting for it.
//!
//! Run: cargo run --release -p zgx-gpu --example group_opacity_time <overlap|apart> <whole|fade|badge> [frames]
use std::time::Instant;
use zgx::compose::prelude::*;
use zgx::reactive::Signal;
use zgx::scene::{Color, Rect};
use zgx::widgets::Ui;
use zgx_gpu::GpuRenderer;

const GEIST: &[u8] = include_bytes!("../../zgx-desktop/examples/support/fonts/GeistVariable.ttf");
const W: f32 = 1280.;
const H: f32 = 800.;
const SCALE: f32 = 2.;

fn card(i: usize, overlap: bool, opacity: &Signal<f32>, badge: &Signal<u32>) -> View {
    let (opacity, badge) = (opacity.clone(), badge.clone());
    let label = div()
        .absolute()
        .left(10.)
        .top(if overlap { 12. } else { 4. })
        .child(
            text(format!("Card {i} title"))
                .font_family("Geist")
                .text_size(13.)
                .text_color(Color(24, 24, 27, 255)),
        );
    let badge = div()
        .absolute()
        .left(if overlap { 70. } else { 110. })
        .top(if overlap { 18. } else { 4. })
        .w(30.)
        .h(16.)
        .rounded(8.)
        .reactive_style(move || {
            let b = badge.get();
            Styles::new().bg(Color(37, 99, (b * 40 % 255) as u8, 255))
        });
    let held = div()
        .w(150.)
        .h(42.)
        .relative()
        .reactive_style(move || Styles::new().opacity(opacity.get()));
    let held = if overlap {
        held.bg(Color(255, 255, 255, 255))
            .rounded(10.)
            .border(1.)
            .border_color(Color(203, 213, 225, 255))
    } else {
        held
    };
    held.child(label).child(badge)
}

#[cfg(target_os = "macos")]
fn drawn_with_metal(gpu: &GpuRenderer) -> bool {
    gpu.debug_metal_frames() > 0
}
#[cfg(not(target_os = "macos"))]
fn drawn_with_metal(_: &GpuRenderer) -> bool {
    false
}
#[cfg(target_os = "macos")]
fn gpu_time(gpu: &mut GpuRenderer, metal: bool) -> Option<f64> {
    metal.then(|| gpu.debug_take_pass_times().iter().map(|(_, us)| us).sum())
}
#[cfg(not(target_os = "macos"))]
fn gpu_time(_: &mut GpuRenderer, _: bool) -> Option<f64> {
    None
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let overlap = match args.get(1).map(String::as_str) {
        Some("overlap") => true,
        Some("apart") => false,
        _ => panic!("overlap or apart"),
    };
    let change = args.get(2).cloned().unwrap_or_else(|| "whole".into());
    let frames: usize = args
        .get(3)
        .map_or(300, |n| n.parse().expect("a frame count"));
    let (w, h) = ((W * SCALE) as u32, (H * SCALE) as u32);
    let mut gpu = GpuRenderer::new(w, h).expect("a GPU adapter");
    gpu.set_scale_factor(SCALE);
    zgx_gpu::text::FontData::new(GEIST)
        .unwrap()
        .install(&mut gpu.text_system().borrow_mut());
    let mut ui = Ui::new(W, H);
    gpu.install_text(&mut ui.scene.borrow_mut());
    let opacity = ui.signal(0.6_f32);
    let badge = ui.signal(0_u32);
    let grid = div()
        .w(W)
        .h(H)
        .p(8.)
        .flex_row()
        .flex_wrap()
        .gap(6.)
        .bg(Color(243, 244, 246, 255))
        .children((0..128).map(|i| card(i, overlap, &opacity, &badge)));
    let _handle = ui.mount(grid);
    ui.prepare_frame();
    let damage = ui.scene.borrow_mut().flush().damage;
    gpu.render(&ui.scene.borrow(), &damage).unwrap();
    gpu.readback().unwrap();
    let layers = gpu.debug_cache_stats().layer_textures;
    let whole = [Rect::new(0., 0., W, H)];
    let metal = drawn_with_metal(&gpu);
    #[cfg(target_os = "macos")]
    gpu.debug_time_passes(metal);
    let (mut times, mut walls) = (Vec::with_capacity(frames), Vec::with_capacity(frames));
    let (mut repaints, mut passes, mut encodes) = (0, 0, Vec::with_capacity(frames));
    for frame in 0..frames + 30 {
        let damage = match change.as_str() {
            "fade" => {
                opacity.set(if frame % 2 == 0 { 0.5 } else { 0.6 });
                ui.prepare_frame();
                ui.scene.borrow_mut().flush().damage
            }
            "badge" => {
                badge.set(frame as u32);
                ui.prepare_frame();
                ui.scene.borrow_mut().flush().damage
            }
            _ => whole.to_vec(),
        };
        let start = Instant::now();
        let stats = gpu.render(&ui.scene.borrow(), &damage).unwrap();
        let encode = start.elapsed().as_secs_f64() * 1e6;
        let us = gpu_time(&mut gpu, metal);
        gpu.readback().unwrap();
        let wall = start.elapsed().as_secs_f64() * 1e6;
        if frame >= 30 {
            times.push(us.unwrap_or(wall));
            walls.push(wall);
            repaints += stats.layer_repaints;
            passes += stats.render_passes;
            encodes.push(encode);
        }
    }
    let stat = |mut v: Vec<f64>| {
        v.sort_by(f64::total_cmp);
        let at = |q: f64| v[((v.len() - 1) as f64 * q) as usize];
        (at(0.5), at(0.1), at(0.9))
    };
    let (m, p10, p90) = stat(times);
    let (wm, wp10, wp90) = stat(walls);
    let (em, _, _) = stat(encodes);
    println!(
        "{} {change}: {} median {m:.0} us, p10 {p10:.0}, p90 {p90:.0}; wall median {wm:.0}, p10 {wp10:.0}, p90 {wp90:.0}; render call median {em:.0} ({frames} frames, {layers} layers, {repaints} layer repaints, {passes} passes, {w}x{h})",
        if overlap { "overlap" } else { "apart" },
        if metal { "Metal GPU" } else { "wall" },
    );
}
