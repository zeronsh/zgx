//! Text past `ui.text`: rich text (`ui.rich`, its runs `ui.span`s), made as
//! lower.rs makes a script's, and on any element selection's look and a
//! list's rows' text for copying.
//!
//! A span is a node of its own kind, its text the `native::extra::TEXT`
//! parts a text's are (literals, and states followed), its look the
//! paragraph-wide styles a text takes (`color`, `bg`, `text_size`,
//! `weight`, `bold`, `italic`, `font`, `line_height`, `underline`,
//! `underline_offset`, `p`/`px`/`py`/`pe`, `rounded`) and this area's own.
//! A paragraph's children are its runs, spans and texts alike, in order.
//!
//! Kinds `8 * kind::AREA..`, properties `0xF000 + 8 * 0x100..`: this
//! area's own, so it grows without touching another's.
use super::{Area, Made, first_extra, first_kind};
use crate::native::{
    Callback, Called, Followed, RawNode, RawProp, RawTree, RowFn, StyleFn, Tree, called, held, lit,
    str_of, tag, token,
};
use crate::node::{Lit, Prop};
use std::{ffi::c_void, rc::Rc, sync::Arc};
use zgx::{
    compose::{SpanHover, SpanIcon, TextFade, TextSpan, View, component, rich_text_signal},
    reactive::Signal,
    rich_text::{Decoration, LineStyle},
    scene::Color,
    text_layout::FontFamily,
    theme::{ThemeScope, Themed, TokenId, TokenValue},
};

/// This area's number.
pub const AREA_NUMBER: u16 = 8;

pub(super) const AREA: Area = Area {
    name: "text",
    number: AREA_NUMBER,
    kinds: &[
        ("RICH", kind::RICH),
        ("SPAN", kind::SPAN),
        ("MARKDOWN", kind::MARKDOWN),
    ],
    extras: &[
        ("STRIKE", extra::STRIKE),
        ("UNDERLINE_STYLE", extra::UNDERLINE_STYLE),
        ("UNDERLINE_COLOR", extra::UNDERLINE_COLOR),
        ("UNDERLINE_THICKNESS", extra::UNDERLINE_THICKNESS),
        ("HREF", extra::HREF),
        ("LINK_HOVER", extra::LINK_HOVER),
        ("FADE_IN", extra::FADE_IN),
        ("ICON", extra::ICON),
        ("INLINE_BOX", extra::INLINE_BOX),
        ("LANG", extra::LANG),
        ("FONT_NAME", extra::FONT_NAME),
        ("SELECTABLE", extra::SELECTABLE),
        ("SELECTION_COLOR", extra::SELECTION_COLOR),
        ("SELECTED_TEXT_COLOR", extra::SELECTED_TEXT_COLOR),
        ("SELECTION_RADIUS", extra::SELECTION_RADIUS),
        ("ROW_TEXT", extra::ROW_TEXT),
        ("MARKDOWN_BREAKS", extra::MARKDOWN_BREAKS),
        ("MARKDOWN_PATHS", extra::MARKDOWN_PATHS),
        ("MARKDOWN_HTML_MARKS", extra::MARKDOWN_HTML_MARKS),
        ("MARKDOWN_AUTOLINKS", extra::MARKDOWN_AUTOLINKS),
        ("MARKDOWN_COPY", extra::MARKDOWN_COPY),
        ("ON_SELECTION_COPY", extra::ON_SELECTION_COPY),
        ("ON_LINK_OPEN", extra::ON_LINK_OPEN),
    ],
};

