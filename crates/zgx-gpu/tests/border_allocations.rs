//! Per-side border widths a pixel scale rounds paint from a decoration the
//! renderer keeps rounded (`DeviceBorders`): frames repainting them make
//! no more allocations than frames repainting widths already whole. A
//! counting allocator of this test's own process measures it, on the test's
//! thread alone: the GPU driver's own threads allocate as they please.
use std::{
    alloc::{GlobalAlloc, Layout as Memory, System},
    cell::Cell,
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
};
use zgx::{decoration::Decoration, scene::*};
use zgx_gpu::GpuRenderer;

struct Counting;
static ALLOCATIONS: AtomicUsize = AtomicUsize::new(0);
thread_local! {
    /// Whether this thread's allocations are counted.
    static COUNTED: Cell<bool> = const { Cell::new(false) };
}
fn count() {
    if COUNTED.with(Cell::get) {
        ALLOCATIONS.fetch_add(1, Ordering::Relaxed);
    }
}
// SAFETY: Every call goes to the system allocator unchanged; only calls
// are counted.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Memory) -> *mut u8 {
        count();
        unsafe { System.alloc(layout) }
    }
    unsafe fn alloc_zeroed(&self, layout: Memory) -> *mut u8 {
        count();
        unsafe { System.alloc_zeroed(layout) }
    }
    unsafe fn dealloc(&self, at: *mut u8, layout: Memory) {
        unsafe { System.dealloc(at, layout) };
    }
    unsafe fn realloc(&self, at: *mut u8, layout: Memory, size: usize) -> *mut u8 {
        count();
        unsafe { System.realloc(at, layout, size) }
    }
}
#[global_allocator]
static ALLOCATOR: Counting = Counting;

const PANELS: usize = 50;
const FRAMES: usize = 10;

/// Allocations over `FRAMES` frames at 1x, each repainting `PANELS` boxes
/// bordered `sides` (a new fill each frame, the same decoration).
fn allocations(sides: Insets) -> usize {
    let mut scene = Scene::new(400., 400.);
    scene.set_pixel_scale(1.);
    let root = scene.root();
    scene.set_kind(root, NodeKind::Container(Layout::Overlay));
    let detail = Arc::new(Decoration {
        border_widths: Some(sides),
        ..Default::default()
    });
    let style = |frame: usize| QuadStyle {
        fill: Color(255, (frame * 20) as u8, 255, 255),
        border_color: Color(0, 0, 0, 255),
        decoration: Some(detail.clone()),
        ..Default::default()
    };
    let nodes: Vec<_> = (0..PANELS)
        .map(|index| {
            let node = scene.append(
                root,
                NodeKind::Panel {
                    layout: Layout::Overlay,
                    quad: style(0),
                },
                Style {
                    width: Some(30.),
                    height: Some(30.),
                    ..Default::default()
                },
            );
            let (x, y) = ((index % 10) as f32 * 38., (index / 10) as f32 * 38.);
            scene.set_transform(node, Transform { x, y });
            node
        })
        .collect();
    let mut gpu = GpuRenderer::new(400, 400).unwrap();
    let mut frame = |scene: &mut Scene, at: usize| {
        for &node in &nodes {
            scene.set_kind(
                node,
                NodeKind::Panel {
                    layout: Layout::Overlay,
                    quad: style(at),
                },
            );
        }
        let report = scene.flush();
        gpu.render(scene, &report.damage).unwrap();
    };
    // Warm: pipelines, the atlas, the kept rounding.
    for at in 1..=3 {
        frame(&mut scene, at);
    }
    let before = ALLOCATIONS.load(Ordering::Relaxed);
    COUNTED.with(|counted| counted.set(true));
    for at in 4..4 + FRAMES {
        frame(&mut scene, at);
    }
    COUNTED.with(|counted| counted.set(false));
    ALLOCATIONS.load(Ordering::Relaxed) - before
}

#[test]
fn rounded_per_side_widths_allocate_nothing_more_in_steady_frames() {
    let whole = allocations(Insets {
        top: 1.,
        right: 2.,
        bottom: 1.,
        left: 3.,
    });
    let rounded = allocations(Insets {
        top: 1.5,
        right: 2.25,
        bottom: 0.5,
        left: 3.75,
    });
    // One allocation a box a frame would be 500 more. Not exact: the Metal
    // driver allocates on this thread too, a few calls more or fewer from
    // run to run (272 against 282 alike).
    assert!(
        rounded < whole + PANELS,
        "allocations over {FRAMES} frames: {rounded} rounding against {whole} whole widths"
    );
}
