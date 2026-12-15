//! App scenes: whole screens as zgx apps build them (a chat, a settings
//! form, a dashboard, an editor, a mail client), each look of which other
//! scenes test alone, here together: text in flex and grid, clipping,
//! truncation, scrolled views, borders and fills nested in each other.
//! Every element is built once, as its view and its HTML at the same time
//! (`B`), so the two can't drift apart; elements given an id have their
//! geometry compared too.
use super::{INK, PAPER, Scene, css, scene};
use zgx::compose::prelude::*;
use zgx::scene::{BoxShadow, Color, Insets, Transform};

const MUTED: Color = Color(113, 113, 122, 255);
const LINE: Color = Color(228, 228, 231, 255);
const SOFT: Color = Color(244, 244, 245, 255);
const BLUE: Color = Color(37, 99, 235, 255);
const GREEN: Color = Color(22, 163, 74, 255);
const CODE_BG: Color = Color(24, 24, 27, 255);
const CODE_INK: Color = Color(228, 228, 231, 255);

/// An element drawn both ways, and the ids given inside it.
pub(super) struct El {
    view: View,
    html: String,
    ids: Vec<String>,
}

/// A box built both ways: each style step goes to the view and to its CSS.
struct B {
    view: View,
    css: String,
    kids: String,
    id: Option<String>,
    ids: Vec<String>,
}

fn boxed(view: View, css: &str) -> B {
    B {
        view,
        css: format!("box-sizing:border-box;{css}"),
        kids: String::new(),
        id: None,
        ids: Vec::new(),
    }
}
/// A column (CSS's flex column, as a zgx div lays out).
fn col() -> B {
    boxed(div().flex_col(), "display:flex;flex-direction:column;")
}
fn row() -> B {
    boxed(div().flex_row(), "display:flex;flex-direction:row;")
}
/// A grid of `n` equal columns.
fn grid(n: u16) -> B {
    boxed(
        div().grid().grid_cols(n),
        &format!("display:grid;grid-template-columns:repeat({n},minmax(0,1fr));"),
    )
}

impl B {
    fn with(mut self, f: impl FnOnce(View) -> View, css: impl AsRef<str>) -> Self {
        self.view = f(self.view);
        self.css.push_str(css.as_ref());
        self
    }
    fn gap(self, g: f32) -> Self {
        self.with(|v| v.gap(g), format!("gap:{g}px;"))
    }
    fn p(self, y: f32, x: f32) -> Self {
        self.with(|v| v.py(y).px(x), format!("padding:{y}px {x}px;"))
    }
    fn w(self, w: f32) -> Self {
        self.with(
            |v| v.w(w).flex_shrink(0.),
            format!("width:{w}px;flex-shrink:0;"),
        )
    }
    fn h(self, h: f32) -> Self {
        self.with(
            |v| v.h(h).flex_shrink(0.),
            format!("height:{h}px;flex-shrink:0;"),
        )
    }
    fn size(self, w: f32, h: f32) -> Self {
        self.w(w).h(h)
    }
    /// Takes an equal share of the room left in a row, its own content not
    /// counted (CSS's `flex: 1 1 0`).
    fn grow(self) -> Self {
        self.with(
            |v| v.grow().flex_basis(0.).min_w(0.),
            "flex:1 1 0;min-width:0;",
        )
    }
    /// Takes the room left in a column, its own content not counted.
    fn fill(self) -> Self {
        self.with(
            |v| v.grow().flex_basis(0.).min_h(0.),
            "flex:1 1 0;min-height:0;",
        )
    }
    fn bg(self, c: Color) -> Self {
        self.with(|v| v.bg(c), format!("background:{};", css(c)))
    }
    fn rounded(self, r: f32) -> Self {
        self.with(|v| v.rounded(r), format!("border-radius:{r}px;"))
    }
    fn border(self, w: f32, c: Color) -> Self {
        self.with(
            |v| v.border(w).border_color(c),
            format!("border:{w}px solid {};", css(c)),
        )
    }
    /// A border on some sides: top, right, bottom, left.
    fn sides(self, [t, r, b, l]: [f32; 4], c: Color) -> Self {
        self.with(
            |v| {
                v.border_edges(Insets {
                    top: t,
                    right: r,
                    bottom: b,
                    left: l,
                })
                .border_color(c)
            },
            format!(
                "border-style:solid;border-color:{};border-width:{t}px {r}px {b}px {l}px;",
                css(c)
            ),
        )
    }
    fn center(self) -> Self {
        self.with(|v| v.items_center(), "align-items:center;")
    }
    fn start(self) -> Self {
        self.with(|v| v.items_start(), "align-items:flex-start;")
    }
    fn end(self) -> Self {
        self.with(|v| v.items_end(), "align-items:flex-end;")
    }
    fn between(self) -> Self {
        self.with(|v| v.justify_between(), "justify-content:space-between;")
    }
    fn justify_end(self) -> Self {
        self.with(|v| v.justify_end(), "justify-content:flex-end;")
    }
    fn clip(self) -> Self {
        self.with(|v| v.overflow_hidden(), "overflow:hidden;")
    }
    /// At (`x`, `y`) in its positioned ancestor, out of the flow.
    fn at(self, x: f32, y: f32) -> Self {
        self.with(
            |v| v.absolute().left(x).top(y),
            format!("position:absolute;left:{x}px;top:{y}px;"),
        )
    }
    /// Held at its scroll view's top once scrolled past (CSS's `position:
    /// sticky`).
    fn sticky(self) -> Self {
        self.with(|v| v.sticky_top(0.), "position:sticky;top:0;")
    }
    /// A drop shadow: `blur` as CSS has it (twice sigma).
    fn shadow(self, dx: f32, dy: f32, blur: f32, spread: f32, color: Color) -> Self {
        self.with(
            |v| {
                v.shadow(BoxShadow {
                    color,
                    offset: Transform { x: dx, y: dy },
                    blur_radius: blur / 2.,
                    spread,
                })
            },
            format!(
                "box-shadow:{dx}px {dy}px {blur}px {spread}px {};",
                css(color)
            ),
        )
    }
    fn max_w(self, w: f32) -> Self {
        self.with(|v| v.max_w(w), format!("max-width:{w}px;"))
    }
    fn id(mut self, id: &str) -> Self {
        self.view = self.view.id(id.to_string());
        self.id = Some(id.to_string());
        self.ids.push(id.to_string());
        self
    }
    fn child(mut self, el: El) -> Self {
        self.view = self.view.child(el.view);
        self.kids.push_str(&el.html);
        self.ids.extend(el.ids);
        self
    }
    fn children(self, els: impl IntoIterator<Item = El>) -> Self {
        els.into_iter().fold(self, Self::child)
    }
    fn done(self) -> El {
        let id = self
            .id
            .map(|id| format!(" id=\"{id}\""))
            .unwrap_or_default();
        El {
            view: self.view,
            html: format!("<div{id} style=\"{}\">{}</div>", self.css, self.kids),
            ids: self.ids,
        }
    }
}