/// This area's kinds.
pub mod kind {
    use super::{AREA_NUMBER, first_kind};
    const AT: u16 = first_kind(AREA_NUMBER);
    /// A paragraph of runs: its children, spans and texts, in order.
    pub const RICH: u16 = AT;
    /// A styled run of a paragraph: its `native::extra::TEXT` parts.
    pub const SPAN: u16 = AT + 1;
    /// Markdown drawn (`ui.markdown_view`): its `native::extra::TEXT`
    /// parts the markdown, a column's styles its own.
    pub const MARKDOWN: u16 = AT + 2;
}
/// This area's properties.
pub mod extra {
    use super::{AREA_NUMBER, first_extra};
    const AT: u16 = first_extra(AREA_NUMBER);
    /// A span struck through: `tag::BOOL`.
    pub const STRIKE: u16 = AT;
    /// How its underline is drawn (`word`): 0 solid, 1 double, 2 dotted,
    /// 3 dashed, 4 wavy. Underlines it.
    pub const UNDERLINE_STYLE: u16 = AT + 1;
    /// Its underline's colour, a colour or a token (`word`). Underlines it.
    pub const UNDERLINE_COLOR: u16 = AT + 2;
    /// Its underline's thickness in points. Underlines it.
    pub const UNDERLINE_THICKNESS: u16 = AT + 3;
    /// Where a span links (`tag::STR`): a link, underlined.
    pub const HREF: u16 = AT + 4;
    /// A link's look under the pointer: its text colour (`tag::COLOR` or
    /// `TOKEN`, `word`; any other tag, its own), underlined if `b` is 1.
    pub const LINK_HOVER: u16 = AT + 5;
    /// Its text fading in: `a` its start (`f64` milliseconds since the
    /// epoch), `b` how long (`f64` ms), `c` its easing's power (`f64`; 0, 2).
    pub const FADE_IN: u16 = AT + 6;
    /// An icon before its text (`tag::STR`): a file's path, or SVG markup
    /// after `"code:"` or with `slot`'s high bit; `c` its size and gap (two
    /// `f32`s, 0 for 12 and 4); `slot`'s low bits its tint's tag (`COLOR`,
    /// `TOKEN`, `BOOL` for the span's colour, 0 for none), `word` its
    /// colour or token.
    pub const ICON: u16 = AT + 7;
    /// A span kept whole on one line, as an inline box: `tag::BOOL`.
    pub const INLINE_BOX: u16 = AT + 8;
    /// The language a span is in (`tag::STR`, `"zh-TW"`).
    pub const LANG: u16 = AT + 9;
    /// A span's font family by name (`tag::STR`): `"mono"`, `"sans"`,
    /// `"serif"`, or a family's, installed or loaded.
    pub const FONT_NAME: u16 = AT + 10;
    /// Its text selectable (`tag::BOOL`), or kept out of a selection.
    pub const SELECTABLE: u16 = AT + 11;
    /// The highlight behind its selected text: a colour or a token
    /// (`word`), or followed: `tag::STATE_INT`, its value the colour's
    /// `0xRRGGBBAA`, below 0 the theme's.
    pub const SELECTION_COLOR: u16 = AT + 12;
    /// Its selected text's colour: as `SELECTION_COLOR`.
    pub const SELECTED_TEXT_COLOR: u16 = AT + 13;
    /// Its selection highlight's corner radius in points, or followed:
    /// `tag::STATE_NUM` or `tag::STATE_F32`.
    pub const SELECTION_RADIUS: u16 = AT + 14;
    /// A virtual list's row text for copying (a [`super::RowTextFn`]).
    pub const ROW_TEXT: u16 = AT + 15;
    /// Markdown's single newlines break lines (`tag::BOOL`).
    pub const MARKDOWN_BREAKS: u16 = AT + 16;
    /// Markdown's repository paths (`src/main.rs:12`) are files.
    pub const MARKDOWN_PATHS: u16 = AT + 17;
    /// Markdown's inline HTML marks (`b`, `em`, `code`, `a href`, `br`…)
    /// style their text.
    pub const MARKDOWN_HTML_MARKS: u16 = AT + 18;
    /// Markdown's autolink literals (`https://…`, `www.…`, emails) link.
    pub const MARKDOWN_AUTOLINKS: u16 = AT + 19;
    /// Markdown's code blocks have a Copy button (`tag::BOOL`, true unless
    /// given).
    pub const MARKDOWN_COPY: u16 = AT + 20;
    /// A copy out of a selectable region, heard whole (a
    /// [`super::SelectionCopyFn`]): its text and HTML, the ids its text
    /// nodes are in and the list rows it spans.
    pub const ON_SELECTION_COPY: u16 = AT + 21;
    /// Asked before a link in the subtree's text opens (a
    /// [`super::LinkOpenFn`]): false leaves it unopened.
    pub const ON_LINK_OPEN: u16 = AT + 22;
}

/// `ON_LINK_OPEN`'s function: told the URL (lent for the call), whether it
/// may open.
pub type LinkOpenFn =
    unsafe extern "C" fn(data: *mut c_void, user: *mut c_void, url: crate::native::RawStr) -> bool;

/// `ON_LINK_OPEN`'s view: a link guard over it, asked with any further out
/// (both must let a link open).
#[cold]
#[inline(never)]
fn link_guarded(view: View, f: LinkOpenFn, data: *mut c_void, user: *mut c_void) -> View {
    use zgx::platform::LinkGuard;
    zgx::compose::provide_with(
        move |cx| {
            let outer = cx.try_service::<LinkGuard>();
            LinkGuard(std::rc::Rc::new(move |url: &str| {
                let raw = crate::native::RawStr {
                    at: url.as_ptr(),
                    len: url.len(),
                };
                // SAFETY: the function given with its words; the URL lent
                // for the call.
                let own = unsafe { f(data, user, raw) };
                own && outer.as_ref().is_none_or(|outer| (outer.0)(url))
            }))
        },
        view,
    )
}

