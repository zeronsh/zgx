//! An input's options past its value, label and placeholder (Luau's
//! `ui.input` and `ui.textarea` props, Rust's editor `View` methods): its
//! caret and placeholder colours, password and read-only fields, spelling,
//! what Tab inserts, a code editor's line numbers and current line, where
//! its caret and first line are, a controlled input's `on_change` and
//! `on_commit`, a code editor's highlighter, ranges and lines, and a text
//! area's atoms (chips), as lower.rs makes a script's.
//!
//! None of it is a kind: an input (`native::kind::INPUT`) given one of
//! these properties is made by this area around its editor
//! (`areas::Editor`), once the area is enabled (zgx-c's
//! `zgx_area_editing`).
//!
//! Kinds `13 * kind::AREA..` (none), properties `0xF000 + 13 * 0x100..`:
//! this area's own, so it grows without touching another's.
use super::{Area, Made, first_extra};
use crate::native::{
    Called, RawNode, RawProp, RawStr, SubmitFn, Tree, areas::controls::ChangedFn, called, held,
    str_of, tag, token,
};
use std::{cell::RefCell, ffi::c_void, rc::Rc, sync::Arc};
use zgx::{
    compose::{Context, View},
    input::{EventContext, EventPhase, InputEvent, Key},
    reactive::Signal,
    rich_text::LineStyle,
    scene::Color,
    svg::SvgData,
    text_edit::{Atom, AtomChange, InputMode, TextEditor},
    theme::{ThemeScope, TokenId, tok},
    widgets::{
        AtomIcon, AtomStyle, AtomSvg, AtomUnderline, EditorUnderline, EditorValue, LineInset,
        LineMark, SpanStyle,
    },
};

/// This area's number.
pub const AREA_NUMBER: u16 = 13;

/// This area's entry points, reached once it is enabled.
static ENTRY: super::Entry = super::Entry::new(none, none, as_given).with_editor(editor);

/// Makes this area's properties work (zgx-c's `zgx_area_editing`): an app
/// that never enables it doesn't link it.
#[doc(hidden)]
pub fn enable() {
    super::enable(AREA_NUMBER, &ENTRY);
}

pub(super) const AREA: Area = Area {
    name: "editing",
    number: AREA_NUMBER,
    kinds: &[],
    extras: &[
        ("PLACEHOLDER_COLOR", extra::PLACEHOLDER_COLOR),
        ("CARET_COLOR", extra::CARET_COLOR),
        ("CARET_WIDTH", extra::CARET_WIDTH),
        ("SELECT_ON_FOCUS", extra::SELECT_ON_FOCUS),
        ("SECURE", extra::SECURE),
        ("INPUT_MODE", extra::INPUT_MODE),
        ("SPELLCHECK", extra::SPELLCHECK),
        ("AUTOCORRECT", extra::AUTOCORRECT),
        ("SMART_PUNCTUATION", extra::SMART_PUNCTUATION),
        ("READ_ONLY", extra::READ_ONLY),
        ("LINE_NUMBERS", extra::LINE_NUMBERS),
        ("TAB", extra::TAB),
        ("CURRENT_LINE", extra::CURRENT_LINE),
        ("DROP_CARET", extra::DROP_CARET),
        ("ON_COMMIT", extra::ON_COMMIT),
        ("ON_CARET", extra::ON_CARET),
        ("ON_TOP_LINE", extra::ON_TOP_LINE),
        ("HIGHLIGHT", extra::HIGHLIGHT),
        ("DECORATIONS", extra::DECORATIONS),
        ("UNDERLINES", extra::UNDERLINES),
        ("FIND_QUERY", extra::FIND_QUERY),
        ("FIND_CASE", extra::FIND_CASE),
        ("FIND_CURRENT", extra::FIND_CURRENT),
        ("FIND_LIMIT", extra::FIND_LIMIT),
        ("FIND_COLOR", extra::FIND_COLOR),
        ("FIND_CURRENT_COLOR", extra::FIND_CURRENT_COLOR),
        ("LINE_INSETS", extra::LINE_INSETS),
        ("LINE_MARKS", extra::LINE_MARKS),
        ("GROUP_SCROLLBAR", extra::GROUP_SCROLLBAR),
        ("ATOM_WASH", extra::ATOM_WASH),
        ("ATOM_COLOR", extra::ATOM_COLOR),
        ("ATOM_WEIGHT", extra::ATOM_WEIGHT),
        ("ATOM_UNDERLINE", extra::ATOM_UNDERLINE),
        ("ATOM_ICON", extra::ATOM_ICON),
        ("ATOM_ICON_WELL", extra::ATOM_ICON_WELL),
        ("ATOM_SVG", extra::ATOM_SVG),
        ("ATOM_PADDING", extra::ATOM_PADDING),
        ("ATOM_RADIUS", extra::ATOM_RADIUS),
        ("ATOMS", extra::ATOMS),
        ("ON_ATOMS", extra::ON_ATOMS),
        ("ON_ATOM_PRESS", extra::ON_ATOM_PRESS),
        ("ON_ATOM_HOVER", extra::ON_ATOM_HOVER),
    ],
};

