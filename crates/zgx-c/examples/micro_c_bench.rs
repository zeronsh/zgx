//! The microbenchmarks (`micro_bench`) built through zgx-c's interface, as
//! the Odin bindings build them: each element a call that writes its node
//! after its children's into flat arrays the caller owns and reuses, the
//! whole tree read in one call; the counter a whole-number state set by its
//! handle; a list's rows written by a C function as they come into view.
//!
//!   SCENE=state|vscroll-fixed|vscroll-variable OPS=2000 cargo run --release -p zgx-c --example micro_c_bench
//!
//! Prints `micro_bench`'s figures, as `"framework":"zgx-c"`.
#[path = "../../zgx-desktop/examples/support/micro_harness.rs"]
mod micro_harness;

use std::ffi::c_void;
use zgx_c::{RawNode, RawProp, RawTree, extra, kind, tag};
use zgx_workload::{micro::*, vlist};

/// What the bindings write: nodes, their properties, their children's
/// places and the text strings point into, each array kept between trees.
#[derive(Default)]
struct Tree {
    nodes: Vec<RawNode>,
    props: Vec<RawProp>,
    kids: Vec<u32>,
    text: Vec<u8>,
    /// Each string prop, and where its text is in `text` (pointed at once
    /// `text` stops growing).
    strings: Vec<(usize, usize, usize)>,
    /// The props of the element being written.
    pending: Vec<RawProp>,
    /// `IDS=named`: every element given an id (`extra::ID`) and marked as
    /// the Odin bindings mark it (`flag::NAMED`), as an app naming its
    /// elements for tests and plugins writes them.
    ids: bool,
}
/// The id every element has with `IDS=named`.
const ID: &str = "row-item";
/// One property of an element being written.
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
fn yes(p: u16) -> RawProp {
    prop(p, tag::BOOL, 1, 0)
}
/// A style made once (`zgx_style_new`) for nodes of `kind` to take whole.
fn made_style(kind: u16, props: &[RawProp]) -> u64 {
    // SAFETY: `props` is live for the call.
    unsafe { zgx_c::zgx_style_new(kind, props.as_ptr(), props.len()) as u64 }
}
fn styled(style: u64) -> RawProp {
    prop(extra::STYLE, tag::NUM, 0, style)
}
/// `STYLES=made`, read once as the bench starts: rows take styles made
/// once (`zgx_style_new`) for what every row shares.
static STYLES: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);
fn styles_made() -> bool {
    STYLES.load(std::sync::atomic::Ordering::Relaxed) == 1
}
/// `STYLES=template`: rows made from a template, given their holes.
fn templated() -> bool {
    STYLES.load(std::sync::atomic::Ordering::Relaxed) == 2
}
/// A template of `nodes` (`Tree::element`'s), made once.
fn made_template(t: &mut Tree) -> u64 {
    let raw = t.raw();
    // SAFETY: the tree is live for the call.
    let made = unsafe { zgx_c::zgx_template_new(&raw) } as u64;
    t.clear();
    made
}
impl Tree {
    fn new() -> Self {
        Self {
            ids: IDS.load(std::sync::atomic::Ordering::Relaxed),
            ..Self::default()
        }
    }
    fn clear(&mut self) {
        self.nodes.clear();
        self.props.clear();
        self.kids.clear();
        self.text.clear();
        self.strings.clear();
    }
    /// A string prop for the element being written, its text copied in as
    /// an Odin `fmt.tprint` would write it to the temporary allocator.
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
    }
    /// The id `IDS=named` gives every element; apart, so the element's
    /// own writing is as it is without.
    #[inline(never)]
    fn id(&mut self) {
        self.props.push(RawProp {
            b: ID.len() as u64,
            ..prop(extra::ID, tag::STR, 0, ID.as_ptr() as u64)
        });
    }
    /// The element: its pending props and `kids`, as a node; its place.
    fn element(&mut self, kind: u16, props: &[RawProp], kids: &[u32]) -> u32 {
        let at = self.props.len() as u32;
        self.props.extend_from_slice(&self.pending);
        self.props.extend_from_slice(props);
        if self.ids {
            self.id();
        }
        let len = self.props.len() as u32 - at;
        self.pending.clear();
        let k = self.kids.len() as u32;
        self.kids.extend_from_slice(kids);
        self.nodes.push(RawNode {
            kind,
            flags: if self.ids { zgx_c::flag::NAMED } else { 0 },
            props: at,
            props_len: len,
            kids: k,
            kids_len: kids.len() as u32,
        });
        self.nodes.len() as u32 - 1
    }
    /// A row made from `template`: its texts (`str`, each `c` its node)
    /// and `holes`.
    fn templated(&mut self, template: u64, holes: &[RawProp]) {
        let at = self.props.len() as u32;
        self.props.push(prop(extra::TEMPLATE, tag::NUM, 0, template));
        for s in &mut self.strings {
            s.0 += 1;
        }
        self.props.extend_from_slice(&self.pending);
        self.props.extend_from_slice(holes);
        self.pending.clear();
        self.nodes.push(RawNode {
            kind: kind::TEMPLATE,
            flags: 0,
            props: at,
            props_len: self.props.len() as u32 - at,
            kids: 0,
            kids_len: 0,
        });
    }
    /// The last text's node in a template (`c`).
    fn for_node(&mut self, node: u64) {
        if let Some(last) = self.pending.last_mut() {
            last.c = node;
        }
    }
    fn raw(&mut self) -> RawTree {
        for &(at, start, len) in &self.strings {
            self.props[at].a = self.text[start..].as_ptr() as u64;
            self.props[at].b = len as u64;
        }
        RawTree {
            nodes: self.nodes.as_ptr(),
            nodes_len: self.nodes.len(),
            props: self.props.as_ptr(),
            props_len: self.props.len(),
            kids: self.kids.as_ptr(),
            kids_len: self.kids.len(),
        }
    }
    fn build(&mut self) -> zgx::compose::View {
        let raw = self.raw();
        // SAFETY: the tree and its text live through the call.
        unsafe { zgx_c::take_view(zgx_c::zgx_view_build(&raw)) }
    }
}