/// Text in Geist at `size` and `weight`, rows `line` apart, on one line
/// unless wrapped (zgx's text wraps only when asked).
fn t(value: &str, size: f32, weight: u16, line: f32, color: Color) -> B {
    let view = text(value)
        .font_family("Geist")
        .text_size(size)
        .font_weight(weight)
        .line_height(line)
        .text_color(color);
    let escaped = value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;");
    B {
        view,
        css: format!(
            "font:{weight} {size}px/{line}px Geist;color:{};white-space:pre;",
            css(color)
        ),
        kids: escaped,
        id: None,
        ids: Vec::new(),
    }
}
impl B {
    fn wrap(self) -> Self {
        self.with(|v| v.text_wrap(true), "white-space:normal;")
    }
    fn truncate(self) -> Self {
        self.with(
            |v| v.truncate().min_w(0.),
            "overflow:hidden;text-overflow:ellipsis;min-width:0;",
        )
    }
    /// At most `n` lines, the last ending in an ellipsis if cut.
    fn clamp(self, n: u32) -> Self {
        self.with(
            |v| {
                v.text_wrap(true)
                    .line_clamp(n)
                    .text_overflow(zgx::text_layout::TextOverflow::Ellipsis)
            },
            format!(
                "white-space:normal;display:-webkit-box;-webkit-box-orient:vertical;-webkit-line-clamp:{n};overflow:hidden;"
            ),
        )
    }
    fn right(self) -> Self {
        self.with(
            |v| v.text_align(zgx::text_layout::TextAlign::Right),
            "text-align:right;",
        )
    }
}

/// The whole screen, `w` by `h`, as one element of the scene.
fn screen(name: &'static str, (w, h): (f32, f32), ground: Color, root: B) -> Scene {
    let root = root
        .with(
            |v| v.absolute().left(0.).top(0.).w(w).h(h),
            format!("position:absolute;left:0;top:0;width:{w}px;height:{h}px;"),
        )
        .done();
    let mut s = scene(name, "apps", (w, h), ground, vec![(root.view, root.html)]);
    s.ids.extend(root.ids);
    super::controls::light(s)
}

/// A round mark (an avatar or an icon's place), `d` across.
fn dot(d: f32, c: Color) -> El {
    row().size(d, d).rounded(d / 2.).bg(c).done()
}

