//! The C interface as a caller in another language uses it: a tree written
//! into flat arrays, built in one call and mounted headless; states set by
//! handle, handlers and rows as C functions.
use std::ffi::c_void;
use zgx_c::*;

fn p(prop: u16, tag: u8, word: u32, a: u64, b: u64, c: u64) -> RawProp {
    RawProp {
        prop,
        tag,
        slot: 0,
        word,
        a,
        b,
        c,
    }
}
fn str_prop(s: &str) -> RawProp {
    p(
        extra::TEXT,
        tag::STR,
        0,
        s.as_ptr() as u64,
        s.len() as u64,
        0,
    )
}
fn style(name: &str) -> u16 {
    prop_names().position(|n| n == name).expect("a style") as u16
}

/// Nodes written children first, as the bindings write them.
#[derive(Default)]
struct Tree {
    nodes: Vec<RawNode>,
    props: Vec<RawProp>,
    kids: Vec<u32>,
}
impl Tree {
    fn node(&mut self, kind: u16, props: &[RawProp], kids: &[u32]) -> u32 {
        let (at, k) = (self.props.len() as u32, self.kids.len() as u32);
        self.props.extend_from_slice(props);
        self.kids.extend_from_slice(kids);
        self.nodes.push(RawNode {
            kind,
            // As a writer marks it: slotted styles or a variant.
            flags: if props
                .iter()
                .any(|p| p.slot != slot::OWN || p.prop == extra::VARIANT)
            {
                flag::STYLED
            } else {
                0
            } | if props
                .iter()
                .any(|p| (extra::ID..=extra::LABEL).contains(&p.prop))
            {
                flag::NAMED
            } else {
                0
            },
            props: at,
            props_len: props.len() as u32,
            kids: k,
            kids_len: kids.len() as u32,
        });
        self.nodes.len() as u32 - 1
    }
    fn raw(&self) -> RawTree {
        RawTree {
            nodes: self.nodes.as_ptr(),
            nodes_len: self.nodes.len(),
            props: self.props.as_ptr(),
            props_len: self.props.len(),
            kids: self.kids.as_ptr(),
            kids_len: self.kids.len(),
        }
    }
}

struct Headless(*mut zgx_c::Headless);
impl Headless {
    fn new() -> Self {
        Self(zgx_headless_new(400., 300.))
    }
    fn mount(&self, tree: &Tree) {
        // SAFETY: a whole tree, live through the call.
        unsafe { zgx_headless_mount(self.0, zgx_view_build(&tree.raw())) }
    }
    fn has(&self, s: &str) -> bool {
        // SAFETY: live.
        unsafe { zgx_headless_has_text(self.0, s.as_ptr(), s.len()) }
    }
    fn click(&self, s: &str) -> bool {
        // SAFETY: live.
        unsafe { zgx_headless_click_text(self.0, s.as_ptr(), s.len()) }
    }
    fn runtime(&self) -> *const zgx::reactive::Runtime {
        // SAFETY: live.
        unsafe { zgx_headless_runtime(self.0) }
    }
}
impl Drop for Headless {
    fn drop(&mut self) {
        // SAFETY: made by `new`, freed once.
        unsafe { zgx_headless_free(self.0) }
    }
}

extern "C" fn add(data: *mut c_void, user: *mut c_void) {
    // SAFETY: the state's handle, and how much to add.
    unsafe { zgx_state_int_set(user, zgx_state_int_get(user) + data as i64) }
}

#[test]
fn a_click_calls_its_handler_and_a_text_follows_its_state() {
    let h = Headless::new();
    // SAFETY: the headless interface's runtime.
    let count = unsafe { zgx_state_int_new(h.runtime(), 0) };
    let mut t = Tree::default();
    let shown = t.node(
        kind::TEXT,
        &[
            str_prop("Clicked "),
            p(extra::TEXT, tag::STATE_INT, 0, count as u64, 0, 0),
            str_prop(" times"),
        ],
        &[],
    );
    let label = t.node(kind::TEXT, &[str_prop("Add two")], &[]);
    let callback: Callback = add;
    let button = t.node(
        kind::BUTTON,
        &[
            p(
                extra::ON_CLICK,
                tag::FN,
                0,
                callback as *const () as u64,
                2,
                count as u64,
            ),
            p(style("p"), tag::NUM, 0, 8f64.to_bits(), 0, 0),
        ],
        &[label],
    );
    t.node(
        kind::COLUMN,
        &[p(style("gap"), tag::NUM, 0, 4f64.to_bits(), 0, 0)],
        &[shown, button],
    );
    h.mount(&t);
    assert!(h.has("Clicked 0 times"));
    assert!(h.click("Add two"));
    assert!(h.click("Add two"));
    // SAFETY: live.
    assert_eq!(unsafe { zgx_state_int_get(count) }, 4);
    assert!(h.has("Clicked 4 times"));
    // SAFETY: live.
    unsafe { zgx_state_int_set(count, -1) };
    assert!(h.has("Clicked -1 times"));
    // SAFETY: the handle this test made, released once.
    unsafe { zgx_state_int_release(count) };
}