/// This area's properties. A colour is `tag::COLOR` or `TOKEN` (`word`), or
/// followed: `tag::STATE_INT`, its value the colour's `0xRRGGBBAA`, below 0
/// for none (the default's).
pub mod extra {
    use super::{AREA_NUMBER, first_extra};
    const AT: u16 = first_extra(AREA_NUMBER);
    /// Its placeholder's colour, instead of the theme's tertiary text.
    pub const PLACEHOLDER_COLOR: u16 = AT;
    /// Its caret's colour, instead of the text's.
    pub const CARET_COLOR: u16 = AT + 1;
    /// Its caret's width in points (`tag::NUM`).
    pub const CARET_WIDTH: u16 = AT + 2;
    /// Its whole text selected as it takes focus (`tag::BOOL`).
    pub const SELECT_ON_FOCUS: u16 = AT + 3;
    /// A password field: masked, never copied (`tag::BOOL`).
    pub const SECURE: u16 = AT + 4;
    /// What kind of text it takes (`word`): 0 text, 1 decimal, 2 numeric,
    /// 3 tel, 4 search, 5 email, 6 url, 7 none.
    pub const INPUT_MODE: u16 = AT + 5;
    /// Its spelling checked: `tag::BOOL`, or a boolean state followed.
    pub const SPELLCHECK: u16 = AT + 6;
    /// Misspellings corrected as they end (`tag::BOOL`).
    pub const AUTOCORRECT: u16 = AT + 7;
    /// Curly quotes and dashes as they are typed (`tag::BOOL`).
    pub const SMART_PUNCTUATION: u16 = AT + 8;
    /// Read but not edited: `tag::BOOL`, or a boolean state followed.
    pub const READ_ONLY: u16 = AT + 9;
    /// Its lines numbered in a gutter (`tag::BOOL`).
    pub const LINE_NUMBERS: u16 = AT + 10;
    /// What Tab inserts instead of moving focus (`tag::STR`).
    pub const TAB: u16 = AT + 11;
    /// A colour behind its caret's line.
    pub const CURRENT_LINE: u16 = AT + 12;
    /// Whether text dragged over it moves its caret (`tag::BOOL`).
    pub const DROP_CARET: u16 = AT + 13;
    /// Told its text on Enter, and as it is left changed (a [`SubmitFn`](crate::native::SubmitFn)).
    pub const ON_COMMIT: u16 = AT + 14;
    /// Told where its caret is as it moves (a [`CaretFn`](super::CaretFn)).
    pub const ON_CARET: u16 = AT + 15;
    /// Told its first line in view as it changes (a [`TopLineFn`](super::TopLineFn)).
    pub const ON_TOP_LINE: u16 = AT + 16;
    /// Styles a text area's lines, as a code editor colours its syntax (a
    /// [`HighlightFn`](super::HighlightFn)): asked for the lines in view, and again only for
    /// those that change, so it reads nothing but its arguments.
    pub const HIGHLIGHT: u16 = AT + 17;
    /// Ranges of a text area's text marked with a colour behind them (a
    /// [`RangesFn`](super::RangesFn)), run again as the states it reads change.
    pub const DECORATIONS: u16 = AT + 18;
    /// Ranges of a text area's text underlined (a [`RangesFn`](super::RangesFn), each
    /// range's `style` its line's), run again as the states it reads
    /// change.
    pub const UNDERLINES: u16 = AT + 19;
    /// A search's matches in its text marked (`tag::STATE_STR`, the query
    /// followed): the props `FIND_*` after it say how.
    pub const FIND_QUERY: u16 = AT + 20;
    /// Its case matched (`tag::BOOL`, or a boolean state; on unless given).
    pub const FIND_CASE: u16 = AT + 21;
    /// Which match is the current one, from 1 (`tag::STATE_INT`; 0 none).
    pub const FIND_CURRENT: u16 = AT + 22;
    /// At most this many marked (`tag::NUM`).
    pub const FIND_LIMIT: u16 = AT + 23;
    /// The matches' colour (the theme's selection's unless given).
    pub const FIND_COLOR: u16 = AT + 24;
    /// The current match's colour (the theme's warning's unless given).
    pub const FIND_CURRENT_COLOR: u16 = AT + 25;
    /// Room around each line of a text area (a [`LineInsetFn`](super::LineInsetFn)).
    pub const LINE_INSETS: u16 = AT + 26;
    /// Shapes beside each line of a text area (a [`LineMarksFn`](super::LineMarksFn)).
    pub const LINE_MARKS: u16 = AT + 27;
    /// Its lines' scroll groups get a scrollbar as a scroll view's
    /// (`tag::BOOL`).
    pub const GROUP_SCROLLBAR: u16 = AT + 28;
    /// The wash behind a text area's atoms that have none of their own (a
    /// colour, fixed or the theme's).
    pub const ATOM_WASH: u16 = AT + 29;
    /// How a text area's atoms show beyond a wash (`ATOM_COLOR` to
    /// `ATOM_RADIUS`, an atom's own as a [`RawAtom`](super::RawAtom)'s `style`): their text's
    /// colour (fixed or the theme's).
    pub const ATOM_COLOR: u16 = AT + 30;
    /// Their text's weight (`tag::NUM`).
    pub const ATOM_WEIGHT: u16 = AT + 31;
    /// A line under their text (`tag::NUM`: `a`, how far below the
    /// baseline, NaN for the font's place; `slot` and `word` its colour's
    /// tag and word, 0 the text's).
    pub const ATOM_UNDERLINE: u16 = AT + 32;
    /// An icon before their text (`tag::STR`: an SVG file, or its markup
    /// with `slot`'s high bit; `c` its size and gap, two `f32`s; `slot`'s
    /// low bits and `word` its tint, `tag::BOOL` the text's colour).
    pub const ATOM_ICON: u16 = AT + 33;
    /// A rounded well behind their icon (after `ATOM_ICON`): its colour as
    /// `tag` and `word`, `a` its radius and padding, two `f32`s.
    pub const ATOM_ICON_WELL: u16 = AT + 34;
    /// Their text shown as a picture instead (`tag::STR` as `ATOM_ICON`'s;
    /// `c` its width and height in EM, two `f32`s; `word` the `f32` of its
    /// descent below the baseline).
    pub const ATOM_SVG: u16 = AT + 35;
    /// Room inside their wash (`tag::NUM`: `a` left and right, two `f32`s;
    /// `word` the `f32` of the room above and below).
    pub const ATOM_PADDING: u16 = AT + 36;
    /// The corners of their wash (`tag::NUM`).
    pub const ATOM_RADIUS: u16 = AT + 37;
    /// A text area's atoms as the states it reads say (an [`AtomsFn`](super::AtomsFn)), run
    /// again as they change.
    pub const ATOMS: u16 = AT + 38;
    /// Told what happened to a text area's atoms (an [`AtomsToldFn`](super::AtomsToldFn)).
    pub const ON_ATOMS: u16 = AT + 39;
    /// Told of an atom pressed and let go in place (an [`AtomPressFn`](super::AtomPressFn)).
    pub const ON_ATOM_PRESS: u16 = AT + 40;
    /// Told of the atom the pointer comes onto (an [`AtomHoverFn`](super::AtomHoverFn)).
    pub const ON_ATOM_HOVER: u16 = AT + 41;
}

/// A styled range of a line (`HighlightFn`'s): its bytes `from..to`, a
/// colour and a wash (each a tag, `tag::COLOR` or `TOKEN`, 0 for none, and
/// its word), a weight (0 the text's), a size and a line pitch (0 the
/// text's), and `flags`: 1 italic, 2 struck, 4 underlined, 8 monospaced.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct RawSpan {
    pub from: u32,
    pub to: u32,
    pub color: u32,
    pub bg: u32,
    pub size: f32,
    pub line_height: f32,
    pub weight: u16,
    pub color_tag: u8,
    pub bg_tag: u8,
    pub flags: u8,
    pub _pad: [u8; 3],
}
/// A text area's line styled: its text, lent for the call, and what the
/// line before it left (0 before the first). Its spans are written to
/// `spans` and `len`, lent until the next call; it returns what it leaves
/// the next line.
pub type HighlightFn = unsafe extern "C" fn(
    data: *mut c_void,
    user: *mut c_void,
    line: RawStr,
    state: u32,
    spans: *mut *const RawSpan,
    len: *mut usize,
) -> u32;
/// A range of a text area's text (`RangesFn`'s): its bytes `from..to`, its
/// colour (`color_tag` `tag::COLOR` or `TOKEN`, 0 the default) and, for an
/// underline, how it is drawn (`style`: 0 wavy, else a
/// `rich_text::LineStyle`'s place plus 1).
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct RawRange {
    pub from: u64,
    pub to: u64,
    pub color: u32,
    pub color_tag: u8,
    pub style: u8,
    pub _pad: [u8; 2],
}
/// A text area's ranges, written to `ranges` and `len`, lent until the
/// next call.
pub type RangesFn = unsafe extern "C" fn(
    data: *mut c_void,
    user: *mut c_void,
    ranges: *mut *const RawRange,
    len: *mut usize,
);
/// A line's room (`LineInsetFn`'s): points before, above and below it; its
/// scroll group (below 0, none); hidden, or never wrapped.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct RawLineInset {
    pub left: f32,
    pub above: f32,
    pub below: f32,
    pub group: i64,
    pub hidden: bool,
    pub nowrap: bool,
}
/// A line's room, given its index, its text (lent for the call) and what
/// the line before it left its highlighter, written to `out`.
pub type LineInsetFn = unsafe extern "C" fn(
    data: *mut c_void,
    user: *mut c_void,
    index: u64,
    line: RawStr,
    state: u32,
    out: *mut RawLineInset,
);
/// A shape beside a line (`LineMarksFn`'s), as `widgets::LineMark`: its box
/// (`w` or `h` infinite to the area's edge, the line's bottom), corner
/// radius, border width and label size; its fill, border and label colours
/// (each a tag, `tag::COLOR` or `TOKEN`, 0 for none, and its word); `flags`
/// 1 from the right edge, 2 a monospaced label, 4 tabular figures, 8 over
/// the text, 16 pinned as its group scrolls; its label, lent.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct RawLineMark {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub bottom: f32,
    pub radius: f32,
    pub border_width: f32,
    pub label_size: f32,
    pub fill: u32,
    pub border_color: u32,
    pub label_color: u32,
    pub fill_tag: u8,
    pub border_tag: u8,
    pub label_tag: u8,
    pub flags: u8,
    pub label: RawStr,
}
/// A line's marks, given its index, its text and what the line before it
/// left its highlighter, written to `marks` and `len`, lent until the next
/// call.
pub type LineMarksFn = unsafe extern "C" fn(
    data: *mut c_void,
    user: *mut c_void,
    index: u64,
    line: RawStr,
    state: u32,
    marks: *mut *const RawLineMark,
    len: *mut usize,
);