/// A chat: a header, a transcript of messages (a reply in markdown's
/// parts: a heading, a paragraph, a list, a code block) scrolled to its end,
/// and a composer.
fn chat() -> Scene {
    let bubble = row()
        .justify_end()
        .child(
            col()
                // CSS's width for an item with none: zgx's own shrinks a
                // bubble to its widest line, by design (tighter than CSS
                // can), so the scene asks for CSS's.
                .with(
                    |v| v.w_calc("fit-content".parse::<zgx::size_calc::SizeCalc>().unwrap()),
                    "",
                )
                .max_w(240.)
                .p(8., 12.)
                .rounded(14.)
                .bg(BLUE)
                .child(
                    t(
                        "Can you show how a retained view repaints after a change?",
                        14.,
                        400,
                        20.,
                        PAPER,
                    )
                    .wrap()
                    .id("chat.ask")
                    .done(),
                )
                .done(),
        )
        .done();
    let item = |k: usize, value: &str| {
        row()
            .gap(8.)
            .start()
            .child(t("•", 14., 400, 20., MUTED).done())
            .child(
                t(value, 14., 400, 20., INK)
                    .wrap()
                    .grow()
                    .id(&format!("chat.item{k}"))
                    .done(),
            )
            .done()
    };
    let code = col()
        .p(10., 12.)
        .rounded(8.)
        .bg(CODE_BG)
        .gap(2.)
        .children(
            [
                "let count = cx.state(0);",
                "text(move || format!(\"{}\", count.get()))",
                "    .text_size(14.)",
            ]
            .iter()
            .enumerate()
            .map(|(k, line)| {
                t(line, 12., 400, 18., CODE_INK)
                    .id(&format!("chat.code{k}"))
                    .done()
            }),
        )
        .done();
    let reply = col()
        .gap(8.)
        .child(row().gap(8.).center().child(dot(24., GREEN)).child(t("Assistant", 13., 600, 18., INK).done()).done())
        .child(t("Retained repaint", 16., 600, 22., INK).id("chat.heading").done())
        .child(
            t(
                "Only the node whose state changed is laid out and drawn again; the rest of the window keeps its pixels.",
                14.,
                400,
                20.,
                INK,
            )
            .wrap()
            .id("chat.para")
            .done(),
        )
        .child(item(0, "A state's write marks the views that read it."))
        .child(item(1, "The next frame repaints only their damage, clipped to it."))
        .child(code)
        .done();
    let transcript = component(|cx| scroll(cx.state(1000.)).scrollbar(false));
    let transcript = B {
        view: transcript,
        css: "box-sizing:border-box;display:flex;flex-direction:column;overflow:hidden;".into(),
        kids: String::new(),
        id: None,
        ids: Vec::new(),
    }
    .fill()
    .id("chat.transcript")
    .child(col().p(12., 16.).gap(16.).child(bubble).child(reply).done());
    let header = row()
        .h(48.)
        .p(0., 16.)
        .center()
        .between()
        .sides([0., 0., 1., 0.], LINE)
        .child(
            t("Repaint questions", 15., 600, 20., INK)
                .truncate()
                .id("chat.title")
                .done(),
        )
        .child(dot(28., Color(203, 213, 225, 255)))
        .done();
    let composer = row()
        .p(10., 12.)
        .sides([1., 0., 0., 0.], LINE)
        .child(
            row()
                .grow()
                .h(40.)
                .p(0., 6.)
                .center()
                .gap(8.)
                .rounded(20.)
                .border(1., LINE)
                .bg(SOFT)
                .child(
                    t("Ask a follow-up…", 14., 400, 20., MUTED)
                        .truncate()
                        .grow()
                        .id("chat.placeholder")
                        .done(),
                )
                .child(row().size(28., 28.).rounded(14.).bg(BLUE).done())
                .done(),
        )
        .done();
    screen(
        "app_chat",
        (360., 400.),
        PAPER,
        col().child(header).child(transcript.done()).child(composer),
    )
    .after_mount(|_, _| {}, SCROLLED)
}

/// Chrome's scrolled views scrolled as zgx's start (their offset's state):
/// the transcript to its end, the editor's code three lines down. Once its
/// font has loaded, as the page's measuring waits.
const SCROLLED: &str = "document.fonts.ready.then(() => { for (const [id, y] of [['chat.transcript', 1000], ['ed.code', 60]]) { const e = document.getElementById(id); if (e) e.scrollTop = y; } });";