#[test]
fn text_that_is_not_utf8_shows_nothing() {
    let h = Headless::new();
    let bad = [b'a', 0xff, b'b'];
    let mut t = Tree::default();
    let ok = t.node(kind::TEXT, &[str_prop("fine")], &[]);
    let wrong = t.node(
        kind::TEXT,
        &[p(extra::TEXT, tag::STR, 0, bad.as_ptr() as u64, 3, 0)],
        &[],
    );
    t.node(kind::ROW, &[], &[ok, wrong]);
    h.mount(&t);
    assert!(h.has("fine"));
    assert!(!h.has("a\u{fffd}b"));
}

/// Writes row `index`: a text naming it.
unsafe extern "C" fn row(data: *mut c_void, _: *mut c_void, index: u64, out: *mut RawTree) {
    // SAFETY: the test's scratch, alive while the list is.
    let (tree, text) = unsafe { &mut *data.cast::<(Tree, String)>() };
    *tree = Tree::default();
    *text = format!("row {index}");
    let s = p(
        extra::TEXT,
        tag::STR,
        0,
        text.as_ptr() as u64,
        text.len() as u64,
        0,
    );
    tree.node(kind::TEXT, &[s], &[]);
    // SAFETY: zgx's to write.
    unsafe { *out = tree.raw() };
}

#[test]
fn a_list_writes_the_rows_in_view_as_they_scroll_in() {
    let h = Headless::new();
    // SAFETY: the headless interface's runtime.
    let offset = unsafe { zgx_state_f32_new(h.runtime(), 0.) };
    let mut scratch = Box::new((Tree::default(), String::new()));
    let row: RowFn = row;
    let mut t = Tree::default();
    let list = t.node(
        kind::LIST,
        &[
            p(extra::LIST_COUNT, tag::NUM, 0, 10_000f64.to_bits(), 0, 0),
            p(extra::LIST_ROW_HEIGHT, tag::NUM, 0, 20f64.to_bits(), 0, 0),
            p(extra::LIST_OFFSET, tag::STATE_F32, 0, offset as u64, 0, 0),
            p(
                extra::LIST_ROW,
                tag::FN,
                0,
                row as *const () as u64,
                &mut *scratch as *mut _ as u64,
                0,
            ),
            p(style("w_full"), tag::BOOL, 1, 0, 0, 0),
            p(style("h_full"), tag::BOOL, 1, 0, 0, 0),
        ],
        &[],
    );
    t.node(
        kind::COLUMN,
        &[
            p(style("w_full"), tag::BOOL, 1, 0, 0, 0),
            p(style("h_full"), tag::BOOL, 1, 0, 0, 0),
        ],
        &[list],
    );
    h.mount(&t);
    assert!(h.has("row 0"));
    assert!(h.has("row 10"));
    assert!(!h.has("row 500"));
    // SAFETY: live.
    unsafe { zgx_state_f32_set(offset, 500. * 20.) };
    assert!(h.has("row 500"));
    assert!(!h.has("row 0"));
    drop(h);
    drop(scratch);
}

#[test]
fn app_tokens_are_named_once_and_declared() {
    let h = Headless::new();
    let name = "test.card";
    // SAFETY: live for the calls.
    let card = unsafe { zgx_token(name.as_ptr(), name.len()) };
    assert_eq!(card, unsafe { zgx_token(name.as_ptr(), name.len()) });
    let ok = "{surface.raised}";
    let bad = "{}";
    // SAFETY: live.
    unsafe {
        assert!(zgx_theme_declare(h.runtime(), card, ok.as_ptr(), ok.len()));
        assert!(!zgx_theme_declare(
            h.runtime(),
            card,
            bad.as_ptr(),
            bad.len()
        ));
        assert!(!zgx_theme_declare(
            h.runtime(),
            u32::MAX - 1,
            ok.as_ptr(),
            ok.len()
        ));
    }
}

/// The names in `text` that `before` and `after` surround (`fn `, `(`).
fn names(text: &str, before: &str, after: &str) -> std::collections::BTreeSet<String> {
    text.match_indices(before)
        .filter_map(|(at, _)| {
            let rest = &text[at + before.len()..];
            let end = rest.find(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))?;
            (rest[..end].starts_with("zgx_") && rest[end..].starts_with(after))
                .then(|| rest[..end].to_string())
        })
        .collect()
}

