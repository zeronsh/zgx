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
            } | if props.iter().any(|p| p.prop >= extra::AREA) {
                flag::AREA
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

/// A text function's: "n is <count>", lent from a buffer it keeps (as the
/// Odin bindings' lend theirs), counting its calls.
struct Worded {
    count: *const c_void,
    calls: usize,
    out: String,
}
unsafe extern "C" fn worded(data: *mut c_void, _: *mut c_void, out: *mut RawProp) {
    // SAFETY: the test's `Worded`, live while it runs.
    let w = unsafe { &mut *data.cast::<Worded>() };
    w.calls += 1;
    // SAFETY: a live state.
    w.out = format!("n is {}", unsafe { zgx_state_int_get(w.count) });
    // SAFETY: zgx's to write.
    unsafe { *out = str_prop(&w.out) };
}

#[test]
fn a_text_part_a_function_gives_follows_what_it_reads_and_goes_with_its_text() {
    let h = Headless::new();
    // SAFETY: the headless interface's runtime.
    let count = unsafe { zgx_state_int_new(h.runtime(), 1) };
    let mut w = Worded {
        count,
        calls: 0,
        out: String::new(),
    };
    let given: StyleFn = worded;
    let fn_part = p(
        extra::TEXT,
        tag::FN,
        0,
        given as *const () as u64,
        &mut w as *mut Worded as u64,
        0,
    );
    let mut t = Tree::default();
    t.node(kind::TEXT, &[str_prop("Now "), fn_part], &[]);
    h.mount(&t);
    assert!(h.has("Now n is 1"));
    assert_eq!(w.calls, 1);
    // SAFETY: live.
    unsafe { zgx_state_int_set(count, 2) };
    assert!(h.has("Now n is 2"));
    assert_eq!(w.calls, 2);
    // A span's part too.
    let mut t = Tree::default();
    let span = t.node(areas::text::kind::SPAN, &[fn_part], &[]);
    t.node(areas::text::kind::RICH, &[], &[span]);
    h.mount(&t);
    assert!(h.has("n is 2"));
    // SAFETY: live.
    unsafe { zgx_state_int_set(count, 3) };
    assert!(h.has("n is 3"));
    // SAFETY: the handle this test made, released once.
    unsafe { zgx_state_int_release(count) };
}

/// A list's rows, each a text function's ("row <index>: <count>"), and
/// the rows whose functions were asked.
struct Asked {
    count: *const c_void,
    asked: Vec<u64>,
    tree: Tree,
    out: String,
}
unsafe extern "C" fn asked_row(data: *mut c_void, _: *mut c_void, index: u64, out: *mut RawTree) {
    // SAFETY: the test's `Asked`, alive while the list is.
    let a = unsafe { &mut *data.cast::<Asked>() };
    let given: StyleFn = asked_text;
    a.tree = Tree::default();
    let part = p(
        extra::TEXT,
        tag::FN,
        0,
        given as *const () as u64,
        data as u64,
        index,
    );
    a.tree.node(kind::TEXT, &[part], &[]);
    // SAFETY: zgx's to write.
    unsafe { *out = a.tree.raw() };
}
unsafe extern "C" fn asked_text(data: *mut c_void, user: *mut c_void, out: *mut RawProp) {
    // SAFETY: the test's `Asked`, alive while the list is.
    let a = unsafe { &mut *data.cast::<Asked>() };
    a.asked.push(user as u64);
    // SAFETY: a live state.
    a.out = format!("row {}: {}", user as u64, unsafe {
        zgx_state_int_get(a.count)
    });
    // SAFETY: zgx's to write.
    unsafe { *out = str_prop(&a.out) };
}

#[test]
fn a_rows_text_function_goes_with_its_row() {
    let h = Headless::new();
    // SAFETY: the headless interface's runtime.
    let (offset, count) = unsafe {
        (
            zgx_state_f32_new(h.runtime(), 0.),
            zgx_state_int_new(h.runtime(), 1),
        )
    };
    let mut a = Box::new(Asked {
        count,
        asked: Vec::new(),
        tree: Tree::default(),
        out: String::new(),
    });
    let row: RowFn = asked_row;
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
                &mut *a as *mut Asked as u64,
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
    assert!(h.has("row 0: 1"));
    // SAFETY: live.
    unsafe { zgx_state_f32_set(offset, 500. * 20.) };
    assert!(h.has("row 500: 1"));
    assert!(!h.has("row 0: 1"));
    a.asked.clear();
    // SAFETY: live.
    unsafe { zgx_state_int_set(count, 2) };
    assert!(h.has("row 500: 2"));
    // Only the rows in view (and those made past its edges) are asked: the
    // rows scrolled away went, and their functions with them.
    assert!(!a.asked.is_empty());
    assert!(a.asked.iter().all(|i| *i >= 490), "{:?}", a.asked);
    drop(h);
    // SAFETY: the handles this test made, each released once.
    unsafe {
        zgx_state_f32_release(offset);
        zgx_state_int_release(count);
    }
}

#[test]
fn a_computed_text_holds_what_its_function_writes_until_released() {
    let h = Headless::new();
    // SAFETY: the headless interface's runtime.
    let count = unsafe { zgx_state_int_new(h.runtime(), 5) };
    let mut w = Worded {
        count,
        calls: 0,
        out: String::new(),
    };
    // SAFETY: the runtime, and a function reading a live `Worded`.
    let text = unsafe {
        zgx_computed_str_new(
            h.runtime(),
            worded,
            &mut w as *mut Worded as *mut c_void,
            std::ptr::null_mut(),
        )
    };
    let mut t = Tree::default();
    t.node(
        kind::TEXT,
        &[
            str_prop("["),
            p(extra::TEXT, tag::STATE_STR, 0, text as u64, 0, 0),
            str_prop("]"),
        ],
        &[],
    );
    h.mount(&t);
    assert!(h.has("[n is 5]"));
    // SAFETY: live.
    unsafe { zgx_state_int_set(count, 6) };
    assert!(h.has("[n is 6]"));
    let mut read = [0u8; 16];
    // SAFETY: live; 16 bytes of room.
    let len = unsafe { zgx_state_str_get(text, read.as_mut_ptr(), read.len()) };
    assert_eq!(&read[..len], b"n is 6");
    // SAFETY: made above, released once.
    unsafe { zgx_computed_release(text) };
    let calls = w.calls;
    // SAFETY: live.
    unsafe { zgx_state_int_set(count, 7) };
    assert!(h.has("[n is 6]"));
    assert_eq!(w.calls, calls);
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
    let mut lib = read("src/lib.rs") + &read("src/compose.rs") + &read("src/post.rs");
    let mut header_text = read("include/zgx.h");
    let mut odin_text = read("../../bindings/odin/zgx/foreign.odin");
    // Each area's own: its module, header and Odin file.
    for area in areas::AREAS {
        lib += &read(&format!("src/{}.rs", area.name));
        // And its submodules' (`src/embed/audio.rs`, `src/platform/fetch.rs`).
        if let Ok(dir) = std::fs::read_dir(dir.join("src").join(area.name)) {
            let mut files: Vec<_> = dir.filter_map(|e| Some(e.ok()?.path())).collect();
            files.sort();
            for file in files {
                lib += &std::fs::read_to_string(&file).expect("an area's submodule");
            }
        }
        header_text += &read(&format!("include/zgx_{}.h", area.name));
        odin_text += &read(&format!("../../bindings/odin/zgx/{}.odin", area.name));
    }
    let mut exported = names(&lib, "extern \"C\" fn ", "(");
    // The states' four each, the macro's.
    exported.extend(names(&lib, ": ", ","));
    exported.extend(names(&lib, ", ", ","));
    exported.extend(names(&lib, ", ", ";"));
    // The peeks', one a line (`i64: zgx_state_int_peek;`).
    exported.extend(names(&lib, ": ", ";"));
    assert!(exported.contains("zgx_state_bool_release") && exported.contains("zgx_view_build"));
    let header = names(&header_text, " *", "(");
    let header = &header | &names(&header_text, " ", "(");
    let odin = names(&odin_text, "\t", " :: proc(");
    assert_eq!(header, exported, "include/zgx.h");
    assert_eq!(odin, exported, "bindings/odin/zgx/foreign.odin");
}

/// The headers compile as C, each area's after zgx.h's own: a name two
/// declare differently fails here, not in a C caller's build. Where no C
/// compiler is on the path (`cc`), nothing to check.
#[test]
fn the_headers_compile_as_c() {
    let header = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("include/zgx.h");
    let checked = std::process::Command::new("cc")
        .args(["-fsyntax-only", "-Wall", "-Werror", "-x", "c"])
        .arg(&header)
        .output();
    let Ok(checked) = checked else {
        return;
    };
    assert!(
        checked.status.success(),
        "include/zgx.h: {}",
        String::from_utf8_lossy(&checked.stderr)
    );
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

/// A kind or a property of an area that has none of that number yet (an
/// older library, a newer binding) is passed over: a column holding its
/// children, the property unread.
#[test]
fn an_area_kind_or_property_unknown_is_passed_over() {
    // Area 1 enabled, as an app using it has (its property unknown).
    zgx_c::containers::zgx_area_containers();
    let h = Headless::new();
    let mut t = Tree::default();
    let inner = t.node(kind::TEXT, &[str_prop("inside")], &[]);
    let unknown = p(areas::first_extra(1) + 0xFF, tag::BOOL, 1, 0, 0, 0);
    let area = t.node(areas::first_kind(12) + 63, &[unknown], &[inner]);
    t.node(kind::COLUMN, &[], &[area]);
    assert_ne!(t.nodes[1].flags & flag::AREA, 0);
    h.mount(&t);
    assert!(h.has("inside"));
}

/// Writes a show's branch: a text, "shown".
unsafe extern "C" fn shown_branch(data: *mut c_void, _: *mut c_void, _: u64, out: *mut RawTree) {
    // SAFETY: the test's scratch, alive while the show is.
    let tree = unsafe { &mut *data.cast::<Tree>() };
    *tree = Tree::default();
    tree.node(kind::TEXT, &[str_prop("shown")], &[]);
    // SAFETY: zgx's to write.
    unsafe { *out = tree.raw() };
}
static SHOW_MOUNTED: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
unsafe extern "C" fn show_mounted(
    _: *mut c_void,
    _: *mut c_void,
    _: *const areas::events::RawEvent,
) -> bool {
    SHOW_MOUNTED.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    false
}

/// A show's own properties are read as it is made, and no area is asked
/// of them again; another area's given it too (a mount handler) is still
/// applied, as any node's.
#[test]
fn a_show_given_another_areas_property_applies_it() {
    use areas::{containers, events};
    zgx_c::containers::zgx_area_containers();
    zgx_c::events::zgx_area_events();
    let h = Headless::new();
    // SAFETY: the headless interface's runtime.
    let on = unsafe { zgx_state_bool_new(h.runtime(), true) };
    let mut scratch = Box::new(Tree::default());
    let (branch, mounted): (RowFn, events::EventFn) = (shown_branch, show_mounted);
    let mut t = Tree::default();
    let props = [
        p(
            containers::extra::SHOW_WHEN,
            tag::STATE_BOOL,
            0,
            on as u64,
            0,
            0,
        ),
        p(
            containers::extra::SHOW_THEN,
            tag::FN,
            0,
            branch as *const () as u64,
            &mut *scratch as *mut Tree as u64,
            0,
        ),
        p(
            events::extra::ON_MOUNT,
            tag::FN,
            0,
            mounted as *const () as u64,
            0,
            0,
        ),
    ];
    let show = t.node(containers::kind::SHOW, &props, &[]);
    t.node(kind::COLUMN, &[], &[show]);
    h.mount(&t);
    assert!(h.has("shown"));
    assert_eq!(
        SHOW_MOUNTED.load(std::sync::atomic::Ordering::Relaxed),
        1,
        "its mount handler ran"
    );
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

/// Messages loaded on an interface end with it: the thread's catalog keeps
/// neither its runtime nor what lives on it (states, owners) once it ends.
#[test]
fn messages_loaded_on_an_interface_end_with_it() {
    let dir = std::env::temp_dir().join(format!("zgx-c-i18n-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("en.json"), r#"{"hello": "Hello"}"#).unwrap();
    let path = dir.to_str().unwrap();
    let h = Headless::new();
    // SAFETY: the headless interface's runtime; the texts live for the call.
    let (loaded, runtime) = unsafe {
        let loaded = zgx_c::text::zgx_i18n_load(
            h.runtime(),
            path.as_ptr(),
            path.len(),
            std::ptr::null(),
            0,
            None,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
        );
        (loaded, (*h.runtime()).downgrade())
    };
    assert!(loaded);
    drop(h);
    std::fs::remove_dir_all(&dir).ok();
    assert!(runtime.upgrade().is_none(), "the catalog kept its runtime");
}

// Composition.
#[path = "abi/compose.rs"]
mod compose;
