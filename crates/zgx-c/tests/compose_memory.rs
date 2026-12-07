//! Owners adding at a mounted tree and taken back, again and again, leave
//! the heap as they found it: a test binary of its own, to count every
//! allocation.
use std::alloc::{GlobalAlloc, Layout, System};
use std::ffi::c_void;
use std::sync::atomic::{AtomicIsize, Ordering};
use zgx::compose::View;
use zgx_c::*;

struct Counted;
static LIVE: AtomicIsize = AtomicIsize::new(0);
// SAFETY: System's, counted.
unsafe impl GlobalAlloc for Counted {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        LIVE.fetch_add(layout.size() as isize, Ordering::Relaxed);
        // SAFETY: the caller's.
        unsafe { System.alloc(layout) }
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        LIVE.fetch_sub(layout.size() as isize, Ordering::Relaxed);
        // SAFETY: the caller's.
        unsafe { System.dealloc(ptr, layout) }
    }
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        LIVE.fetch_add(size as isize - layout.size() as isize, Ordering::Relaxed);
        // SAFETY: the caller's.
        unsafe { System.realloc(ptr, layout, size) }
    }
}
#[global_allocator]
static ALLOC: Counted = Counted;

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
fn node(kind: u16, props: (u32, u32), kids: (u32, u32)) -> RawNode {
    RawNode {
        kind,
        flags: 0,
        props: props.0,
        props_len: props.1,
        kids: kids.0,
        kids_len: kids.1,
    }
}
fn build(props: &[RawProp], nodes: &[RawNode], kids: &[u32]) -> *mut View {
    let tree = RawTree {
        nodes: nodes.as_ptr(),
        nodes_len: nodes.len(),
        props: props.as_ptr(),
        props_len: props.len(),
        kids: kids.as_ptr(),
        kids_len: kids.len(),
    };
    // SAFETY: a whole tree, live through the call.
    unsafe { zgx_view_build(&tree) }
}
unsafe extern "C" fn added(_: *mut c_void, _: *mut c_void) -> *mut View {
    build(
        &[str_prop(extra::TEXT, "Added")],
        &[node(kind::TEXT, (0, 1), (0, 0))],
        &[],
    )
}
unsafe extern "C" fn freed(_: *mut c_void, user: *mut c_void) {
    // SAFETY: the test's counter.
    unsafe { *(user as *mut usize) += 1 }
}
unsafe extern "C" fn shout(
    _: *mut c_void,
    _: *mut c_void,
    _: *const u8,
    _: usize,
    out: *mut TextOut,
) {
    // SAFETY: the filter's out.
    unsafe { zgx_text_out_set(out, "Loud".as_ptr(), 4) }
}

#[test]
fn contributing_and_taking_back_returns_to_the_baseline() {
    let h = zgx_headless_new(400., 300.);
    // SAFETY: live.
    let runtime = unsafe { zgx_headless_runtime(h) };
    let shows = |s: &str| {
        // SAFETY: live.
        unsafe { zgx_headless_has_text(h, s.as_ptr(), s.len()) }
    };
    let mut count = 0usize;
    let user = &mut count as *mut usize as *mut c_void;
    let cycle = |name: &str| {
        // SAFETY: live; the strings live for the calls, `count` the test.
        unsafe {
            let o = zgx_owner_new(runtime, name.as_ptr(), name.len());
            let (target, title, text) = ("#save", "#title", "text");
            let r = zgx_contribute(
                runtime,
                o,
                target.as_ptr(),
                target.len(),
                1,
                0,
                added,
                std::ptr::null_mut(),
                user,
                Some(freed),
            );
            assert_eq!(r, COMPOSE_OK);
            let r = zgx_filter_text(
                runtime,
                o,
                title.as_ptr(),
                title.len(),
                text.as_ptr(),
                text.len(),
                0,
                shout,
                std::ptr::null_mut(),
                user,
                Some(freed),
            );
            assert_eq!(r, COMPOSE_OK);
            assert!(shows("Added") && shows("Loud"));
            assert_eq!(zgx_retract(runtime, o), COMPOSE_OK);
            assert!(!shows("Added") && shows("Title"));
        }
    };
    let view = build(
        &[
            str_prop(extra::TEXT, "Title"),
            str_prop(extra::ID, "title"),
            str_prop(extra::TEXT, "Save"),
            str_prop(extra::ID, "save"),
        ],
        &[
            RawNode {
                flags: flag::NAMED,
                ..node(kind::TEXT, (0, 2), (0, 0))
            },
            RawNode {
                flags: flag::NAMED,
                ..node(kind::BUTTON, (2, 2), (0, 0))
            },
            node(kind::COLUMN, (4, 0), (0, 2)),
        ],
        &[0, 1],
    );
    // SAFETY: live; a view `zgx_view_build` made.
    unsafe { zgx_headless_mount(h, view) };
    // Warm: what grows to its working size once (the scene's, the
    // runtime's) does.
    for _ in 0..64 {
        cycle("warm");
    }
    let mut grew = Vec::with_capacity(4);
    let baseline = LIVE.load(Ordering::Relaxed);
    for _ in 0..4 {
        for _ in 0..50 {
            cycle("plugin");
        }
        grew.push(LIVE.load(Ordering::Relaxed) - baseline);
    }
    assert_eq!(
        count,
        2 * 264,
        "every filter and contribution let go of once"
    );
    assert!(
        grew.iter().all(|&bytes| bytes <= 0),
        "bytes more than before, after each 50 cycles: {grew:?}"
    );
    // SAFETY: made above, freed once.
    unsafe { zgx_headless_free(h) };
}