/// Every function the library exports is declared in `include/zgx.h` and in
/// the Odin bindings, and they declare no other.
#[test]
fn the_header_and_the_bindings_declare_every_function() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let read = |p: &str| std::fs::read_to_string(dir.join(p)).expect(p);
    let lib = read("src/lib.rs");
    let mut exported = names(&lib, "extern \"C\" fn ", "(");
    // The states' four each, the macro's.
    exported.extend(names(&lib, ": ", ","));
    exported.extend(names(&lib, ", ", ","));
    exported.extend(names(&lib, ", ", ";"));
    assert!(exported.contains("zgx_state_bool_release") && exported.contains("zgx_view_build"));
    let header = names(&read("include/zgx.h"), " *", "(");
    let header = &header | &names(&read("include/zgx.h"), " ", "(");
    let odin = names(
        &read("../../bindings/odin/zgx/foreign.odin"),
        "\t",
        " :: proc(",
    );
    assert_eq!(header, exported, "include/zgx.h");
    assert_eq!(odin, exported, "bindings/odin/zgx/foreign.odin");
}

/// A child must be an earlier node: one later, or the node itself, is left
/// out (a tree that names itself is never made without end).
#[test]
fn a_child_after_its_parent_is_left_out() {
    let h = Headless::new();
    let mut t = Tree::default();
    let early = t.node(kind::TEXT, &[str_prop("early")], &[]);
    // Names itself (1) and a node after it (2).
    let looped = t.node(kind::ROW, &[], &[1, 2, early]);
    t.node(kind::COLUMN, &[], &[looped]);
    h.mount(&t);
    assert!(h.has("early"));
}

fn bounds(h: &Headless, s: &str, up: u32) -> [f32; 4] {
    let mut out = [0f32; 4];
    // SAFETY: live; four floats.
    assert!(unsafe { zgx_headless_bounds(h.0, s.as_ptr(), s.len(), up, out.as_mut_ptr()) });
    out
}
fn num(style_name: &str, v: f64) -> RawProp {
    p(style(style_name), tag::NUM, 0, v.to_bits(), 0, 0)
}

/// A recipe's options style the elements that pick them, by place or by a
/// state; the element's own styles win; hover styles apply under the pointer.
#[test]
fn a_recipe_styles_by_the_options_picked() {
    let h = Headless::new();
    // Base px 4; axis 0: option 0 h 20, option 1 h 40 and px 30 on hover.
    let props = [
        num("px", 4.),
        num("h", 20.),
        num("h", 40.),
        RawProp {
            slot: slot::HOVER,
            ..num("px", 30.)
        },
    ];
    let layer = |axis, option, props, props_len| RawLayer {
        axis,
        option,
        props,
        props_len,
        when: [0; 4],
    };
    let layers = [layer(BASE, 0, 0, 1), layer(0, 0, 1, 1), layer(0, 1, 2, 2)];
    let raw = RawRecipe {
        layers: layers.as_ptr(),
        layers_len: layers.len(),
        props: props.as_ptr(),
        props_len: props.len(),
        options: [2, 0, 0, 0],
    };
    // SAFETY: a whole recipe, read in the call.
    let recipe = unsafe { zgx_recipe_new(&raw) };
    // SAFETY: the headless interface's runtime.
    let size = unsafe { zgx_state_int_new(h.runtime(), 0) };
    let variant = p(extra::VARIANT, 0, 0, recipe as u64, 0, 0);
    let fixed = |option| p(extra::PICK, tag::INDEX, 0, option, 0, 0);
    let mut t = Tree::default();
    let button = |t: &mut Tree, label: &'static str, props: &[RawProp]| {
        let text = t.node(kind::TEXT, &[str_prop(label)], &[]);
        t.node(kind::BUTTON, props, &[text])
    };
    let small = button(&mut t, "small", &[variant, fixed(0)]);
    let large = button(&mut t, "large", &[variant, fixed(1)]);
    let own = button(&mut t, "own", &[variant, fixed(1), num("h", 50.)]);
    let followed = button(
        &mut t,
        "followed",
        &[
            variant,
            p(extra::PICK, tag::STATE_INT, 0, size as u64, 0, 0),
        ],
    );
    t.node(
        kind::COLUMN,
        &[p(style("items"), tag::WORD, 0, 0, 0, 0)],
        &[small, large, own, followed],
    );
    h.mount(&t);
    // SAFETY: the caller's handle, let go: the elements keep the recipe.
    unsafe { zgx_recipe_release(recipe) };
    assert_eq!(bounds(&h, "small", 1)[3], 20.);
    assert_eq!(bounds(&h, "large", 1)[3], 40.);
    assert_eq!(bounds(&h, "own", 1)[3], 50.);
    assert_eq!(bounds(&h, "followed", 1)[3], 20.);
    // SAFETY: live.
    unsafe { zgx_state_int_set(size, 1) };
    assert_eq!(bounds(&h, "followed", 1)[3], 40.);
    let (button, label) = (bounds(&h, "large", 1), bounds(&h, "large", 0));
    assert_eq!(button[2] - label[2], 8.);
    let run = "large";
    // SAFETY: live.
    assert!(unsafe { zgx_headless_hover_text(h.0, run.as_ptr(), run.len()) });
    let (button, label) = (bounds(&h, "large", 1), bounds(&h, "large", 0));
    assert_eq!(button[2] - label[2], 60.);
}

