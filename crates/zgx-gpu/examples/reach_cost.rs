//! What one box whose corners reach past its middle costs a frame: a tab
//! (120 by 32, its top corners rounded `radius`) over a scrolling list of
//! text rows, offscreen at 2x. Run with radius 16 (within half the tab) and
//! 32 (past it) and compare: the process's CPU time a frame (every thread:
//! the renderer's and the GPU driver's), scrolling and at rest, its
//! resident memory after each, and how many frames were drawn with Metal
//! directly (macOS).
//!
//! Run: cargo run --release -p zgx-gpu --example reach_cost <radius> [inside]
use zgx::{compose::prelude::*, decoration::Corners, widgets::Ui};
use zgx_gpu::GpuRenderer;

const W: f32 = 1114.;
const H: f32 = 685.;
const SCALE: f32 = 2.;

#[cfg(target_os = "macos")]
fn cpu_ns() -> u64 {
    unsafe extern "C" {
        fn clock_gettime_nsec_np(clock: u32) -> u64;
    }
    // CLOCK_PROCESS_CPUTIME_ID
    unsafe { clock_gettime_nsec_np(12) }
}
#[cfg(not(target_os = "macos"))]
fn cpu_ns() -> u64 {
    let stat = std::fs::read_to_string("/proc/self/stat").unwrap();
    let fields: Vec<&str> = stat
        .rsplit(')')
        .next()
        .unwrap()
        .split_whitespace()
        .collect();
    let ticks: u64 = fields[11].parse::<u64>().unwrap() + fields[12].parse::<u64>().unwrap();
    ticks * 10_000_000
}

fn resident_mb() -> f64 {
    let out = std::process::Command::new("ps")
        .args(["-o", "rss=", "-p", &std::process::id().to_string()])
        .output()
        .unwrap();
    String::from_utf8_lossy(&out.stdout)
        .trim()
        .parse::<f64>()
        .unwrap()
        / 1024.
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let radius: f32 = args.next().expect("a radius").parse()?;
    // `inside`: the tab scrolls with the rows, a few points each way, so
    // every frame draws it again.
    let inside = args.next().is_some_and(|mode| mode == "inside");
    let frames = 600;
    let mut gpu = GpuRenderer::new((W * SCALE) as u32, (H * SCALE) as u32)?;
    gpu.set_scale_factor(SCALE);
    let mut ui = Ui::new(W, H);
    ui.scene.borrow_mut().set_pixel_scale(SCALE);
    gpu.install_text(&mut ui.scene.borrow_mut());
    let offset = ui.signal(0_f32);
    let rows = (0..400).map(|i| {
        div()
            .h(28.)
            .px(12.)
            .bg(rgb(if i % 2 == 0 { 0xffffff } else { 0xf3f4f6 }))
            .rounded(6.)
            .child(text(format!("Row {i}: 48,213 requests, p99 12.7 ms, all green")).text_size(13.))
    });
    let tab = div()
        .w(120.)
        .h(32.)
        .bg(rgb(0x2563eb))
        .rounded_corners(Corners {
            top_left: radius,
            top_right: radius,
            bottom_right: 0.,
            bottom_left: 0.,
        });
    let header = div().h(40.).shrink_0().p(4.);
    let (header, list) = match inside {
        false => (
            header.child(tab),
            column().w_full().gap(2.).p(8.).children(rows),
        ),
        true => (
            header,
            column().w_full().gap(2.).p(8.).child(tab).children(rows),
        ),
    };
    ui.mount(
        column()
            .w(W)
            .h(H)
            .bg(rgb(0xe5e7eb))
            .child(header)
            .child(scroll(offset.clone()).w(W).grow().child(list)),
    );
    let step = |frame: usize| match inside {
        false => ((frame % 300) as f32) * 3.,
        true => ((frame % 10) as f32) * 1.,
    };
    let render = |ui: &mut Ui, gpu: &mut GpuRenderer| -> Result<(), Box<dyn std::error::Error>> {
        ui.prepare_frame();
        let damage = ui.scene.borrow_mut().flush().damage;
        gpu.render(&ui.scene.borrow(), &damage)?;
        std::hint::black_box(gpu.debug_present_offscreen()?);
        Ok(())
    };
    // Warm: shaders (the corners module too), glyphs.
    for frame in 0..120 {
        offset.set(step(frame));
        render(&mut ui, &mut gpu)?;
        if frame == 1 {
            std::thread::sleep(std::time::Duration::from_millis(500));
        }
    }
    let direct = gpu.debug_metal_frames();
    let start = cpu_ns();
    for frame in 0..frames {
        offset.set(step(frame));
        render(&mut ui, &mut gpu)?;
    }
    let scrolling = (cpu_ns() - start) as f64 / frames as f64 / 1e3;
    let scrolled_mb = resident_mb();
    let direct = gpu.debug_metal_frames() - direct;
    let start = cpu_ns();
    for _ in 0..frames {
        render(&mut ui, &mut gpu)?;
    }
    let rest = (cpu_ns() - start) as f64 / frames as f64 / 1e3;
    println!(
        "radius {radius}{}: scrolling {scrolling:.1} us CPU a frame ({direct} of {frames} direct), \
         {scrolled_mb:.1} MB; at rest {rest:.1} us a frame, {:.1} MB",
        if inside { " inside" } else { "" },
        resident_mb()
    );
    Ok(())
}