/// A copy out of a selectable region, as `ON_SELECTION_COPY` hears it, lent
/// for the call: its plain text and HTML as they would go on the clipboard;
/// for each text node it spans, in order, the id of the element it is in
/// (its own, or the nearest around it inside the region; empty for none);
/// and for each virtual list it spans, its id (empty for none) and its
/// first and last rows (from 0), mounted or not.
#[repr(C)]
pub struct RawSelectionCopy {
    pub text: crate::native::RawStr,
    pub html: crate::native::RawStr,
    pub leaves: *const crate::native::RawStr,
    pub leaves_len: usize,
    pub rows: *const RawSelectedRows,
    pub rows_len: usize,
}
/// A virtual list's rows a copy spans (`RawSelectionCopy::rows`).
#[repr(C)]
pub struct RawSelectedRows {
    pub list: crate::native::RawStr,
    pub first: u64,
    pub last: u64,
}
/// A copy's handler (`ON_SELECTION_COPY`): it writes what goes on the
/// clipboard into `out` with `events::copy_answer` and returns true, or
/// returns false for the selection's own text and HTML.
pub type SelectionCopyFn = unsafe extern "C" fn(
    data: *mut c_void,
    user: *mut c_void,
    request: *const RawSelectionCopy,
    out: *mut c_void,
) -> bool;

thread_local! {
    /// The trees the host mounted (`mounted`): where a copy finds the
    /// ids its text is in.
    static MOUNTED: std::cell::RefCell<Vec<zgx::compose::ViewHandle>> =
        const { std::cell::RefCell::new(Vec::new()) };
}
/// Keeps `handle`, a tree the host (zgx-c) mounted, for a copy to find the
/// ids its text is in; lets go of those no longer mounted.
#[doc(hidden)]
pub fn mounted(handle: zgx::compose::ViewHandle) {
    MOUNTED.with_borrow_mut(|all| {
        all.retain(zgx::compose::ViewHandle::is_mounted);
        all.push(handle);
    });
}
/// The id of the element `leaf` is in: its own, else the nearest with one
/// around it inside `region` (its own counting where `with_region`).
fn leaf_id(
    ids: &rustc_hash::FxHashMap<zgx::scene::NodeId, String>,
    request: &zgx::widgets::SelectionCopyRequest,
    leaf: zgx::scene::NodeId,
    with_region: bool,
) -> Option<String> {
    let scene = request.ui.scene.borrow();
    let mut node = Some(leaf);
    while let Some(at) = node {
        if at == request.region && !with_region {
            break;
        }
        if let Some(id) = ids.get(&at) {
            return Some(id.clone());
        }
        if at == request.region {
            break;
        }
        node = scene.parent(at);
    }
    None
}
/// `ON_SELECTION_COPY`'s view: the request read and lent whole.
#[cold]
#[inline(never)]
fn selection_copy(view: View, f: SelectionCopyFn, data: *mut c_void, user: *mut c_void) -> View {
    use crate::native::RawStr;
    let lend = |s: &str| RawStr {
        at: s.as_ptr(),
        len: s.len(),
    };
    view.on_selection_copy(move |request| {
        // Every mounted element with an id, by its node: read once a copy.
        let ids: rustc_hash::FxHashMap<_, _> =
            MOUNTED.with_borrow(|all| all.iter().flat_map(|h| h.ids()).collect());
        let leaves: Vec<Option<String>> = (request.leaves.iter())
            .map(|leaf| leaf_id(&ids, request, *leaf, false))
            .collect();
        let lists: Vec<Option<String>> = (request.rows.iter())
            .map(|span| leaf_id(&ids, request, span.list, true))
            .collect();
        let raw_leaves: Vec<RawStr> = leaves
            .iter()
            .map(|id| lend(id.as_deref().unwrap_or("")))
            .collect();
        let raw_rows: Vec<RawSelectedRows> = (request.rows.iter().zip(&lists))
            .map(|(span, list)| RawSelectedRows {
                list: lend(list.as_deref().unwrap_or("")),
                first: span.first as u64,
                last: span.last as u64,
            })
            .collect();
        let raw = RawSelectionCopy {
            text: lend(request.text),
            html: lend(request.html),
            leaves: raw_leaves.as_ptr(),
            leaves_len: raw_leaves.len(),
            rows: raw_rows.as_ptr(),
            rows_len: raw_rows.len(),
        };
        let mut answer: Option<zgx::widgets::ClipboardContent> = None;
        let out = (&raw mut answer).cast::<c_void>();
        // SAFETY: the caller's: `f` takes `data` and `user`; what it is lent
        // lives through the call.
        let answered = unsafe { f(data, user, &raw, out) };
        answer.filter(|_| answered)
    })
}

/// A list's row `index`'s plain text: its bytes, `len` long, lent until
/// the next call, or null past its end.
pub type RowTextFn = unsafe extern "C" fn(
    data: *mut c_void,
    user: *mut c_void,
    index: u64,
    len: *mut usize,
) -> *const u8;