/// A text area's atom, as an [`AtomsFn`] gives it and as one is told, as
/// zgx-c's `RawAtom` is (`zgx_editor_atoms`): its key (given empty, a fresh
/// one), its bytes `from..to` of the text, its data (JSON), its `bg` (a
/// colour as a script names one, `"#3b82f6"`), the name a reader hears for
/// it (empty: its text), each lent; and how it shows beyond its text area's
/// atom style: `style_len` of this area's `ATOM_COLOR` to `ATOM_RADIUS`
/// properties at `style`, lent (none as one is told).
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct RawAtom {
    pub key: RawStr,
    pub from: u64,
    pub to: u64,
    pub data: RawStr,
    pub bg: RawStr,
    pub name: RawStr,
    pub style: *const RawProp,
    pub style_len: usize,
}
/// An atom lost (an [`AtomsToldFn`]'s): as it was, and the text it had.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct RawLostAtom {
    pub atom: RawAtom,
    pub label: RawStr,
}
/// A text area's atoms, given its text and its atoms now (lent for the
/// call), written to `atoms` and `len`, lent until the next call.
pub type AtomsFn = unsafe extern "C" fn(
    data: *mut c_void,
    user: *mut c_void,
    text: RawStr,
    now: *const RawAtom,
    now_len: usize,
    atoms: *mut *const RawAtom,
    len: *mut usize,
);
/// What happened to a text area's atoms: why (`"edit"`, `"undo"`,
/// `"redo"` or `"set"`), all of them as they are, those made and those lost,
/// each lent for the call.
pub type AtomsToldFn = unsafe extern "C" fn(
    data: *mut c_void,
    user: *mut c_void,
    reason: RawStr,
    atoms: *const RawAtom,
    atoms_len: usize,
    added: *const RawAtom,
    added_len: usize,
    lost: *const RawLostAtom,
    lost_len: usize,
);
/// An atom pressed and let go in place, the text its range is in, and
/// where across and down the window, in points: true takes the press (the
/// caret stays out of the chip).
pub type AtomPressFn = unsafe extern "C" fn(
    data: *mut c_void,
    user: *mut c_void,
    atom: *const RawAtom,
    text: RawStr,
    x: f32,
    y: f32,
) -> bool;
/// The atom the pointer came onto (null as it leaves one), the text its
/// range is in, and its box on the line under the pointer (`x`, `y`,
/// width, height in the window's points; null with no atom).
pub type AtomHoverFn = unsafe extern "C" fn(
    data: *mut c_void,
    user: *mut c_void,
    atom: *const RawAtom,
    text: RawStr,
    area: *const [f32; 4],
);

/// A colour given as a tag and its word, in `theme`.
fn shade_in(tag: u8, word: u32, theme: &ThemeScope) -> Option<Color> {
    match tag {
        tag::COLOR => {
            let [r, g, b, a] = word.to_be_bytes();
            Some(Color(r, g, b, a))
        }
        tag::TOKEN => theme.get(token(word)?).color(),
        _ => None,
    }
}
/// What a function lent: `len` items at `at`.
///
/// # Safety
/// `at` is null or `len` items, live while the slice is.
unsafe fn lent_slice<'a, T>(at: *const T, len: usize) -> &'a [T] {
    if at.is_null() || len == 0 {
        &[]
    } else {
        // SAFETY: the caller's.
        unsafe { std::slice::from_raw_parts(at, len) }
    }
}

/// Where a text area's caret is: its line and column (characters), from 1;
/// where its selection starts and where the caret is (bytes).
pub type CaretFn = unsafe extern "C" fn(
    data: *mut c_void,
    user: *mut c_void,
    line: u64,
    column: u64,
    anchor: u64,
    focus: u64,
);
/// A text area's first line in view, from 1.
pub type TopLineFn = unsafe extern "C" fn(data: *mut c_void, user: *mut c_void, line: u64);

/// This area has no kinds.
unsafe fn none(_: &Tree, _: usize, _: &RawNode, _: &[RawProp]) -> Option<Made> {
    None
}
/// Its properties are its inputs' ([`editor`]): read as the input is made.
unsafe fn as_given(_: &mut View, _: &[RawProp], _: u16) {}

/// A colour: fixed, the theme's, or followed.
enum Shade {
    Fixed(Color),
    Token(TokenId),
    State(Signal<i64>),
}
impl Shade {
    /// # Safety
    /// As [`crate::native::build`]'s.
    unsafe fn of(p: &RawProp) -> Option<Self> {
        Some(match p.tag {
            tag::COLOR => {
                let [r, g, b, a] = p.word.to_be_bytes();
                Self::Fixed(Color(r, g, b, a))
            }
            tag::TOKEN => Self::Token(token(p.word)?),
            // SAFETY: the caller's.
            tag::STATE_INT if p.a != 0 => Self::State(unsafe { held(p.a) }),
            _ => return None,
        })
    }
    /// Now, in `theme` (followed where it reads a state).
    fn get(&self, theme: &ThemeScope) -> Option<Color> {
        match self {
            Self::Fixed(color) => Some(*color),
            Self::Token(t) => theme.get(*t).color(),
            Self::State(s) => {
                let n = s.get();
                let [r, g, b, a] = (n as u32).to_be_bytes();
                (n >= 0).then_some(Color(r, g, b, a))
            }
        }
    }
}

/// A switch: fixed or followed.
enum Flag {
    Fixed(bool),
    State(Signal<bool>),
}
impl Flag {
    /// # Safety
    /// As [`crate::native::build`]'s.
    unsafe fn of(p: &RawProp) -> Option<Self> {
        match p.tag {
            tag::BOOL => Some(Self::Fixed(p.word != 0)),
            // SAFETY: the caller's.
            tag::STATE_BOOL if p.a != 0 => Some(Self::State(unsafe { held(p.a) })),
            _ => None,
        }
    }
}

