//! The GPU's time for a frame of large box shadows drawn whole, offscreen:
//! four dialog-size boxes (sigma 25, corners 12) and six menu-size ones
//! (sigma 8, corners 8), `LAYERS` times over (1 by default) to stand out of
//! the GPU's clock noise. For comparing a change to the quad shader's
//! shadows before and after, as `gpu_frame_time` does for a dense frame.
//!
//! Prints the median, p10 and p90 of a frame in microseconds: on macOS the
//! Metal command buffer's GPU time. With `WGPU=1` (and on other systems,
//! whatever backend wgpu takes there), drawn through wgpu instead and timed
//! by the clock round a frame and its readback, which waits for the GPU:
//! the readback's copy is in every frame's time alike. With `SMALL=1`,
//! shadows too small for one corner's tile instead: 60 buttons (sigma 6,
//! corners 6) and 20 round avatars (sigma 10); with `SHARP=1`, those boxes'
//! shadows sharp instead (no blur): focus rings (a 2 px spread) and the
//! avatars' drop shadows.
//!
//! Run: LAYERS=10 cargo run --release -p zgx-gpu --example shadow_frame_time [scale] [frames]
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

    fn small() -> View {
        let sharp = std::env::var_os("SHARP").is_some_and(|v| v != "0");
        let shadow = |sigma: f32, y: f32, alpha: u8| match sharp {
            false => shadow(sigma, y, alpha),
            true => BoxShadow {
                color: Color(37, 99, 235, alpha),
                offset: Transform { x: 0., y: y - 3. },
                blur_radius: 0.,
                spread: (6. - y).max(0.) * 2. / 3.,
            },
        };
        let buttons = (0..60).map(|i| {
            div()
                .absolute()
                .left(30. + (i % 6) as f32 * 205.)
                .top(30. + (i / 6) as f32 * 60.)
                .w(160.)
                .h(30.)
                .bg(Color(255, 255, 255, 255))
                .rounded(6.)
                .shadow(shadow(6., 3., 60))
        });
        let avatars = (0..20).map(|i| {
            div()
                .absolute()
                .left(40. + (i % 10) as f32 * 120.)
                .top(640. + (i / 10) as f32 * 80.)
                .w(48.)
                .h(48.)
                .bg(Color(255, 255, 255, 255))
                .rounded(24.)
                .shadow(shadow(10., 4., 70))
        });
        div()
            .absolute()
            .left(0.)
            .top(0.)
            .w(W)
            .h(H)
            .children(buttons)
            .children(avatars)
    }

    fn scene() -> View {
        if ["SMALL", "SHARP"]
            .into_iter()
            .any(|name| std::env::var_os(name).is_some_and(|v| v != "0"))
        {
            return small();
        }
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
        let wall =
            cfg!(not(target_os = "macos")) || std::env::var_os("WGPU").is_some_and(|v| v != "0");
        #[cfg(target_os = "macos")]
        gpu.set_direct_metal(!wall);
        gpu.render(&ui.scene.borrow(), &[Rect::new(0., 0., W, H)])
            .unwrap();
        gpu.readback().unwrap();
        #[cfg(target_os = "macos")]
        if !wall {
            assert!(gpu.debug_metal_frames() > 0, "drawn with Metal");
            gpu.debug_time_passes(true);
        }
        let whole = [Rect::new(0., 0., W, H)];
        let mut times = Vec::with_capacity(frames);
        for frame in 0..frames + 30 {
            let start = std::time::Instant::now();
            gpu.render(&ui.scene.borrow(), &whole).unwrap();
            let us = if wall {
                gpu.readback().unwrap();
                start.elapsed().as_secs_f64() * 1e6
            } else {
                #[cfg(target_os = "macos")]
                let us: f64 = gpu.debug_take_pass_times().iter().map(|(_, us)| us).sum();
                #[cfg(not(target_os = "macos"))]
                let us = 0.;
                us
            };
            if frame >= 30 {
                times.push(us);
            }
        }
        times.sort_by(f64::total_cmp);
        let at = |q: f64| times[((times.len() - 1) as f64 * q) as usize];
        println!(
            "{scale}x{}: median {:.1} us, p10 {:.1}, p90 {:.1} ({} frames, {w}x{h})",
            if wall { " (wgpu, clock)" } else { "" },
            at(0.5),
            at(0.1),
            at(0.9),
            times.len()
        );
    }
}

fn main() {
    frame::main();
}