/// The view of a node of one of this area's kinds.
///
/// # Safety
/// As [`crate::native::build`]'s.
pub(super) unsafe fn made<const COMPOSED: bool>(
    tree: &Tree,
    at: usize,
    raw: &RawNode,
    own: &[RawProp],
) -> Option<Made> {
    match raw.kind {
        kind::MARKDOWN => {
            let markdown = MARKDOWN.get();
            debug_assert!(
                markdown.is_some(),
                "zgx markdown drawn before it was enabled (zgx-c's zgx_markdown_view_on)"
            );
            Some(Made {
                // SAFETY: the caller's.
                view: unsafe { (markdown?)(own) },
                kids_made: true,
            })
        }
        // SAFETY: the caller's.
        kind::RICH => Some(Made {
            view: unsafe { rich_of(tree, at, raw) },
            kids_made: true,
        }),
        // A span outside a paragraph: a paragraph of it alone.
        kind::SPAN => {
            // SAFETY: the caller's.
            let run = unsafe { Run::of(props_of(tree, raw)) };
            Some(Made {
                view: paragraph(vec![run]),
                kids_made: true,
            })
        }
        _ => None,
    }
}

/// What draws markdown (`markdown_of`), once an app has asked for it
/// (`enable_markdown`): the parser and its tables (pulldown-cmark's HTML
/// entities, thousands of pointers relocated as a process starts) are
/// linked only into an app that draws markdown, as an area is.
static MARKDOWN: std::sync::OnceLock<unsafe fn(&[RawProp]) -> View> = std::sync::OnceLock::new();

/// Makes markdown nodes (`kind::MARKDOWN`) draw: called before an app
/// first builds one (zgx-c's `zgx_markdown_view_on`; the Odin bindings'
/// `markdown_view` does). An app that never calls it doesn't link the
/// markdown parser.
#[doc(hidden)]
pub fn enable_markdown() {
    let _ = MARKDOWN.set(markdown_of);
}

/// Markdown drawn as `ui.markdown_view` draws it: its text the node's
/// parts (followed), its options its flags; selectable, as prose is,
/// unless it says otherwise (`apply`).
///
/// # Safety
/// As [`crate::native::build`]'s.
unsafe fn markdown_of(own: &[RawProp]) -> View {
    use crate::markdown::view::{Source, ViewOptions, view};
    // SAFETY: the caller's.
    let run = unsafe { Run::of(own) };
    let flag = |prop: u16, default: bool| {
        own.iter()
            .rev()
            .find(|p| p.prop == prop)
            .map_or(default, on)
    };
    let options = ViewOptions {
        parse: crate::markdown::Options {
            breaks: flag(extra::MARKDOWN_BREAKS, false),
            paths: flag(extra::MARKDOWN_PATHS, false),
            html_marks: flag(extra::MARKDOWN_HTML_MARKS, false),
            autolinks: flag(extra::MARKDOWN_AUTOLINKS, false),
            code: None,
        },
        copy: flag(extra::MARKDOWN_COPY, true),
    };
    view(move || Source::Made(run.text()), options).selectable(true)
}

/// A node's own properties.
fn props_of<'a>(tree: &Tree<'a>, raw: &RawNode) -> &'a [RawProp] {
    let start = raw.props as usize;
    (tree.props)
        .get(start..start.saturating_add(raw.props_len as usize))
        .unwrap_or(&[])
}

/// A paragraph of node `at`'s children.
///
/// # Safety
/// As [`crate::native::build`]'s.
unsafe fn rich_of(tree: &Tree, at: usize, raw: &RawNode) -> View {
    let range = raw.kids as usize..(raw.kids as usize).saturating_add(raw.kids_len as usize);
    let mut runs = Vec::new();
    for &kid in tree.kids.get(range).unwrap_or(&[]) {
        let kid = kid as usize;
        if kid >= at {
            continue;
        }
        let node = &tree.nodes[kid];
        if matches!(node.kind, kind::SPAN | crate::native::kind::TEXT) {
            // SAFETY: the caller's.
            runs.push(unsafe { Run::of(props_of(tree, node)) });
        }
    }
    paragraph(runs)
}

/// A paragraph of `runs`, followed as the states they read change; where
/// one takes a theme's number or font, in its theme.
fn paragraph(runs: Vec<Run>) -> View {
    let runs: Rc<[Run]> = runs.into();
    if !runs.iter().any(Run::themed) {
        return rich_text_signal(move || runs.iter().map(|run| run.span(None)).collect());
    }
    component(move |cx| {
        let (runs, theme) = (runs.clone(), cx.theme());
        rich_text_signal(move || runs.iter().map(|run| run.span(Some(&theme))).collect())
    })
}

/// A part of a run's text.
enum Part {
    Str(Box<str>),
    Int(Signal<i64>),
    Num(Signal<f64>),
    Text(Signal<String>),
}