/// A row of `20 + 20 × (index % 2)` points, its words `row {index}`.
extern "C" fn tall_row(_: *mut c_void, user: *mut c_void, index: u64, out: *mut RawTree) {
    // SAFETY: the test's scratch (the second word), live through the list.
    let (tree, text) = unsafe { &mut *(user as *mut (Tree, String)) };
    *tree = Tree::default();
    *text = format!("row {index}");
    let words = tree.node(kind::TEXT, &[str_prop(text)], &[]);
    tree.node(
        kind::ROW,
        &[num("h", 20. + 20. * (index % 2) as f64)],
        &[words],
    );
    // SAFETY: zgx's to write.
    unsafe { *out = tree.raw() };
}

fn list_tree(props: &[RawProp]) -> Tree {
    let mut t = Tree::default();
    let fill = [
        p(style("w_full"), tag::BOOL, 1, 0, 0, 0),
        p(style("h_full"), tag::BOOL, 1, 0, 0, 0),
    ];
    let list = t.node(kind::LIST, &[props, &fill].concat(), &[]);
    t.node(kind::COLUMN, &fill, &[list]);
    t
}

/// Measured rows take their own heights, the estimate only until they
/// mount.
#[test]
fn a_measured_list_rows_take_their_own_heights() {
    let h = Headless::new();
    // SAFETY: the headless interface's runtime.
    let offset = unsafe { zgx_state_f32_new(h.runtime(), 0.) };
    let mut scratch = Box::new((Tree::default(), String::new()));
    let row: RowFn = tall_row;
    let t = list_tree(&[
        p(extra::LIST_COUNT, tag::NUM, 0, 1_000f64.to_bits(), 0, 0),
        num_extra(extra::LIST_ROW_HEIGHT, 30.),
        p(extra::LIST_MEASURED, tag::BOOL, 1, 0, 0, 0),
        p(extra::LIST_OFFSET, tag::STATE_F32, 0, offset as u64, 0, 0),
        p(
            extra::LIST_ROW,
            tag::FN,
            0,
            row as *const () as u64,
            0,
            &mut *scratch as *mut _ as u64,
        ),
    ]);
    h.mount(&t);
    let (first, second, third) = (
        bounds(&h, "row 0", 1),
        bounds(&h, "row 1", 1),
        bounds(&h, "row 2", 1),
    );
    assert_eq!((first[3], second[3], third[3]), (20., 40., 20.));
    assert_eq!(second[1] - first[1], 20.);
    assert_eq!(third[1] - second[1], 40.);
    assert!(!h.has("row 500"));
    drop(h);
    drop(scratch);
}

fn num_extra(prop: u16, v: f64) -> RawProp {
    p(prop, tag::NUM, 0, v.to_bits(), 0, 0)
}

/// A keyed list's items, and what its rows write with.
struct Items {
    keys: Vec<u64>,
    /// Read by `keys_of`, so setting it re-reads the keys.
    version: *const c_void,
    rows: Vec<(Tree, String)>,
}
extern "C" fn keys_of(data: *mut c_void, _: *mut c_void, count: u64, out: *mut u64) {
    // SAFETY: the test's items, live through the list.
    let items = unsafe { &*(data as *const Items) };
    // SAFETY: live; read so the keys follow it.
    unsafe { zgx_state_int_get(items.version) };
    // SAFETY: `count` keys' room.
    let out = unsafe { std::slice::from_raw_parts_mut(out, count as usize) };
    out.copy_from_slice(&items.keys[..count as usize]);
}
extern "C" fn keyed_row(
    data: *mut c_void,
    _: *mut c_void,
    key: u64,
    _: u64,
    index: *const c_void,
    out: *mut RawTree,
) {
    // SAFETY: the test's items, live through the list.
    let items = unsafe { &mut *(data as *mut Items) };
    // Each row its own arrays, as zgx reads them in the call.
    items
        .rows
        .push((Tree::default(), format!("item {key} at ")));
    let (tree, text) = items.rows.last_mut().unwrap();
    tree.node(
        kind::TEXT,
        &[
            str_prop(text),
            p(extra::TEXT, tag::STATE_INT, 0, index as u64, 0, 0),
        ],
        &[],
    );
    // SAFETY: zgx's to write.
    unsafe { *out = tree.raw() };
}

