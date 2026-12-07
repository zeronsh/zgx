//! The GPU's time for a frame of large box shadows drawn whole, offscreen:
//! four dialog-size boxes (sigma 25, corners 12) and six menu-size ones
//! (sigma 8, corners 8), `LAYERS` times over (1 by default) to stand out of
//! the GPU's clock noise. For comparing a change to the quad shader's
//! shadows before and after, as `gpu_frame_time` does for a dense frame.
//!
//! Prints the median, p10 and p90 of a frame in microseconds: the Metal
//! command buffer's GPU time, so macOS only (it stops elsewhere).
//!
//! Run: LAYERS=10 cargo run --release -p zgx-gpu --example shadow_frame_time [scale] [frames]
#[cfg(target_os = "macos")]
mod frame {
    use zgx::compose::prelude::*;
    use zgx::scene::{BoxShadow, Color, Rect, Transform};
    use zgx::widgets::Ui;
    use zgx_gpu::GpuRenderer;

    const W: f32 = 1280.;
    const H: f32 = 800.;

    fn shadow(sigma: f32, y: f32, alpha: u8) -> BoxShadow {
        BoxShadow {
            color: Color(0, 0, 0, alpha),
            offset: Transform { x: 0., y },
            blur_radius: sigma,
            spread: 0.,
        }
    }

    fn scene() -> View {
        let dialogs = (0..4).map(|i| {
            div()
                .absolute()
                .left(60. + i as f32 * 150.)
                .top(60. + i as f32 * 60.)
                .w(560.)
                .h(400.)
                .bg(Color(255, 255, 255, 255))
                .rounded(12.)
                .shadow(shadow(25., 25., 64))
        });
        let menus = (0..6).map(|i| {
            div()
                .absolute()
                .left(40. + i as f32 * 200.)
                .top(300. + (i % 2) as f32 * 120.)
                .w(240.)
                .h(320.)
                .bg(Color(255, 255, 255, 255))
                .rounded(8.)
                .shadow(shadow(8., 10., 40))
        });
        div()
            .absolute()
            .left(0.)
            .top(0.)
            .w(W)
            .h(H)
            .children(dialogs)
            .children(menus)
    }

    fn layers(n: usize) -> View {
        div()
            .w(W)
            .h(H)
            .bg(Color(243, 244, 246, 255))
            .children((0..n).map(|_| scene()))
    }

    pub fn main() {
        let scale: f32 = std::env::args().nth(1).map_or(1., |s| s.parse().unwrap());
        let frames: usize = std::env::args().nth(2).map_or(400, |n| n.parse().unwrap());
        let (w, h) = ((W * scale) as u32, (H * scale) as u32);
        let mut gpu = GpuRenderer::new(w, h).expect("a GPU adapter");
        gpu.set_scale_factor(scale);
        let mut ui = Ui::new(W, H);
        gpu.install_text(&mut ui.scene.borrow_mut());
        let _handle = ui.mount(layers(
            std::env::var("LAYERS").map_or(1, |n| n.parse().unwrap()),
        ));
        ui.prepare_frame();
        let damage = ui.scene.borrow_mut().flush().damage;
        gpu.render(&ui.scene.borrow(), &damage).unwrap();
        gpu.readback().unwrap();
        assert!(gpu.debug_metal_frames() > 0, "drawn with Metal");
        gpu.debug_time_passes(true);
        let whole = [Rect::new(0., 0., W, H)];
        let mut times = Vec::with_capacity(frames);
        for frame in 0..frames + 30 {
            gpu.render(&ui.scene.borrow(), &whole).unwrap();
            let us: f64 = gpu.debug_take_pass_times().iter().map(|(_, us)| us).sum();
            if frame >= 30 {
                times.push(us);
            }
        }
        times.sort_by(f64::total_cmp);
        let at = |q: f64| times[((times.len() - 1) as f64 * q) as usize];
        println!(
            "{scale}x: median {:.1} us, p10 {:.1}, p90 {:.1} ({} frames, {w}x{h})",
            at(0.5),
            at(0.1),
            at(0.9),
            times.len()
        );
    }
}

#[cfg(target_os = "macos")]
fn main() {
    frame::main();
}
#[cfg(not(target_os = "macos"))]
fn main() {
    eprintln!("shadow_frame_time reads Metal's GPU time: macOS only");
}
