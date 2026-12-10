//! The direct Metal path's first-frame libraries (draw.metal, copy_offset.metal)
//! are compiled when zgx is built, where Xcode's Metal toolchain is, and
//! loaded rather than compiled at start: a launch whose shader cache misses
//! drew its first frame about 150 ms later for compiling them. What they draw
//! is what the same sources compiled at start draw, byte for byte, and a
//! library built from a source edited since is never loaded.
#![cfg(target_os = "macos")]
use zgx::{compose::prelude::*, widgets::Ui};
use zgx_gpu::GpuRenderer;

const W: f32 = 240.;
const H: f32 = 180.;

/// Rounded and bordered boxes, a see-through one over them, a shadow and
/// text: both of draw.metal's pipelines (`vs`/`fs`, `vs_basic`/`fs_basic`).
fn drawn(scale: f32) -> Vec<u8> {
    let mut gpu = GpuRenderer::new((W * scale) as u32, (H * scale) as u32).unwrap();
    gpu.set_scale_factor(scale);
    let mut ui = Ui::new(W, H);
    ui.mount(
        overlay().w(W).h(H).bg(rgb(0x101820)).child(
            column()
                .w(W)
                .h(H)
                .p(12.)
                .gap(8.)
                .child(
                    div()
                        .w(200.)
                        .h(40.)
                        .rounded(10.)
                        .border(2.)
                        .border_color(rgb(0xd0a040))
                        .bg(rgb(0x3a6a9a))
                        .shadow(zgx::scene::BoxShadow {
                            color: rgba(0x000000a0),
                            offset: zgx::scene::Transform { x: 0., y: 4. },
                            blur_radius: 12.,
                            spread: 0.,
                        }),
                )
                .child(div().w(200.).h(40.).rounded(20.).bg(rgb(0x9a3a6a)))
                .child(
                    text("Built ahead, drawn the same")
                        .text_size(14.)
                        .text_color(rgb(0xffffff)),
                )
                .child(
                    div()
                        .absolute()
                        .left(60.)
                        .top(30.)
                        .w(100.)
                        .h(80.)
                        .rounded(6.)
                        .bg(rgba(0xffffff60)),
                ),
        ),
    );
    ui.prepare_frame();
    let damage = ui.scene.borrow_mut().flush().damage;
    // The first frame uploads its glyphs, which wgpu draws; the next, all
    // drawn again, goes direct.
    gpu.render(&ui.scene.borrow(), &damage).unwrap();
    gpu.render(&ui.scene.borrow(), &[zgx::scene::Rect::new(0., 0., W, H)])
        .unwrap();
    gpu.debug_present_offscreen().unwrap()
}

/// One test drawing both ways: the counters and the switch are the process's.
#[test]
fn frames_from_the_libraries_built_ahead_match_those_compiled_at_start() {
    for scale in [1., 2.] {
        zgx_gpu::debug_compile_metal_libraries_at_start(false);
        let (loaded, compiled) = zgx_gpu::debug_metal_library_counts();
        let ahead = drawn(scale);
        let after = zgx_gpu::debug_metal_library_counts();
        let built = zgx_gpu::debug_built_metal_libraries().is_some();
        // Drawn on the direct path, its two libraries made for it: loaded
        // where they were built (this toolchain), else compiled.
        if built {
            assert_eq!(after, (loaded + 2, compiled), "loaded at {scale}x");
        } else {
            assert_eq!(after, (loaded, compiled + 2), "compiled at {scale}x");
        }
        zgx_gpu::debug_compile_metal_libraries_at_start(true);
        let at_start = drawn(scale);
        zgx_gpu::debug_compile_metal_libraries_at_start(false);
        assert_eq!(
            zgx_gpu::debug_metal_library_counts(),
            (after.0, after.1 + 2),
            "compiled at start at {scale}x"
        );
        if ahead != at_start {
            // Drawn a third time, as the first was: whichever of the two it
            // matches was drawn as the process draws it.
            let again = drawn(scale);
            let kept = keep(
                scale,
                [
                    ("ahead", &ahead),
                    ("at-start", &at_start),
                    ("again", &again),
                ],
            );
            panic!(
                "the libraries built ahead draw otherwise at {scale}x: {}; drawn again, {}; kept in {}",
                unlike(&ahead, &at_start, scale),
                match (again == ahead, again == at_start) {
                    (true, _) => "as ahead".to_string(),
                    (_, true) => "as at start".to_string(),
                    _ => format!(
                        "like neither ({} from ahead)",
                        unlike(&ahead, &again, scale)
                    ),
                },
                kept.display(),
            );
        }
    }
}

/// How frame `b` differs from `a`, both `W` × `H` points at `scale`: the
/// pixels that do, the box round them and the largest difference in one
/// channel.
fn unlike(a: &[u8], b: &[u8], scale: f32) -> String {
    let width = (W * scale) as usize;
    let (mut pixels, mut most) = (0, 0);
    let (mut x0, mut y0, mut x1, mut y1) = (usize::MAX, usize::MAX, 0, 0);
    for (i, (a, b)) in a
        .as_chunks::<4>()
        .0
        .iter()
        .zip(b.as_chunks::<4>().0)
        .enumerate()
    {
        if a != b {
            let (x, y) = (i % width, i / width);
            pixels += 1;
            (x0, y0, x1, y1) = (x0.min(x), y0.min(y), x1.max(x), y1.max(y));
            most = (a.iter().zip(b)).fold(most, |most, (a, b)| most.max(a.abs_diff(*b)));
        }
    }
    format!("{pixels} pixels within ({x0}, {y0})-({x1}, {y1}), by up to {most}")
}

/// The frames as PNGs where CI keeps the Metal job's evidence (else the
/// temporary directory): a difference seen once in hundreds of CI runs, and
/// never on a Mac of ours, is looked at in them. Their directory.
fn keep(scale: f32, frames: [(&str, &Vec<u8>); 3]) -> std::path::PathBuf {
    let dir = std::env::var_os("RUNNER_TEMP")
        .map(|temp| std::path::PathBuf::from(temp).join("zgx-macos-parity"))
        .unwrap_or_else(std::env::temp_dir)
        .join("metal-libraries-built");
    let _ = std::fs::create_dir_all(&dir);
    let (width, height) = ((W * scale) as u32, (H * scale) as u32);
    for (name, frame) in frames {
        if let Some(image) = image::RgbaImage::from_raw(width, height, frame.clone()) {
            let _ = image.save(dir.join(format!("{name}-{scale}x.png")));
        }
    }
    dir
}

/// Built from the sources compiled in: build.rs hashes each source as it
/// compiles it, and one edited since (a rebuild that couldn't compile it)
/// would be compiled at start rather than run stale.
#[test]
fn the_libraries_built_ahead_are_of_the_sources_compiled_in() {
    if let Some(fresh) = zgx_gpu::debug_built_metal_libraries() {
        assert_eq!(fresh, [true, true], "draw.metal, copy_offset.metal");
    }
}