/// What a scene keeps alive, and what one operation does to it.
type Scene = (Box<dyn std::any::Any>, Box<dyn FnMut(usize)>);

/// A style's index, by its name: what the bindings' generated enum holds.
fn style(name: &str) -> u16 {
    zgx_c::prop_names()
        .position(|n| n == name)
        .expect("a style") as u16
}

fn state(ui: &mut zgx::widgets::Ui) -> Scene {
    let (w, h, gap) = (style("w"), style("h"), style("gap"));
    // SAFETY: the window's runtime, live while it runs.
    let counter = unsafe { zgx_c::zgx_state_int_new(&ui.runtime, 0) };
    let mut t = Tree::new();
    t.str(extra::TEXT, "Count: ");
    let count = t.element(
        kind::TEXT,
        &[
            prop(extra::TEXT, tag::STATE_INT, 0, counter as u64),
            num(h, 20.),
        ],
        &[],
    );
    let mut lines = Vec::with_capacity(STATIC_ROWS);
    let mut cells = Vec::with_capacity(STATIC_COLUMNS);
    for r in 0..STATIC_ROWS {
        cells.clear();
        for c in 0..STATIC_COLUMNS {
            t.str(extra::TEXT, r * STATIC_COLUMNS + c);
            cells.push(t.element(kind::TEXT, &[num(w, CELL.0), num(h, CELL.1)], &[]));
        }
        lines.push(t.element(kind::ROW, &[num(gap, 2.)], &cells));
    }
    let grid = t.element(kind::COLUMN, &[num(gap, 2.)], &lines);
    t.element(
        kind::COLUMN,
        &[
            yes(style("w_full")),
            yes(style("h_full")),
            num(style("p"), 8.),
            num(gap, 6.),
            color(style("bg"), vlist::BACKGROUND),
            num(style("text_size"), FONT_SIZE),
            color(style("color"), vlist::TEXT),
        ],
        &[count, grid],
    );
    let view = t.build();
    // The Rust scene's font, which no property names yet.
    ui.mount(zgx::style::Styled::font_family(view, zgx_workload::FONT));
    let step: Box<dyn FnMut(usize)> = Box::new(move |op| {
        // SAFETY: held for the bench's life.
        unsafe { zgx_c::zgx_state_int_set(counter, op as i64 + 1) };
    });
    (Box::new(()), step)
}

