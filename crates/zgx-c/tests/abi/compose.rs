//! Owners adding at C trees.
use super::*;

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

static FIRST: &str = "First";
static LAST: &str = "Last";

#[test]
fn an_owner_adds_a_trees_first_and_last_child_and_removes_an_element() {
    let h = Headless::new();
    let o = owner(&h, "inside");
    page(&h);
    // SAFETY: live; the data static.
    unsafe {
        assert_eq!(
            contribute(&h, o, "#save", 3, &FIRST, None, std::ptr::null_mut()),
            0
        );
        assert_eq!(
            contribute(&h, o, "#save", 4, &LAST, None, std::ptr::null_mut()),
            0
        );
        assert_eq!(
            contribute(&h, o, ".note", 5, &INSTEAD, None, std::ptr::null_mut()),
            0
        );
    }
    let x = |s: &str| {
        let mut r = [0f32; 4];
        // SAFETY: live; four floats.
        assert!(unsafe { zgx_headless_bounds(h.0, s.as_ptr(), s.len(), 0, r.as_mut_ptr()) });
        r[0]
    };
    assert!(h.shows("First") && h.shows("Last"));
    assert!(
        x("First") < x("Save") && x("Save") < x("Last"),
        "inside the button"
    );
    assert!(!h.shows("A note"), "removed");
    assert!(!h.has("Instead"), "a removal builds nothing");
    // SAFETY: live.
    assert_eq!(unsafe { zgx_retract(h.runtime(), o) }, 0);
    assert!(!h.has("First") && !h.has("Last"));
    assert!(h.shows("A note") && h.shows("Save"));
}

/// A text `#lent` reading "Lent", named.
unsafe extern "C" fn build_named(_: *mut c_void, _: *mut c_void) -> *mut View {
    let mut t = Tree::default();
    t.node(
        kind::TEXT,
        &[str_prop("Lent"), id_prop(extra::ID, "lent")],
        &[],
    );
    // SAFETY: a whole tree, live through the call.
    unsafe { zgx_view_build(&t.raw()) }
}

#[test]
fn an_owners_tree_is_a_target_for_others_and_never_its_own() {
    let h = Headless::new();
    page(&h);
    let (lender, other) = (owner(&h, "lender"), owner(&h, "other"));
    let target = "#lent";
    // SAFETY: live; the data static.
    unsafe {
        let r = zgx_contribute(
            h.runtime(),
            lender,
            "#title".as_ptr(),
            "#title".len(),
            1,
            0,
            build_named,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            None,
        );
        assert_eq!(r, 0);
        assert_eq!(
            contribute(&h, lender, target, 1, &INSTEAD, None, std::ptr::null_mut()),
            0
        );
        assert_eq!(
            contribute(&h, other, target, 1, &ADDED, None, std::ptr::null_mut()),
            0
        );
    }
    assert!(h.shows("Lent"));
    assert!(h.shows("Added"), "another owner's at the lender's element");
    assert!(!h.has("Instead"), "never the lender's own");
    // SAFETY: live.
    assert_eq!(unsafe { zgx_retract(h.runtime(), lender) }, 0);
    assert!(!h.has("Lent") && !h.has("Added"), "gone with its target");
}

/// A column of the `&'static str` at `data` above the element it wraps
/// (`kind::ORIGINAL`).
unsafe extern "C" fn build_card(data: *mut c_void, _: *mut c_void) -> *mut View {
    // SAFETY: a `&'static str` the test gave.
    let s: &&'static str = unsafe { &*(data as *const &'static str) };
    let mut t = Tree::default();
    let title = t.node(kind::TEXT, &[str_prop(s)], &[]);
    let original = t.node(kind::ORIGINAL, &[], &[]);
    t.node(kind::COLUMN, &[], &[title, original]);
    // SAFETY: a whole tree, live through the call.
    unsafe { zgx_view_build(&t.raw()) }
}
unsafe extern "C" fn build_nothing(_: *mut c_void, _: *mut c_void) -> *mut View {
    std::ptr::null_mut()
}
static CARD: &str = "Card";
static OUTER: &str = "Outer";
const WRAP: u32 = 6;

