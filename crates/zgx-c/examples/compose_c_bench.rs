//! Mounting and composing through zgx-c's interface against the same in
//! Rust (`SIDE=c|rust`), headless and undrawn, as `mount_bench` mounts:
//! `N` rows of two texts, padded, rounded and coloured, in a column, built,
//! mounted, laid out, flushed and torn down. What each row costs is the
//! difference of two `N`s.
//!
//!   SCENE=mount|composed|selectors|retract|owners SIDE=c N=2000 cargo run --release -p zgx-c --example compose_c_bench
//!
//! - `mount`: the rows alone.
//! - `composed`: an owner adds after an element nothing has (`#nowhere`),
//!   so every element is built where owners add, matching none.
//! - `selectors`: every row has the class `row`, and an owner adds a
//!   badge after each (`.row`).
//! - `retract`: as `selectors`, then the owner is taken back, a frame.
//! - `owners`: `OWNERS` owners (100), each adding a text into a row of its
//!   own (`#r<k>`).
//!
//! Prints the row and node counts; cachegrind counts the rest.
use std::ffi::c_void;
use zgx::{compose::prelude::*, scene::Color, widgets::Ui};
use zgx_c::{RawNode, RawProp, RawTree, extra, flag, kind, tag};
use zgx_script::{Composition, composition::Place};

/// What the bindings write: nodes, their properties, their children's
/// places and the text strings point into, each array kept between trees.
#[derive(Default)]
struct Tree {
    nodes: Vec<RawNode>,
    props: Vec<RawProp>,
    kids: Vec<u32>,
    text: Vec<u8>,
    /// Each string prop, and where its text is in `text`.
    strings: Vec<(usize, usize, usize)>,
    pending: Vec<RawProp>,
    named: bool,
}
fn prop(prop: u16, tag: u8, word: u32, a: u64) -> RawProp {
    RawProp {
        prop,
        tag,
        slot: 0,
        word,
        a,
        b: 0,
        c: 0,
    }
}
fn num(p: u16, v: f32) -> RawProp {
    prop(p, tag::NUM, 0, f64::from(v).to_bits())
}
fn color(p: u16, rgb: u32) -> RawProp {
    prop(p, tag::COLOR, (rgb << 8) | 0xff, 0)
}
impl Tree {
    /// A string prop for the element being written, its text copied in as
    /// an Odin `fmt.tprint` would write it.
    fn str(&mut self, p: u16, s: impl std::fmt::Display) {
        use std::io::Write;
        let start = self.text.len();
        let _ = write!(self.text, "{s}");
        self.strings.push((
            self.props.len() + self.pending.len(),
            start,
            self.text.len() - start,
        ));
        self.pending.push(prop(p, tag::STR, 0, 0));
        if (extra::ID..=extra::LABEL).contains(&p) {
            self.named = true;
        }
    }
    fn element(&mut self, kind: u16, props: &[RawProp], kids: &[u32]) -> u32 {
        let at = self.props.len() as u32;
        self.props.extend_from_slice(&self.pending);
        self.props.extend_from_slice(props);
        let len = self.props.len() as u32 - at;
        self.pending.clear();
        let k = self.kids.len() as u32;
        self.kids.extend_from_slice(kids);
        self.nodes.push(RawNode {
            kind,
            flags: if std::mem::take(&mut self.named) {
                flag::NAMED
            } else {
                0
            },
            props: at,
            props_len: len,
            kids: k,
            kids_len: kids.len() as u32,
        });
        self.nodes.len() as u32 - 1
    }
    fn build(&mut self) -> *mut View {
        for &(at, start, len) in &self.strings {
            self.props[at].a = self.text[start..].as_ptr() as u64;
            self.props[at].b = len as u64;
        }
        let raw = RawTree {
            nodes: self.nodes.as_ptr(),
            nodes_len: self.nodes.len(),
            props: self.props.as_ptr(),
            props_len: self.props.len(),
            kids: self.kids.as_ptr(),
            kids_len: self.kids.len(),
        };
        // SAFETY: the tree and its text live through the call.
        unsafe { zgx_c::zgx_view_build(&raw) }
    }
}