/// An input's options of this area, read from its properties.
#[derive(Default)]
struct Options {
    placeholder_color: Option<Shade>,
    caret_color: Option<Shade>,
    caret_width: Option<f32>,
    select_on_focus: bool,
    secure: bool,
    input_mode: Option<InputMode>,
    spellcheck: Option<Flag>,
    autocorrect: bool,
    smart_punctuation: bool,
    read_only: Option<Flag>,
    line_numbers: bool,
    tab: Option<String>,
    current_line: Option<Shade>,
    no_drop_caret: bool,
    change: Option<Called<ChangedFn>>,
    commit: Option<Called<SubmitFn>>,
    caret: Option<Called<CaretFn>>,
    top_line: Option<Called<TopLineFn>>,
    highlight: Option<Called<HighlightFn>>,
    decorations: Option<Called<RangesFn>>,
    underlines: Option<Called<RangesFn>>,
    find: Option<Box<Find>>,
    line_insets: Option<Called<LineInsetFn>>,
    line_marks: Option<Called<LineMarksFn>>,
    group_scrollbar: bool,
    atom_wash: Option<(u8, u32)>,
    atom_look: Option<Look>,
    atoms: Option<Called<AtomsFn>>,
    told_atoms: Option<Called<AtomsToldFn>>,
    atom_press: Option<Called<AtomPressFn>>,
    atom_hover: Option<Called<AtomHoverFn>>,
}

/// A search's matches marked in a text area (`extra::FIND_*`).
struct Find {
    query: Signal<String>,
    case: Option<Flag>,
    current: Option<Signal<i64>>,
    limit: usize,
    color: Option<Shade>,
    current_color: Option<Shade>,
}

/// What an input's properties of this area make of it.
///
/// # Safety
/// As [`crate::native::build`]'s.
unsafe fn editor(own: &[RawProp]) -> Option<Box<dyn super::Editor>> {
    let mut o = Options::default();
    let on = |p: &RawProp| p.tag == tag::BOOL && p.word != 0;
    for p in own {
        // SAFETY (each): the caller's.
        match p.prop {
            extra::PLACEHOLDER_COLOR => o.placeholder_color = unsafe { Shade::of(p) },
            extra::CARET_COLOR => o.caret_color = unsafe { Shade::of(p) },
            extra::CARET_WIDTH if p.tag == tag::NUM => {
                o.caret_width = Some(f64::from_bits(p.a) as f32)
            }
            extra::SELECT_ON_FOCUS => o.select_on_focus = on(p),
            extra::SECURE => o.secure = on(p),
            extra::INPUT_MODE => {
                o.input_mode = Some(match p.word {
                    1 => InputMode::Decimal,
                    2 => InputMode::Numeric,
                    3 => InputMode::Tel,
                    4 => InputMode::Search,
                    5 => InputMode::Email,
                    6 => InputMode::Url,
                    7 => InputMode::None,
                    _ => InputMode::Text,
                })
            }
            extra::SPELLCHECK => o.spellcheck = unsafe { Flag::of(p) },
            extra::AUTOCORRECT => o.autocorrect = on(p),
            extra::SMART_PUNCTUATION => o.smart_punctuation = on(p),
            extra::READ_ONLY => o.read_only = unsafe { Flag::of(p) },
            extra::LINE_NUMBERS => o.line_numbers = on(p),
            extra::TAB if p.tag == tag::STR => o.tab = Some(unsafe { str_of(p) }.to_owned()),
            extra::CURRENT_LINE => o.current_line = unsafe { Shade::of(p) },
            extra::DROP_CARET => o.no_drop_caret = p.tag == tag::BOOL && p.word == 0,
            extra::ON_COMMIT if p.tag == tag::FN && p.a != 0 => {
                // SAFETY: a function of this type, the caller's.
                let f = unsafe { std::mem::transmute::<usize, SubmitFn>(p.a as usize) };
                o.commit = Some(called(f, p));
            }
            extra::ON_CARET if p.tag == tag::FN && p.a != 0 => {
                // SAFETY: as above.
                let f = unsafe { std::mem::transmute::<usize, CaretFn>(p.a as usize) };
                o.caret = Some(called(f, p));
            }
            extra::ON_TOP_LINE if p.tag == tag::FN && p.a != 0 => {
                // SAFETY: as above.
                let f = unsafe { std::mem::transmute::<usize, TopLineFn>(p.a as usize) };
                o.top_line = Some(called(f, p));
            }
            extra::HIGHLIGHT if p.tag == tag::FN && p.a != 0 => {
                // SAFETY: as above.
                let f = unsafe { std::mem::transmute::<usize, HighlightFn>(p.a as usize) };
                o.highlight = Some(called(f, p));
            }
            extra::DECORATIONS | extra::UNDERLINES if p.tag == tag::FN && p.a != 0 => {
                // SAFETY: as above.
                let f = unsafe { std::mem::transmute::<usize, RangesFn>(p.a as usize) };
                match p.prop {
                    extra::DECORATIONS => o.decorations = Some(called(f, p)),
                    _ => o.underlines = Some(called(f, p)),
                }
            }
            extra::FIND_QUERY if p.tag == tag::STATE_STR && p.a != 0 => {
                o.find = Some(Box::new(Find {
                    query: unsafe { held(p.a) },
                    case: None,
                    current: None,
                    limit: usize::MAX,
                    color: None,
                    current_color: None,
                }));
            }
            extra::FIND_CASE => {
                if let Some(find) = &mut o.find {
                    find.case = unsafe { Flag::of(p) };
                }
            }
            extra::FIND_CURRENT if p.tag == tag::STATE_INT && p.a != 0 => {
                if let Some(find) = &mut o.find {
                    find.current = Some(unsafe { held(p.a) });
                }
            }
            extra::FIND_LIMIT if p.tag == tag::NUM => {
                if let Some(find) = &mut o.find {
                    let limit = f64::from_bits(p.a);
                    find.limit = if limit >= 0. {
                        limit as usize
                    } else {
                        usize::MAX
                    };
                }
            }
            extra::FIND_COLOR | extra::FIND_CURRENT_COLOR => {
                if let Some(find) = &mut o.find {
                    let shade = unsafe { Shade::of(p) };
                    match p.prop {
                        extra::FIND_COLOR => find.color = shade,
                        _ => find.current_color = shade,
                    }
                }
            }
            extra::LINE_INSETS if p.tag == tag::FN && p.a != 0 => {
                // SAFETY: as above.
                let f = unsafe { std::mem::transmute::<usize, LineInsetFn>(p.a as usize) };
                o.line_insets = Some(called(f, p));
            }
            extra::LINE_MARKS if p.tag == tag::FN && p.a != 0 => {
                // SAFETY: as above.
                let f = unsafe { std::mem::transmute::<usize, LineMarksFn>(p.a as usize) };
                o.line_marks = Some(called(f, p));
            }
            extra::GROUP_SCROLLBAR => o.group_scrollbar = on(p),
            extra::ATOM_WASH => o.atom_wash = Some((p.tag, p.word)),
            extra::ATOMS if p.tag == tag::FN && p.a != 0 => {
                // SAFETY: as above.
                let f = unsafe { std::mem::transmute::<usize, AtomsFn>(p.a as usize) };
                o.atoms = Some(called(f, p));
            }
            extra::ON_ATOMS if p.tag == tag::FN && p.a != 0 => {
                // SAFETY: as above.
                let f = unsafe { std::mem::transmute::<usize, AtomsToldFn>(p.a as usize) };
                o.told_atoms = Some(called(f, p));
            }
            extra::ON_ATOM_PRESS if p.tag == tag::FN && p.a != 0 => {
                // SAFETY: as above.
                let f = unsafe { std::mem::transmute::<usize, AtomPressFn>(p.a as usize) };
                o.atom_press = Some(called(f, p));
            }
            extra::ON_ATOM_HOVER if p.tag == tag::FN && p.a != 0 => {
                // SAFETY: as above.
                let f = unsafe { std::mem::transmute::<usize, AtomHoverFn>(p.a as usize) };
                o.atom_hover = Some(called(f, p));
            }
            super::controls::extra::ON_CHANGE if p.tag == tag::FN && p.a != 0 => {
                // SAFETY: as above.
                let f = unsafe { std::mem::transmute::<usize, ChangedFn>(p.a as usize) };
                o.change = Some(called(f, p));
            }
            _ => {}
        }
    }
    // SAFETY: the caller's.
    o.atom_look = unsafe { Look::of(own) };
    Some(Box::new(o))
}