#[test]
fn owners_wrap_a_trees_element_and_stack_by_priority() {
    let h = Headless::new();
    page(&h);
    let (card, outer, none) = (owner(&h, "card"), owner(&h, "outer"), owner(&h, "none"));
    let mut freed = 0usize;
    let wrap =
        |o: u64, priority: i32, build: BuildFn, what: &'static &'static str, freed: &mut usize| {
            // SAFETY: live; the data static, the count live through the test.
            unsafe {
                zgx_contribute(
                    h.runtime(),
                    o,
                    "#title".as_ptr(),
                    "#title".len(),
                    WRAP,
                    priority,
                    build,
                    data(what),
                    freed as *mut usize as *mut c_void,
                    Some(count_free),
                )
            }
        };
    // The outer first: order is by priority, not as added.
    assert_eq!(wrap(outer, 1, build_card, &OUTER, &mut freed), 0);
    assert_eq!(wrap(card, 0, build_card, &CARD, &mut freed), 0);
    assert_eq!(wrap(none, 2, build_nothing, &CARD, &mut freed), 0);
    let y = |s: &str| {
        let mut r = [0f32; 4];
        // SAFETY: live; four floats.
        assert!(unsafe { zgx_headless_bounds(h.0, s.as_ptr(), s.len(), 0, r.as_mut_ptr()) });
        r[1]
    };
    assert!(h.shows("Title") && h.shows("Card") && h.shows("Outer"));
    assert!(
        y("Outer") < y("Card") && y("Card") < y("Title") && y("Title") < y("A note"),
        "the lowest priority innermost, the element in place"
    );
    // SAFETY: live.
    assert_eq!(unsafe { zgx_retract(h.runtime(), card) }, 0);
    assert!(!h.has("Card") && h.shows("Outer") && h.shows("Title"));
    assert!(y("Outer") < y("Title"));
    // SAFETY: live.
    unsafe {
        assert_eq!(zgx_retract(h.runtime(), outer), 0);
        assert_eq!(zgx_retract(h.runtime(), none), 0);
    }
    assert!(!h.has("Outer") && h.shows("Title"), "unwrapped, as it was");
    assert_eq!(freed, 3, "each wrap's data let go of once");
}

unsafe extern "C" fn wider(_: *mut c_void, _: *mut c_void, w: f64) -> f64 {
    // Given the element's own (NaN where it sets none).
    if w.is_nan() { 0. } else { w * 2. }
}
unsafe extern "C" fn allowed(data: *mut c_void, _: *mut c_void) -> bool {
    // SAFETY: the test's flag, live through the test.
    unsafe { &*(data as *const std::cell::Cell<bool>) }.get()
}

#[test]
fn filters_set_a_trees_style_and_stop_or_pass_its_click() {
    let h = Headless::new();
    // SAFETY: the headless interface's runtime.
    let count = unsafe { zgx_state_int_new(h.runtime(), 0) };
    let mut t = Tree::default();
    let label = t.node(kind::TEXT, &[str_prop("Go")], &[]);
    let callback: Callback = add;
    t.node(
        kind::BUTTON,
        &[
            id_prop(extra::ID, "go"),
            p(
                extra::ON_CLICK,
                tag::FN,
                0,
                callback as *const () as u64,
                1,
                count as u64,
            ),
            p(style("w"), tag::NUM, 0, 60f64.to_bits(), 0, 0),
        ],
        &[label],
    );
    h.mount(&t);
    let o = owner(&h, "gatekeeper");
    let pass = std::cell::Cell::new(false);
    let (target, w, on_click) = ("#go", "w", "on_click");
    // SAFETY: live; the strings live for the calls, `pass` through the test.
    unsafe {
        let r = zgx_filter_number(
            h.runtime(),
            o,
            target.as_ptr(),
            target.len(),
            w.as_ptr(),
            w.len(),
            0,
            wider,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            None,
        );
        assert_eq!(r, COMPOSE_OK);
        let r = zgx_filter_handler(
            h.runtime(),
            o,
            target.as_ptr(),
            target.len(),
            on_click.as_ptr(),
            on_click.len(),
            0,
            allowed,
            &pass as *const std::cell::Cell<bool> as *mut c_void,
            std::ptr::null_mut(),
            None,
        );
        assert_eq!(r, COMPOSE_OK);
        // A handler filter takes handlers alone, a number filter numbers.
        let r = zgx_filter_handler(
            h.runtime(),
            o,
            target.as_ptr(),
            target.len(),
            w.as_ptr(),
            w.len(),
            0,
            allowed,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            None,
        );
        assert_eq!(r, COMPOSE_BAD_PROP);
    }
    let width = || {
        let mut r = [0f32; 4];
        // SAFETY: live; four floats.
        assert!(unsafe { zgx_headless_bounds(h.0, "Go".as_ptr(), 2, 1, r.as_mut_ptr()) });
        r[2]
    };
    assert_eq!(width(), 120.);
    assert!(h.click("Go"));
    // SAFETY: live.
    assert_eq!(unsafe { zgx_state_int_get(count) }, 0, "stopped");
    pass.set(true);
    assert!(h.click("Go"));
    // SAFETY: live.
    assert_eq!(unsafe { zgx_state_int_get(count) }, 1, "passed");
    // SAFETY: live.
    assert_eq!(unsafe { zgx_retract(h.runtime(), o) }, COMPOSE_OK);
    assert_eq!(width(), 60.);
    // SAFETY: the handle this test made, released once.
    unsafe { zgx_state_int_release(count) };
}