/// A number written, or a theme's.
#[derive(Clone, Copy)]
enum Num {
    Value(f32),
    Token(TokenId),
}
impl Num {
    fn of(lit: &Lit) -> Option<Self> {
        match *lit {
            Lit::Num(n) => Some(Num::Value(n)),
            Lit::Token(t) => Some(Num::Token(t)),
            _ => None,
        }
    }
    fn get(self, theme: Option<&ThemeScope>) -> Option<f32> {
        match self {
            Num::Value(n) => Some(n),
            Num::Token(t) => match theme?.get(t) {
                TokenValue::Number(n) => Some(n),
                _ => None,
            },
        }
    }
}
fn color(lit: &Lit) -> Option<Themed<Color>> {
    match *lit {
        Lit::Color(c) => Some(Themed::Value(c)),
        Lit::Token(t) => Some(Themed::Token(t)),
        _ => None,
    }
}
/// A colour or a token in `word`, as `tag` says.
fn color_in(tag: u8, word: u32) -> Option<Themed<Color>> {
    match tag {
        tag::COLOR => {
            let [r, g, b, a] = word.to_be_bytes();
            Some(Themed::Value(Color(r, g, b, a)))
        }
        tag::TOKEN => token(word).map(Themed::Token),
        _ => None,
    }
}
fn font_family(name: &str) -> FontFamily {
    match name {
        "mono" | "monospace" => FontFamily::Monospace,
        "sans" | "sans-serif" => FontFamily::SansSerif,
        "serif" => FontFamily::Serif,
        name => FontFamily::Named(name.into()),
    }
}
fn number(p: &RawProp) -> Option<f32> {
    (p.tag == tag::NUM).then(|| f64::from_bits(p.a) as f32)
}
fn on(p: &RawProp) -> bool {
    p.tag == tag::BOOL && p.word != 0
}

/// A font named, or a theme's.
#[derive(Clone)]
enum Font {
    Family(FontFamily),
    Token(TokenId),
}

/// One run of a paragraph, as its node says: read once, its states and
/// tokens as it is made.
#[derive(Default)]
struct Run {
    parts: Vec<Part>,
    color: Option<Themed<Color>>,
    bg: Option<Themed<Color>>,
    size: Option<Num>,
    weight: Option<Num>,
    line_height: Option<Num>,
    padding: [Option<Num>; 3],
    radius: Option<Num>,
    font: Option<Font>,
    bold: bool,
    italic: bool,
    underline: Option<bool>,
    strike: bool,
    boxed: bool,
    underline_offset: Option<f32>,
    underline_style: Option<LineStyle>,
    underline_color: Option<Themed<Color>>,
    underline_thickness: Option<f32>,
    lang: Option<Box<str>>,
    label: Option<Arc<str>>,
    href: Option<Arc<str>>,
    hover: Option<SpanHover>,
    fade: Option<TextFade>,
    icon: Option<SpanIcon>,
    click: Option<Called<Callback>>,
    menu: Option<Called<RowFn>>,
    /// Its styles given as states or procs (`ui.color(shade)`), read as
    /// its paragraph is made, so the paragraph follows them.
    followed: Vec<Followed>,
}
impl Run {
    /// # Safety
    /// As [`crate::native::build`]'s.
    unsafe fn of(own: &[RawProp]) -> Self {
        let mut run = Run::default();
        let mut hover = None;
        for p in own {
            match p.prop {
                crate::native::extra::TEXT => run.parts.push(match p.tag {
                    // SAFETY (each): the caller's.
                    tag::STR => Part::Str(unsafe { str_of(p) }.into()),
                    tag::STATE_INT => Part::Int(unsafe { held(p.a) }),
                    tag::STATE_NUM => Part::Num(unsafe { held(p.a) }),
                    tag::STATE_STR => Part::Text(unsafe { held(p.a) }),
                    _ => continue,
                }),
                crate::native::extra::ON_CLICK if p.tag == tag::FN && p.a != 0 => {
                    // SAFETY: a function of this type, the caller's.
                    let f: Callback =
                        unsafe { std::mem::transmute::<usize, Callback>(p.a as usize) };
                    run.click = Some(called(f, p));
                }
                // SAFETY: the caller's.
                crate::native::extra::LABEL if p.tag == tag::STR => {
                    run.label = Some(unsafe { str_of(p) }.into())
                }
                super::overlays::extra::CONTEXT_MENU if p.tag == tag::FN && p.a != 0 => {
                    // SAFETY: a function of this type, the caller's.
                    let f: RowFn = unsafe { std::mem::transmute::<usize, RowFn>(p.a as usize) };
                    run.menu = Some(called(f, p));
                }
                extra::STRIKE => run.strike = on(p),
                extra::INLINE_BOX => run.boxed = on(p),
                extra::UNDERLINE_STYLE => {
                    run.underline_style = Some(match p.word {
                        1 => LineStyle::Double,
                        2 => LineStyle::Dotted,
                        3 => LineStyle::Dashed,
                        4 => LineStyle::Wavy,
                        _ => LineStyle::Solid,
                    })
                }
                extra::UNDERLINE_COLOR => run.underline_color = color_in(p.tag, p.word),
                extra::UNDERLINE_THICKNESS => run.underline_thickness = number(p),
                // SAFETY (each): the caller's.
                extra::HREF if p.tag == tag::STR => run.href = Some(unsafe { str_of(p) }.into()),
                extra::LANG if p.tag == tag::STR => run.lang = Some(unsafe { str_of(p) }.into()),
                extra::FONT_NAME if p.tag == tag::STR => {
                    run.font = Some(Font::Family(font_family(unsafe { str_of(p) })))
                }
                extra::LINK_HOVER => hover = Some((color_in(p.tag, p.word), p.b == 1)),
                extra::FADE_IN => {
                    let power = f64::from_bits(p.c);
                    run.fade = Some(TextFade {
                        start: f64::from_bits(p.a),
                        ms: f64::from_bits(p.b) as f32,
                        power: if power > 0. { power as f32 } else { 2. },
                    })
                }
                // SAFETY: the caller's.
                extra::ICON if p.tag == tag::STR => run.icon = unsafe { icon(p) },
                crate::native::extra::FOLLOW if p.tag == tag::FN && p.a != 0 => {
                    // SAFETY: a function of this type, the caller's.
                    let f = unsafe { std::mem::transmute::<usize, StyleFn>(p.a as usize) };
                    run.followed.push(Followed::Given(called(f, p)));
                }
                prop => {
                    let Some(prop) = Prop::ALL.get(prop as usize) else {
                        continue;
                    };
                    // SAFETY: the caller's.
                    if let Some(state) = unsafe { Followed::of(*prop, p) } {
                        run.followed.push(state);
                        continue;
                    }
                    run.set(*prop, p);
                }
            }
        }
        if let Some((color, underlined)) = hover {
            run.hover = Some(SpanHover {
                underline: underlined.then(|| run.decoration()),
                text_color: color,
            });
        }
        run
    }