/// A settings form: sections of labelled rows, a label and its help text
/// beside a field, a switch or a choice, dividers, and the form's buttons.
fn settings() -> Scene {
    let field = |value: &'static str| El {
        view: component(move |cx| {
            text_input("Field", cx.state(value.to_string()))
                .w(180.)
                .h(32.)
                .flex_shrink(0.)
                .px(8.)
                .bg(PAPER)
                .border(1.)
                .border_color(Color(212, 212, 216, 255))
                .rounded(6.)
                .font_family("Geist")
                .text_size(14.)
                .text_color(INK)
        }),
        html: format!(
            "<input value=\"{value}\" style=\"box-sizing:border-box;width:180px;height:32px;flex-shrink:0;margin:0;padding:0 8px;background:#fff;border:1px solid {};border-radius:6px;outline:none;font:400 14px Geist;color:{}\">",
            css(Color(212, 212, 216, 255)),
            css(INK)
        ),
        ids: Vec::new(),
    };
    let switch = |on: bool| {
        row()
            .size(36., 20.)
            .rounded(10.)
            .p(0., 2.)
            .center()
            .bg(if on { BLUE } else { Color(212, 212, 216, 255) })
            .with(
                |v| if on { v.justify_end() } else { v },
                if on { "justify-content:flex-end;" } else { "" },
            )
            .child(dot(16., PAPER))
            .done()
    };
    let setting = |k: usize, label: &str, help: &str, control: El| {
        row()
            .p(12., 0.)
            .gap(16.)
            .center()
            .sides([0., 0., 1., 0.], LINE)
            .child(
                col()
                    .grow()
                    .gap(2.)
                    .child(
                        t(label, 14., 500, 20., INK)
                            .id(&format!("set.label{k}"))
                            .done(),
                    )
                    .child(
                        t(help, 13., 400, 18., MUTED)
                            .wrap()
                            .id(&format!("set.help{k}"))
                            .done(),
                    )
                    .done(),
            )
            .child(control)
            .done()
    };
    let choice = row()
        .h(32.)
        .p(0., 10.)
        .gap(8.)
        .center()
        .rounded(6.)
        .border(1., Color(212, 212, 216, 255))
        .child(
            t("Every refresh", 14., 400, 20., INK)
                .id("set.choice")
                .done(),
        )
        .child(t("▾", 12., 400, 16., MUTED).done())
        .done();
    let button = |label: &str, fill: Color, ink: Color, border: Color| {
        row()
            .h(32.)
            .p(0., 14.)
            .center()
            .rounded(6.)
            .bg(fill)
            .border(1., border)
            .child(t(label, 14., 500, 20., ink).done())
            .done()
    };
    screen(
        "app_settings",
        (440., 380.),
        PAPER,
        col()
            .p(20., 24.)
            .child(t("Window", 18., 600, 24., INK).id("set.title").done())
            .child(
                t(
                    "How the window draws and waits when nothing changes.",
                    13.,
                    400,
                    18.,
                    MUTED,
                )
                .id("set.lede")
                .done(),
            )
            .child(
                col()
                    .child(setting(
                        0,
                        "Title",
                        "Shown in the title bar and the window list.",
                        field("Retained views"),
                    ))
                    .child(setting(
                        1,
                        "Overlay scrollbars",
                        "Hide scrollbars until a view scrolls, as the system does.",
                        switch(true),
                    ))
                    .child(setting(
                        2,
                        "Reduce motion",
                        "Animations end at once.",
                        switch(false),
                    ))
                    .child(setting(
                        3,
                        "Repaint",
                        "When damaged regions are drawn again after a change of state.",
                        choice,
                    ))
                    .done(),
            )
            .child(
                row()
                    .p(16., 0.)
                    .gap(8.)
                    .justify_end()
                    .child(button("Cancel", PAPER, INK, Color(212, 212, 216, 255)))
                    .child(button("Save changes", BLUE, PAPER, BLUE))
                    .done(),
            ),
    )
}