/// The keys given back in reverse, with one not among them (left out).
unsafe extern "C" fn reverse(
    data: *mut c_void,
    _: *mut c_void,
    text: *const u8,
    len: usize,
    out: *mut TextOut,
) {
    // SAFETY: zgx's: `len` bytes of UTF-8; the test's log, live through it.
    let (text, seen) = unsafe {
        (
            std::str::from_utf8(std::slice::from_raw_parts(text, len)).unwrap(),
            &*(data as *const std::cell::RefCell<Vec<String>>),
        )
    };
    seen.borrow_mut().push(text.to_owned());
    let back: Vec<&str> = text.split(' ').rev().chain(["nowhere"]).collect();
    let back = back.join(" ");
    // SAFETY: the out the filter was given.
    unsafe { zgx_text_out_set(out, back.as_ptr(), back.len()) }
}

#[test]
fn a_text_filter_orders_a_trees_children_by_their_keys() {
    let h = Headless::new();
    let mut t = Tree::default();
    let a = t.node(
        kind::TEXT,
        &[str_prop("Alpha"), id_prop(extra::ID, "a")],
        &[],
    );
    let b = t.node(kind::TEXT, &[str_prop("Beta")], &[]);
    let c = t.node(
        kind::TEXT,
        &[str_prop("Gamma"), id_prop(extra::ID, "c")],
        &[],
    );
    t.node(kind::COLUMN, &[id_prop(extra::ID, "list")], &[a, b, c]);
    h.mount(&t);
    let o = owner(&h, "sorter");
    let seen = std::cell::RefCell::new(Vec::<String>::new());
    let (target, order) = ("#list", "order");
    // SAFETY: live; the strings live for the call, `seen` through the test.
    let r = unsafe {
        zgx_filter_text(
            h.runtime(),
            o,
            target.as_ptr(),
            target.len(),
            order.as_ptr(),
            order.len(),
            0,
            reverse,
            &seen as *const _ as *mut c_void,
            std::ptr::null_mut(),
            None,
        )
    };
    assert_eq!(r, COMPOSE_OK);
    let y = |s: &str| {
        let mut r = [0f32; 4];
        // SAFETY: live; four floats.
        assert!(unsafe { zgx_headless_bounds(h.0, s.as_ptr(), s.len(), 0, r.as_mut_ptr()) });
        r[1]
    };
    assert!(h.shows("Alpha"));
    assert_eq!(
        *seen.borrow(),
        ["a 2 c"],
        "each child's id, or its place from 1"
    );
    assert!(y("Gamma") < y("Beta") && y("Beta") < y("Alpha"), "reversed");
    // SAFETY: live.
    assert_eq!(unsafe { zgx_retract(h.runtime(), o) }, COMPOSE_OK);
    assert!(h.shows("Alpha"));
    assert!(
        y("Alpha") < y("Beta") && y("Beta") < y("Gamma"),
        "as it was"
    );
}