/// A style's index, by its name: what the bindings' generated enum holds.
fn style(name: &str) -> u16 {
    zgx_c::prop_names()
        .position(|n| n == name)
        .expect("a style") as u16
}

/// What a scene names its rows: nothing, a class, or an id each.
#[derive(Clone, Copy, PartialEq)]
enum Names {
    None,
    Class,
    Ids,
}

/// The rows in C, as `mount_bench`'s Rust `rows`.
fn c_rows(n: usize, names: Names) -> View {
    let s = [
        "gap",
        "px",
        "py",
        "bg",
        "rounded",
        "text_size",
        "color",
        "w",
    ]
    .map(style);
    let [gap, px, py, bg, rounded, size, text_color, w] = s;
    let mut t = Tree::default();
    let mut rows = Vec::with_capacity(n);
    for i in 1..=n {
        t.str(extra::TEXT, format_args!("Row {i}"));
        let label = t.element(kind::TEXT, &[num(size, 13.)], &[]);
        t.str(extra::TEXT, format_args!("{} MB", i * 3));
        let size_ = t.element(
            kind::TEXT,
            &[num(size, 12.), color(text_color, 0x8899aa)],
            &[],
        );
        match names {
            Names::None => {}
            Names::Class => t.str(extra::CLASS, "row"),
            Names::Ids => t.str(extra::ID, format_args!("r{i}")),
        }
        rows.push(t.element(
            kind::ROW,
            &[
                num(gap, 8.),
                num(px, 12.),
                num(py, 6.),
                color(bg, 0x1b2230),
                num(rounded, 6.),
            ],
            &[label, size_],
        ));
    }
    t.element(kind::COLUMN, &[num(w, 1200.), num(gap, 4.)], &rows);
    // SAFETY: `zgx_view_build`'s, taken once.
    unsafe { zgx_c::take_view(t.build()) }
}

/// The rows in Rust (`mount_bench`'s).
fn rust_rows(n: usize, names: Names) -> View {
    let row = |i: usize| {
        let row = row()
            .gap(8.)
            .px(12.)
            .py(6.)
            .bg(Color(0x1b, 0x22, 0x30, 255))
            .rounded(6.)
            .child(text(format!("Row {i}")).text_size(13.))
            .child(
                text(format!("{} MB", i * 3))
                    .text_size(12.)
                    .text_color(Color(0x88, 0x99, 0xaa, 255)),
            );
        match names {
            Names::None => row,
            Names::Class => row.class("row"),
            Names::Ids => row.id(format!("r{i}")),
        }
    };
    column().w(1200.).gap(4.).children((1..=n).map(row))
}

/// What a C owner adds: a tree its build writes, as an Odin proc does.
/// Written into one tree kept between calls, its style looked up once:
/// as the bindings write into their per-thread arrays, a style an enum.
fn scratch(write: impl FnOnce(&mut Tree)) -> *mut View {
    thread_local! {
        static TREE: std::cell::RefCell<Tree> = std::cell::RefCell::default();
    }
    TREE.with_borrow_mut(|t| {
        t.nodes.clear();
        t.props.clear();
        t.kids.clear();
        t.text.clear();
        t.strings.clear();
        write(t);
        t.build()
    })
}
unsafe extern "C" fn c_badge(_: *mut c_void, _: *mut c_void) -> *mut View {
    thread_local! {
        static SIZE: u16 = style("text_size");
    }
    let size = SIZE.with(|s| *s);
    scratch(|t| {
        t.str(extra::TEXT, "new");
        t.element(kind::TEXT, &[num(size, 11.)], &[]);
    })
}
unsafe extern "C" fn c_empty(_: *mut c_void, _: *mut c_void) -> *mut View {
    scratch(|t| {
        t.element(kind::DIV, &[], &[]);
    })
}
fn rust_badge() -> View {
    text("new").text_size(11.)
}