/// What the fixed list's rows read: their scratch tree and style indices;
/// in `vscroll-derived`, the state their labels read and the label last
/// written, lent to zgx as an Odin text proc's is.
struct Rows {
    tree: Tree,
    w_full: u16,
    h: u16,
    px: u16,
    items: u16,
    bg: u16,
    center: u32,
    mark: *const c_void,
    label: String,
    /// The row's shared style, with `STYLES=made`.
    row: Option<u64>,
    /// The row's template, with `STYLES=template`.
    template: Option<u64>,
}
/// Row `index` of the fixed list, as an Odin row proc writes it.
unsafe extern "C" fn fixed_row(data: *mut c_void, _: *mut c_void, index: u64, out: *mut RawTree) {
    // SAFETY: the bench's `Rows`, alive while the list is.
    let rows = unsafe { &mut *data.cast::<Rows>() };
    let index = index as usize;
    let derived = !rows.mark.is_null();
    let t = &mut rows.tree;
    t.clear();
    if let Some(template) = rows.template {
        t.str(extra::TEXT, fixed_label(index));
        let bg = RawProp {
            c: 1,
            ..color(rows.bg, vlist::ROW_COLORS[index % 2])
        };
        t.templated(template, &[bg]);
        // SAFETY: zgx's to write.
        unsafe { *out = t.raw() };
        return;
    }
    let label = if derived {
        // The label as a text proc: the bench's `Rows`, and the row's index.
        let given = RawProp {
            b: data as u64,
            c: index as u64,
            ..prop(extra::TEXT, tag::FN, 0, derived_text as *const () as u64)
        };
        t.element(kind::TEXT, &[given], &[])
    } else {
        t.str(extra::TEXT, fixed_label(index));
        t.element(kind::TEXT, &[], &[])
    };
    if let Some(row) = rows.row {
        t.element(
            kind::ROW,
            &[styled(row), color(rows.bg, vlist::ROW_COLORS[index % 2])],
            &[label],
        );
        // SAFETY: zgx's to write.
        unsafe { *out = t.raw() };
        return;
    }
    t.element(
        kind::ROW,
        &[
            yes(rows.w_full),
            num(rows.h, FIXED_ROW),
            num(rows.px, 12.),
            prop(rows.items, tag::WORD, rows.center, 0),
            color(rows.bg, vlist::ROW_COLORS[index % 2]),
        ],
        &[label],
    );
    // SAFETY: zgx's to write.
    unsafe { *out = t.raw() };
}

/// Row `user`'s label in `vscroll-derived`, as an Odin text proc writes
/// it: formatted, copied into a buffer of its own and lent to zgx.
unsafe extern "C" fn derived_text(data: *mut c_void, user: *mut c_void, out: *mut RawProp) {
    // SAFETY: the bench's `Rows`, alive while the list is.
    let rows = unsafe { &mut *data.cast::<Rows>() };
    // SAFETY: a live state.
    let mark = unsafe { zgx_c::zgx_state_int_get(rows.mark) };
    // Formatted into a buffer kept between calls, as `fmt.tprintf` writes
    // to the temporary arena (no allocation of its own) and the bindings
    // copy it into theirs.
    rows.label.clear();
    micro_harness::write_derived_label(&mut rows.label, user as usize, mark);
    // SAFETY: zgx's to write.
    unsafe {
        *out = RawProp {
            b: rows.label.len() as u64,
            ..prop(extra::TEXT, tag::STR, 0, rows.label.as_ptr() as u64)
        }
    };
}

fn derived_list(ui: &mut zgx::widgets::Ui) -> Scene {
    // SAFETY: the window's runtime, live while it runs.
    let mark = unsafe { zgx_c::zgx_state_int_new(&ui.runtime, 0) };
    let (rows, mut scroll) = list_of_rows(ui, mark);
    let step: Box<dyn FnMut(usize)> = Box::new(move |op| {
        scroll(op);
        // SAFETY: held for the bench's life.
        unsafe { zgx_c::zgx_state_int_set(mark, op as i64 + 1) };
    });
    (rows, step)
}