    /// Style `prop` as `p` gives it.
    fn set(&mut self, prop: Prop, p: &RawProp) {
        match lit(p) {
            Some(lit) => self.set_lit(prop, lit),
            None => self.unset(prop),
        }
    }

    /// Style `prop` unset: a followed one's, before its value now.
    fn unset(&mut self, prop: Prop) {
        match prop {
            Prop::TextColor => self.color = None,
            Prop::Bg => self.bg = None,
            Prop::TextSize => self.size = None,
            Prop::Weight => self.weight = None,
            Prop::LineHeight => self.line_height = None,
            Prop::Rounded => self.radius = None,
            Prop::P => self.padding = [None, None, self.padding[2]],
            Prop::Px => self.padding[0] = None,
            Prop::Py => self.padding[1] = None,
            Prop::Pe => self.padding[2] = None,
            Prop::Bold => self.bold = false,
            Prop::Italic => self.italic = false,
            Prop::Underline => self.underline = None,
            Prop::UnderlineOffset => self.underline_offset = None,
            Prop::Font => self.font = None,
            _ => {}
        }
    }

    /// Style `prop` as `lit`.
    fn set_lit(&mut self, prop: Prop, lit: Lit) {
        let num = Num::of;
        let on = matches!(lit, Lit::Bool(true));
        match prop {
            Prop::TextColor => self.color = color(&lit),
            Prop::Bg => self.bg = color(&lit),
            Prop::TextSize => self.size = num(&lit),
            Prop::Weight => self.weight = num(&lit),
            Prop::LineHeight => self.line_height = num(&lit),
            Prop::Rounded => self.radius = num(&lit),
            Prop::P => self.padding = [num(&lit), num(&lit), None],
            Prop::Px => self.padding[0] = num(&lit),
            Prop::Py => self.padding[1] = num(&lit),
            Prop::Pe => self.padding[2] = num(&lit),
            Prop::Bold => self.bold = on,
            Prop::Italic => self.italic = on,
            Prop::Underline => self.underline = Some(on),
            Prop::UnderlineOffset => {
                self.underline_offset = match lit {
                    Lit::Num(n) => Some(n),
                    _ => None,
                }
            }
            Prop::Font => {
                if let Lit::Token(t) = lit {
                    self.font = Some(Font::Token(t));
                }
            }
            _ => {}
        }
    }

    /// Whether it reads a theme's number or font.
    fn themed(&self) -> bool {
        let token = |n: &Option<Num>| matches!(n, Some(Num::Token(_)));
        [self.size, self.weight, self.line_height, self.radius]
            .iter()
            .chain(&self.padding)
            .any(token)
            || matches!(self.font, Some(Font::Token(_)))
            // A proc's may give a token.
            || self.followed.iter().any(|f| matches!(f, Followed::Given(_)))
    }

    fn decoration(&self) -> Decoration {
        let d = Decoration::new(self.underline_thickness.unwrap_or(1.))
            .line(self.underline_style.unwrap_or_default());
        match self.underline_offset {
            Some(offset) => d.offset(offset),
            None => d,
        }
    }

    /// Its text now (tracked).
    fn text(&self) -> String {
        use std::fmt::Write;
        if let [Part::Str(only)] = self.parts.as_slice() {
            return only.to_string();
        }
        let mut out = String::new();
        for part in &self.parts {
            match part {
                Part::Str(s) => out.push_str(s),
                Part::Int(n) => {
                    let _ = write!(out, "{}", n.get());
                }
                Part::Num(n) => {
                    let _ = write!(out, "{}", crate::Value::Num(n.get()));
                }
                Part::Text(t) => t.with(|t| out.push_str(t)),
            }
        }
        out
    }

