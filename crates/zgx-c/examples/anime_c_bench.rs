//! anime_bench's scene built and animated through zgx-c, as an Odin app
//! does: 1,000 dots, each a node of a native tree with a class, moved down
//! and faded by one `zgx_animate` (staggered, looping, alternating), 120 Hz
//! frames delivered headless. What anime's named native elements and its
//! engine cost a compiled app a frame (the gate's `anime-c`; `anime` is
//! the same motion from Luau).
//!
//!   cargo run --release -p zgx-c --example anime_c_bench
//!
//! (`FRAMES` sets the frame count, 600 by default; at least 300, as the
//! probe half way needs.)
use std::{
    cell::RefCell,
    rc::Rc,
    time::{Duration, Instant},
};
use zgx::{
    compose::{TaskRunner, provide},
    frame::{Frame, FrameClock},
    task::LocalExecutor,
    widgets::Ui,
};
use zgx_c::{RawNode, RawProp, RawTree, extra, kind, tag};
use zgx_script::native::areas::anim::anime::{RawValue, value};

const N: usize = 1000;

fn frames() -> u32 {
    std::env::var("FRAMES")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(600)
}

/// A style's index, by its name: what the bindings' generated enum holds.
fn style(name: &str) -> u16 {
    zgx_c::prop_names()
        .position(|n| n == name)
        .expect("a style") as u16
}
fn prop(prop: u16, tag: u8, word: u32, a: u64, b: u64) -> RawProp {
    RawProp {
        prop,
        tag,
        slot: 0,
        word,
        a,
        b,
        c: 0,
    }
}
fn num(p: u16, v: f32) -> RawProp {
    prop(p, tag::NUM, 0, f64::from(v).to_bits(), 0)
}

/// The overlay of dots, as `ui.overlay({ui.w(1200), ui.h(900), dots})` and
/// each dot `ui.div({ui.class("dot"), ui.w(6), ui.h(6), ui.bg(…), ui.x(…)})`
/// write it.
fn dots() -> zgx::compose::View {
    zgx_c::containers::zgx_area_containers();
    let (w, h, bg, x) = (style("w"), style("h"), style("bg"), style("x"));
    const CLASS: &str = "dot";
    let mut nodes = Vec::with_capacity(N + 1);
    let mut props = Vec::with_capacity(N * 5 + 2);
    for i in 0..N {
        let at = props.len() as u32;
        props.extend_from_slice(&[
            prop(
                extra::CLASS,
                tag::STR,
                0,
                CLASS.as_ptr() as u64,
                CLASS.len() as u64,
            ),
            num(w, 6.),
            num(h, 6.),
            prop(bg, tag::COLOR, (0x58a6ff << 8) | 0xff, 0, 0),
            num(x, (i % 40 * 20) as f32),
        ]);
        nodes.push(RawNode {
            kind: kind::DIV,
            flags: zgx_c::flag::NAMED,
            props: at,
            props_len: props.len() as u32 - at,
            kids: 0,
            kids_len: 0,
        });
    }
    let kids: Vec<u32> = (0..N as u32).collect();
    let at = props.len() as u32;
    props.extend_from_slice(&[num(w, 1200.), num(h, 900.)]);
    nodes.push(RawNode {
        kind: zgx_script::native::areas::containers::kind::OVERLAY,
        flags: 0,
        props: at,
        props_len: 2,
        kids: 0,
        kids_len: N as u32,
    });
    let raw = RawTree {
        nodes: nodes.as_ptr(),
        nodes_len: nodes.len(),
        props: props.as_ptr(),
        props_len: props.len(),
        kids: kids.as_ptr(),
        kids_len: kids.len(),
    };
    // SAFETY: the tree and its text live through the call.
    unsafe { zgx_c::take_view(zgx_c::zgx_view_build(&raw)) }
}

fn number(n: f64) -> RawValue {
    RawValue {
        tag: value::NUM,
        num: n,
        ..nil()
    }
}
fn yes() -> RawValue {
    RawValue {
        tag: value::BOOL,
        num: 1.,
        ..nil()
    }
}
fn nil() -> RawValue {
    RawValue {
        tag: value::NIL,
        num: 0.,
        text: std::ptr::null(),
        len: 0,
        ptr: std::ptr::null(),
        data: std::ptr::null_mut(),
        user: std::ptr::null_mut(),
    }
}
/// Puts `value` at `key` in `table`.
fn put(table: *mut std::ffi::c_void, key: &str, value: RawValue) {
    // SAFETY: a table not yet taken; the key and the value's text live
    // through the call.
    unsafe { zgx_c::anim::zgx_anime_put(table, key.as_ptr(), key.len(), &value) };
}

