//! A list's rows built without nodes: while a row's function runs, the
//! plainest elements it makes (a row, column, div, button or text with
//! literal styles, interaction styles and an `on_click`) are written into
//! one arena for the row, each a light handle, and the row's view is built
//! from it root first, as `lower` builds a node's (`lower::direct_into`).
//! No `Rc<Node>`, userdata or lowering pass is made for them, nor dropped:
//! most of what a script's row cost beyond the views it makes.
//!
//! What isn't plain is a node as before. A node among an arena element's
//! children is lowered in its place (`EMBED`); a handle given where a node
//! is taken (`ui.show`'s branches, a tooltip, a node's children) becomes a
//! node of its own kind (`Kind::Direct`), built from the arena when it
//! lowers. A handle kept past its row's build is told apart by the row's
//! serial and refused as an error, never read as another row's element.
use std::cell::{Cell, RefCell};
use std::rc::Rc;

use crate::node::{Handler, Kind, Lit, Node, Prop, Pseudo, Styles, Text};

/// An arena element's kind.
pub(crate) const COLUMN: u8 = 0;
pub(crate) const ROW: u8 = 1;
pub(crate) const DIV: u8 = 2;
pub(crate) const BUTTON: u8 = 3;
pub(crate) const TEXT: u8 = 4;
pub(crate) const SVG: u8 = 5;
pub(crate) const SHOW: u8 = 6;
pub(crate) const SWITCH: u8 = 7;

/// A child that is a node (`Arena::embeds`), not an arena element.
pub(crate) const EMBED: u32 = 1 << 31;
/// No `on_click` (`Made::click`).
pub(crate) const NONE: u32 = u32::MAX;

/// An element as its row's arena holds it: ranges into the arena's lists.
#[derive(Clone, Copy)]
pub(crate) struct Made {
    pub kind: u8,
    pub props: u32,
    pub props_len: u32,
    pub pseudo: u32,
    pub pseudo_len: u32,
    pub kids: u32,
    pub kids_len: u32,
    /// Its `on_click` in `clicks`, or `NONE`.
    pub click: u32,
    /// A text's content in `texts`, an icon's in `svgs`, a show's in
    /// `shows`, a switch's in `switches`.
    pub text: u32,
}

/// What a row's function made, in order: each element after its children.
#[derive(Default)]
pub(crate) struct Arena {
    serial: u32,
    pub nodes: Vec<Made>,
    pub props: Vec<(Prop, Lit)>,
    pub pseudo: Vec<(Pseudo, Styles)>,
    pub clicks: Vec<Handler>,
    pub texts: Vec<Text>,
    /// An icon's label and source (`Kind::Svg`'s).
    pub svgs: Vec<(String, crate::node::Source)>,
    /// A show's condition and branches (`NONE`: no alternative).
    pub shows: Vec<(crate::node::Source, u32, u32)>,
    /// A switch's value, its cases in `cases` (start, count) and default.
    pub switches: Vec<(crate::node::Source, u32, u32, u32)>,
    pub cases: Vec<(crate::Value, u32)>,
    /// Whether `svgs`, `shows`, `switches` or `cases` hold anything: most
    /// rows have none to clear.
    pub branched: bool,
    pub kids: Vec<u32>,
    pub embeds: Vec<Rc<Node>>,
    /// A node's property list, lent to each element as `fill_from` reads
    /// its table and given back emptied (its room kept).
    pub lent: Vec<(Prop, crate::node::Source)>,
    /// The script its elements are of: the owner of a node made of one.
    pub owner: std::rc::Weak<crate::Vm>,
    /// Elements of the row made as nodes, not plain enough for it.
    pub fell_back: u32,
}
impl Arena {
    fn clear(&mut self) {
        self.nodes.clear();
        self.props.clear();
        self.pseudo.clear();
        self.clicks.clear();
        self.texts.clear();
        if std::mem::take(&mut self.branched) {
            self.svgs.clear();
            self.shows.clear();
            self.switches.clear();
            self.cases.clear();
        }
        self.kids.clear();
        self.embeds.clear();
        self.owner = std::rc::Weak::new();
        self.fell_back = 0;
    }
}