    /// Its span now, its tokens' numbers and fonts `theme`'s, its followed
    /// styles' values read (tracked) where it has any.
    fn span(&self, theme: Option<&ThemeScope>) -> TextSpan {
        if self.followed.is_empty() {
            return self.span_as(self, theme);
        }
        let mut look = self.look();
        for f in &self.followed {
            if let Some(prop) = f.prop() {
                look.unset(prop);
            }
            if let Some((prop, lit)) = f.now() {
                look.set_lit(prop, lit);
            }
        }
        self.span_as(&look, theme)
    }

    /// Its styles alone, to set its followed ones' values on.
    fn look(&self) -> Run {
        Run {
            color: self.color,
            bg: self.bg,
            size: self.size,
            weight: self.weight,
            line_height: self.line_height,
            padding: self.padding,
            radius: self.radius,
            font: self.font.clone(),
            bold: self.bold,
            italic: self.italic,
            underline: self.underline,
            underline_offset: self.underline_offset,
            underline_style: self.underline_style,
            underline_color: self.underline_color,
            underline_thickness: self.underline_thickness,
            ..Run::default()
        }
    }

    /// Its span, styled as `look` is.
    fn span_as(&self, look: &Run, theme: Option<&ThemeScope>) -> TextSpan {
        let num = |n: Option<Num>| n.and_then(|n| n.get(theme));
        let mut out = zgx::compose::text_span(self.text());
        if let Some(c) = look.color {
            out = out.text_color(c);
        }
        if let Some(c) = look.bg {
            out = out.background(c);
        }
        if let Some(s) = num(look.size) {
            out = out.text_size(s);
        }
        match (num(look.weight), look.bold) {
            (Some(w), _) => out = out.font_weight(w as u16),
            (None, true) => out = out.font_weight(700),
            _ => {}
        }
        if look.italic {
            out = out.italic(true);
        }
        if let Some(h) = num(look.line_height) {
            out = out.line_height(h);
        }
        match &look.font {
            Some(Font::Family(f)) => out = out.font_family(f.clone()),
            Some(Font::Token(t)) => {
                if let Some(TokenValue::Font(f)) = theme.map(|theme| theme.get(*t)) {
                    out = out.font_family(f);
                }
            }
            None => {}
        }
        if let Some(lang) = &self.lang {
            out = out.lang(&**lang);
        }
        let decorated = look.underline_style.is_some()
            || look.underline_color.is_some()
            || look.underline_thickness.is_some();
        if look.underline == Some(true) || (decorated && look.underline != Some(false)) {
            out = out.underline(look.decoration());
        }
        if let Some(c) = look.underline_color {
            out = out.underline_color(c);
        }
        if self.strike {
            out = out.strikethrough(Default::default());
        }
        let [across, down, end] = look.padding.map(num);
        if across.is_some() || down.is_some() {
            out = out.padding(across.unwrap_or(0.), down.unwrap_or(0.));
        }
        if let Some(end) = end {
            out = out.padding_end(end);
        }
        if let Some(r) = num(look.radius).filter(|r| *r > 0.) {
            out = out.radius(r);
        }
        if self.boxed {
            out = out.inline_box();
        }
        if let Some(hover) = self.hover.clone() {
            out = out.hover(hover);
        }
        if let Some(fade) = self.fade {
            out = out.fade_in(fade);
        }
        if let Some(icon) = &self.icon {
            out = out.icon(icon.clone());
        }
        if let Some((f, data, user)) = self.click {
            // SAFETY: the caller's: live as long as the view.
            out = out.on_click(move || unsafe { f(data, user) });
            if self.underline == Some(false) {
                out = out.no_underline();
            }
        }
        if let Some((f, data, user)) = self.menu {
            out = out.context_menu(move |_| {
                let mut out = RawTree::EMPTY;
                // SAFETY: the caller's: a whole tree written, or none.
                unsafe {
                    f(data, user, 0, &mut out);
                    super::overlays::items(&out)
                }
            });
        }
        if let Some(label) = &self.label {
            out = out.label(label.clone());
        }
        if let Some(href) = &self.href {
            out = out.href(href.clone());
            if self.underline == Some(false) {
                out = out.no_underline();
            }
        }
        out
    }
}

/// A span's icon, from its `ICON` property.
///
/// # Safety
/// As [`crate::native::build`]'s.
unsafe fn icon(p: &RawProp) -> Option<SpanIcon> {
    // SAFETY: the caller's.
    let src = unsafe { str_of(p) };
    // Its markup, with `slot`'s high bit.
    let src = match p.slot & 0x80 != 0 {
        true => std::borrow::Cow::Owned(format!("code:{src}")),
        false => std::borrow::Cow::Borrowed(src),
    };
    let svg = match super::media::load_svg(&src) {
        Ok(svg) => svg,
        Err(why) => {
            eprintln!("ui.span icon: {why}");
            return None;
        }
    };
    let (size, gap) = super::media::pair(p.c);
    // In the span's colour: the SVG's `currentColor`, untinted.
    let current = p.slot & 0x7F == tag::BOOL;
    let tint = color_in(p.slot & 0x7F, p.word);
    Some(SpanIcon {
        svg: match current {
            true => Arc::new(svg.current_color()),
            false => svg,
        },
        size: if size > 0. { size } else { 12. },
        gap: if gap > 0. { gap } else { 4. },
        tint,
        bg: None,
        radius: 0.,
        pad: 0.,
    })
}