/// A dashboard: a grid of figure cards, a card of bars and a table whose
/// first column truncates and whose numbers align right.
fn dashboard() -> Scene {
    let card = || {
        col()
            .p(12., 14.)
            .gap(4.)
            .rounded(10.)
            .border(1., LINE)
            .bg(PAPER)
    };
    let figure = |k: usize, label: &str, value: &str, delta: &str| {
        card()
            .child(
                t(label, 12., 500, 16., MUTED)
                    .truncate()
                    .id(&format!("dash.label{k}"))
                    .done(),
            )
            .child(
                t(value, 22., 600, 28., INK)
                    .id(&format!("dash.value{k}"))
                    .done(),
            )
            .child(
                row()
                    .child(
                        row()
                            .p(1., 6.)
                            .rounded(9.)
                            .bg(Color(220, 252, 231, 255))
                            .child(t(delta, 11., 600, 16., GREEN).done())
                            .done(),
                    )
                    .done(),
            )
            .done()
    };
    let bars = [38., 62., 50., 84., 70., 96., 58.];
    let chart =
        card()
            .gap(8.)
            .child(t("Frames drawn", 13., 600, 18., INK).done())
            .child(
                row()
                    .h(96.)
                    .gap(6.)
                    .end()
                    .sides([0., 0., 1., 0.], LINE)
                    .children(bars.iter().enumerate().map(|(k, &h)| {
                        col()
                            .grow()
                            .h(h)
                            .with(
                                |v| {
                                    v.rounded_corners(zgx::decoration::Corners {
                                        top_left: 3.,
                                        top_right: 3.,
                                        bottom_right: 0.,
                                        bottom_left: 0.,
                                    })
                                },
                                "border-radius:3px 3px 0 0;",
                            )
                            .bg(if k == 5 {
                                BLUE
                            } else {
                                Color(191, 219, 254, 255)
                            })
                            .id(&format!("dash.bar{k}"))
                            .done()
                    }))
                    .done(),
            )
            .child(
                row()
                    .gap(6.)
                    .children(["M", "T", "W", "T", "F", "S", "S"].iter().enumerate().map(
                        |(k, d)| {
                            t(d, 11., 400, 14., MUTED)
                                .id(&format!("dash.day{k}"))
                                .grow()
                                .with(
                                    |v| v.text_align(zgx::text_layout::TextAlign::Center),
                                    "text-align:center;",
                                )
                                .done()
                        },
                    ))
                    .done(),
            )
            .done();
    let cell = |value: &str, w: Option<f32>, right: bool, weight: u16, color: Color, id: String| {
        let mut c = t(value, 13., weight, 18., color).id(&id);
        c = match w {
            Some(w) => c.w(w),
            None => c.grow().truncate(),
        };
        if right {
            c = c.right();
        }
        c.done()
    };
    let rows = [
        ("Scroll a long transcript", "1,204", "0.4 ms"),
        ("Type into the composer", "862", "0.2 ms"),
        ("Resize the sidebar while it streams", "311", "1.8 ms"),
    ];
    let table = card()
        .gap(0.)
        .p(4., 14.)
        .child(
            row()
                .p(6., 0.)
                .gap(8.)
                .sides([0., 0., 1., 0.], LINE)
                .child(cell("Scene", None, false, 500, MUTED, "dash.th0".into()))
                .child(cell(
                    "Frames",
                    Some(56.),
                    true,
                    500,
                    MUTED,
                    "dash.th1".into(),
                ))
                .child(cell("Mean", Some(56.), true, 500, MUTED, "dash.th2".into()))
                .done(),
        )
        .children(rows.iter().enumerate().map(|(k, (a, b, c))| {
            row()
                .p(6., 0.)
                .gap(8.)
                .with(
                    |v| {
                        if k + 1 < rows.len() {
                            v.border_edges(Insets {
                                top: 0.,
                                right: 0.,
                                bottom: 1.,
                                left: 0.,
                            })
                            .border_color(SOFT)
                        } else {
                            v
                        }
                    },
                    if k + 1 < rows.len() {
                        format!(
                            "border-style:solid;border-color:{};border-width:0 0 1px 0;",
                            css(SOFT)
                        )
                    } else {
                        String::new()
                    },
                )
                .child(cell(a, None, false, 400, INK, format!("dash.td{k}0")))
                .child(cell(b, Some(56.), true, 400, INK, format!("dash.td{k}1")))
                .child(cell(c, Some(56.), true, 400, INK, format!("dash.td{k}2")))
                .done()
        }))
        .done();
    screen(
        "app_dashboard",
        (480., 400.),
        Color(250, 250, 250, 255),
        col()
            .p(16., 16.)
            .gap(12.)
            .child(
                grid(3)
                    .gap(12.)
                    .child(figure(0, "Frames per second", "120", "+4%"))
                    .child(figure(1, "Idle CPU", "0.0%", "−0.3"))
                    .child(figure(2, "Memory at rest", "41 MB", "−6 MB"))
                    .done(),
            )
            .child(grid(2).gap(12.).child(chart).child(table).done()),
    )
}