/// A keyed row keeps its view as its item moves, its place a state it
/// shows; only a change of the count or of what the keys read asks for the
/// keys again.
#[test]
fn a_keyed_list_row_follows_its_item() {
    for measured in [false, true] {
        let h = Headless::new();
        // SAFETY: the headless interface's runtime.
        let (offset, count, version) = unsafe {
            (
                zgx_state_f32_new(h.runtime(), 0.),
                zgx_state_int_new(h.runtime(), 3),
                zgx_state_int_new(h.runtime(), 0),
            )
        };
        let mut items = Box::new(Items {
            keys: vec![70, 80, 90, 100],
            version,
            rows: Vec::new(),
        });
        let (keys, row): (KeysFn, KeyedRowFn) = (keys_of, keyed_row);
        let data = &mut *items as *mut Items as u64;
        let t = list_tree(&[
            p(extra::LIST_COUNT, tag::STATE_INT, 0, count as u64, 0, 0),
            num_extra(extra::LIST_ROW_HEIGHT, 20.),
            p(extra::LIST_MEASURED, tag::BOOL, measured as u32, 0, 0, 0),
            p(extra::LIST_OFFSET, tag::STATE_F32, 0, offset as u64, 0, 0),
            p(
                extra::LIST_KEYS,
                tag::FN,
                0,
                keys as *const () as u64,
                data,
                0,
            ),
            p(
                extra::LIST_KEYED_ROW,
                tag::FN,
                0,
                row as *const () as u64,
                data,
                0,
            ),
        ]);
        h.mount(&t);
        assert!(h.has("item 70 at 0") && h.has("item 90 at 2"), "{measured}");
        assert!(!h.has("item 100 at 3"));
        let made = items.rows.len();
        // Moved: 90 first.
        items.keys = vec![90, 70, 80, 100];
        // SAFETY: live.
        unsafe { zgx_state_int_set(version, 1) };
        assert!(h.has("item 90 at 0") && h.has("item 70 at 1") && h.has("item 80 at 2"));
        assert_eq!(items.rows.len(), made, "rows moved, none made ({measured})");
        // SAFETY: live.
        unsafe { zgx_state_int_set(count, 4) };
        assert!(h.has("item 100 at 3"));
        assert_eq!(items.rows.len(), made + 1);
        drop(h);
        drop(items);
    }
}

/// Twice the state its data is, counting its calls in its user word.
extern "C" fn twice(data: *mut c_void, user: *mut c_void) -> i64 {
    // SAFETY: the test's state and counter.
    unsafe {
        *(user as *mut u32) += 1;
        zgx_state_int_get(data) * 2
    }
}

/// A computed value is a state: shown as one, current as soon as what it
/// reads is set, its function called only then; released, it stops.
#[test]
fn a_computed_value_follows_what_it_reads() {
    let h = Headless::new();
    let mut calls = Box::new(0u32);
    let f: ComputeInt = twice;
    // SAFETY: the headless interface's runtime; the counter outlives it.
    let (count, doubled) = unsafe {
        let count = zgx_state_int_new(h.runtime(), 1);
        let calls = &mut *calls as *mut u32 as *mut c_void;
        (
            count,
            zgx_computed_int_new(h.runtime(), f, count as *mut c_void, calls),
        )
    };
    assert_eq!(*calls, 1);
    let mut t = Tree::default();
    t.node(
        kind::TEXT,
        &[
            str_prop("Twice: "),
            p(extra::TEXT, tag::STATE_INT, 0, doubled as u64, 0, 0),
        ],
        &[],
    );
    h.mount(&t);
    assert!(h.has("Twice: 2"));
    // SAFETY: live.
    unsafe {
        zgx_state_int_set(count, 21);
        assert_eq!(zgx_state_int_get(doubled), 42);
    }
    assert!(h.has("Twice: 42"));
    assert_eq!(*calls, 2, "called once a change, not a frame");
    // SAFETY: made by `zgx_computed_int_new`, released once.
    unsafe {
        zgx_computed_release(doubled);
        zgx_state_int_set(count, 5);
    }
    assert_eq!(*calls, 2);
    assert!(h.has("Twice: 42"));
    drop(h);
}

// Composition.

use zgx::compose::View;