/// An owner of `side`'s, adding what `build` (C) or `view` (Rust) makes
/// `place` each element `target` names: the C owner's number, or the Rust
/// owner, kept.
enum Owner {
    C(u64),
    Rust(zgx_script::Owner),
}
fn add(
    ui: &Ui,
    c: bool,
    name: &str,
    target: &str,
    place: Place,
    build: zgx_c::BuildFn,
    view: fn() -> View,
) -> Owner {
    if c {
        let at = match place {
            Place::Before => 0,
            Place::After => 1,
            Place::Prepend => 3,
            Place::Append => 4,
            _ => unreachable!("not a bench place"),
        };
        // SAFETY: the window's runtime; texts live for the calls.
        unsafe {
            let owner = zgx_c::zgx_owner_new(&ui.runtime, name.as_ptr(), name.len());
            let code = zgx_c::zgx_contribute(
                &ui.runtime,
                owner,
                target.as_ptr(),
                target.len(),
                at,
                0,
                build,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                None,
            );
            assert_eq!(code, 0, "a contribution");
            Owner::C(owner)
        }
    } else {
        let owner = Composition::of(&ui.runtime).owner(name);
        owner.contribute(target, place, view).expect("a target");
        Owner::Rust(owner)
    }
}
fn retract(ui: &Ui, owner: Owner) {
    match owner {
        // SAFETY: the window's runtime.
        Owner::C(owner) => assert_eq!(unsafe { zgx_c::zgx_retract(&ui.runtime, owner) }, 0),
        Owner::Rust(owner) => owner.retract(),
    }
}

fn frame(ui: &mut Ui) {
    ui.prepare_frame();
    let flushed = ui.scene.borrow_mut().flush();
    if zgx_fingerprint::on() {
        zgx_fingerprint::frame(&ui.scene.borrow(), &flushed);
    }
}

fn env<T: std::str::FromStr>(name: &str, default: T) -> T {
    std::env::var(name)
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(default)
}

fn run(scene: &str, c: bool, n: usize) -> usize {
    let mut ui = Ui::new(1200., 900.);
    let mut owners = Vec::new();
    // Owners first: an element is a mount point only if it mounts after
    // its runtime's first owner.
    let names = match scene {
        "mount" => Names::None,
        "composed" => {
            owners.push(add(&ui, c, "bench", "#nowhere", Place::After, c_empty, div));
            Names::None
        }
        "selectors" | "retract" => {
            owners.push(add(
                &ui,
                c,
                "badges",
                ".row",
                Place::After,
                c_badge,
                rust_badge,
            ));
            Names::Class
        }
        "owners" => {
            for k in 1..=env("OWNERS", 100).min(n) {
                let (name, target) = (format!("owner{k}"), format!("#r{k}"));
                owners.push(add(
                    &ui,
                    c,
                    &name,
                    &target,
                    Place::Append,
                    c_badge,
                    rust_badge,
                ));
            }
            Names::Ids
        }
        other => panic!("SCENE {other}: mount, composed, selectors, retract or owners"),
    };
    let view = if c {
        c_rows(n, names)
    } else {
        rust_rows(n, names)
    };
    ui.mount(view);
    frame(&mut ui);
    if scene == "retract" {
        for owner in owners.drain(..) {
            retract(&ui, owner);
        }
        frame(&mut ui);
    }
    let nodes = ui.scene.borrow().len();
    drop(ui);
    drop(owners);
    nodes
}

fn main() {
    let scene = std::env::var("SCENE").unwrap_or_else(|_| "mount".into());
    let c = std::env::var("SIDE").map_or(true, |s| s != "rust");
    let n = env("N", 2000);
    // A small run first, as `mount_bench` warms what a first mount builds
    // once (fonts, tables).
    run(&scene, c, n.min(100));
    let nodes = run(&scene, c, n);
    println!(
        "{scene} ({}): {n} rows, {nodes} nodes",
        if c { "zgx-c" } else { "rust" }
    );
}
