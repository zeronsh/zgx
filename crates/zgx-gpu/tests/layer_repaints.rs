//! A frame repainting many layers gives each its own vertex buffer while
//! the GPU reads the one before, rather than waiting for the GPU between
//! them (128 groups a frame took 61 µs each, 51 of them waiting). Each frame
//! still draws as a renderer new to the scene does, and once at rest the
//! buffers go back to a window's few.
use std::sync::Arc;
use zgx::decoration::FillShader;
use zgx::scene::*;
use zgx_gpu::GpuRenderer;

fn gpu_fixture() -> std::sync::MutexGuard<'static, ()> {
    static DEVICE_TEST: std::sync::Mutex<()> = std::sync::Mutex::new(());
    DEVICE_TEST
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}
const SIZE: u32 = 160;
const LAYERS: usize = 24;
const AS_PAINTED: &str = "fn layer(input: LayerInput) -> vec4<f32> { return input.color; }";
fn fixed(width: f32, height: f32) -> Style {
    Style {
        width: Some(width),
        height: Some(height),
        ..Default::default()
    }
}

#[test]
fn a_frame_repainting_many_layers_draws_each_and_lets_their_buffers_go_at_rest() {
    let _gpu = gpu_fixture();
    let shader = FillShader::new(AS_PAINTED, None);
    let mut gpu = GpuRenderer::new(SIZE, SIZE).unwrap();
    let mut scene = Scene::new(SIZE as f32, SIZE as f32);
    scene.set_kind(scene.root(), NodeKind::Container(Layout::Overlay));
    // Layers 20 points square, six a row, each holding a box that changes
    // every frame.
    let boxes: Vec<NodeId> = (0..LAYERS)
        .map(|i| {
            let layer = scene.append(
                scene.root(),
                NodeKind::Container(Layout::Overlay),
                fixed(20., 20.),
            );
            let (x, y) = ((i % 6) as f32 * 24., (i / 6) as f32 * 24.);
            scene.set_transform(layer, Transform { x, y });
            scene.set_layer_shader(layer, Some(Arc::clone(&shader)));
            scene.append(layer, NodeKind::Rect(Color(0, 0, 0, 255)), fixed(16., 16.))
        })
        .collect();
    for frame in 0..6u8 {
        for (i, id) in boxes.iter().enumerate() {
            let color = Color(frame * 40, (i * 10) as u8, 255 - frame * 40, 255);
            scene.set_kind(*id, NodeKind::Rect(color));
        }
        let damage = scene.flush().damage;
        let stats = gpu.render(&scene, &damage).unwrap();
        if frame > 0 {
            assert_eq!(stats.layer_repaints, LAYERS, "frame {frame}");
        }
        let pixels = gpu.readback().unwrap();
        let mut fresh = GpuRenderer::new(SIZE, SIZE).unwrap();
        fresh
            .render(&scene, &[Rect::new(0., 0., SIZE as f32, SIZE as f32)])
            .unwrap();
        let wanted = fresh.readback().unwrap();
        let differ = (pixels.chunks(4).zip(wanted.chunks(4)))
            .filter(|(a, b)| a != b)
            .count();
        assert_eq!(differ, 0, "frame {frame}: pixels differ from a fresh frame");
    }
    gpu.trim();
    assert!(gpu.debug_cache_stats().vertex_buffers <= 4);
}