/// The editor an input makes, once mounted: what a controlled input's
/// value tells as it changes (an answer to an edit, or a new document).
type Loaded = Rc<std::cell::OnceCell<Rc<RefCell<TextEditor>>>>;

impl super::Editor for Options {
    fn build(
        mut self: Box<Self>,
        cx: &mut Context,
        value: EditorValue,
        base: Box<dyn FnOnce(EditorValue) -> View>,
    ) -> View {
        let loaded = Loaded::default();
        // A long text's edits are its own: it is never controlled.
        let (text, controlled) = match (self.change.take(), value) {
            (Some(change), EditorValue::String(value)) => {
                let (text, listener) = controlled(cx, value, change, self.commit.take(), &loaded);
                (text.into(), Some(listener))
            }
            (_, value) => (value, None),
        };
        let mut view = base(text.clone());
        let theme = cx.theme();
        view = code(view, &mut self, &text, &theme);
        if let Some(shade) = self.placeholder_color {
            let theme = theme.clone();
            view = view.placeholder_color_when(move || {
                (shade.get(&theme)).unwrap_or_else(|| theme.color(tok::TEXT_TERTIARY))
            });
        }
        if let Some(shade) = self.caret_color {
            let theme = theme.clone();
            view = view.caret_color_when(move || shade.get(&theme));
        }
        if let Some(shade) = self.current_line {
            view = view.current_line(move || shade.get(&theme));
        }
        if let Some(width) = self.caret_width {
            view = view.caret_width(width);
        }
        if self.select_on_focus {
            view = view.select_on_focus(true);
        }
        if self.secure {
            view = view.secure(true);
        }
        if let Some(mode) = self.input_mode {
            view = view.input_mode(mode);
        }
        match self.spellcheck {
            Some(Flag::Fixed(on)) => view = view.spellcheck(on),
            Some(Flag::State(s)) => view = view.spellcheck_when(move || s.get()),
            None => {}
        }
        if self.autocorrect || self.smart_punctuation {
            view = view
                .autocorrect(self.autocorrect)
                .smart_punctuation(self.smart_punctuation);
        }
        match self.read_only {
            Some(Flag::Fixed(on)) => view = view.read_only(on),
            Some(Flag::State(s)) => view = view.read_only_when(move || s.get()),
            None => {}
        }
        if self.line_numbers {
            view = view.line_numbers(true);
        }
        if let Some(tab) = self.tab {
            view = view.tab_indent(tab);
        }
        if self.no_drop_caret {
            view = view.drop_caret(false);
        }
        if let Some((f, data, user)) = self.caret {
            view = view.on_caret(move |c| {
                let at = |n: usize| n as u64;
                // SAFETY: the caller's: live as long as the view.
                unsafe {
                    f(
                        data,
                        user,
                        at(c.line),
                        at(c.column),
                        at(c.anchor),
                        at(c.focus),
                    )
                }
            });
        }
        if let Some((f, data, user)) = self.top_line {
            // SAFETY: as above.
            view = view.on_top_line(move |line| unsafe { f(data, user, line as u64) });
        }
        if let Some(listener) = controlled {
            view = view.on_event(listener).on_mount(move |node| {
                if let Some(editor) = node.editor() {
                    let _ = loaded.set(editor.editor);
                }
            });
        }
        if let Some(commit) = self.commit {
            view = view.on_event(commit_of(text, commit));
        }
        view
    }
}

/// A code editor's options: its highlighter, ranges, a search's matches
/// and its lines' room and marks.
fn code(mut view: View, o: &mut Options, text: &EditorValue, theme: &Rc<ThemeScope>) -> View {
    if let Some((f, data, user)) = o.highlight.take() {
        let theme = theme.clone();
        view = view.span_highlighter(move |line, state| {
            let (mut at, mut len) = (std::ptr::null(), 0);
            // SAFETY: the caller's: live as long as the view; its spans
            // lent until its next call.
            let next = unsafe { f(data, user, RawStr::of(line), state, &mut at, &mut len) };
            let spans = unsafe { lent_slice(at, len) };
            let out = spans
                .iter()
                .filter_map(|s| span_of(s, line, &theme))
                .collect();
            (out, next)
        });
    }
    let ranges = |(f, data, user): Called<RangesFn>| {
        move || {
            let (mut at, mut len) = (std::ptr::null(), 0);
            // SAFETY: as above.
            unsafe { f(data, user, &mut at, &mut len) };
            unsafe { lent_slice(at, len) }.to_vec()
        }
    };
    let given = o.decorations.take().map(ranges).map(|given| {
        let theme = theme.clone();
        move || {
            let fallback = theme.color(tok::SELECTION);
            let list = given();
            list.iter()
                .filter(|r| r.to >= r.from)
                .map(|r| {
                    let color = shade_in(r.color_tag, r.color, &theme).unwrap_or(fallback);
                    (r.from as usize..r.to as usize, color)
                })
                .collect::<Vec<_>>()
        }
    });
    let found = o.find.take().map(|find| {
        let (text, theme) = (text.clone(), theme.clone());
        move || {
            let query = find.query.get();
            if query.is_empty() {
                return Vec::new();
            }
            let case = match &find.case {
                Some(Flag::Fixed(on)) => *on,
                Some(Flag::State(s)) => s.get(),
                None => true,
            };
            let current = find.current.as_ref().map_or(0, |c| c.get().max(0) as usize);
            let marked = (find.color.as_ref())
                .and_then(|c| c.get(&theme))
                .unwrap_or_else(|| theme.color(tok::SELECTION));
            let strong = (find.current_color.as_ref())
                .and_then(|c| c.get(&theme))
                .unwrap_or_else(|| theme.color(tok::WARNING));
            let found = match &text {
                // Kept: the find bar's count (`count_matches`) of the same
                // search, and a query typed and taken back, read nothing again.
                EditorValue::String(text) => {
                    crate::value::find_kept_string(text, query.as_bytes(), case, find.limit)
                }
                EditorValue::Text(text) => std::rc::Rc::new(text.with(|text| {
                    let pieces = text.chunks().map(str::as_bytes).collect::<Vec<_>>();
                    crate::value::find_all(&pieces, query.as_bytes(), case, find.limit)
                })),
            };
            (found.0.iter().copied().enumerate())
                .map(|(i, (from, to))| (from..to, if i + 1 == current { strong } else { marked }))
                .collect()
        }
    });
    match (given, found) {
        (Some(given), Some(found)) => {
            view = view.decorations(move || {
                let mut all = given();
                all.extend(found());
                all
            });
        }
        (Some(given), None) => view = view.decorations(given),
        (None, Some(found)) => view = view.decorations(found),
        (None, None) => {}
    }
    if let Some(lines) = o.underlines.take().map(ranges) {
        let theme = theme.clone();
        view = view.underlines(move || {
            let danger = theme.color(tok::DANGER);
            (lines().iter().filter(|r| r.to >= r.from))
                .map(|r| EditorUnderline {
                    range: r.from as usize..r.to as usize,
                    color: shade_in(r.color_tag, r.color, &theme).unwrap_or(danger),
                    line: match r.style {
                        1 => LineStyle::Solid,
                        2 => LineStyle::Double,
                        3 => LineStyle::Dotted,
                        4 => LineStyle::Dashed,
                        _ => LineStyle::Wavy,
                    },
                })
                .collect()
        });
    }
    if let Some((f, data, user)) = o.line_insets.take() {
        view = view.line_insets(move |index, line, state| {
            let mut out = RawLineInset {
                group: -1,
                ..RawLineInset::default()
            };
            // SAFETY: as above.
            unsafe { f(data, user, index as u64, RawStr::of(line), state, &mut out) };
            if out.hidden {
                return LineInset::hidden();
            }
            let room = |n: f32| if n.is_finite() { n.max(0.) } else { 0. };
            let mut inset = LineInset::new(room(out.left), room(out.above), room(out.below));
            if out.group >= 0 {
                inset = inset.in_group(out.group.min(i64::from(u32::MAX)) as u32);
            }
            if out.nowrap {
                inset = inset.unwrapped();
            }
            inset
        });
    }
    if let Some((f, data, user)) = o.line_marks.take() {
        let theme = theme.clone();
        view = view.line_marks(move |index, line, state| {
            let (mut at, mut len) = (std::ptr::null(), 0);
            // SAFETY: as above.
            unsafe {
                f(
                    data,
                    user,
                    index as u64,
                    RawStr::of(line),
                    state,
                    &mut at,
                    &mut len,
                )
            };
            let marks = unsafe { lent_slice(at, len) };
            marks.iter().map(|m| mark_of(m, &theme)).collect()
        });
    }
    if o.group_scrollbar {
        view = view.group_scrollbar();
    }
    atoms(view, o, theme)
}