/// `ui.animate(".dot", {{"y", 300}, {"opacity", 0.2}}, {duration = 1000,
/// delay = ui.stagger(2), loop = -1, alternate = true, ease = "inOutSine"})`.
fn animate() -> *const std::ffi::c_void {
    let params = zgx_c::anim::zgx_anime_table_new();
    put(params, "y", number(300.));
    put(params, "opacity", number(0.2));
    put(params, "duration", number(1000.));
    let stagger = zgx_c::anim::zgx_anime_table_new();
    put(stagger, "value", number(2.));
    put(
        params,
        "delay",
        RawValue {
            tag: value::STAGGER,
            ptr: stagger.cast_const(),
            ..nil()
        },
    );
    put(params, "loop", yes());
    put(params, "alternate", yes());
    const EASE: &str = "inOutSine";
    put(
        params,
        "ease",
        RawValue {
            tag: value::TEXT,
            text: EASE.as_ptr(),
            len: EASE.len(),
            ..nil()
        },
    );
    const TARGETS: &str = ".dot";
    // SAFETY: the targets live through the call; the table is taken.
    let animation = unsafe {
        zgx_c::anim::zgx_animate(
            TARGETS.as_ptr(),
            TARGETS.len(),
            params,
            None,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
        )
    };
    assert!(!animation.is_null(), "ui.animate: no animation");
    animation
}

/// How many of the scene's nodes are moved down and faded.
fn moved(ui: &Ui) -> usize {
    let scene = ui.scene.borrow();
    let mut all = vec![scene.root()];
    let mut moved = 0;
    while let Some(node) = all.pop() {
        all.extend_from_slice(scene.children(node));
        moved += usize::from(scene.transform(node).y > 0. && scene.effects(node).opacity < 1.);
    }
    moved
}

fn main() {
    let mut ui = Ui::new(1200., 900.);
    let executor = Rc::new(RefCell::new(LocalExecutor::new()));
    let clock = FrameClock::new();
    let built = Instant::now();
    let root = dots();
    let _handle = ui.mount(provide(
        TaskRunner::from_executor(executor.clone()),
        provide(
            clock.clone(),
            zgx_script::native::areas::reactive::hosted(root),
        ),
    ));
    let settle = || while executor.borrow_mut().tick() > 0 {};
    settle();
    let animation = animate();
    settle();
    ui.prepare_frame();
    ui.scene.borrow_mut().flush();
    let mounted = built.elapsed();
    let interval = Duration::from_secs_f64(1. / 120.);
    let start = Instant::now();
    let (mut animate, mut scene) = (Duration::ZERO, Duration::ZERO);
    // The probe: half way (2.5 s, every dot within the animation's 3 s
    // of stagger and motion; at 6 s alternating brings all back at once)
    // every dot is down and faded.
    let mut moving = None;
    for index in 1..=frames() {
        let began = Instant::now();
        clock.deliver(Frame {
            index: index as u64,
            time: start + interval * index,
            interval,
        });
        settle();
        let animated = Instant::now();
        ui.prepare_frame();
        let report = ui.scene.borrow_mut().flush();
        std::hint::black_box(report.damage.len());
        animate += animated - began;
        scene += animated.elapsed();
        if index == frames() / 2 {
            moving = Some(moved(&ui));
        }
    }
    // SAFETY: `zgx_animate`'s, once.
    unsafe { zgx_c::anim::zgx_animation_release(animation) };
    assert_eq!(moving, Some(N), "dots moved and faded half way");
    let frames = frames().max(1);
    let us = |d: Duration| d.as_secs_f64() * 1e6;
    println!("{N} native elements, y + opacity every frame, mean per frame:");
    println!(
        "  zgx-c + anime engine: {:>7.1} µs  (animate {:>6.1}, scene {:>6.1})  build+mount+layout {:>5.2} ms",
        us((animate + scene) / frames),
        us(animate / frames),
        us(scene / frames),
        mounted.as_secs_f64() * 1e3
    );
}
