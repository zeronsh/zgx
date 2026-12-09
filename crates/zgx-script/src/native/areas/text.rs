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
    Callback, Called, RawNode, RawProp, RawTree, RowFn, Tree, called, held, lit, str_of, tag, token,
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
    kinds: &[("RICH", kind::RICH), ("SPAN", kind::SPAN)],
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
    /// The highlight behind its selected text: a colour or a token (`word`).
    pub const SELECTION_COLOR: u16 = AT + 12;
    /// Its selected text's colour: a colour or a token (`word`).
    pub const SELECTED_TEXT_COLOR: u16 = AT + 13;
    /// Its selection highlight's corner radius in points.
    pub const SELECTION_RADIUS: u16 = AT + 14;
    /// A virtual list's row text for copying (a [`super::RowTextFn`]).
    pub const ROW_TEXT: u16 = AT + 15;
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
    _own: &[RawProp],
) -> Option<Made> {
    match raw.kind {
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
    fn of(p: &RawProp) -> Option<Self> {
        match lit(p)? {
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
fn color(p: &RawProp) -> Option<Themed<Color>> {
    match lit(p)? {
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
                prop => {
                    let Some(prop) = Prop::ALL.get(prop as usize) else {
                        continue;
                    };
                    match prop {
                        Prop::TextColor => run.color = color(p),
                        Prop::Bg => run.bg = color(p),
                        Prop::TextSize => run.size = Num::of(p),
                        Prop::Weight => run.weight = Num::of(p),
                        Prop::LineHeight => run.line_height = Num::of(p),
                        Prop::Rounded => run.radius = Num::of(p),
                        Prop::P => run.padding = [Num::of(p), Num::of(p), None],
                        Prop::Px => run.padding[0] = Num::of(p),
                        Prop::Py => run.padding[1] = Num::of(p),
                        Prop::Pe => run.padding[2] = Num::of(p),
                        Prop::Bold => run.bold = on(p),
                        Prop::Italic => run.italic = on(p),
                        Prop::Underline => run.underline = Some(on(p)),
                        Prop::UnderlineOffset => run.underline_offset = number(p),
                        Prop::Font => {
                            if let Some(Lit::Token(t)) = lit(p) {
                                run.font = Some(Font::Token(t));
                            }
                        }
                        _ => {}
                    }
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

    /// Whether it reads a theme's number or font.
    fn themed(&self) -> bool {
        let token = |n: &Option<Num>| matches!(n, Some(Num::Token(_)));
        [self.size, self.weight, self.line_height, self.radius]
            .iter()
            .chain(&self.padding)
            .any(token)
            || matches!(self.font, Some(Font::Token(_)))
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

    /// Its span now, its tokens' numbers and fonts `theme`'s.
    fn span(&self, theme: Option<&ThemeScope>) -> TextSpan {
        let num = |n: Option<Num>| n.and_then(|n| n.get(theme));
        let mut out = zgx::compose::text_span(self.text());
        if let Some(c) = self.color {
            out = out.text_color(c);
        }
        if let Some(c) = self.bg {
            out = out.background(c);
        }
        if let Some(s) = num(self.size) {
            out = out.text_size(s);
        }
        match (num(self.weight), self.bold) {
            (Some(w), _) => out = out.font_weight(w as u16),
            (None, true) => out = out.font_weight(700),
            _ => {}
        }
        if self.italic {
            out = out.italic(true);
        }
        if let Some(h) = num(self.line_height) {
            out = out.line_height(h);
        }
        match &self.font {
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
        let decorated = self.underline_style.is_some()
            || self.underline_color.is_some()
            || self.underline_thickness.is_some();
        if self.underline == Some(true) || (decorated && self.underline != Some(false)) {
            out = out.underline(self.decoration());
        }
        if let Some(c) = self.underline_color {
            out = out.underline_color(c);
        }
        if self.strike {
            out = out.strikethrough(Default::default());
        }
        let [across, down, end] = self.padding.map(num);
        if across.is_some() || down.is_some() {
            out = out.padding(across.unwrap_or(0.), down.unwrap_or(0.));
        }
        if let Some(end) = end {
            out = out.padding_end(end);
        }
        if let Some(r) = num(self.radius).filter(|r| *r > 0.) {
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

/// `view` given this area's properties among its node's (`own`).
///
/// # Safety
/// As [`crate::native::build`]'s.
pub(super) unsafe fn apply(mut view: View, own: &[RawProp], kind: u16) -> View {
    let mut tokens: Vec<(u16, TokenId)> = Vec::new();
    for p in own {
        match p.prop {
            extra::SELECTABLE => view = view.selectable(on(p)),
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
                Some(Themed::Token(t)) => tokens.push((p.prop, t)),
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
        for &(prop, t) in &tokens {
            let theme = cx.theme();
            let color = move || theme.get(t).color().unwrap_or(Color(0, 0, 0, 0));
            view = match prop {
                extra::SELECTION_COLOR => view.selection_color_when(color),
                _ => view.selected_text_color_when(color),
            };
        }
        view
    })
}