fn fixed_list(ui: &mut zgx::widgets::Ui) -> Scene {
    list_of_rows(ui, std::ptr::null())
}

fn list_of_rows(ui: &mut zgx::widgets::Ui, mark: *const c_void) -> Scene {
    // SAFETY: the window's runtime, live while it runs.
    let offset = unsafe { zgx_c::zgx_state_f32_new(&ui.runtime, 0.) };
    let center = zgx_c::WORDS
        .iter()
        .position(|w| *w == "center")
        .expect("a word") as u32;
    let (w_full, h, px, items) = (style("w_full"), style("h"), style("px"), style("items"));
    let row = styles_made().then(|| {
        made_style(
            kind::ROW,
            &[
                yes(w_full),
                num(h, FIXED_ROW),
                num(px, 12.),
                prop(items, tag::WORD, center, 0),
            ],
        )
    });
    let mut rows = Box::new(Rows {
        tree: Tree::new(),
        w_full,
        h,
        px,
        items,
        bg: style("bg"),
        center,
        mark,
        label: String::new(),
        row,
        template: None,
    });
    if templated() {
        let t = &mut rows.tree;
        let label = t.element(kind::TEXT, &[], &[]);
        t.element(
            kind::ROW,
            &[
                yes(w_full),
                num(h, FIXED_ROW),
                num(px, 12.),
                prop(items, tag::WORD, center, 0),
            ],
            &[label],
        );
        rows.template = Some(made_template(t));
    }
    let data: *mut Rows = &mut *rows;
    let mut t = Tree::new();
    let list = t.element(
        kind::LIST,
        &[
            num(extra::LIST_COUNT, ROWS as f32),
            num(extra::LIST_ROW_HEIGHT, FIXED_ROW),
            num(extra::LIST_OVERSCAN, 2.),
            prop(extra::LIST_OFFSET, tag::STATE_F32, 0, offset as u64),
            RawProp {
                b: data as u64,
                ..prop(extra::LIST_ROW, tag::FN, 0, fixed_row as *const () as u64)
            },
            yes(style("w_full")),
            yes(style("h_full")),
        ],
        &[],
    );
    t.element(
        kind::COLUMN,
        &[
            yes(style("w_full")),
            yes(style("h_full")),
            color(style("bg"), vlist::BACKGROUND),
            num(style("text_size"), vlist::FONT_SIZE),
            color(style("color"), vlist::TEXT),
        ],
        &[list],
    );
    let view = t.build();
    ui.mount(zgx::style::Styled::font_family(view, zgx_workload::FONT));
    let end = ROWS as f32 * FIXED_ROW - VIEWPORT;
    let step: Box<dyn FnMut(usize)> = Box::new(move |_| {
        // SAFETY: held for the bench's life.
        unsafe {
            let next = zgx_c::zgx_state_f32_get(offset) + STEP;
            zgx_c::zgx_state_f32_set(offset, if next > end { 0. } else { next });
        }
    });
    (rows, step)
}