pub(crate) type Shared = Rc<RefCell<Arena>>;

thread_local! {
    /// The arena of the row being built, if any.
    static CURRENT: RefCell<Option<Shared>> = const { RefCell::new(None) };
    /// An arena no node holds, kept for the next row.
    static SPARE: RefCell<Option<Shared>> = const { RefCell::new(None) };
    static SERIAL: Cell<u32> = const { Cell::new(0) };
    /// Whether rows build this way (tests build them both ways).
    static ON: Cell<bool> = const { Cell::new(true) };
    /// Whether `CURRENT` holds an arena: one read for an element made
    /// outside any row's build.
    static ACTIVE: Cell<bool> = const { Cell::new(false) };
}

/// Whether a row is being built into an arena.
#[inline(always)]
pub(crate) fn active() -> bool {
    ACTIVE.with(Cell::get)
}

/// Whether list rows on this thread build through an arena (`true`
/// unless a test turned it off).
#[doc(hidden)]
pub fn set_enabled(on: bool) {
    ON.with(|o| o.set(on));
}

/// A handle's top byte: no address a pointer holds in user space has it.
const MARK: u64 = 0xD1 << 56;
const INDEX_BITS: u32 = 24;
const INDEX_MASK: u64 = (1 << INDEX_BITS) - 1;

fn handle(serial: u32, at: u32) -> mlua::LightUserData {
    let bits = MARK | (u64::from(serial) << INDEX_BITS) | u64::from(at);
    mlua::LightUserData(bits as usize as *mut std::ffi::c_void)
}

/// The arena element a light userdata is, checked against the arena: an
/// error if it is one of an earlier row's; `None` if it isn't a handle.
pub(crate) fn index_of(p: &mlua::LightUserData, arena: &Arena) -> Option<mlua::Result<u32>> {
    let bits = p.0 as usize as u64;
    if bits & (0xFF << 56) != MARK {
        return None;
    }
    let serial = ((bits >> INDEX_BITS) & u64::from(u32::MAX)) as u32;
    let at = (bits & INDEX_MASK) as u32;
    Some(
        if serial == arena.serial && (at as usize) < arena.nodes.len() {
            Ok(at)
        } else {
            Err(stale())
        },
    )
}

#[cold]
fn stale() -> mlua::Error {
    mlua::Error::runtime(
        "an element made while an earlier row of a ui.list was built is used after it: \
         make it where it is shown",
    )
}

/// Whether `p` is a handle (of any row).
pub(crate) fn is_handle(p: &mlua::LightUserData) -> bool {
    (p.0 as usize as u64) & (0xFF << 56) == MARK
}

/// The row being built's arena, if rows build this way and one is.
#[inline]
pub(crate) fn current() -> Option<Shared> {
    CURRENT.with(|c| c.borrow().clone())
}

/// A row's build begins: its elements go to a new arena until
/// [`Building::end`] (or the guard drops, should the build unwind). `None`
/// where rows don't build this way (a 32-bit target, whose pointers can't
/// hold a handle, or a test's choice).
pub(crate) fn begin() -> Option<Building> {
    if cfg!(not(target_pointer_width = "64")) || !ON.with(Cell::get) {
        return None;
    }
    let arena = SPARE.with(|s| s.borrow_mut().take()).unwrap_or_default();
    let serial = SERIAL.with(|s| {
        let next = s.get().wrapping_add(1);
        s.set(next);
        next
    });
    arena.borrow_mut().serial = serial;
    ACTIVE.with(|a| a.set(true));
    Some(Building {
        previous: Some(CURRENT.with(|c| c.replace(Some(arena)))),
    })
}