/// A code editor: tabs, a gutter of line numbers aligned right beside
/// lines of coloured tokens scrolled down three lines, and a status bar.
fn editor() -> Scene {
    let kw = Color(197, 134, 192, 255);
    let ty = Color(78, 201, 176, 255);
    let st = Color(206, 145, 120, 255);
    let fun = Color(220, 220, 170, 255);
    let plain = Color(212, 212, 212, 255);
    let comment = Color(106, 153, 85, 255);
    let lines: [&[(&str, Color)]; 16] = [
        &[("// A counter, retained.", comment)],
        &[("use ", kw), ("zgx::compose::prelude::*;", plain)],
        &[],
        &[
            ("fn ", kw),
            ("counter", fun),
            ("(cx: &", plain),
            ("Cx", ty),
            (") -> ", plain),
            ("View", ty),
            (" {", plain),
        ],
        &[
            ("    let ", kw),
            ("count = cx.", plain),
            ("state", fun),
            ("(0);", plain),
        ],
        &[("    div", fun), ("()", plain)],
        &[("        .", plain), ("flex_col", fun), ("()", plain)],
        &[("        .", plain), ("gap", fun), ("(8.)", plain)],
        &[
            ("        .", plain),
            ("child", fun),
            ("(", plain),
            ("text", fun),
            ("(", plain),
            ("\"Clicks\"", st),
            ("))", plain),
        ],
        &[
            ("        .", plain),
            ("child", fun),
            ("(", plain),
            ("button", fun),
            ("().", plain),
            ("on_click", fun),
            ("(", plain),
            ("move", kw),
            (" |_| {", plain),
        ],
        &[
            ("            count.", plain),
            ("update", fun),
            ("(|n| *n += 1);", plain),
        ],
        &[("        }))", plain)],
        &[("}", plain)],
        &[],
        &[("// Only the label repaints.", comment)],
        &[],
    ];
    let line = |k: usize, tokens: &[(&str, Color)]| {
        let current = k == 10;
        row()
            .h(20.)
            .center()
            .with(
                |v| {
                    if current {
                        v.bg(Color(42, 45, 46, 255))
                    } else {
                        v
                    }
                },
                if current {
                    format!("background:{};", css(Color(42, 45, 46, 255)))
                } else {
                    String::new()
                },
            )
            .child(
                t(
                    &format!("{}", k + 1),
                    12.,
                    400,
                    20.,
                    if current {
                        plain
                    } else {
                        Color(110, 118, 129, 255)
                    },
                )
                .w(40.)
                .right()
                .id(&format!("ed.num{k}"))
                .done(),
            )
            .child(row().w(16.).done())
            .children(tokens.iter().enumerate().map(|(j, &(value, color))| {
                t(value, 12., 400, 20., color)
                    .id(&format!("ed.tok{k}.{j}"))
                    .done()
            }))
            .done()
    };
    let code = B {
        view: component(|cx| scroll(cx.state(60.)).scrollbar(false)),
        css: "box-sizing:border-box;display:flex;flex-direction:column;overflow:hidden;".into(),
        kids: String::new(),
        id: None,
        ids: Vec::new(),
    }
    .fill()
    .bg(Color(30, 30, 30, 255))
    .id("ed.code")
    .child(
        col()
            .p(6., 0.)
            .children(lines.iter().enumerate().map(|(k, l)| line(k, l)))
            .done(),
    );
    let tab = |k: usize, label: &str, active: bool| {
        row()
            .h(36.)
            .p(0., 14.)
            .center()
            .bg(if active {
                Color(30, 30, 30, 255)
            } else {
                Color(45, 45, 45, 255)
            })
            .sides(
                [if active { 2. } else { 0. }, 1., 0., 0.],
                if active { BLUE } else { Color(37, 37, 38, 255) },
            )
            .child(
                t(
                    label,
                    12.,
                    400,
                    16.,
                    if active {
                        PAPER
                    } else {
                        Color(150, 150, 150, 255)
                    },
                )
                .id(&format!("ed.tab{k}"))
                .done(),
            )
            .done()
    };
    let status = row()
        .h(22.)
        .p(0., 10.)
        .center()
        .between()
        .bg(Color(0, 122, 204, 255))
        .child(
            t("main  ✓ 0 problems", 11., 400, 14., PAPER)
                .id("ed.status0")
                .done(),
        )
        .child(
            t("Ln 11, Col 30   UTF-8   Rust", 11., 400, 14., PAPER)
                .id("ed.status1")
                .done(),
        )
        .done();
    screen(
        "app_editor",
        (440., 300.),
        Color(30, 30, 30, 255),
        col()
            .child(
                row()
                    .bg(Color(37, 37, 38, 255))
                    .child(tab(0, "counter.rs", true))
                    .child(tab(1, "main.rs", false))
                    .child(tab(2, "Cargo.toml", false))
                    .done(),
            )
            .child(code.done())
            .child(status),
    )
    .after_mount(|_, _| {}, SCROLLED)
}

/// A mail client: a sidebar of folders with counts beside a list of
/// messages, each a sender and time on one line, a subject cut to fit and a
/// preview of at most two lines.
fn mail() -> Scene {
    let folder = |k: usize, name: &str, count: Option<&str>, active: bool| {
        let mut r = row()
            .h(30.)
            .p(0., 8.)
            .gap(8.)
            .center()
            .rounded(6.)
            .child(
                row()
                    .size(14., 14.)
                    .rounded(3.)
                    .bg(if active {
                        BLUE
                    } else {
                        Color(161, 161, 170, 255)
                    })
                    .done(),
            )
            .child(
                t(name, 13., if active { 600 } else { 400 }, 18., INK)
                    .truncate()
                    .grow()
                    .id(&format!("mail.folder{k}"))
                    .done(),
            );
        if active {
            r = r.bg(Color(228, 228, 231, 255));
        }
        if let Some(count) = count {
            r = r.child(
                t(count, 12., 500, 16., MUTED)
                    .id(&format!("mail.count{k}"))
                    .done(),
            );
        }
        r.done()
    };
    let message = |k: usize, from: &str, time: &str, subject: &str, preview: &str, unread: bool| {
        col()
            .p(10., 14.)
            .gap(2.)
            .sides([0., 0., 1., 0.], LINE)
            .with(
                |v| {
                    if k == 0 {
                        v.bg(Color(239, 246, 255, 255))
                    } else {
                        v
                    }
                },
                if k == 0 {
                    format!("background:{};", css(Color(239, 246, 255, 255)))
                } else {
                    String::new()
                },
            )
            .child(
                row()
                    .gap(8.)
                    .center()
                    .child(
                        t(from, 13., if unread { 600 } else { 500 }, 18., INK)
                            .truncate()
                            .grow()
                            .id(&format!("mail.from{k}"))
                            .done(),
                    )
                    .child(
                        t(time, 12., 400, 16., MUTED)
                            .id(&format!("mail.time{k}"))
                            .done(),
                    )
                    .done(),
            )
            .child(
                t(subject, 13., 500, 18., INK)
                    .truncate()
                    .id(&format!("mail.subject{k}"))
                    .done(),
            )
            .child(
                t(preview, 12., 400, 17., MUTED)
                    .clamp(2)
                    .id(&format!("mail.preview{k}"))
                    .done(),
            )
            .done()
    };
    let sidebar = col()
        .w(150.)
        .p(12., 8.)
        .gap(2.)
        .bg(Color(250, 250, 250, 255))
        .sides([0., 1., 0., 0.], LINE)
        .child(t("Mail", 15., 600, 20., INK).id("mail.title").done())
        .child(row().h(8.).done())
        .child(folder(0, "Inbox", Some("12"), true))
        .child(folder(1, "Drafts", Some("3"), false))
        .child(folder(2, "Sent", None, false))
        .child(folder(
            3,
            "Release announcements and notes",
            Some("128"),
            false,
        ))
        .child(folder(4, "Archive", None, false))
        .done();
    let list = col()
        .grow()
        .clip()
        .child(message(
            0,
            "Rendering team",
            "9:41",
            "Damage tracking lands in the next release",
            "Each view now reports exactly the region it changed, so the compositor redraws only that.",
            true,
        ))
        .child(message(
            1,
            "Avery Quinn-Hollingsworth",
            "Yesterday",
            "Re: the sidebar flickers while resizing",
            "I tried the build from this morning and the flicker is gone, though the list scrolls a little after.",
            false,
        ))
        .child(message(
            2,
            "Build bot",
            "Mon",
            "Nightly: all 2,431 tests passed",
            "No regressions in layout or text.",
            false,
        ))
        .done();
    screen(
        "app_mail",
        (460., 320.),
        PAPER,
        row().child(sidebar).child(list),
    )
}

