//! An input's options past its value, label and placeholder (Luau's
//! `ui.input` and `ui.textarea` props, Rust's editor `View` methods): its
//! caret and placeholder colours, password and read-only fields, spelling,
//! what Tab inserts, a code editor's line numbers and current line, where
//! its caret and first line are, and a controlled input's `on_change` and
//! `on_commit`, as lower.rs makes a script's.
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
use std::{cell::RefCell, ffi::c_void, rc::Rc};
use zgx::{
    compose::{Context, View},
    input::{EventContext, EventPhase, InputEvent, Key},
    reactive::Signal,
    rich_text::LineStyle,
    scene::Color,
    text_edit::{InputMode, TextEditor},
    theme::{ThemeScope, TokenId, tok},
    widgets::{EditorUnderline, LineInset, LineMark, SpanStyle},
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
unsafe fn as_given(view: View, _: &[RawProp], _: u16) -> View {
    view
}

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
            super::controls::extra::ON_CHANGE if p.tag == tag::FN && p.a != 0 => {
                // SAFETY: as above.
                let f = unsafe { std::mem::transmute::<usize, ChangedFn>(p.a as usize) };
                o.change = Some(called(f, p));
            }
            _ => {}
        }
    }
    Some(Box::new(o))
}

/// The editor an input makes, once mounted: what a controlled input's
/// value tells as it changes (an answer to an edit, or a new document).
type Loaded = Rc<std::cell::OnceCell<Rc<RefCell<TextEditor>>>>;

impl super::Editor for Options {
    fn build(
        mut self: Box<Self>,
        cx: &mut Context,
        value: Signal<String>,
        base: Box<dyn FnOnce(Signal<String>) -> View>,
    ) -> View {
        let loaded = Loaded::default();
        let (text, controlled) = match self.change.take() {
            Some(change) => {
                let (text, listener) = controlled(cx, value, change, self.commit.take(), &loaded);
                (text, Some(listener))
            }
            None => (value, None),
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
fn code(mut view: View, o: &mut Options, text: &Signal<String>, theme: &Rc<ThemeScope>) -> View {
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
            let (found, _) = text.with(|text| {
                crate::value::find_all(&[text.as_bytes()], query.as_bytes(), case, find.limit)
            });
            (found.into_iter().enumerate())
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
    view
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
    value: Signal<String>,
    commit: Called<SubmitFn>,
) -> impl FnMut(&mut EventContext) + 'static {
    // What it held as it was focused, or last committed.
    let mut since: Option<String> = None;
    move |cx: &mut EventContext| {
        if cx.phase == EventPhase::Capture || cx.target != cx.current_target {
            return;
        }
        match &cx.event {
            InputEvent::Focus => since = Some(value.with_untracked(Clone::clone)),
            InputEvent::KeyDown {
                key: Key::Enter,
                modifiers,
                ..
            } if !modifiers.shift => {
                let now = value.with_untracked(Clone::clone);
                // SAFETY: the caller's: live as long as the view.
                unsafe { tell(commit, &now) };
                since = Some(now);
            }
            InputEvent::Blur => {
                let now = value.with_untracked(Clone::clone);
                if since.take().is_some_and(|was| was != now) {
                    // SAFETY: as above.
                    unsafe { tell(commit, &now) };
                }
            }
            _ => {}
        }
    }
}