/// A selection colour read where its view is: the theme's, or a state's
/// `0xRRGGBBAA` (below 0, the theme's own), followed.
enum Hue {
    Token(TokenId),
    State(Signal<i64>),
}

/// `view` given this area's properties among its node's (`own`).
///
/// # Safety
/// As [`crate::native::build`]'s.
pub(super) unsafe fn apply(mut view: View, own: &[RawProp], kind: u16) -> View {
    let mut tokens: Vec<(u16, Hue)> = Vec::new();
    for p in own {
        match p.prop {
            extra::SELECTABLE => view = view.selectable(on(p)),
            extra::ON_SELECTION_COPY if p.tag == tag::FN && p.a != 0 => {
                // SAFETY: a function of this type, the caller's.
                let f: SelectionCopyFn =
                    unsafe { std::mem::transmute::<usize, SelectionCopyFn>(p.a as usize) };
                let (data, user) = (p.b as usize as *mut c_void, p.c as usize as *mut c_void);
                view = selection_copy(view, f, data, user);
            }
            extra::ON_LINK_OPEN if p.tag == tag::FN && p.a != 0 => {
                // SAFETY: a function of this type, the caller's.
                let f: LinkOpenFn =
                    unsafe { std::mem::transmute::<usize, LinkOpenFn>(p.a as usize) };
                let (data, user) = (p.b as usize as *mut c_void, p.c as usize as *mut c_void);
                view = link_guarded(view, f, data, user);
            }
            // Following a state (SAFETY, each: the caller's live state).
            extra::SELECTION_RADIUS if p.tag == tag::STATE_NUM && p.a != 0 => {
                let r = unsafe { crate::native::held::<f64>(p.a) };
                view = view.selection_radius_when(move || r.get() as f32);
            }
            extra::SELECTION_RADIUS if p.tag == tag::STATE_F32 && p.a != 0 => {
                let r = unsafe { crate::native::held::<f32>(p.a) };
                view = view.selection_radius_when(move || r.get());
            }
            extra::SELECTION_RADIUS => {
                if let Some(r) = number(p) {
                    view = view.selection_radius(r);
                }
            }
            extra::SELECTION_COLOR | extra::SELECTED_TEXT_COLOR => match color_in(p.tag, p.word) {
                Some(Themed::Value(c)) if p.prop == extra::SELECTION_COLOR => {
                    view = view.selection_color(c)
                }
                Some(Themed::Value(c)) => view = view.selected_text_color(c),
                Some(Themed::Token(t)) => tokens.push((p.prop, Hue::Token(t))),
                // SAFETY: the caller's.
                None if p.tag == tag::STATE_INT && p.a != 0 => {
                    tokens.push((p.prop, Hue::State(unsafe { held(p.a) })));
                }
                None => {}
            },
            // A virtual list's alone (a list with no offset is a column).
            extra::ROW_TEXT if p.tag == tag::FN && p.a != 0 && super::is_list(&view, kind) => {
                // SAFETY: a function of this type, the caller's.
                let f: RowTextFn = unsafe { std::mem::transmute::<usize, RowTextFn>(p.a as usize) };
                let (f, data, user) = called(f, p);
                view = view.row_text(move |index| {
                    let mut len = 0;
                    // SAFETY: the caller's: `len` bytes, lent for the call.
                    let at = unsafe { f(data, user, index as u64, &mut len) };
                    (!at.is_null()).then(|| {
                        // SAFETY: as above.
                        let bytes = unsafe { std::slice::from_raw_parts(at, len) };
                        String::from_utf8_lossy(bytes).into_owned()
                    })
                });
            }
            _ => {}
        }
    }
    if tokens.is_empty() {
        return view;
    }
    // Theme colours: read where the view is, followed.
    let mut view = Some(view);
    component(move |cx| {
        let mut view = view.take().unwrap_or_else(zgx::compose::div);
        for (prop, hue) in tokens {
            let theme = cx.theme();
            let color = move || {
                let t = match &hue {
                    Hue::Token(t) => *t,
                    Hue::State(s) => {
                        let n = s.get();
                        if n >= 0 {
                            let [r, g, b, a] = (n as u32).to_be_bytes();
                            return Color(r, g, b, a);
                        }
                        match prop {
                            extra::SELECTION_COLOR => zgx::theme::tok::SELECTION.into(),
                            _ => zgx::theme::tok::SELECTION_TEXT.into(),
                        }
                    }
                };
                theme.get(t).color().unwrap_or(Color(0, 0, 0, 0))
            };
            view = match prop {
                extra::SELECTION_COLOR => view.selection_color_when(color),
                _ => view.selected_text_color_when(color),
            };
        }
        view
    })
}