fn id_prop(prop: u16, s: &'static str) -> RawProp {
    p(prop, tag::STR, 0, s.as_ptr() as u64, s.len() as u64, 0)
}
impl Headless {
    /// Whether a text shows `s` and is laid out (a hidden one is not).
    fn shows(&self, s: &str) -> bool {
        let mut r = [0f32; 4];
        // SAFETY: live; four floats.
        let found = unsafe { zgx_headless_bounds(self.0, s.as_ptr(), s.len(), 0, r.as_mut_ptr()) };
        found && r[2] > 0. && r[3] > 0.
    }
}
fn owner(h: &Headless, name: &str) -> u64 {
    // SAFETY: the headless interface's runtime; the name live for the call.
    unsafe { zgx_owner_new(h.runtime(), name.as_ptr(), name.len()) }
}
/// A tree of two texts and a button, `#title`, `.note` and `#save`.
fn page(h: &Headless) {
    let mut t = Tree::default();
    let title = t.node(
        kind::TEXT,
        &[str_prop("Title"), id_prop(extra::ID, "title")],
        &[],
    );
    let note = t.node(
        kind::TEXT,
        &[str_prop("A note"), id_prop(extra::CLASS, "note")],
        &[],
    );
    let label = t.node(kind::TEXT, &[str_prop("Save")], &[]);
    let save = t.node(kind::BUTTON, &[id_prop(extra::ID, "save")], &[label]);
    t.node(kind::COLUMN, &[], &[title, note, save]);
    h.mount(&t);
}
/// A text showing the `&'static str` at `data`.
unsafe extern "C" fn build_text(data: *mut c_void, _: *mut c_void) -> *mut View {
    // SAFETY: a `&'static str` the test gave.
    let s: &&'static str = unsafe { &*(data as *const &'static str) };
    let mut t = Tree::default();
    t.node(kind::TEXT, &[str_prop(s)], &[]);
    // SAFETY: a whole tree, live through the call.
    unsafe { zgx_view_build(&t.raw()) }
}
static ADDED: &str = "Added";
static INSTEAD: &str = "Instead";
fn data(s: &'static &'static str) -> *mut c_void {
    s as *const &str as *mut c_void
}
unsafe fn contribute(
    h: &Headless,
    owner: u64,
    target: &str,
    place: u32,
    what: &'static &'static str,
    free: Option<FreeFn>,
    user: *mut c_void,
) -> i32 {
    // SAFETY: the caller's.
    unsafe {
        zgx_contribute(
            h.runtime(),
            owner,
            target.as_ptr(),
            target.len(),
            place,
            0,
            build_text,
            data(what),
            user,
            free,
        )
    }
}
/// Counts its calls in the `usize` at `user`.
unsafe extern "C" fn count_free(_: *mut c_void, user: *mut c_void) {
    // SAFETY: a live `usize` the test gave.
    unsafe { *(user as *mut usize) += 1 }
}
unsafe extern "C" fn shout(
    _: *mut c_void,
    _: *mut c_void,
    text: *const u8,
    len: usize,
    out: *mut TextOut,
) {
    // SAFETY: zgx's: `len` bytes of UTF-8.
    let text = std::str::from_utf8(unsafe { std::slice::from_raw_parts(text, len) }).unwrap();
    let loud = format!("{text}!");
    // SAFETY: the out the filter was given.
    unsafe { zgx_text_out_set(out, loud.as_ptr(), loud.len()) }
}
unsafe extern "C" fn hide(_: *mut c_void, _: *mut c_void, _: bool) -> bool {
    true
}

#[test]
fn an_owner_adds_beside_and_instead_of_a_trees_elements_and_takes_it_back() {
    let h = Headless::new();
    let o = owner(&h, "tools");
    assert_ne!(o, 0);
    page(&h);
    assert!(h.shows("A note"));
    // SAFETY: live; the data static.
    unsafe {
        assert_eq!(
            contribute(&h, o, "#save", 1, &ADDED, None, std::ptr::null_mut()),
            0
        );
        assert_eq!(
            contribute(&h, o, ".note", 2, &INSTEAD, None, std::ptr::null_mut()),
            0
        );
    }
    assert!(h.shows("Added"), "after #save, at once");
    let y = |s: &str| {
        let mut r = [0f32; 4];
        // SAFETY: live; four floats.
        assert!(unsafe { zgx_headless_bounds(h.0, s.as_ptr(), s.len(), 0, r.as_mut_ptr()) });
        r[1]
    };
    assert!(y("Added") > y("Save"), "below the button, in the column");
    assert!(h.shows("Instead"));
    assert!(!h.shows("A note"), "replaced");
    assert!(h.has("Save") && h.has("Title"));
    // SAFETY: live.
    assert_eq!(unsafe { zgx_retract(h.runtime(), o) }, 0);
    assert!(!h.has("Added") && !h.has("Instead"));
    assert!(h.shows("A note"), "back");
}

#[test]
fn an_owner_made_after_the_tree_mounted_adds_at_once_and_takes_back() {
    let h = Headless::new();
    page(&h);
    assert!(h.shows("Save"));
    let o = owner(&h, "late");
    // SAFETY: live; the data static.
    unsafe {
        assert_eq!(
            contribute(&h, o, "#save", 1, &ADDED, None, std::ptr::null_mut()),
            0
        );
        assert_eq!(
            contribute(&h, o, ".note", 2, &INSTEAD, None, std::ptr::null_mut()),
            0
        );
    }
    assert!(h.shows("Added") && h.shows("Instead"), "no remount");
    assert!(!h.shows("A note"));
    // SAFETY: live.
    assert_eq!(unsafe { zgx_retract(h.runtime(), o) }, 0);
    assert!(!h.has("Added") && !h.has("Instead"));
    assert!(h.shows("A note"));
}