/// A text area's atoms: their wash and look, what gives them, and what is
/// told of them.
fn atoms(mut view: View, o: &mut Options, theme: &Rc<ThemeScope>) -> View {
    if let Some(color) = (o.atom_wash.take()).and_then(|(t, w)| shade_in(t, w, theme)) {
        view = view.atom_wash(color);
    }
    if let Some(look) = o.atom_look.take() {
        view = view.atom_style(look.style(theme));
    }
    if let Some((f, data, user)) = o.atoms.take() {
        let theme = theme.clone();
        view = view.atoms_when(move |editor| {
            let text = editor.text().into_owned();
            let now: Vec<Atom> = editor.atoms().to_vec();
            let read: Vec<Told> = now.iter().map(Told::of).collect();
            let raw: Vec<RawAtom> = read.iter().map(Told::raw).collect();
            let (mut at, mut len) = (std::ptr::null(), 0);
            let lent = (raw.as_ptr(), raw.len());
            // SAFETY: the caller's: live as long as the view; its atoms
            // lent until its next call.
            unsafe {
                f(
                    data,
                    user,
                    RawStr::of(&text),
                    lent.0,
                    lent.1,
                    &mut at,
                    &mut len,
                )
            };
            let given = unsafe { lent_slice(at, len) };
            let mut atoms: Vec<Atom> = (given.iter())
                .filter_map(|a| unsafe { atom_of(a, &text, &now, editor, &theme) })
                .collect();
            atoms.sort_by_key(|a| a.range.start);
            atoms
        });
    }
    if let Some((f, data, user)) = o.told_atoms.take() {
        view = view.on_atoms(move |event| {
            let read: Vec<Told> = event.atoms.iter().map(Told::of).collect();
            let all: Vec<RawAtom> = read.iter().map(Told::raw).collect();
            let (mut made, mut gone) = (Vec::new(), Vec::new());
            for change in event.changes {
                match change {
                    AtomChange::Added(atom) => made.push(Told::of(atom)),
                    AtomChange::Removed(atom, _, label) => gone.push((Told::of(atom), label)),
                }
            }
            let added: Vec<RawAtom> = made.iter().map(Told::raw).collect();
            let lost: Vec<RawLostAtom> = (gone.iter())
                .map(|(atom, label)| RawLostAtom {
                    atom: atom.raw(),
                    label: RawStr::of(label),
                })
                .collect();
            // SAFETY: as above.
            unsafe {
                f(
                    data,
                    user,
                    RawStr::of(event.reason),
                    all.as_ptr(),
                    all.len(),
                    added.as_ptr(),
                    added.len(),
                    lost.as_ptr(),
                    lost.len(),
                )
            }
        });
    }
    if let Some((f, data, user)) = o.atom_press.take() {
        view = view.on_atom_press(move |press| {
            let read = Told::of(press.atom);
            let atom = read.raw();
            // SAFETY: as above.
            unsafe { f(data, user, &atom, RawStr::of(press.text), press.x, press.y) }
        });
    }
    if let Some((f, data, user)) = o.atom_hover.take() {
        view = view.on_atom_hover(move |hover| {
            let read = hover.atom.map(Told::of);
            let atom = read.as_ref().map(Told::raw);
            let area = (hover.area).map(|r| [r.x, r.y, r.width, r.height]);
            let atom_at = (atom.as_ref()).map_or(std::ptr::null(), |a| a as *const RawAtom);
            let area_at = (area.as_ref()).map_or(std::ptr::null(), |a| a as *const [f32; 4]);
            // SAFETY: as above.
            unsafe { f(data, user, atom_at, RawStr::of(hover.text), area_at) }
        });
    }
    view
}

/// An atom as it is told: its key, data and `bg` read (as zgx-c's
/// `zgx_editor_atoms` reads them), lent as [`RawAtom`]s while it lives.
struct Told<'a> {
    atom: &'a Atom,
    key: String,
    data: Option<&'a str>,
    bg: Option<&'a str>,
}
impl<'a> Told<'a> {
    fn of(atom: &'a Atom) -> Self {
        let (key, data, bg) = super::components::atoms::read(atom);
        Self {
            atom,
            key,
            data,
            bg,
        }
    }
    fn raw(&self) -> RawAtom {
        RawAtom {
            key: RawStr::of(&self.key),
            from: self.atom.range.start as u64,
            to: self.atom.range.end as u64,
            data: RawStr::of(self.data.unwrap_or("")),
            bg: RawStr::of(self.bg.unwrap_or("")),
            name: RawStr::of(self.atom.name.as_deref().unwrap_or("")),
            style: std::ptr::null(),
            style_len: 0,
        }
    }
}