/// Whether a list's rows build into an arena: until one has, a row most
/// of whose elements were not plain enough for it counts, and after
/// `MISSES` such rows the list's rows are nodes (a list's rows share a
/// shape, and an element that falls back costs more than one made as a
/// node).
#[derive(Default)]
pub(crate) struct Rows(Cell<u8>);
const MISSES: u8 = 4;
const BUILDS: u8 = u8::MAX;
impl Rows {
    #[inline]
    pub(crate) fn tries(&self) -> bool {
        self.0.get() < MISSES || self.0.get() == BUILDS
    }
    /// A row was built: mostly into the arena (`direct`), or mostly as
    /// nodes.
    #[inline]
    pub(crate) fn built(&self, direct: bool) {
        match direct {
            true => self.0.set(BUILDS),
            false if self.0.get() < MISSES => self.0.set(self.0.get() + 1),
            false => {}
        }
    }
}

/// A row being built into an arena: the arena current before it, put back
/// as it ends.
pub(crate) struct Building {
    previous: Option<Option<Shared>>,
}
impl Building {
    /// The row's arena, the one before it current again.
    pub(crate) fn end(mut self) -> Shared {
        let previous = self.previous.take().expect("ends once");
        ACTIVE.with(|a| a.set(previous.is_some()));
        CURRENT
            .with(|c| c.replace(previous))
            .expect("the row's arena, from `begin`")
    }
}
impl Drop for Building {
    fn drop(&mut self) {
        if let Some(previous) = self.previous.take() {
            ACTIVE.with(|a| a.set(previous.is_some()));
            CURRENT.with(|c| *c.borrow_mut() = previous);
        }
    }
}

/// The row's arena, kept for the next row if nothing holds it (a node made
/// of one of its elements does).
pub(crate) fn recycle(arena: Shared) {
    if Rc::strong_count(&arena) == 1 {
        arena.borrow_mut().clear();
        SPARE.with(|s| *s.borrow_mut() = Some(arena));
    }
}

/// The handle of the element just pushed, or `None` if the arena is full.
pub(crate) fn pushed(arena: &Arena) -> Option<mlua::LightUserData> {
    let at = arena.nodes.len() as u64 - 1;
    (at <= INDEX_MASK).then(|| handle(arena.serial, at as u32))
}

/// A handle given where a node is taken: a node of the element, built from
/// its arena as it lowers.
pub(crate) fn node_of(p: &mlua::LightUserData) -> Option<mlua::Result<Node>> {
    let arena = current();
    let Some(arena) = arena else {
        return is_handle(p).then(|| Err(stale()));
    };
    let (at, owner) = {
        let held = arena.borrow();
        match index_of(p, &held)? {
            Ok(at) => (at, held.owner.clone()),
            Err(e) => return Some(Err(e)),
        }
    };
    Some(Ok(Node::new(owner, Kind::Direct(arena, at))))
}

/// The element kind selectors match of element `at` (`Node::tag`).
pub(crate) fn tag(arena: &Arena, at: u32) -> &'static str {
    match arena.nodes.get(at as usize).map(|made| made.kind) {
        Some(COLUMN) => "column",
        Some(ROW) => "row",
        Some(BUTTON) => "button",
        Some(TEXT) => "text",
        Some(SVG) => "svg",
        Some(SHOW) => "show",
        Some(SWITCH) => "switch",
        _ => "div",
    }
}

/// An element with no styles or children of its own (a show, a switch),
/// its parts at `at` in their list: its handle.
pub(crate) fn push_bare(arena: &mut Arena, kind: u8, at: u32) -> mlua::Result<mlua::LightUserData> {
    arena.nodes.push(Made {
        kind,
        props: 0,
        props_len: 0,
        pseudo: 0,
        pseudo_len: 0,
        kids: 0,
        kids_len: 0,
        click: NONE,
        text: at,
    });
    pushed(arena)
        .ok_or_else(|| mlua::Error::runtime("a list's row has more than 16 million elements"))
}

#[cfg(test)]
mod tests {
    use super::Rows;

    #[test]
    fn a_list_whose_rows_fall_back_stops_trying_unless_one_built() {
        let rows = Rows::default();
        for _ in 0..3 {
            rows.built(false);
            assert!(rows.tries());
        }
        rows.built(false);
        assert!(!rows.tries(), "four rows made mostly nodes");

        let mixed = Rows::default();
        mixed.built(true);
        for _ in 0..10 {
            mixed.built(false);
        }
        assert!(mixed.tries(), "a row of it was made mostly in the arena");
    }
}