#[test]
fn a_tree_mounted_after_the_owner_added_shows_its_additions() {
    let h = Headless::new();
    let o = owner(&h, "early");
    // SAFETY: live; the data static.
    unsafe {
        assert_eq!(
            contribute(&h, o, "#title", 0, &ADDED, None, std::ptr::null_mut()),
            0
        );
    }
    page(&h);
    assert!(h.has("Added") && h.has("Title"));
}

#[test]
fn filters_change_a_trees_text_and_hide_its_elements() {
    let h = Headless::new();
    let o = owner(&h, "filters");
    page(&h);
    let (target, text, hidden) = ("#title", "text", "hidden");
    // SAFETY: live; the strings live for the calls.
    unsafe {
        let r = zgx_filter_text(
            h.runtime(),
            o,
            target.as_ptr(),
            target.len(),
            text.as_ptr(),
            text.len(),
            0,
            shout,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            None,
        );
        assert_eq!(r, 0);
        let note = ".note";
        let r = zgx_filter_bool(
            h.runtime(),
            o,
            note.as_ptr(),
            note.len(),
            hidden.as_ptr(),
            hidden.len(),
            0,
            hide,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            None,
        );
        assert_eq!(r, 0);
    }
    assert!(h.has("Title!"));
    assert!(!h.has("Title"));
    assert!(!h.shows("A note"), "hidden");
    // SAFETY: live.
    assert_eq!(unsafe { zgx_retract(h.runtime(), o) }, 0);
    assert!(h.shows("Title") && h.shows("A note"));
}

#[test]
fn a_taken_back_owner_is_stale_and_bad_targets_and_props_are_refused() {
    let h = Headless::new();
    let o = owner(&h, "once");
    let mut freed = 0usize;
    let user = &mut freed as *mut usize as *mut c_void;
    // SAFETY: live; `freed` outlives the runtime's hold on it (refusals
    // free at once).
    unsafe {
        assert_eq!(
            contribute(&h, o, "", 0, &ADDED, Some(count_free), user),
            COMPOSE_BAD_TARGET
        );
        let (target, prop) = ("#title", "colour");
        let r = zgx_filter_text(
            h.runtime(),
            o,
            target.as_ptr(),
            target.len(),
            prop.as_ptr(),
            prop.len(),
            0,
            shout,
            std::ptr::null_mut(),
            user,
            Some(count_free),
        );
        assert_eq!(r, COMPOSE_BAD_PROP);
        assert_eq!(zgx_retract(h.runtime(), o), COMPOSE_OK);
        assert_eq!(zgx_retract(h.runtime(), o), COMPOSE_STALE_OWNER);
        assert_eq!(
            contribute(&h, o, "#title", 0, &ADDED, Some(count_free), user),
            COMPOSE_STALE_OWNER
        );
        assert_eq!(zgx_retract(h.runtime(), 0xdead_beef), COMPOSE_STALE_OWNER);
        let bad = [0xffu8, 0xfe];
        assert_eq!(zgx_owner_new(h.runtime(), bad.as_ptr(), bad.len()), 0);
    }
    assert_eq!(freed, 3, "each refused call's data let go of at once");
}

#[test]
fn what_an_owner_holds_is_let_go_of_once_on_retract_or_as_the_runtime_ends() {
    let mut freed = 0usize;
    let user = &mut freed as *mut usize as *mut c_void;
    {
        let h = Headless::new();
        let o = owner(&h, "kept");
        page(&h);
        // SAFETY: live; `freed` outlives the headless interface.
        unsafe {
            assert_eq!(
                contribute(&h, o, "#save", 1, &ADDED, Some(count_free), user),
                0
            );
            assert_eq!(
                contribute(&h, o, "#title", 0, &ADDED, Some(count_free), user),
                0
            );
        }
        assert!(h.has("Added"));
        // SAFETY: live.
        assert_eq!(unsafe { zgx_retract(h.runtime(), o) }, 0);
        // SAFETY: as `freed` is only written by zgx's calls.
        assert_eq!(unsafe { *(user as *mut usize) }, 2, "on retract");
        assert_eq!(unsafe { zgx_retract(h.runtime(), o) }, COMPOSE_STALE_OWNER);
        assert_eq!(unsafe { *(user as *mut usize) }, 2, "not again");

        let o = owner(&h, "left");
        // SAFETY: live.
        unsafe {
            assert_eq!(
                contribute(&h, o, "#save", 1, &ADDED, Some(count_free), user),
                0
            );
        }
        assert_eq!(unsafe { *(user as *mut usize) }, 2);
    }
    assert_eq!(
        freed, 3,
        "the last as the headless interface (its runtime) ended"
    );
}

