//! A frame's paint walk takes its stack from the scene, kept from the walk
//! before: it allocates its list of items and nothing else. A stack made
//! afresh each frame (a kilobyte for a window a few levels deep) sent
//! glibc's allocator through consolidating the frame's freed blocks every
//! frame. (Its own process: a counting allocator.)
use std::{
    alloc::{GlobalAlloc, Layout, System},
    cell::Cell,
};
use zgx::{compose::prelude::*, scene::Rect, widgets::Ui};

thread_local! {
    // Const, destructor-free TLS keeps allocator bookkeeping allocation-free.
    static COUNTING: Cell<bool> = const { Cell::new(false) };
    static REQUESTS: Cell<usize> = const { Cell::new(0) };
}

struct CountingAllocator;

fn record_request() {
    if COUNTING.try_with(Cell::get).unwrap_or(false) {
        let _ = REQUESTS.try_with(|count| count.set(count.get() + 1));
    }
}

// SAFETY: Every allocation operation delegates unchanged to System. TLS only
// records calls on the measured test thread and never allocates or owns memory.
unsafe impl GlobalAlloc for CountingAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        record_request();
        // SAFETY: The caller supplies the GlobalAlloc layout contract.
        unsafe { System.alloc(layout) }
    }
    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        record_request();
        // SAFETY: The caller supplies the GlobalAlloc layout contract.
        unsafe { System.alloc_zeroed(layout) }
    }
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        record_request();
        // SAFETY: The original allocation and new size are forwarded unchanged.
        unsafe { System.realloc(ptr, layout, new_size) }
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        // SAFETY: The original allocation and layout are forwarded unchanged.
        unsafe { System.dealloc(ptr, layout) }
    }
}

#[global_allocator]
static ALLOCATOR: CountingAllocator = CountingAllocator;

fn allocation_requests(f: impl FnOnce()) -> usize {
    struct Reset;
    impl Drop for Reset {
        fn drop(&mut self) {
            COUNTING.with(|enabled| enabled.set(false));
        }
    }
    REQUESTS.with(|count| count.set(0));
    COUNTING.with(|enabled| enabled.set(true));
    let reset = Reset;
    f();
    drop(reset);
    REQUESTS.with(Cell::get)
}

/// Nested panels, a few levels deep with siblings at each, as a window's
/// tree is.
fn window() -> View {
    let mut root = column().w(300.).h(300.);
    for _ in 0..4 {
        let mut panel = row().w(300.).h(60.).bg(rgb(0xeeeeee));
        for _ in 0..5 {
            panel = panel.child(
                div()
                    .w(50.)
                    .h(50.)
                    .bg(rgb(0x3366ff))
                    .child(div().w(20.).h(20.).bg(rgb(0xff0000))),
            );
        }
        root = root.child(panel);
    }
    root
}

#[test]
fn a_frames_paint_walk_allocates_its_items_alone() {
    let mut ui = Ui::new(300., 300.);
    ui.mount(window());
    ui.prepare_frame();
    ui.scene.borrow_mut().flush();
    let scene = ui.scene.borrow();
    let damage = [Rect::new(0., 0., 300., 300.)];
    // The walks before: the stack's room and the walks' sizes settle.
    for _ in 0..2 {
        drop(scene.layer_items_within(None, Some(&damage)));
        drop(scene.layer_items(None));
    }
    let within = allocation_requests(|| drop(scene.layer_items_within(None, Some(&damage))));
    let whole = allocation_requests(|| drop(scene.layer_items(None)));
    assert_eq!((within, whole), (1, 1), "the items' list alone, each walk");
}
