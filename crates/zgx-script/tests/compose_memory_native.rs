//! Owners adding at a mounted native tree and taken back, again and again,
//! leave the heap as they found it. A process of its own: it counts every
//! allocation (zgx-c's tests link zgx-desktop, whose `mimalloc` a
//! workspace build turns on, so the count lives here).
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::rc::Rc;
use std::sync::atomic::{AtomicIsize, Ordering};
use zgx::compose::prelude::*;
use zgx_script::native::{RawNode, RawProp, RawTree, extra, kind, tag};
use zgx_script::{Composition, Placement, Value};

struct Counting;
static LIVE: AtomicIsize = AtomicIsize::new(0);
// SAFETY: each call is the system allocator's, and counts what it does.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        LIVE.fetch_add(layout.size() as isize, Ordering::Relaxed);
        // SAFETY: the caller's layout.
        unsafe { System.alloc(layout) }
    }
    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        LIVE.fetch_add(layout.size() as isize, Ordering::Relaxed);
        // SAFETY: as `alloc`.
        unsafe { System.alloc_zeroed(layout) }
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        LIVE.fetch_sub(layout.size() as isize, Ordering::Relaxed);
        // SAFETY: the caller's block, from this allocator.
        unsafe { System.dealloc(ptr, layout) }
    }
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        LIVE.fetch_add(size as isize - layout.size() as isize, Ordering::Relaxed);
        // SAFETY: the caller's block and layout.
        unsafe { System.realloc(ptr, layout, size) }
    }
}
#[global_allocator]
static GLOBAL: Counting = Counting;

fn str_prop(prop: u16, s: &'static str) -> RawProp {
    RawProp {
        prop,
        tag: tag::STR,
        slot: 0,
        word: 0,
        a: s.as_ptr() as u64,
        b: s.len() as u64,
        c: 0,
    }
}
fn node(kind: u16, props: (u32, u32), kids: (u32, u32), flags: u16) -> RawNode {
    RawNode {
        kind,
        flags,
        props: props.0,
        props_len: props.1,
        kids: kids.0,
        kids_len: kids.1,
    }
}
fn texts(ui: &zgx::widgets::Ui) -> Vec<String> {
    let scene = ui.scene.borrow();
    let mut found = Vec::new();
    let mut stack = vec![scene.root()];
    while let Some(at) = stack.pop() {
        if let zgx::scene::NodeKind::Text { text, .. } = scene.kind(at) {
            found.push(text.to_string());
        }
        stack.extend(scene.children(at).iter().copied());
    }
    found
}

#[test]
fn contributing_and_taking_back_returns_to_the_baseline() {
    let mut ui = zgx::widgets::Ui::new(400., 300.);
    let named = zgx_script::native::flag::NAMED;
    let props = [
        str_prop(extra::TEXT, "Title"),
        str_prop(extra::ID, "title"),
        str_prop(extra::TEXT, "Save"),
        str_prop(extra::ID, "save"),
    ];
    let nodes = [
        node(kind::TEXT, (0, 2), (0, 0), named),
        node(kind::BUTTON, (2, 2), (0, 0), named),
        node(kind::COLUMN, (4, 0), (0, 2), 0),
    ];
    let kids = [0u32, 1];
    let raw = RawTree {
        nodes: nodes.as_ptr(),
        nodes_len: nodes.len(),
        props: props.as_ptr(),
        props_len: props.len(),
        kids: kids.as_ptr(),
        kids_len: kids.len(),
    };
    // Mounted before any owner: kept, and built again as the first comes.
    // SAFETY: a whole tree, live through the call.
    ui.mount(unsafe { zgx_script::native::build(&raw) });
    ui.prepare_frame();
    let composition = Composition::of(&ui.runtime);
    let freed = Rc::new(Cell::new(0usize));
    let cycle = |ui: &mut zgx::widgets::Ui, name: &str| {
        let owner = composition.owner(name);
        let held = Dropped(freed.clone());
        composition
            .contribute(owner, "#save", Placement::After, 0, move || {
                let _ = &held;
                text("Added")
            })
            .unwrap();
        let held = Dropped(freed.clone());
        composition
            .filter(owner, "#title", "text", 0, move |_| {
                let _ = &held;
                Value::Str("Loud".into())
            })
            .unwrap();
        ui.prepare_frame();
        let shown = texts(ui);
        assert!(shown.iter().any(|t| t == "Added") && shown.iter().any(|t| t == "Loud"));
        composition.retract(owner).unwrap();
        ui.prepare_frame();
        let shown = texts(ui);
        assert!(!shown.iter().any(|t| t == "Added") && shown.iter().any(|t| t == "Title"));
    };
    // Warm: what grows to its working size once does. Each cycle mounts
    // and removes the same few nodes under new generations, so two
    // collections step up a few times and then hold:
    // - the scene's `dirty` queue doubles at cycles 13 and 45 (+256, +512
    //   bytes): with no frame painted it is only compacted past twice the
    //   arena's slots (`Scene::remove`), so its room is bounded by them;
    // - the `Ui`'s per-node `owned` map: removed nodes' entries leave
    //   tombstones, and the rehash they force once, near cycle 97 on macOS
    //   (+2,592 bytes), may move it to the next size if the live entries
    //   then reach half its buckets; later ones rehash in place, as its live
    //   entries (the nodes mounted) do not grow.
    // Measured flat over 2,000 cycles after, on macOS and Linux.
    for _ in 0..200 {
        cycle(&mut ui, "warm");
    }
    let mut grew = Vec::with_capacity(4);
    let baseline = LIVE.load(Ordering::Relaxed);
    for _ in 0..4 {
        for _ in 0..50 {
            cycle(&mut ui, "plugin");
        }
        grew.push(LIVE.load(Ordering::Relaxed) - baseline);
    }
    assert_eq!(
        freed.get(),
        2 * 400,
        "every filter and contribution let go of"
    );
    assert!(
        grew.iter().all(|&bytes| bytes <= 0),
        "bytes more than before, after each 50 cycles: {grew:?}"
    );
}

/// Counts its drop.
struct Dropped(Rc<Cell<usize>>);
impl Drop for Dropped {
    fn drop(&mut self) {
        self.0.set(self.0.get() + 1);
    }
}