/// Clamped and ellipsized text sized by its content, as CSS sizes it: a
/// clamp cuts lines, never width, and an ellipsis changes no size at all (a
/// line that doesn't wrap is as wide in no room as uncut). (A clamp's lines
/// in a box narrower than a word break inside it, as zgx's wrapped text's
/// do, where CSS's run out of the box: not a clamp's, so not here.)
fn clamp_sizes() -> Scene {
    const TITLE: &str = "Deep learning and its attention mechanisms";
    let title = || t(TITLE, 13., 400, 18., INK);
    // Too narrow for its line: a line that doesn't wrap is as wide as it
    // is uncut, its ellipsis drawn but not measured.
    let narrow = |el: El| col().w(40.).start().child(el).done();
    let root = col()
        .p(8., 10.)
        .gap(10.)
        .start()
        .child(narrow(title().truncate().id("truncate_narrow").done()))
        .child(
            row()
                .w(0.)
                .child(title().clamp(2).id("clamp2_zero_row").done())
                .done(),
        )
        .child(
            col()
                .w(380.)
                .start()
                .child(
                    t("A short title", 13., 400, 18., INK)
                        .clamp(2)
                        .id("clamp2_fits")
                        .done(),
                )
                .done(),
        );
    screen("app_clamp_sizes", (420., 260.), PAPER, root)
}

