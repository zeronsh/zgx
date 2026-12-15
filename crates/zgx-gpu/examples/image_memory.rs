//! Resident memory with pictures drawn smaller than they are, at rest after
//! a frame: the bytes of the images' textures and the process's RSS. Three
//! scenes: a grid of 48 photos (1600 by 1200) as thumbnails, two 4000 by
//! 3000 photos in cards, and 24 small pictures drawn at their own size.
//! Run: cargo run --release -p zgx-gpu --example image_memory [grid|cards|own] [1|2]
use std::sync::Arc;
use zgx::{image::ImageData, scene::*};
use zgx_gpu::GpuRenderer;

fn rss_mb() -> f64 {
    let out = std::process::Command::new("ps")
        .args(["-o", "rss=", "-p", &std::process::id().to_string()])
        .output()
        .expect("ps");
    String::from_utf8_lossy(&out.stdout)
        .trim()
        .parse::<f64>()
        .unwrap_or(0.)
        / 1024.
}

fn photo(w: u32, h: u32, shade: u8) -> Arc<ImageData> {
    let mut pixels = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h {
        for x in 0..w {
            pixels.extend_from_slice(&[shade, (x * 255 / w) as u8, (y * 255 / h) as u8, 255]);
        }
    }
    Arc::new(ImageData::new(w, h, pixels).unwrap())
}

fn fixed(w: f32, h: f32) -> Style {
    Style {
        width: Some(w),
        height: Some(h),
        ..Default::default()
    }
}

fn main() {
    let mut args = std::env::args().skip(1);
    let which = args.next().unwrap_or_else(|| "grid".into());
    let scale: f32 = args.next().and_then(|s| s.parse().ok()).unwrap_or(2.);
    // (columns, rows, card, picture)
    let (columns, rows, card, picture) = match which.as_str() {
        "grid" => (8, 6, (120., 90.), (1600, 1200)),
        "cards" => (2, 1, (300., 420.), (4000, 3000)),
        "own" => (6, 4, (64., 48.), (64, 48)),
        other => panic!("{other}: grid, cards or own"),
    };
    let (width, height) = (columns as f32 * card.0, rows as f32 * card.1);
    let mut gpu = GpuRenderer::new(
        (width * scale).ceil() as u32,
        (height * scale).ceil() as u32,
    )
    .expect("GPU");
    gpu.set_scale_factor(scale);
    let mut scene = Scene::new(width, height);
    scene.set_kind(scene.root(), NodeKind::Container(Layout::Column));
    let before = rss_mb();
    for row in 0..rows {
        let line = scene.append(
            scene.root(),
            NodeKind::Container(Layout::Row),
            fixed(width, card.1),
        );
        for column in 0..columns {
            let shade = (row * columns + column) as u8;
            let image = photo(picture.0, picture.1, shade);
            scene.append(line, NodeKind::Image(image), fixed(card.0, card.1));
        }
    }
    let report = scene.flush();
    gpu.render(&scene, &report.damage).expect("a frame");
    assert!(gpu.take_issues().is_empty());
    // At rest: a second, idle frame, then what is held.
    let report = scene.flush();
    gpu.render(&scene, &report.damage).expect("a frame");
    let held = gpu.debug_cache_stats().image_bytes;
    println!(
        "{which} at {scale}x: {} pictures, textures {:.2} MB, RSS {:.1} MB ({:.1} MB before)",
        columns * rows,
        held as f64 / 1e6,
        rss_mb(),
        before,
    );
}