/// An atom given over `text` as the editor takes it, as a script's list
/// gives one (`crate::atoms::from_list`): one of `now` with its key, data,
/// `bg` and name and no look kept as it is; else its key's id, or a new
/// one. None for a range that is empty, past the text or within a
/// character.
///
/// # Safety
/// `a`'s texts and style lent, live while it is read.
unsafe fn atom_of(
    a: &RawAtom,
    text: &str,
    now: &[Atom],
    editor: &mut TextEditor,
    theme: &ThemeScope,
) -> Option<Atom> {
    let (from, to) = (usize::try_from(a.from).ok()?, usize::try_from(a.to).ok()?);
    if to <= from || to > text.len() || !text.is_char_boundary(from) || !text.is_char_boundary(to) {
        return None;
    }
    let some = |s: RawStr| {
        // SAFETY: the caller's.
        let bytes = unsafe { lent_slice(s.at, s.len) };
        (!bytes.is_empty()).then(|| String::from_utf8_lossy(bytes).into_owned())
    };
    let (key, data, bg) = (some(a.key).unwrap_or_default(), some(a.data), some(a.bg));
    let name: Option<Arc<str>> = some(a.name).map(Into::into);
    // SAFETY: the caller's.
    let look = unsafe { Look::of(lent_slice(a.style, a.style_len)) };
    let keyed = |atom: &&Atom| {
        !key.is_empty() && crate::atoms::script_atom(atom).is_some_and(|s| s.key == key)
    };
    let same = |old: &&Atom| {
        old.name == name
            && old.style.is_none()
            && crate::atoms::script_atom(old).is_some_and(|s| s.data == data && s.bg == bg)
    };
    if look.is_none()
        && let Some(old) = now.iter().filter(keyed).find(same)
    {
        return Some(Atom {
            range: from..to,
            ..old.clone()
        });
    }
    let id = (now.iter().find(keyed)).map_or_else(|| editor.new_atom_id(), |old| old.id);
    let wash = bg.as_deref().and_then(super::components::atoms::wash);
    let (_, payload) = super::components::atoms::payload(&key, data, bg);
    Some(Atom {
        id,
        range: from..to,
        wash,
        payload: Some(payload),
        style: look.map(|look| Arc::new(look.style(theme))),
        name,
    })
}

/// A colour as a tag and its word (`tag::COLOR` or `TOKEN`, 0 none).
type Paint = (u8, u32);

/// How atoms show beyond a wash (`extra::ATOM_COLOR` to `ATOM_RADIUS`), its
/// pictures loaded as it is read, its colours the theme's as it is used.
#[derive(Default)]
struct Look {
    color: Option<Paint>,
    weight: Option<u16>,
    underline: Option<(Paint, f32)>,
    icon: Option<Icon>,
    svg: Option<(Arc<SvgData>, [f32; 3])>,
    padding: Option<[f32; 3]>,
    radius: Option<f32>,
}
/// An atom's icon: its picture, size and gap, its tint (`tag::BOOL`, the
/// text's colour), and its well's colour, radius and padding.
struct Icon {
    svg: Arc<SvgData>,
    size: f32,
    gap: f32,
    tint: Paint,
    well: (Paint, f32, f32),
}
impl Look {
    /// What `props` say, or none where they say nothing of it.
    ///
    /// # Safety
    /// As [`crate::native::build`]'s.
    unsafe fn of(props: &[RawProp]) -> Option<Self> {
        let mut look = Self::default();
        let mut any = false;
        let number = |n: f32| if n.is_finite() { n.max(0.) } else { 0. };
        for p in props {
            let num = p.tag == tag::NUM;
            match p.prop {
                extra::ATOM_COLOR => look.color = Some((p.tag, p.word)),
                extra::ATOM_WEIGHT if num => {
                    look.weight = Some(f64::from_bits(p.a).clamp(1., 1000.) as u16)
                }
                extra::ATOM_UNDERLINE if num => {
                    look.underline = Some(((p.slot, p.word), f64::from_bits(p.a) as f32))
                }
                // SAFETY (each): the caller's.
                extra::ATOM_ICON if p.tag == tag::STR => {
                    look.icon = unsafe { picture(p, "ui.atom_style icon") }.map(|svg| {
                        let (size, gap) = super::media::pair(p.c);
                        Icon {
                            svg,
                            size: number(size),
                            gap: number(gap),
                            tint: (p.slot & 0x7F, p.word),
                            well: ((0, 0), 0., 0.),
                        }
                    })
                }
                extra::ATOM_ICON_WELL => {
                    if let Some(icon) = &mut look.icon {
                        let (radius, pad) = super::media::pair(p.a);
                        icon.well = ((p.tag, p.word), number(radius), number(pad));
                    }
                }
                extra::ATOM_SVG if p.tag == tag::STR => {
                    look.svg = unsafe { picture(p, "ui.atom_style svg") }.map(|svg| {
                        let (width, height) = super::media::pair(p.c);
                        (svg, [width, height, f32::from_bits(p.word)])
                    })
                }
                extra::ATOM_PADDING if num => {
                    let (left, right) = super::media::pair(p.a);
                    look.padding = Some([left, right, f32::from_bits(p.word)].map(number));
                }
                extra::ATOM_RADIUS if num => look.radius = Some(number(f64::from_bits(p.a) as f32)),
                _ => continue,
            }
            any = true;
        }
        any.then_some(look)
    }
    /// As the editor takes it, in `theme`.
    fn style(&self, theme: &ThemeScope) -> AtomStyle {
        let paint = |(t, w): Paint| shade_in(t, w, theme);
        let text = self.color.and_then(paint);
        AtomStyle {
            color: text,
            weight: self.weight,
            underline: self.underline.map(|(color, offset)| AtomUnderline {
                color: paint(color),
                offset: (!offset.is_nan()).then_some(offset),
            }),
            icon: self.icon.as_ref().map(|icon| {
                let tint = match icon.tint {
                    (tag::BOOL, _) => text,
                    tint => paint(tint),
                };
                let (bg, radius, pad) = icon.well;
                AtomIcon {
                    svg: match tint {
                        Some(tint) => Arc::new(icon.svg.tinted(tint)),
                        None => icon.svg.clone(),
                    },
                    size: icon.size,
                    gap: icon.gap,
                    bg: paint(bg),
                    radius,
                    pad,
                }
            }),
            svg: self
                .svg
                .as_ref()
                .map(|(svg, [width, height, descent])| AtomSvg {
                    svg: svg.clone(),
                    width: *width,
                    height: *height,
                    descent: *descent,
                }),
            padding: self.padding,
            radius: self.radius,
        }
    }
}
/// The SVG a `tag::STR` property names (its markup with `slot`'s high
/// bit), loaded; none, said, if it can't be.
///
/// # Safety
/// As [`crate::native::build`]'s.
unsafe fn picture(p: &RawProp, what: &str) -> Option<Arc<SvgData>> {
    // SAFETY: the caller's.
    let src = unsafe { str_of(p) };
    let src = match p.slot & 0x80 != 0 {
        true => std::borrow::Cow::Owned(format!("code:{src}")),
        false => std::borrow::Cow::Borrowed(src),
    };
    super::media::load_svg(&src)
        .map_err(|why| eprintln!("{what}: {why}"))
        .ok()
}

/// A span as the editor takes it: within `line`'s characters, styled.
fn span_of(
    s: &RawSpan,
    line: &str,
    theme: &ThemeScope,
) -> Option<(std::ops::Range<usize>, SpanStyle)> {
    let (mut start, mut end) = (
        (s.from as usize).min(line.len()),
        (s.to as usize).min(line.len()),
    );
    if end <= start {
        return None;
    }
    while !line.is_char_boundary(start) {
        start -= 1;
    }
    while !line.is_char_boundary(end) {
        end += 1;
    }
    let mut style = SpanStyle::default();
    style.color = shade_in(s.color_tag, s.color, theme);
    style.background = shade_in(s.bg_tag, s.bg, theme);
    style.weight = (s.weight != 0).then(|| s.weight.clamp(1, 1000));
    style.italic = s.flags & 1 != 0;
    style.strike = s.flags & 2 != 0;
    style.underline = s.flags & 4 != 0;
    if s.flags & 8 != 0 {
        style = style.mono();
    }
    if s.size > 0. {
        style = style.size(s.size.clamp(1., 512.));
    }
    if s.line_height > 0. {
        style = style.line_height(s.line_height.clamp(1., 1024.));
    }
    Some((start..end, style))
}