/// What the measured list's rows read: their scratch tree and style
/// indices.
struct Chat {
    tree: Tree,
    s: [u16; 8],
    /// The shared styles of the author, time, head, body, image and row,
    /// with `STYLES=made`.
    made: Option<[u64; 6]>,
    /// The row's template, with `STYLES=template`.
    template: Option<u64>,
}
/// Row `index` of the measured list (`vlist_view::chat_row`), as an Odin
/// row proc writes it.
unsafe extern "C" fn chat_row(data: *mut c_void, _: *mut c_void, index: u64, out: *mut RawTree) {
    // SAFETY: the bench's `Chat`, alive while the list is.
    let chat = unsafe { &mut *data.cast::<Chat>() };
    let index = index as usize;
    let [w_full, px, py, gap, bg, h, color_, w] = chat.s;
    let t = &mut chat.tree;
    t.clear();
    if let Some(template) = chat.template {
        t.str(extra::TEXT, vlist::author(index));
        t.str(extra::TEXT, vlist::time(index));
        t.for_node(1);
        t.str(extra::TEXT, vlist::text(index));
        t.for_node(3);
        let bg = RawProp {
            c: 5,
            ..color(bg, vlist::ROW_COLORS[index % 2])
        };
        let absent = RawProp {
            c: 4,
            ..prop(extra::ABSENT, tag::BOOL, 1, 0)
        };
        let holes = [bg, absent];
        t.templated(template, &holes[..if vlist::has_image(index) { 1 } else { 2 }]);
        // SAFETY: zgx's to write.
        unsafe { *out = t.raw() };
        return;
    }
    if let Some([author, time, head, body, image, row]) = chat.made {
        t.str(extra::TEXT, vlist::author(index));
        let author = t.element(kind::TEXT, &[styled(author)], &[]);
        t.str(extra::TEXT, vlist::time(index));
        let time = t.element(kind::TEXT, &[styled(time)], &[]);
        let head = t.element(kind::ROW, &[styled(head)], &[author, time]);
        t.str(extra::TEXT, vlist::text(index));
        let body = t.element(kind::TEXT, &[styled(body)], &[]);
        let image = vlist::has_image(index).then(|| t.element(kind::DIV, &[styled(image)], &[]));
        let kids = [head, body, image.unwrap_or(0)];
        t.element(
            kind::COLUMN,
            &[styled(row), color(bg, vlist::ROW_COLORS[index % 2])],
            &kids[..if image.is_some() { 3 } else { 2 }],
        );
        // SAFETY: zgx's to write.
        unsafe { *out = t.raw() };
        return;
    }
    t.str(extra::TEXT, vlist::author(index));
    let author = t.element(kind::TEXT, &[color(color_, vlist::AUTHOR)], &[]);
    t.str(extra::TEXT, vlist::time(index));
    let time = t.element(kind::TEXT, &[color(color_, vlist::MUTED)], &[]);
    let head = t.element(
        kind::ROW,
        &[num(gap, 8.), num(h, vlist::LINE_HEIGHT)],
        &[author, time],
    );
    t.str(extra::TEXT, vlist::text(index));
    let body = t.element(kind::TEXT, &[num(w, vlist::TEXT_WIDTH)], &[]);
    let image = vlist::has_image(index).then(|| {
        t.element(
            kind::DIV,
            &[
                num(w, vlist::IMAGE.0),
                num(h, vlist::IMAGE.1),
                color(bg, vlist::IMAGE_COLOR),
            ],
            &[],
        )
    });
    let kids = [head, body, image.unwrap_or(0)];
    t.element(
        kind::COLUMN,
        &[
            yes(w_full),
            num(px, vlist::PAD.0),
            num(py, vlist::PAD.1),
            num(gap, vlist::GAP),
            color(bg, vlist::ROW_COLORS[index % 2]),
        ],
        &kids[..if image.is_some() { 3 } else { 2 }],
    );
    // SAFETY: zgx's to write.
    unsafe { *out = t.raw() };
}