/// An issue tracker: tabs with counts, a list scrolled two rows down under
/// its sticky header row, each row a title cut to fit, an owner's avatar, a
/// progress bar and a status badge; over it an open menu and, at the
/// bottom, a toast, both with shadows.
fn tracker() -> Scene {
    let pill = |label: &str, fill: Color, ink: Color| {
        row()
            .p(1., 8.)
            .rounded(10.)
            .bg(fill)
            .child(t(label, 11., 600, 16., ink).done())
            .done()
    };
    let tab = |k: usize, label: &str, count: &str, active: bool| {
        row()
            .h(40.)
            .gap(6.)
            .center()
            .sides([0., 0., 2., 0.], if active { BLUE } else { PAPER })
            .child(
                t(label, 13., 500, 18., if active { INK } else { MUTED })
                    .id(&format!("trk.tab{k}"))
                    .done(),
            )
            .child(pill(count, SOFT, MUTED))
            .done()
    };
    let cols = |title: El, owner: El, progress: El, status: El| {
        row()
            .h(36.)
            .p(0., 16.)
            .gap(12.)
            .center()
            .sides([0., 0., 1., 0.], LINE)
            .child(title)
            .child(row().w(28.).child(owner).done())
            .child(row().w(72.).child(progress).done())
            .child(row().w(80.).child(status).done())
    };
    let issues = [
        ("Wheel scrolling eases in whole pixels", 0.9, 2),
        (
            "A focus ring at 1.5x lands between pixels on Windows",
            0.35,
            1,
        ),
        ("Text in a scaled layer keeps its baseline", 0.6, 1),
        ("Sticky headers hold while a long list streams in", 0.15, 0),
        ("Menus open beside the pointer on a second display", 1.0, 2),
        ("Overlay scrollbars fade after the view settles", 0.5, 1),
        ("A toast's shadow is cut by its window's edge", 0.0, 0),
        ("Tabs keep their counts when renamed", 0.75, 1),
        ("Dark controls take the theme's raised surface", 0.25, 0),
        ("Selection washes cross right-to-left words", 0.4, 1),
    ];
    let status = [
        ("Todo", SOFT, MUTED),
        ("In progress", Color(219, 234, 254, 255), BLUE),
        ("Done", Color(220, 252, 231, 255), GREEN),
    ];
    let avatars = [
        Color(244, 114, 182, 255),
        Color(129, 140, 248, 255),
        Color(52, 211, 153, 255),
    ];
    let bar = |k: usize, done: f32| {
        row()
            .size(72., 6.)
            .rounded(3.)
            .bg(SOFT)
            .clip()
            .child(
                row()
                    .size(72. * done, 6.)
                    .bg(if done >= 1. { GREEN } else { BLUE })
                    .id(&format!("trk.bar{k}"))
                    .done(),
            )
            .done()
    };
    let head = cols(
        t("Title", 12., 500, 16., MUTED).grow().id("trk.th").done(),
        t("", 12., 500, 16., MUTED).done(),
        t("Progress", 12., 500, 16., MUTED).done(),
        t("Status", 12., 500, 16., MUTED).done(),
    )
    .bg(Color(250, 250, 250, 255))
    .sticky()
    .id("trk.head")
    .done();
    let list = B {
        view: component(|cx| scroll(cx.state(72.)).scrollbar(false)),
        css: "box-sizing:border-box;display:flex;flex-direction:column;overflow:hidden;".into(),
        kids: String::new(),
        id: None,
        ids: Vec::new(),
    }
    .fill()
    .id("trk.list")
    .child(
        col()
            .child(head)
            .children(issues.iter().enumerate().map(|(k, &(title, done, st))| {
                let (label, fill, ink) = status[st];
                cols(
                    t(title, 13., 400, 18., INK)
                        .grow()
                        .truncate()
                        .id(&format!("trk.title{k}"))
                        .done(),
                    dot(20., avatars[k % 3]),
                    bar(k, done),
                    pill(label, fill, ink),
                )
                .done()
            }))
            .done(),
    );
    let item = |k: usize, label: &str, keys: &str, ink: Color, hot: bool| {
        row()
            .h(30.)
            .p(0., 10.)
            .center()
            .between()
            .rounded(4.)
            .bg(if hot { SOFT } else { PAPER })
            .child(
                t(label, 13., 400, 18., ink)
                    .id(&format!("trk.item{k}"))
                    .done(),
            )
            .child(t(keys, 12., 400, 16., MUTED).done())
            .done()
    };
    let menu = col()
        .at(280., 96.)
        .w(180.)
        .p(4., 4.)
        .rounded(8.)
        .border(1., LINE)
        .bg(PAPER)
        .shadow(0., 8., 24., -4., Color(0, 0, 0, 40))
        .child(item(0, "Assign to me", "I", INK, false))
        .child(item(1, "Move to Done", "D", INK, true))
        .child(item(2, "Copy link", "Ctrl+L", INK, false))
        .child(
            row()
                .h(1.)
                .bg(LINE)
                .with(|v| v.my(4.), "margin:4px 0;")
                .done(),
        )
        .child(item(3, "Delete", "Del", Color(220, 38, 38, 255), false))
        .id("trk.menu")
        .done();
    let toast = row()
        .at(16., 316.)
        .h(40.)
        .p(0., 14.)
        .gap(16.)
        .center()
        .rounded(8.)
        .bg(CODE_BG)
        .shadow(0., 4., 12., 0., Color(0, 0, 0, 60))
        .child(
            t("Moved 3 issues to Done", 13., 400, 18., CODE_INK)
                .id("trk.toast")
                .done(),
        )
        .child(t("Undo", 13., 600, 18., Color(147, 197, 253, 255)).done())
        .done();
    screen(
        "app_tracker",
        (480., 380.),
        PAPER,
        col()
            .child(
                row()
                    .p(0., 16.)
                    .gap(20.)
                    .center()
                    .sides([0., 0., 1., 0.], LINE)
                    .child(t("Issues", 15., 600, 20., INK).id("trk.title").done())
                    .child(tab(0, "Open", "24", true))
                    .child(tab(1, "Closed", "112", false))
                    .done(),
            )
            .child(list.done())
            .child(menu)
            .child(toast),
    )
    .after_mount(|_, _| {}, TRACKER_SCROLLED)
}

/// Chrome's list scrolled as zgx's starts, two rows down.
const TRACKER_SCROLLED: &str = "document.fonts.ready.then(() => { const e = document.getElementById('trk.list'); if (e) e.scrollTop = 72; });";

pub(super) fn scenes() -> Vec<Scene> {
    vec![
        chat(),
        settings(),
        dashboard(),
        editor(),
        mail(),
        clamp_sizes(),
        tracker(),
    ]
}