/// Writes row `index`: a text naming it, its id `row-<index>`.
unsafe extern "C" fn named_row(data: *mut c_void, _: *mut c_void, index: u64, out: *mut RawTree) {
    // SAFETY: the test's scratch, alive while the list is.
    let (tree, text) = unsafe { &mut *data.cast::<(Tree, String)>() };
    *tree = Tree::default();
    *text = format!("row {index}row-{index}");
    let (label, id) = text.split_at(text.find("row-").unwrap());
    let s = |prop: u16, s: &str| p(prop, tag::STR, 0, s.as_ptr() as u64, s.len() as u64, 0);
    tree.node(kind::TEXT, &[s(extra::TEXT, label), s(extra::ID, id)], &[]);
    // SAFETY: zgx's to write.
    unsafe { *out = tree.raw() };
}

#[test]
fn an_owner_made_after_a_list_mounted_adds_in_its_rows() {
    let h = Headless::new();
    // SAFETY: the headless interface's runtime.
    let offset = unsafe { zgx_state_f32_new(h.runtime(), 0.) };
    let mut scratch = Box::new((Tree::default(), String::new()));
    let row: RowFn = named_row;
    let mut t = Tree::default();
    let list = t.node(
        kind::LIST,
        &[
            p(extra::LIST_COUNT, tag::NUM, 0, 100f64.to_bits(), 0, 0),
            p(extra::LIST_ROW_HEIGHT, tag::NUM, 0, 20f64.to_bits(), 0, 0),
            p(extra::LIST_OFFSET, tag::STATE_F32, 0, offset as u64, 0, 0),
            p(
                extra::LIST_ROW,
                tag::FN,
                0,
                row as *const () as u64,
                &mut *scratch as *mut _ as u64,
                0,
            ),
            p(style("w_full"), tag::BOOL, 1, 0, 0, 0),
            p(style("h_full"), tag::BOOL, 1, 0, 0, 0),
            // Named, so the tree is kept for an owner made later.
            id_prop(extra::ID, "rows"),
        ],
        &[],
    );
    t.node(
        kind::COLUMN,
        &[
            p(style("w_full"), tag::BOOL, 1, 0, 0, 0),
            p(style("h_full"), tag::BOOL, 1, 0, 0, 0),
        ],
        &[list],
    );
    h.mount(&t);
    assert!(h.has("row 2"));
    let o = owner(&h, "rows");
    // SAFETY: live; the data static.
    unsafe {
        assert_eq!(
            contribute(&h, o, "#row-2", 1, &ADDED, None, std::ptr::null_mut()),
            0
        );
    }
    assert!(h.shows("Added"), "in the row, no remount");
    assert!(h.has("row 2"));
    // SAFETY: live.
    assert_eq!(unsafe { zgx_retract(h.runtime(), o) }, 0);
    assert!(!h.has("Added") && h.has("row 2"));
}

/// A click making the runtime's first owner, adding after `#save`.
extern "C" fn plug_in(_: *mut c_void, user: *mut c_void) {
    let runtime = user as *const zgx::reactive::Runtime;
    let (name, target) = ("clicked", "#save");
    // SAFETY: the headless interface's runtime; the strings live.
    unsafe {
        let o = zgx_owner_new(runtime, name.as_ptr(), name.len());
        let r = zgx_contribute(
            runtime,
            o,
            target.as_ptr(),
            target.len(),
            1,
            0,
            build_text,
            data(&ADDED),
            std::ptr::null_mut(),
            None,
        );
        assert_eq!(r, COMPOSE_OK);
    }
}

#[test]
fn an_owner_made_in_a_click_adds_at_once() {
    let h = Headless::new();
    let callback: Callback = plug_in;
    let mut t = Tree::default();
    let label = t.node(kind::TEXT, &[str_prop("Plug in")], &[]);
    let plug = t.node(
        kind::BUTTON,
        &[p(
            extra::ON_CLICK,
            tag::FN,
            0,
            callback as *const () as u64,
            0,
            h.runtime() as u64,
        )],
        &[label],
    );
    let saved = t.node(kind::TEXT, &[str_prop("Save")], &[]);
    let save = t.node(kind::BUTTON, &[id_prop(extra::ID, "save")], &[saved]);
    t.node(kind::COLUMN, &[], &[plug, save]);
    h.mount(&t);
    assert!(!h.has("Added"));
    assert!(h.click("Plug in"));
    assert!(h.shows("Added") && h.shows("Save"));
    assert!(h.click("Plug in"), "the tree built again works");
}
