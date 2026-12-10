//! What a still window's renderer holds at rest, by holder: each example
//! app's common interactions (`support/apps.rs`) drawn on a GPU offscreen
//! at `SCALE` (1 or 2, default 2), then the window at rest as the desktop
//! host rests it: its trim at 1.5 s (`GpuRenderer::trim`, `trim_layers`),
//! then at 30 s (`trim_atlas`, `rest_layers`). Then the first frame after,
//! the whole window damaged, timed against the first frame after the
//! 1.5 s trim. `APP` picks an app; `TOP` how many holders to list (default 8).
//! Run: cargo run --release -p zgx-script --example rest_audit
#[path = "support/apps.rs"]
mod apps;
#[path = "support/bench_limits.rs"]
mod bench_limits;

use std::time::Instant;
use zgx::scene::{Rect, Scene};
use zgx_gpu::GpuRenderer;

struct Gpu {
    gpu: GpuRenderer,
    size: (f32, f32),
}
impl Gpu {
    /// Its holders' bytes, largest first, and their sum; the device's own
    /// count too, where it has one (Metal).
    fn held(&self, stage: &str) {
        let mut report = zgx::memory::Report::default();
        self.gpu.memory(&mut report);
        let gpu: Vec<_> = (report.lines.iter())
            // Holders apart: not the device's own count, nor a part of
            // another's ("layers live" is of "layers").
            .filter(|line| line.area == "gpu")
            .filter(|line| line.name != "device allocated" && line.name != "layers live")
            .filter_map(|line| Some((line.bytes?, line)))
            .collect();
        let total: usize = gpu.iter().map(|(bytes, _)| bytes).sum();
        let device = self.gpu.debug_device_allocated_bytes();
        let mib = |bytes: usize| bytes as f64 / (1 << 20) as f64;
        println!(
            "  {stage}: named holders {:.2} MiB{}",
            mib(total),
            device.map_or(String::new(), |d| format!(
                ", device {:.2} MiB",
                mib(d as usize)
            ))
        );
        let top = std::env::var("TOP").map_or(8, |t| t.parse().unwrap_or(8));
        let mut sorted = gpu.clone();
        sorted.sort_by_key(|(bytes, _)| std::cmp::Reverse(*bytes));
        for (bytes, line) in sorted.into_iter().take(top).filter(|(b, _)| *b > 0) {
            let entries = line.entries.map_or(String::new(), |n| format!(" ({n})"));
            println!("    {:>8.3} MiB  {}{entries}", mib(bytes), line.name);
        }
    }
    /// The whole window drawn, timed, and its layers drawn again.
    fn whole(&mut self, scene: &Scene) -> (f64, usize) {
        let start = Instant::now();
        let damage = [Rect::new(0., 0., self.size.0, self.size.1)];
        let stats = self.gpu.render(scene, &damage).expect("a frame drawn");
        self.gpu.readback().expect("the GPU caught up");
        (start.elapsed().as_secs_f64() * 1e3, stats.layer_repaints)
    }
}
impl apps::Drawing for Gpu {
    fn draw(&mut self, scene: &Scene, damage: &[Rect]) {
        self.gpu.render(scene, damage).expect("a frame drawn");
    }
    fn finish(&mut self) {
        self.gpu.readback().expect("the GPU caught up");
    }
    fn rest(&mut self, scene: &Scene) {
        self.finish();
        self.held("after its interactions");
        self.gpu.trim();
        self.gpu.trim_layers(scene);
        self.held("at 1.5 s");
        // The first frame after each rest, the whole window damaged: after
        // the 1.5 s trim, then (rested again) after the 30 s one.
        let (before, kept) = self.whole(scene);
        self.gpu.trim();
        self.gpu.trim_layers(scene);
        self.gpu.trim_atlas();
        self.gpu.rest_layers();
        self.held("at 30 s");
        let (after, repaints) = self.whole(scene);
        println!(
            "  first frame, whole window: after 30 s {after:.2} ms ({repaints} layers drawn \
             again), after 1.5 s {before:.2} ms ({kept})"
        );
    }
}

fn main() {
    let scale: f32 = std::env::var("SCALE").map_or(2., |s| s.parse().expect("a scale"));
    apps::run(&|scene, (w, h)| {
        println!("{w}x{h} pt at {scale}x");
        // What the device holds for the context all windows share (its
        // pipelines among it), apart from what this window's renderer adds.
        let shared = GpuRenderer::new(1, 1).expect("a GPU");
        let context = shared.debug_device_allocated_bytes();
        let mut gpu = GpuRenderer::new((w * scale) as u32, (h * scale) as u32).expect("a GPU");
        gpu.set_scale_factor(scale);
        gpu.install_text(scene);
        let mib = |bytes: f64| bytes / (1 << 20) as f64;
        println!(
            "  a new renderer, nothing drawn: device {:.2} MiB (a 1x1 one alone: {:.2}); its \
             target {:.2} MiB",
            gpu.debug_device_allocated_bytes()
                .map_or(0., |d| mib(d as f64)),
            context.map_or(0., |d| mib(d as f64)),
            mib((w * scale) as f64 * (h * scale) as f64 * 4.)
        );
        drop(shared);
        Some(Box::new(Gpu { gpu, size: (w, h) }) as Box<dyn apps::Drawing>)
    });
}