/// A line mark as the editor takes it.
fn mark_of(m: &RawLineMark, theme: &ThemeScope) -> LineMark {
    let clear = Color(0, 0, 0, 0);
    let length = |n: f32| if n.is_nan() { 0. } else { n.max(0.) };
    let number = |n: f32| if n.is_nan() { 0. } else { n };
    let fill = shade_in(m.fill_tag, m.fill, theme).unwrap_or(clear);
    let mut made = LineMark::new(number(m.x), number(m.y), length(m.w), length(m.h), fill);
    made.bottom = number(m.bottom);
    made.radius = length(m.radius);
    made.border_color = shade_in(m.border_tag, m.border_color, theme).unwrap_or(clear);
    made.border_width = length(m.border_width);
    made.from_right = m.flags & 1 != 0;
    made = made.mono(m.flags & 2 != 0).tabular(m.flags & 4 != 0);
    made.over_text = m.flags & 8 != 0;
    made.pinned = m.flags & 16 != 0;
    if m.label.len > 0 {
        // SAFETY: the caller's: lent with the mark.
        let label = unsafe { std::slice::from_raw_parts(m.label.at, m.label.len) };
        let color = shade_in(m.label_tag, m.label_color, theme).unwrap_or(Color(0, 0, 0, 255));
        let size = if m.label_size > 0. {
            m.label_size.clamp(1., 512.)
        } else {
            13.
        };
        made.label = Some((String::from_utf8_lossy(label).into(), color, size));
    }
    made
}

/// An input's text now, whole (untracked).
fn now_of(value: &EditorValue) -> String {
    match value {
        EditorValue::String(text) => text.with_untracked(Clone::clone),
        EditorValue::Text(text) => text.with_untracked(|text| text.to_cow().into_owned()),
    }
}

/// Tells `f` of `text`.
///
/// # Safety
/// `f`'s caller's: live as long as the view.
unsafe fn tell((f, data, user): Called<SubmitFn>, text: &str) {
    // SAFETY: the caller's.
    unsafe { f(data, user, text.as_ptr(), text.len()) }
}

/// A controlled input's text (`on_change`): `shown` while it isn't
/// focused; focused, what is being typed, each edit told to `change`
/// instead of written to `shown`, whose answer (a number formatted) waits
/// until it is left. A change to `shown` from elsewhere while it is focused
/// (a send clearing the draft) shows at once. Enter, or leaving it changed,
/// tells `commit`, and it shows `shown` again. `shown`'s next change after
/// an edit is its answer, kept in the history; any other is a new document
/// and leaves nothing to undo. As lower.rs's `controlled_input`, with the
/// listener that does that.
fn controlled(
    cx: &mut Context,
    shown: Signal<String>,
    change: Called<ChangedFn>,
    commit: Option<Called<SubmitFn>>,
    editor: &Loaded,
) -> (Signal<String>, impl FnMut(&mut EventContext) + 'static) {
    let text = cx.state(String::new());
    let runtime = cx.runtime();
    // `shown` as last seen, and whether the input is being edited.
    let latest: Rc<RefCell<String>> = Rc::default();
    let editing: Rc<std::cell::Cell<bool>> = Rc::default();
    // An edit was told to `change`: `shown`'s next change is its answer.
    let echo: Rc<std::cell::Cell<bool>> = Rc::default();
    let (t, l, e, o) = (text.clone(), latest.clone(), editing.clone(), echo.clone());
    let (from, loaded) = (shown.clone(), editor.clone());
    let mut first = true;
    cx.retain(runtime.effect(move || {
        let now = from.get();
        let changed = *l.borrow() != now;
        l.borrow_mut().clone_from(&now);
        // Its first text arrives after it mounts: no edit, or the first
        // undo would empty the field.
        if std::mem::take(&mut first)
            && !now.is_empty()
            && let Some(editor) = loaded.get()
        {
            editor.borrow_mut().load_next();
        }
        let answer = o.replace(false);
        if !e.get() || (!answer && changed) {
            if t.with_untracked(|shown| *shown != now)
                && let Some(editor) = loaded.get()
            {
                if answer {
                    editor.borrow_mut().answer_next();
                } else {
                    editor.borrow_mut().load_next();
                }
            }
            t.set(now);
        }
    }));
    let (t, l, e) = (text.clone(), latest.clone(), editing.clone());
    let (quiet, told) = (runtime.clone(), echo.clone());
    let (f, data, user) = change;
    cx.retain(runtime.effect(move || {
        let now = t.get();
        if e.get() && now != *l.borrow() {
            told.set(true);
            // SAFETY: the caller's: live as long as the view.
            quiet.untracked(|| unsafe { f(data, user, 0., RawStr::of(&now)) });
        }
    }));
    let (t, loaded) = (text.clone(), editor.clone());
    let listener = move |cx: &mut EventContext| {
        if cx.phase == EventPhase::Capture || cx.target != cx.current_target {
            return;
        }
        // What `shown` made of the edit, shown: part of that edit.
        let answered = || {
            let now = latest.borrow().clone();
            if t.with_untracked(|shown| *shown != now)
                && let Some(editor) = loaded.get()
            {
                editor.borrow_mut().answer_next();
            }
            t.set(now);
        };
        let commit_now = || {
            let typed = t.with_untracked(Clone::clone);
            if typed != *latest.borrow()
                && let Some(commit) = commit
            {
                echo.set(true);
                // SAFETY: the caller's.
                unsafe { tell(commit, &typed) };
            }
        };
        match &cx.event {
            InputEvent::Focus => editing.set(true),
            InputEvent::KeyDown {
                key: Key::Enter,
                modifiers,
                ..
            } if !modifiers.shift => {
                commit_now();
                answered();
            }
            InputEvent::Blur => {
                commit_now();
                editing.set(false);
                answered();
            }
            _ => {}
        }
    };
    (text, listener)
}

/// `on_commit` on an input bound to a state: on Enter, and on leaving it
/// changed since it was focused, as lower.rs's `state_commit`.
fn commit_of(
    value: EditorValue,
    commit: Called<SubmitFn>,
) -> impl FnMut(&mut EventContext) + 'static {
    // What it held as it was focused, or last committed.
    let mut since: Option<String> = None;
    move |cx: &mut EventContext| {
        if cx.phase == EventPhase::Capture || cx.target != cx.current_target {
            return;
        }
        match &cx.event {
            InputEvent::Focus => since = Some(now_of(&value)),
            InputEvent::KeyDown {
                key: Key::Enter,
                modifiers,
                ..
            } if !modifiers.shift => {
                let now = now_of(&value);
                // SAFETY: the caller's: live as long as the view.
                unsafe { tell(commit, &now) };
                since = Some(now);
            }
            InputEvent::Blur => {
                let now = now_of(&value);
                if since.take().is_some_and(|was| was != now) {
                    // SAFETY: as above.
                    unsafe { tell(commit, &now) };
                }
            }
            _ => {}
        }
    }
}