fn measured_list(ui: &mut zgx::widgets::Ui) -> Scene {
    // SAFETY: the window's runtime, live while it runs.
    let offset = unsafe { zgx_c::zgx_state_f32_new(&ui.runtime, 0.) };
    let s = ["w_full", "px", "py", "gap", "bg", "h", "color", "w"].map(style);
    let [w_full, px, py, gap, bg, h, color_, w] = s;
    let made = styles_made().then(|| {
        [
            made_style(kind::TEXT, &[color(color_, vlist::AUTHOR)]),
            made_style(kind::TEXT, &[color(color_, vlist::MUTED)]),
            made_style(kind::ROW, &[num(gap, 8.), num(h, vlist::LINE_HEIGHT)]),
            made_style(kind::TEXT, &[num(w, vlist::TEXT_WIDTH)]),
            made_style(
                kind::DIV,
                &[
                    num(w, vlist::IMAGE.0),
                    num(h, vlist::IMAGE.1),
                    color(bg, vlist::IMAGE_COLOR),
                ],
            ),
            made_style(
                kind::COLUMN,
                &[
                    yes(w_full),
                    num(px, vlist::PAD.0),
                    num(py, vlist::PAD.1),
                    num(gap, vlist::GAP),
                ],
            ),
        ]
    });
    let mut chat = Box::new(Chat {
        tree: Tree::new(),
        s,
        made,
        template: None,
    });
    if templated() {
        let t = &mut chat.tree;
        let author = t.element(kind::TEXT, &[color(color_, vlist::AUTHOR)], &[]);
        let time = t.element(kind::TEXT, &[color(color_, vlist::MUTED)], &[]);
        let head = t.element(
            kind::ROW,
            &[num(gap, 8.), num(h, vlist::LINE_HEIGHT)],
            &[author, time],
        );
        let body = t.element(kind::TEXT, &[num(w, vlist::TEXT_WIDTH)], &[]);
        let image = t.element(
            kind::DIV,
            &[
                num(w, vlist::IMAGE.0),
                num(h, vlist::IMAGE.1),
                color(bg, vlist::IMAGE_COLOR),
            ],
            &[],
        );
        t.element(
            kind::COLUMN,
            &[
                yes(w_full),
                num(px, vlist::PAD.0),
                num(py, vlist::PAD.1),
                num(gap, vlist::GAP),
            ],
            &[head, body, image],
        );
        chat.template = Some(made_template(t));
    }
    let data: *mut Chat = &mut *chat;
    let mut t = Tree::new();
    let list = t.element(
        kind::LIST,
        &[
            num(extra::LIST_COUNT, ROWS as f32),
            num(extra::LIST_ROW_HEIGHT, micro_harness::vlist_view::ESTIMATE),
            yes(extra::LIST_MEASURED),
            num(extra::LIST_OVERSCAN, 2.),
            prop(extra::LIST_OFFSET, tag::STATE_F32, 0, offset as u64),
            RawProp {
                b: data as u64,
                ..prop(extra::LIST_ROW, tag::FN, 0, chat_row as *const () as u64)
            },
            yes(style("w_full")),
            yes(style("h_full")),
        ],
        &[],
    );
    t.element(
        kind::COLUMN,
        &[
            yes(style("w_full")),
            yes(style("h_full")),
            color(style("bg"), vlist::BACKGROUND),
            num(style("text_size"), vlist::FONT_SIZE),
            num(style("line_height"), vlist::LINE_HEIGHT),
            yes(style("wrap")),
            color(style("color"), vlist::TEXT),
        ],
        &[list],
    );
    let view = t.build();
    ui.mount(zgx::style::Styled::font_family(view, vlist::FONT));
    // As the Luau scene's: the rows' estimated end (the runs stop short of
    // it).
    let end = ROWS as f32 * micro_harness::vlist_view::ESTIMATE - VIEWPORT;
    let step: Box<dyn FnMut(usize)> = Box::new(move |_| {
        // SAFETY: held for the bench's life.
        unsafe {
            let next = zgx_c::zgx_state_f32_get(offset) + STEP;
            zgx_c::zgx_state_f32_set(offset, if next > end { 0. } else { next });
        }
    });
    (chat, step)
}

/// `IDS=named`, read once as the bench starts (`main`): no tree reads the
/// environment, so the cells pay nothing for it but the one read.
static IDS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

fn main() {
    STYLES.store(
        match std::env::var("STYLES").as_deref() {
            Ok("made") => 1,
            Ok("template") => 2,
            _ => 0,
        },
        std::sync::atomic::Ordering::Relaxed,
    );
    IDS.store(
        std::env::var_os("IDS").is_some_and(|v| v == "named"),
        std::sync::atomic::Ordering::Relaxed,
    );
    micro_harness::main(
        "zgx-c",
        Some(&|ui, scene| match scene {
            "state" => state(ui),
            "vscroll-fixed" => fixed_list(ui),
            "vscroll-variable" => measured_list(ui),
            "vscroll-derived" => derived_list(ui),
            other => panic!(
                "SCENE {other}: state, vscroll-fixed, vscroll-variable or vscroll-derived (zgx-c)"
            ),
        }),
    );
}
