//! Layout geometry: where boxes land. Flex (grow, shrink, basis, wrap, gaps,
//! alignment, min and max), grid (tracks, `fr`, gaps, spans, auto rows),
//! percentages and fractional sizes as each snaps to device pixels, padding
//! and borders inside a border box, and absolute insets. Every box has an
//! id, so the geometry table compares each edge of each; each is filled, so
//! the pictures compare how its edges snap.
//!
//! zgx's boxes are border boxes and its `div` a flex column, so each element
//! here is one in its CSS too (`box-sizing:border-box;display:flex`).
use super::{Scene, css};

#[path = "layout2.rs"]
pub(super) mod layout2;
use zgx::compose::prelude::*;
use zgx::layout::Length;
use zgx::scene::{Align, Color, Insets};

const GROUND: Color = Color(243, 244, 246, 255);
const SHADES: [Color; 6] = [
    Color(37, 99, 235, 255),
    Color(220, 38, 38, 255),
    Color(22, 163, 74, 255),
    Color(217, 119, 6, 255),
    Color(124, 58, 237, 255),
    Color(8, 145, 178, 255),
];
const FRAME: Color = Color(209, 213, 219, 255);
const LINE: Color = Color(75, 85, 99, 255);

/// An element in both: its view, its CSS and its children.
struct El {
    view: View,
    style: String,
    kids: Vec<El>,
    /// Its text, for a text.
    content: &'static str,
    /// For a scroll view: how far it is scrolled, and its styles over
    /// `scroll` (its view is made as it mounts, with its offset's signal).
    scroll: Option<(f32, Styler)>,
    /// Scrolled across (`scroll_x`, `scrollLeft`) rather than down.
    across: bool,
}
type Styler = Box<dyn FnOnce(View) -> View>;

/// A flex column (zgx's `div`, a CSS `display:flex;flex-direction:column`).
fn col(view: View, style: &str) -> El {
    El {
        view,
        style: format!("display:flex;flex-direction:column;{style}"),
        kids: Vec::new(),
        content: "",
        scroll: None,
        across: false,
    }
}
/// A flex row.
fn row(view: View, style: &str) -> El {
    El {
        view: view.flex_row(),
        style: format!("display:flex;flex-direction:row;{style}"),
        kids: Vec::new(),
        content: "",
        scroll: None,
        across: false,
    }
}
/// A box filled with the `k`th shade.
fn fill(k: usize, view: View, style: &str) -> El {
    let c = SHADES[k % SHADES.len()];
    col(view.bg(c), &format!("background:{};{style}", css(c)))
}
impl El {
    fn kid(mut self, kid: El) -> Self {
        self.kids.push(kid);
        self
    }
    fn kids(mut self, kids: impl IntoIterator<Item = El>) -> Self {
        self.kids.extend(kids);
        self
    }
    /// Placed absolutely in the scene at (`x`, `y`).
    fn at(mut self, x: f32, y: f32) -> Self {
        self.view = self.view.absolute().left(x).top(y);
        self.style = format!("{};position:absolute;left:{x}px;top:{y}px", self.style);
        self
    }
    /// Its view, its HTML, and every id given in it, `prefix` and a number.
    fn build(self, prefix: &str, ids: &mut Vec<String>) -> (View, String) {
        let id = format!("{prefix}{}", ids.len());
        ids.push(id.clone());
        // A scroll view here has no scrollbar (`scrollbar(true)` gives one),
        // so neither has Chrome's: where its scrollbars always show (Linux,
        // Windows) one would take 15 from the content's width.
        let bar = match self.scroll {
            Some(_) => "scrollbar-width:none;",
            None => "",
        };
        let mut html = format!(
            "<div id=\"{id}\" style=\"box-sizing:border-box;{bar}{}\">{}",
            self.style, self.content
        );
        let mut kids = Vec::new();
        for kid in self.kids {
            let (v, h) = kid.build(prefix, ids);
            kids.push(v);
            html.push_str(&h);
        }
        html.push_str("</div>");
        let view = match self.scroll {
            None => self.view.id(id).children(kids),
            Some((offset, style)) => {
                let (side, make): (_, fn(zgx::reactive::Signal<f32>) -> View) = if self.across {
                    ("scrollLeft", scroll_x)
                } else {
                    ("scrollTop", scroll)
                };
                html.push_str(&format!(
                    "<script>document.getElementById(\"{id}\").{side}={offset}</script>"
                ));
                component(move |cx| style(make(cx.state(offset))).id(id).children(kids))
            }
        };
        (view, html)
    }
}

/// A scene of elements each placed absolutely.
fn layout_scene(name: &'static str, (width, height): (f32, f32), items: Vec<El>) -> Scene {
    let mut view = div().w(width).h(height).bg(GROUND);
    let mut html = String::new();
    let mut ids = Vec::new();
    for item in items {
        let (v, h) = item.build("e", &mut ids);
        view = view.child(v);
        html.push_str(&h);
    }
    Scene {
        name,
        category: "layout",
        width,
        height,
        ground: GROUND,
        view,
        html,
        ids,
        after_mount: None,
    }
}

/// A frame for a row or grid: `w` wide, `h` tall (0: as tall as it holds).
fn frame(view: View, style: &str, w: f32, h: f32) -> (View, String) {
    let mut v = view.w(w).bg(FRAME);
    let mut s = format!("width:{w}px;background:{};{style}", css(FRAME));
    if h > 0. {
        v = v.h(h);
        s.push_str(&format!("height:{h}px;"));
    }
    (v, s)
}
fn frow(x: f32, y: f32, w: f32, h: f32, view: View, style: &str) -> El {
    let (v, s) = frame(view, style, w, h);
    row(v, &s).at(x, y)
}

fn flex_grow() -> Scene {
    let w = 301.;
    let h = 16.;
    let grown = |k: usize, grow: f32, basis: f32| {
        fill(
            k,
            div().flex_grow(grow).flex_basis(basis),
            &format!("flex:{grow} 1 {basis}px"),
        )
    };
    let sized = |k: usize, width: f32, grow: f32, shrink: f32| {
        fill(
            k,
            div().w(width).flex_grow(grow).flex_shrink(shrink),
            &format!("width:{width}px;flex-grow:{grow};flex-shrink:{shrink}"),
        )
    };
    layout_scene(
        "geo_flex_grow",
        (321., 190.),
        vec![
            // Thirds of an odd width.
            frow(10., 10., w, h, div(), "").kids((0..3).map(|k| grown(k, 1., 0.))),
            // Grow by 1, 2, 3 from widths of their own.
            frow(10., 32., w, h, div(), "").kids([
                sized(0, 50., 1., 1.),
                sized(1, 70., 2., 1.),
                sized(2, 30., 3., 1.),
            ]),
            // Shrink, weighted by width.
            frow(10., 54., w, h, div(), "").kids([
                sized(0, 150., 0., 1.),
                sized(1, 150., 0., 1.),
                sized(2, 100., 0., 1.),
            ]),
            // Shrink 0, 1, 3.
            frow(10., 76., w, h, div(), "").kids([
                sized(3, 120., 0., 0.),
                sized(4, 120., 0., 1.),
                sized(5, 120., 0., 3.),
            ]),
            // Padding and a border round the items.
            frow(
                10.,
                98.,
                w,
                24.,
                div().px(7.5).py(3.).border(2.).border_color(LINE),
                &format!("padding:3px 7.5px;border:2px solid {};", css(LINE)),
            )
            .kids((0..4).map(|k| grown(k, 1., 0.))),
            // Max and min widths caught while growing.
            frow(10., 128., w, h, div(), "").kids([
                fill(
                    0,
                    div().flex_grow(1.).flex_basis(0.).max_w(40.),
                    "flex:1 1 0px;max-width:40px",
                ),
                fill(
                    1,
                    div().flex_grow(1.).flex_basis(0.).min_w(150.),
                    "flex:1 1 0px;min-width:150px",
                ),
                fill(2, div().flex_grow(1.).flex_basis(0.), "flex:1 1 0px"),
                fill(3, div().flex_grow(1.).flex_basis(0.), "flex:1 1 0px"),
            ]),
            // A basis in percent and fractional widths.
            frow(10., 150., w, h, div(), "").kids([
                fill(
                    0,
                    div().flex_basis(Length::Percent(0.3333)).shrink_0(),
                    "flex:0 0 33.33%",
                ),
                fill(1, div().w(40.25).shrink_0(), "width:40.25px;flex-shrink:0"),
                fill(2, div().w(33.6).shrink_0(), "width:33.6px;flex-shrink:0"),
                grown(3, 1., 0.),
            ]),
            // A column growing.
            {
                let (v, s) = frame(div(), "", 60., 0.);
                col(v.h(170.), &format!("{s}height:170px;"))
                    .at(250., 10.)
                    .kids([
                        fill(0, div().h(25.).shrink_0(), "height:25px;flex-shrink:0"),
                        fill(1, div().flex_grow(1.).flex_basis(0.), "flex:1 1 0px"),
                        fill(2, div().flex_grow(2.).flex_basis(0.), "flex:2 1 0px"),
                    ])
            },
        ],
    )
}

fn flex_align() -> Scene {
    let w = 230.;
    let three = |view: View, style: &str, y: f32| {
        frow(10., y, w, 16., view, style)
            .kids((0..3).map(|k| fill(k, div().w(37.).h(16.), "width:37px;height:16px")))
    };
    let tall = |view: View, style: &str, x: f32| {
        frow(x, 120., 70., 50., view, style).kids([
            fill(0, div().w(20.).h(13.), "width:20px;height:13px"),
            fill(1, div().w(20.).h(27.5), "width:20px;height:27.5px"),
            fill(2, div().w(20.), "width:20px"),
        ])
    };
    layout_scene(
        "geo_flex_align",
        (250., 180.),
        vec![
            three(div().justify_center(), "justify-content:center;", 10.),
            three(div().justify_end(), "justify-content:flex-end;", 28.),
            three(
                div().justify_between(),
                "justify-content:space-between;",
                46.,
            ),
            three(div().justify_around(), "justify-content:space-around;", 64.),
            three(div().justify_evenly(), "justify-content:space-evenly;", 82.),
            three(
                div().gap(9.5).justify_center(),
                "gap:9.5px;justify-content:center;",
                100.,
            ),
            tall(div().items_start(), "align-items:flex-start;", 10.),
            tall(div().items_center(), "align-items:center;", 90.),
            tall(div().items_end(), "align-items:flex-end;", 170.),
        ],
    )
}

fn flex_wrap() -> Scene {
    let chip = |k: usize, width: f32| {
        fill(
            k,
            div().w(width).h(14.),
            &format!("width:{width}px;height:14px"),
        )
    };
    let widths = [55., 38.5, 71., 44., 60., 29., 83., 47.5];
    layout_scene(
        "geo_flex_wrap",
        (260., 210.),
        vec![
            // Wrapping with gaps across and down.
            frow(
                10.,
                10.,
                241.,
                0.,
                div().flex_wrap().gap_x(7.).gap_y(5.),
                "flex-wrap:wrap;column-gap:7px;row-gap:5px;",
            )
            .kids(widths.iter().enumerate().map(|(k, &w)| chip(k, w))),
            // The same items growing to fill their lines.
            frow(
                10.,
                70.,
                241.,
                0.,
                div().flex_wrap().gap(6.),
                "flex-wrap:wrap;gap:6px;",
            )
            .kids(widths.iter().enumerate().map(|(k, &w)| {
                fill(
                    k,
                    div().w(w).h(14.).flex_grow(1.),
                    &format!("width:{w}px;height:14px;flex-grow:1"),
                )
            })),
            // Lines centred in a taller frame, items centred on each.
            frow(
                10.,
                130.,
                241.,
                70.,
                div()
                    .flex_wrap()
                    .gap(4.)
                    .align_content(zgx::layout::ContentAlign::Center)
                    .justify_center(),
                "flex-wrap:wrap;gap:4px;align-content:center;justify-content:center;",
            )
            .kids(widths.iter().enumerate().map(|(k, &w)| chip(k, w))),
        ],
    )
}

fn grid_tracks() -> Scene {
    let tracks = |s: &str| s.parse::<zgx::grid_tracks::GridTracks>().expect("tracks");
    let cell = |k: usize, view: View, style: &str| fill(k, view, style);
    let (g1, s1) = frame(
        div()
            .grid()
            .grid_template_columns(tracks("60 1fr 2fr"))
            .grid_template_rows(tracks("20 auto 1fr"))
            .gap_x(6.5)
            .gap_y(4.),
        "display:grid;grid-template-columns:60px 1fr 2fr;grid-template-rows:20px auto 1fr;column-gap:6.5px;row-gap:4px;",
        290.,
        110.,
    );
    let (g2, s2) = frame(
        div().grid().grid_cols(3).gap(5.),
        "display:grid;grid-template-columns:repeat(3,minmax(0,1fr));gap:5px;",
        251.,
        0.,
    );
    let (g3, s3) = frame(
        div()
            .grid()
            .grid_template_columns(tracks("repeat(auto-fill, minmax(70, 1fr))"))
            .gap(3.),
        "display:grid;grid-template-columns:repeat(auto-fill,minmax(70px,1fr));gap:3px;",
        251.,
        0.,
    );
    layout_scene(
        "geo_grid_tracks",
        (310., 260.),
        vec![
            col(g1, &s1).at(10., 10.).kids([
                cell(0, div().row_span(3), "grid-row:span 3"),
                cell(1, div().col_span(2), "grid-column:span 2"),
                cell(2, div().h(17.), "height:17px"),
                cell(3, div(), ""),
                cell(4, div().col_span(2), "grid-column:span 2"),
            ]),
            col(g2, &s2).at(10., 130.).kids((0..7).map(|k| {
                let h = 12. + (k % 3) as f32 * 3.5;
                cell(k, div().h(h), &format!("height:{h}px"))
            })),
            col(g3, &s3)
                .at(10., 200.)
                .kids((0..5).map(|k| cell(k, div().h(12.), "height:12px"))),
        ],
    )
}

fn percent_sizes() -> Scene {
    let (outer, so) = frame(div().h(40.), "height:40px;", 257.5, 0.);
    let (inner, si) = frame(
        div().h(40.).p_percent(2.5),
        "height:40px;padding:2.5%;",
        200.3,
        0.,
    );
    layout_scene(
        "geo_percent_sizes",
        (290., 170.),
        vec![
            // Percent widths of a fractional width, from a fractional left.
            row(outer, &so).at(10.25, 10.).kids([
                fill(
                    0,
                    div().w_percent(33.333).shrink_0(),
                    "width:33.333%;flex-shrink:0",
                ),
                fill(
                    1,
                    div().w_percent(25.).h_percent(50.).shrink_0(),
                    "width:25%;height:50%;flex-shrink:0",
                ),
                fill(
                    2,
                    div().w_percent(12.5).h_percent(75.).shrink_0(),
                    "width:12.5%;height:75%;flex-shrink:0",
                ),
                fill(
                    3,
                    div().w_percent(17.).shrink_0(),
                    "width:17%;flex-shrink:0",
                ),
            ]),
            // Percent padding, from the width, on every side.
            row(inner, &si).at(10.6, 60.).kids([
                fill(
                    0,
                    div().w_percent(50.).shrink_0(),
                    "width:50%;flex-shrink:0",
                ),
                fill(
                    1,
                    div().w_percent(30.).shrink_0(),
                    "width:30%;flex-shrink:0",
                ),
            ]),
            // Boxes at thirds and fifths of a pixel.
            row(div(), "").at(10., 115.).kids(
                [
                    (13.33, 20.),
                    (13.66, 20.2),
                    (14.2, 19.8),
                    (13.5, 20.5),
                    (14.75, 20.25),
                    (12.4, 21.6),
                ]
                .into_iter()
                .enumerate()
                .map(|(k, (w, h))| {
                    fill(
                        k,
                        div().w(w).h(h).shrink_0().mr(3.3),
                        &format!("width:{w}px;height:{h}px;flex-shrink:0;margin-right:3.3px"),
                    )
                }),
            ),
            fill(4, div().w(37.3).h(9.7), "width:37.3px;height:9.7px").at(150.4, 117.6),
            fill(5, div().w(41.5).h(10.5), "width:41.5px;height:10.5px").at(200.5, 117.5),
            fill(0, div().w(40.).h(10.), "width:40px;height:10px").at(150.25, 140.75),
            fill(1, div().w(40.).h(10.), "width:40px;height:10px").at(200.75, 140.25),
        ],
    )
}

fn box_model() -> Scene {
    let boxed = |x: f32, y: f32, border: [f32; 4], pad: f32| {
        let [t, r, b, l] = border;
        fill(
            0,
            div()
                .w(120.)
                .h(60.)
                .p(pad)
                .border_color(LINE)
                .border_edges(Insets {
                    top: t,
                    right: r,
                    bottom: b,
                    left: l,
                }),
            &format!(
                "width:120px;height:60px;padding:{pad}px;border-style:solid;border-color:{};border-width:{t}px {r}px {b}px {l}px",
                css(LINE)
            ),
        )
        .at(x, y)
        .kid(fill(1, div().h(14.), "height:14px"))
        .kid(fill(2, div().h(10.).mx(4.).mt(3.), "height:10px;margin:3px 4px 0"))
    };
    layout_scene(
        "geo_box_model",
        (290., 230.),
        vec![
            boxed(10., 10., [3.; 4], 6.),
            boxed(150., 10., [1., 4., 8., 2.], 5.),
            boxed(10., 80., [1.5; 4], 4.5),
            boxed(150., 80., [0.5, 2.5, 1.25, 3.75], 3.),
            boxed(10., 150., [0.; 4], 7.25),
            // Nested borders and padding.
            fill(
                3,
                div().w(120.).h(70.).p(3.).border(2.).border_color(LINE),
                &format!(
                    "width:120px;height:70px;padding:3px;border:2px solid {}",
                    css(LINE)
                ),
            )
            .at(150., 150.)
            .kid(
                fill(
                    4,
                    div().grow().p(2.5).border(1.5).border_color(LINE),
                    &format!("flex-grow:1;padding:2.5px;border:1.5px solid {}", css(LINE)),
                )
                .kid(fill(5, div().grow(), "flex-grow:1")),
            ),
        ],
    )
}

fn absolute_insets() -> Scene {
    let container = |x: f32, y: f32| {
        fill(
            3,
            div()
                .relative()
                .w(130.)
                .h(90.)
                .p(6.)
                .border(3.)
                .border_color(LINE),
            &format!(
                "position:relative;width:130px;height:90px;padding:6px;border:3px solid {}",
                css(LINE)
            ),
        )
        .at(x, y)
    };
    let abs = |k: usize, view: View, style: &str| {
        fill(k, view.absolute(), &format!("position:absolute;{style}"))
    };
    layout_scene(
        "geo_absolute",
        (300., 120.),
        vec![
            container(10., 10.).kids([
                abs(
                    0,
                    div().left(0.).top(0.).w(20.).h(15.),
                    "left:0;top:0;width:20px;height:15px",
                ),
                abs(
                    1,
                    div().right(4.5).top(5.).w(25.).h(15.),
                    "right:4.5px;top:5px;width:25px;height:15px",
                ),
                abs(
                    2,
                    div().left(10.).right(30.).bottom(0.).h(12.),
                    "left:10px;right:30px;bottom:0;height:12px",
                ),
                abs(
                    4,
                    div().right(0.).bottom(20.).top(30.).w(14.),
                    "right:0;bottom:20px;top:30px;width:14px",
                ),
            ]),
            container(160., 10.).kids([
                abs(
                    0,
                    div()
                        .left(Length::Percent(0.25))
                        .top(Length::Percent(0.1))
                        .w(30.)
                        .h(10.),
                    "left:25%;top:10%;width:30px;height:10px",
                ),
                abs(
                    1,
                    div()
                        .left(Length::Percent(0.1))
                        .right(Length::Percent(0.33))
                        .top(Length::Percent(0.5))
                        .h(13.),
                    "left:10%;right:33%;top:50%;height:13px",
                ),
                abs(
                    2,
                    div().w_percent(40.).h_percent(20.).right(0.).bottom(0.),
                    "width:40%;height:20%;right:0;bottom:0",
                ),
            ]),
        ],
    )
}

/// Text in Geist at `size` on rows `line` apart (explicit: `normal` is
/// another lane's), wrapping if `wrap`, as CSS's `white-space` says.
fn label(value: &'static str, size: f32, line: f32, wrap: bool, view: View, style: &str) -> El {
    let v = text(value)
        .text_wrap(wrap)
        .font_family("Geist")
        .text_size(size)
        .line_height(line)
        .text_color(LINE);
    El {
        view: view_over(v, view),
        style: format!(
            "display:block;font:400 {size}px/{line}px Geist;color:{};{}{style}",
            css(LINE),
            if wrap { "" } else { "white-space:nowrap;" }
        ),
        kids: Vec::new(),
        content: value,
        scroll: None,
        across: false,
    }
}
/// `extra`'s refinements on `base`: a label's flex and size settings.
fn view_over(base: View, mut extra: View) -> View {
    base.style(extra.styles_mut().clone())
}

fn text_flex() -> Scene {
    let l =
        |value: &'static str, view: View, style: &str| label(value, 13., 18., false, view, style);
    let lw =
        |value: &'static str, view: View, style: &str| label(value, 13., 18., true, view, style);
    layout_scene(
        "geo_text_flex",
        (260., 300.),
        vec![
            // Labels spread across, centred down.
            frow(
                10.,
                10.,
                240.,
                30.,
                div().justify_between().items_center(),
                "justify-content:space-between;align-items:center;",
            )
            .kids([
                l("Inbox", div(), ""),
                l("Sent mail", div(), ""),
                l("Archive", div(), ""),
            ]),
            // An unbreakable label holds; the box beside it gives way.
            frow(10., 46., 160., 0., div(), "").kids([
                l("Unbreakable", div(), ""),
                fill(0, div().w(150.).h(18.), "width:150px;height:18px"),
            ]),
            // A wrapping label grows into what a fixed box leaves.
            frow(
                10.,
                70.,
                200.,
                0.,
                div().items_start(),
                "align-items:flex-start;",
            )
            .kids([
                lw(
                    "A longer sentence that wraps inside its item",
                    div().flex_grow(1.),
                    "flex-grow:1",
                ),
                fill(
                    1,
                    div().w(60.).h(20.).shrink_0(),
                    "width:60px;height:20px;flex-shrink:0",
                ),
            ]),
            // Baselines of three sizes lined up.
            frow(
                10.,
                130.,
                240.,
                0.,
                div().items_baseline().gap(6.),
                "align-items:baseline;gap:6px;",
            )
            .kids([
                label("Small", 11., 16., false, div(), ""),
                label("Larger", 20., 26., false, div(), ""),
                // A box's baseline is its first child's.
                col(div().pt(7.), "padding-top:7px").kid(label("Body", 13., 18., false, div(), "")),
            ]),
            // Auto margins.
            frow(10., 168., 240., 20., div(), "").kids([
                fill(2, div().w(30.), "width:30px"),
                fill(3, div().w(30.).ml_auto(), "width:30px;margin-left:auto"),
                fill(4, div().w(30.).mx_auto(), "width:30px;margin:0 auto"),
            ]),
            // Labels growing from their own widths (flex: 1 1 auto).
            frow(10., 194., 240., 0., div(), "").kids([
                fill(5, div().flex_grow(1.), "flex-grow:1").kid(l("One", div(), "")),
                fill(3, div().flex_grow(1.), "flex-grow:1").kid(l("Three more", div(), "")),
                fill(2, div().flex_grow(2.), "flex-grow:2").kid(l("Two", div(), "")),
            ]),
            // A label sized by itself, absolutely.
            col(
                div().bg(FRAME).px(5.),
                &format!("background:{};padding:0 5px", css(FRAME)),
            )
            .kid(l("Floating label", div(), ""))
            .at(10., 222.),
            // An aspect ratio gives the height.
            fill(
                0,
                div().w(50.).aspect_ratio(1.5),
                "width:50px;aspect-ratio:1.5",
            )
            .at(150., 222.),
            fill(
                1,
                div().w(33.3).aspect_ratio(0.75),
                "width:33.3px;aspect-ratio:0.75",
            )
            .at(210., 222.),
            // A column of labels, the second wrapping at its width.
            col(
                div().w(120.).gap(2.5).bg(FRAME),
                &format!("width:120px;gap:2.5px;background:{}", css(FRAME)),
            )
            .at(10., 246.)
            .kids([l("Title", div(), ""), lw("Two words wrap here", div(), "")]),
        ],
    )
}

fn text_grid() -> Scene {
    let tracks = |s: &str| s.parse::<zgx::grid_tracks::GridTracks>().expect("tracks");
    let l = |value: &'static str| label(value, 13., 18., false, div(), "");
    let (g1, s1) = frame(
        div()
            .grid()
            .grid_template_columns(tracks("auto 1fr auto"))
            .gap_x(8.)
            .gap_y(3.),
        "display:grid;grid-template-columns:auto 1fr auto;column-gap:8px;row-gap:3px;",
        250.,
        0.,
    );
    let (g2, s2) = frame(
        div()
            .grid()
            .grid_template_columns(tracks("repeat(2, auto)"))
            .justify_stretch()
            .gap(4.),
        "display:grid;grid-template-columns:repeat(2,auto);justify-content:stretch;gap:4px;",
        250.,
        0.,
    );
    let (g3, s3) = frame(
        div().grid().grid_template_columns(tracks("90 1fr")).gap(4.),
        "display:grid;grid-template-columns:90px 1fr;gap:4px;",
        250.,
        0.,
    );
    layout_scene(
        "geo_text_grid",
        (270., 230.),
        vec![
            col(g1, &s1).at(10., 10.).kids([
                l("Name"),
                fill(0, div().h(10.), "height:10px"),
                l("12"),
                l("Longer name"),
                fill(1, div().h(10.), "height:10px"),
                l("3,456"),
            ]),
            col(g2, &s2)
                .at(10., 60.)
                .kids([l("Key"), l("A value"), l("Another key"), l("V")]),
            col(g3, &s3).at(10., 110.).kids([
                l("Label"),
                label(
                    "A value long enough to wrap onto a second line",
                    13.,
                    18.,
                    true,
                    div(),
                    "",
                ),
                l("Short"),
                fill(2, div(), ""),
            ]),
        ],
    )
}

fn scrolled() -> Scene {
    let rows = |n: usize, h: f32| {
        (0..n).map(move |k| {
            fill(
                k,
                div().h(h).shrink_0(),
                &format!("height:{h}px;flex-shrink:0"),
            )
        })
    };
    let scroller = |offset: f32, x: f32, view: Styler, style: &str, kids: Vec<El>| {
        let mut e = col(
            div(),
            &format!("overflow:auto;{style};background:{}", css(FRAME)),
        );
        e.scroll = Some((
            offset,
            Box::new(move |v: View| view(v).bg(FRAME).absolute().left(x).top(10.)),
        ));
        e.style = format!("{};position:absolute;left:{x}px;top:10px", e.style);
        e.kids = kids;
        e
    };
    layout_scene(
        "geo_scroll",
        (330., 140.),
        vec![
            scroller(
                45.,
                10.,
                Box::new(|v| v.w(90.).h(120.)),
                "width:90px;height:120px",
                rows(8, 30.).collect(),
            ),
            scroller(
                37.,
                115.,
                Box::new(|v| v.w(90.).h(120.).p(6.).gap(4.)),
                "width:90px;height:120px;padding:6px;gap:4px",
                rows(8, 22.5).collect(),
            ),
            // Scrolled to its end, padding below.
            scroller(
                1000.,
                220.,
                Box::new(|v| v.w(90.).h(120.).pb(10.).gap(3.)),
                "width:90px;height:120px;padding-bottom:10px;gap:3px",
                rows(6, 25.).collect(),
            ),
        ],
    )
}

fn scrolled_more() -> Scene {
    let chips = |n: usize, w: f32, style: &'static str, view: fn(View) -> View| {
        (0..n).map(move |k| fill(k, view(div().w(w)), &format!("width:{w}px;{style}")))
    };
    let scroller = |offset: f32, (x, y): (f32, f32), across: bool, view: Styler, style: &str| {
        let mut e = if across {
            row(
                div(),
                &format!("overflow:auto;{style};background:{}", css(FRAME)),
            )
        } else {
            col(
                div(),
                &format!("overflow:auto;{style};background:{}", css(FRAME)),
            )
        };
        e.scroll = Some((
            offset,
            Box::new(move |v: View| view(v).bg(FRAME).absolute().left(x).top(y)),
        ));
        e.across = across;
        e.style = format!("{};position:absolute;left:{x}px;top:{y}px", e.style);
        e
    };
    layout_scene(
        "geo_scroll_more",
        (330., 230.),
        vec![
            // Across, scrolled to its end: the padding at the end scrolls in too.
            scroller(
                1000.,
                (10., 10.),
                true,
                Box::new(|v| v.w(120.).h(40.).p(6.).gap(4.)),
                "width:120px;height:40px;padding:6px;gap:4px",
            )
            .kids(chips(6, 30., "flex-shrink:0", |v| v.shrink_0())),
            // Across, part way.
            scroller(
                33.5,
                (140., 10.),
                true,
                Box::new(|v| v.w(120.).h(40.).px(5.).items_center()),
                "width:120px;height:40px;padding:0 5px;align-items:center",
            )
            .kids(chips(5, 37.5, "height:20px;flex-shrink:0", |v| {
                v.h(20.).shrink_0()
            })),
            // Scroll content keeps its extent along its axis (zgx's documented
            // exception to shrinking; CSS: flex-shrink:0), and an item that
            // grows fills a scroller its content doesn't.
            scroller(
                0.,
                (10., 60.),
                true,
                Box::new(|v| v.w(120.).h(20.).gap(4.)),
                "width:120px;height:20px;gap:4px",
            )
            .kids([
                fill(0, div().w(30.).shrink_0(), "width:30px;flex-shrink:0"),
                fill(1, div().grow().flex_basis(0.).shrink_0(), "flex:1 0 0px"),
                fill(2, div().w(25.5).shrink_0(), "width:25.5px;flex-shrink:0"),
            ]),
            // Down, to its end: the last item's margin scrolls in.
            scroller(
                1000.,
                (10., 90.),
                false,
                Box::new(|v| v.w(90.).h(120.).gap(3.)),
                "width:90px;height:120px;gap:3px",
            )
            .kids((0..5).map(|k| {
                if k == 4 {
                    fill(
                        k,
                        div().h(25.).mb(12.).shrink_0(),
                        "height:25px;margin-bottom:12px;flex-shrink:0",
                    )
                } else {
                    fill(k, div().h(25.).shrink_0(), "height:25px;flex-shrink:0")
                }
            })),
            // Down, holding a wrapping row.
            scroller(
                21.25,
                (115., 90.),
                false,
                Box::new(|v| v.w(110.).h(120.).p(4.)),
                "width:110px;height:120px;padding:4px",
            )
            .kid(
                row(
                    div().flex_wrap().gap(3.).shrink_0(),
                    "flex-wrap:wrap;gap:3px;flex-shrink:0",
                )
                .kids(chips(9, 31., "height:30px", |v| v.h(30.))),
            ),
            // Down, a grid's rows scrolled.
            {
                let tracks = |s: &str| s.parse::<zgx::grid_tracks::GridTracks>().expect("tracks");
                let mut e = scroller(
                    17.,
                    (235., 90.),
                    false,
                    Box::new(move |v| {
                        v.w(85.)
                            .h(120.)
                            .grid()
                            .grid_template_columns(tracks("1fr 1fr"))
                            .gap(2.)
                    }),
                    "width:85px;height:120px;display:grid;grid-template-columns:1fr 1fr;gap:2px",
                );
                e.style = e.style.replace("display:flex;flex-direction:column;", "");
                e.kids((0..10).map(|k| fill(k, div().h(23.), "height:23px")))
            },
        ],
    )
}

fn flex_more() -> Scene {
    let chip = |k: usize, w: f32, h: f32| {
        fill(
            k,
            div().w(w).h(h).shrink_0(),
            &format!("width:{w}px;height:{h}px;flex-shrink:0"),
        )
    };
    let lw =
        |value: &'static str, view: View, style: &str| label(value, 13., 18., true, view, style);
    layout_scene(
        "geo_flex_more",
        (300., 330.),
        vec![
            // Reversed: a row from the right, a wrapping row's lines from the bottom.
            // (`col`: `row` would turn it forward again.)
            {
                let (v, s) = frame(
                    div().flex_row_reverse().gap(5.),
                    "flex-direction:row-reverse;gap:5px;",
                    280.,
                    16.,
                );
                col(v, &s).at(10., 10.).kids([
                    chip(0, 40., 16.),
                    chip(1, 55.5, 16.),
                    chip(2, 30., 16.),
                ])
            },
            frow(
                10.,
                32.,
                140.,
                50.,
                div().flex_wrap_reverse().gap(4.),
                "flex-wrap:wrap-reverse;gap:4px;",
            )
            .kids((0..5).map(|k| chip(k, 38., 12.))),
            // A column wrapping into a second column.
            {
                let (v, s) = frame(
                    div().flex_wrap().gap(4.),
                    "flex-wrap:wrap;gap:4px;",
                    130.,
                    50.,
                );
                col(v, &s)
                    .at(160., 32.)
                    .kids((0..5).map(|k| chip(k, 50., 14.)))
            },
            // A growing item holding a wrapping row: its children wrap at its width.
            frow(
                10.,
                90.,
                280.,
                0.,
                div().items_start(),
                "align-items:flex-start;",
            )
            .kids([
                fill(
                    5,
                    div().w(60.).h(20.).shrink_0(),
                    "width:60px;height:20px;flex-shrink:0",
                ),
                row(
                    div().flex_grow(1.).flex_wrap().gap(3.).bg(FRAME),
                    &format!(
                        "flex-grow:1;flex-wrap:wrap;gap:3px;background:{}",
                        css(FRAME)
                    ),
                )
                .kids((0..6).map(|k| chip(k, 45., 12.))),
            ]),
            // A clipping item shrinks below its content; a box of text stops at its longest word.
            frow(10., 130., 200., 20., div(), "").kids([
                fill(
                    0,
                    div().w(150.).overflow_hidden(),
                    "width:150px;overflow:hidden",
                )
                .kid(chip(1, 140., 20.)),
                fill(2, div().w(150.), "width:150px").kid(chip(3, 100., 20.)),
            ]),
            frow(
                10.,
                156.,
                120.,
                0.,
                div().items_start(),
                "align-items:flex-start;",
            )
            .kids([
                fill(4, div().px(4.), "padding:0 4px").kid(lw(
                    "Supercalifragilistic word",
                    div(),
                    "",
                )),
                fill(5, div().w(100.).h(18.), "width:100px;height:18px"),
            ]),
            // Padding wider than the box: it is as wide as its padding.
            fill(
                0,
                div().w(20.).h(12.).px(15.),
                "width:20px;height:12px;padding:0 15px",
            )
            .at(150., 160.),
            // Negative margins pull a neighbour over; auto margins centre down a column.
            frow(10., 225., 200., 20., div(), "").kids([
                chip(0, 60., 20.),
                fill(
                    1,
                    div().w(60.).h(20.).shrink_0().ml(-12.5),
                    "width:60px;height:20px;flex-shrink:0;margin-left:-12.5px",
                ),
                fill(
                    2,
                    div().w(60.).h(14.).shrink_0().mt(-3.).ml(7.),
                    "width:60px;height:14px;flex-shrink:0;margin-top:-3px;margin-left:7px",
                ),
            ]),
            {
                let (v, s) = frame(div(), "", 60., 80.);
                col(v, &s).at(230., 225.).kids([
                    fill(
                        3,
                        div().w(30.).h(15.).my_auto().mx_auto(),
                        "width:30px;height:15px;margin:auto",
                    ),
                    fill(4, div().h(10.), "height:10px"),
                ])
            },
            // Grow with a max, shrink with a min, the rest taking what they leave.
            frow(10., 255., 280., 16., div(), "").kids([
                fill(
                    0,
                    div().flex_grow(1.).max_w(50.5),
                    "flex-grow:1;max-width:50.5px",
                ),
                fill(1, div().flex_grow(1.), "flex-grow:1"),
                fill(
                    2,
                    div().flex_grow(3.).min_w(120.),
                    "flex-grow:3;min-width:120px",
                ),
            ]),
            frow(10., 277., 180., 16., div(), "").kids([
                fill(3, div().w(120.).min_w(100.), "width:120px;min-width:100px"),
                fill(4, div().w(120.), "width:120px"),
                fill(5, div().w(60.).flex_shrink(2.), "width:60px;flex-shrink:2"),
            ]),
            // A stretched item of an aspect ratio, and one capped.
            frow(10., 299., 280., 26., div(), "").kids([
                fill(0, div().aspect_ratio(2.), "aspect-ratio:2"),
                fill(
                    1,
                    div().w(30.).aspect_ratio(1.).max_h(20.),
                    "width:30px;aspect-ratio:1;max-height:20px",
                ),
            ]),
        ],
    )
}

fn grid_more() -> Scene {
    let tracks = |s: &str| s.parse::<zgx::grid_tracks::GridTracks>().expect("tracks");
    let lines = |s: &str| s.parse::<zgx::grid_tracks::GridLines>().expect("lines");
    let (g1, s1) = frame(
        div()
            .grid()
            .grid_template_columns(tracks("50 1fr 50"))
            .grid_template_rows(tracks("16 1fr 14"))
            .grid_template_areas(
                "head head head\nside main main\nfoot foot foot"
                    .parse()
                    .expect("areas"),
            )
            .gap(3.),
        "display:grid;grid-template-columns:50px 1fr 50px;grid-template-rows:16px 1fr 14px;grid-template-areas:'head head head' 'side main main' 'foot foot foot';gap:3px;",
        170.,
        90.,
    );
    let (g2, s2) = frame(
        div()
            .grid()
            .grid_template_rows(tracks("repeat(3, 14)"))
            .grid_flow("column".parse().expect("flow"))
            .gap(4.),
        "display:grid;grid-template-rows:repeat(3,14px);grid-auto-flow:column;gap:4px;",
        110.,
        0.,
    );
    let (g3, s3) = frame(
        div()
            .grid()
            .grid_template_columns(tracks("repeat(4, 1fr)"))
            .grid_flow("row dense".parse().expect("flow"))
            .gap(3.),
        "display:grid;grid-template-columns:repeat(4,1fr);grid-auto-flow:row dense;gap:3px;",
        170.,
        0.,
    );
    let (g4, s4) = frame(
        div()
            .grid()
            .grid_template_columns(tracks("minmax(auto, 1fr) fit-content(60) 25%"))
            .gap(5.),
        "display:grid;grid-template-columns:minmax(auto,1fr) fit-content(60px) 25%;gap:5px;",
        250.,
        40.,
    );
    let l = |value: &'static str| label(value, 13., 18., false, div(), "");
    layout_scene(
        "geo_grid_more",
        (300., 260.),
        vec![
            col(g1, &s1).at(10., 10.).kids([
                fill(0, div().grid_area("head"), "grid-area:head"),
                fill(1, div().grid_area("side"), "grid-area:side"),
                fill(2, div().grid_area("main"), "grid-area:main"),
                fill(3, div().grid_area("foot"), "grid-area:foot"),
            ]),
            col(g2, &s2).at(190., 10.).kids((0..7).map(|k| {
                let w = 20. + (k % 2) as f32 * 7.5;
                fill(k, div().w(w), &format!("width:{w}px"))
            })),
            col(g3, &s3).at(10., 110.).kids([
                fill(0, div().h(12.), "height:12px"),
                fill(
                    1,
                    div().h(12.).col_span(3),
                    "height:12px;grid-column:span 3",
                ),
                fill(
                    2,
                    div().h(12.).col_span(2),
                    "height:12px;grid-column:span 2",
                ),
                fill(
                    3,
                    div().h(12.).grid_column(lines("1 / 2")),
                    "height:12px;grid-column:1 / 2",
                ),
                fill(
                    4,
                    div().h(12.).col_span(3),
                    "height:12px;grid-column:span 3",
                ),
                fill(5, div().h(12.), "height:12px"),
            ]),
            // Self alignment in cells, and tracks from content.
            col(g4, &s4).at(10., 170.).kids([
                fill(
                    0,
                    div().w(30.).h(12.).align_self(Align::Center),
                    "width:30px;height:12px;align-self:center",
                ),
                l("Fit me in"),
                fill(
                    2,
                    div().h(10.).align_self(Align::End),
                    "height:10px;align-self:end",
                ),
            ]),
        ],
    )
}

fn sized() -> Scene {
    let calc = |s: &str| std::sync::Arc::new(s.parse::<zgx::size_calc::SizeCalc>().expect("calc"));
    let (outer, so) = frame(div(), "", 250., 0.);
    let lw =
        |value: &'static str, view: View, style: &str| label(value, 13., 18., true, view, style);
    layout_scene(
        "geo_sizes",
        (270., 230.),
        vec![
            col(outer, &so).at(10., 10.).kids([
                fill(
                    0,
                    div().h(10.).w_calc(calc("calc(100% - 24px)")),
                    "height:10px;width:calc(100% - 24px)",
                ),
                fill(
                    1,
                    div().h(10.).w_calc(calc("min(50%, 100px)")),
                    "height:10px;width:min(50%, 100px)",
                ),
                fill(
                    2,
                    div().h(10.).w_calc(calc("clamp(40px, 33.3%, 200px)")),
                    "height:10px;width:clamp(40px, 33.3%, 200px)",
                ),
                fill(
                    3,
                    div().h(10.).w_calc(calc("max(30%, 90px)")),
                    "height:10px;width:max(30%, 90px)",
                ),
                fill(
                    4,
                    div().w_calc(calc("fit-content")).px(4.),
                    "width:fit-content;padding:0 4px",
                )
                .kid(lw("Fit content", div(), "")),
                fill(5, div().w_calc(calc("min-content")), "width:min-content").kid(lw(
                    "Min content here",
                    div(),
                    "",
                )),
            ]),
            // A percentage height in a box of no height is auto; in one with a height, a share.
            {
                let (v, s) = frame(div().items_start(), "align-items:flex-start;", 120., 0.);
                row(v, &s).at(10., 160.).kids([
                    fill(1, div().w(30.).h_percent(50.), "width:30px;height:50%").kid(fill(
                        2,
                        div().h(14.),
                        "height:14px",
                    )),
                    fill(3, div().w(30.).h(40.), "width:30px;height:40px"),
                ])
            },
            {
                let (v, s) = frame(div().items_start(), "align-items:flex-start;", 120., 50.);
                row(v, &s).at(140., 160.).kids([
                    fill(4, div().w(30.).h_percent(50.), "width:30px;height:50%"),
                    fill(
                        5,
                        div().w(30.).h_percent(33.3).mt(3.5),
                        "width:30px;height:33.3%;margin-top:3.5px",
                    ),
                    fill(
                        0,
                        div().w(30.).min_h_percent(80.),
                        "width:30px;min-height:80%",
                    ),
                ])
            },
        ],
    )
}

fn sizing_more() -> Scene {
    let tracks = |s: &str| s.parse::<zgx::grid_tracks::GridTracks>().expect("tracks");
    let chip = |k: usize, w: f32, h: f32| {
        fill(
            k,
            div().w(w).h(h).shrink_0(),
            &format!("width:{w}px;height:{h}px;flex-shrink:0"),
        )
    };
    let (g1, s1) = frame(
        div()
            .grid()
            .grid_template_columns(tracks("minmax(60, 1fr) 2fr"))
            .gap(4.),
        "display:grid;grid-template-columns:minmax(60px,1fr) 2fr;gap:4px;",
        130.,
        0.,
    );
    let (g2, s2) = frame(
        div()
            .grid()
            .grid_template_columns(tracks("repeat(auto-fit, minmax(50, 1fr))"))
            .gap(3.),
        "display:grid;grid-template-columns:repeat(auto-fit,minmax(50px,1fr));gap:3px;",
        230.,
        0.,
    );
    let (g3, s3) = frame(
        div()
            .grid()
            .grid_template_columns(tracks("auto auto"))
            .gap(2.)
            .justify_start(),
        "display:grid;grid-template-columns:auto auto;gap:2px;justify-content:start;",
        200.,
        0.,
    );
    let (g4, s4) = frame(
        div()
            .grid()
            .grid_template_columns(tracks("max-content 1fr"))
            .gap(5.),
        "display:grid;grid-template-columns:max-content 1fr;gap:5px;",
        200.,
        0.,
    );
    let (g5, s5) = frame(
        div()
            .grid()
            .grid_template_columns(tracks("repeat(auto-fit, minmax(50, 1fr))"))
            .gap(3.),
        "display:grid;grid-template-columns:repeat(auto-fit,minmax(50px,1fr));gap:3px;",
        230.,
        0.,
    );
    let container = |x: f32, y: f32| {
        fill(
            3,
            div().relative().w(130.).h(60.).p(5.),
            "position:relative;width:130px;height:60px;padding:5px",
        )
        .at(x, y)
    };
    let abs = |k: usize, view: View, style: &str| {
        fill(k, view.absolute(), &format!("position:absolute;{style}"))
    };
    layout_scene(
        "geo_sizing_more",
        (300., 330.),
        vec![
            // A percentage basis, percentage padding and margin (of the row's width).
            frow(10., 10., 280., 16., div(), "").kids([
                fill(
                    0,
                    div().flex_basis(Length::Percent(0.3)).shrink_0(),
                    "flex-basis:30%;flex-shrink:0",
                ),
                fill(
                    1,
                    div().w(60.).px_percent(5.).shrink_0(),
                    "width:60px;padding:0 5%;flex-shrink:0",
                ),
                fill(
                    2,
                    div().w(30.).ml_percent(5.).shrink_0(),
                    "width:30px;margin-left:5%;flex-shrink:0",
                ),
            ]),
            // A basis with padding and a border, growing beside one without.
            frow(10., 32., 280., 16., div(), "").kids([
                fill(
                    3,
                    div()
                        .flex_basis(40.)
                        .px(10.)
                        .border(4.)
                        .border_color(LINE)
                        .grow(),
                    &format!(
                        "flex:1 1 40px;padding:0 10px;border:4px solid {}",
                        css(LINE)
                    ),
                ),
                fill(4, div().flex_basis(40.).grow(), "flex:1 1 40px"),
                fill(
                    5,
                    div().w(50.).border(3.).border_color(LINE).shrink_0(),
                    &format!("width:50px;border:3px solid {};flex-shrink:0", css(LINE)),
                ),
            ]),
            // A growing item holding something wider: held at it (min-width:
            // auto) unless its minimum is 0, then it shrinks and overflows.
            frow(10., 54., 200., 16., div(), "").kids([
                fill(0, div().grow(), "flex-grow:1").kid(chip(1, 150., 16.)),
                fill(2, div().grow(), "flex-grow:1").kid(chip(3, 30., 16.)),
            ]),
            frow(10., 76., 200., 16., div(), "").kids([
                fill(0, div().grow().min_w(0.), "flex-grow:1;min-width:0").kid(chip(1, 150., 16.)),
                fill(2, div().grow(), "flex-grow:1").kid(chip(3, 30., 16.)),
            ]),
            // Absolute: centred by auto margins between insets, a right margin,
            // a percentage minimum.
            container(10., 100.).kids([
                abs(
                    0,
                    div().left(0.).right(0.).w(40.).h(10.).mx_auto(),
                    "left:0;right:0;width:40px;height:10px;margin:0 auto",
                ),
                abs(
                    1,
                    div().right(0.).top(20.).w(30.).h(10.).mr(7.5),
                    "right:0;top:20px;width:30px;height:10px;margin-right:7.5px",
                ),
                abs(
                    2,
                    div().left(0.).bottom(0.).min_w_percent(50.).h(8.),
                    "left:0;bottom:0;min-width:50%;height:8px",
                ),
            ]),
            container(160., 100.).kids([abs(
                4,
                div().top(0.).bottom(0.).left(10.).w(20.).my_auto().h(30.),
                "top:0;bottom:0;left:10px;width:20px;height:30px;margin:auto 0",
            )]),
            // Grid: a minimum over a share, auto-fit dropping empty tracks,
            // auto tracks at their content, max-content beside a share.
            col(g1, &s1).at(10., 180.).kids([
                fill(0, div().h(12.), "height:12px"),
                fill(1, div().h(12.), "height:12px"),
            ]),
            col(g2, &s2)
                .at(10., 210.)
                .kids((0..3).map(|k| fill(k, div().h(12.), "height:12px"))),
            col(g3, &s3).at(10., 240.).kids([
                fill(0, div().h(10.), "height:10px").kid(chip(1, 40., 10.)),
                fill(2, div().h(10.), "height:10px").kid(chip(3, 25., 10.)),
                fill(
                    4,
                    div().h(10.).col_span(2),
                    "height:10px;grid-column:span 2",
                )
                .kid(chip(5, 120., 10.)),
            ]),
            col(g4, &s4).at(10., 280.).kids([
                fill(0, div(), "").kid(chip(1, 63.5, 12.)),
                fill(2, div().h(12.), "height:12px"),
            ]),
            // Auto-fit with the second and last tracks left empty by placement.
            col(g5, &s5).at(10., 305.).kids([
                fill(
                    0,
                    div().h(12.).col_start(1),
                    "height:12px;grid-column-start:1",
                ),
                fill(
                    1,
                    div().h(12.).col_start(3),
                    "height:12px;grid-column-start:3",
                ),
            ]),
        ],
    )
}

fn margins_and_lines() -> Scene {
    let chip = |k: usize, w: f32| fill(k, div().w(w).h(14.), &format!("width:{w}px;height:14px"));
    let bare = |k: usize, w: f32| fill(k, div().w(w), &format!("width:{w}px"));
    let widths = [55., 38.5, 71., 44., 60., 29.];
    layout_scene(
        "geo_margins_and_lines",
        (300., 360.),
        vec![
            // An auto margin pushes the last item to the end.
            frow(10., 10., 200., 14., div(), "").kids([
                chip(0, 30.),
                chip(1, 40.),
                fill(
                    2,
                    div().w(25.).h(14.).ml_auto(),
                    "width:25px;height:14px;margin-left:auto",
                ),
            ]),
            // Auto margins on both sides of the middle item centre it in the room left.
            frow(10., 30., 200., 14., div(), "").kids([
                chip(0, 30.),
                fill(
                    1,
                    div().w(40.).h(14.).mx_auto(),
                    "width:40px;height:14px;margin:0 auto",
                ),
                chip(2, 55.),
            ]),
            // A negative margin pulls an item over the one before.
            frow(10., 50., 200., 14., div(), "").kids([
                chip(0, 50.),
                fill(
                    1,
                    div().w(40.).h(14.).ml(-12.5),
                    "width:40px;height:14px;margin-left:-12.5px",
                ),
                fill(
                    2,
                    div().w(30.).h(14.).ml(7.25),
                    "width:30px;height:14px;margin-left:7.25px",
                ),
            ]),
            // A column's auto top margin sends an item to the bottom.
            {
                let (v, s) = frame(div(), "", 60., 0.);
                col(v.h(100.), &format!("{s}height:100px;"))
                    .at(230., 10.)
                    .kids([
                        fill(0, div().h(20.), "height:20px"),
                        fill(1, div().h(15.).mt_auto(), "height:15px;margin-top:auto"),
                        fill(2, div().h(10.).mb(5.), "height:10px;margin-bottom:5px"),
                    ])
            },
            // Wrapping lines in a taller frame stretch to fill it (align-content
            // normal), items without a height stretching to their line.
            frow(
                10.,
                75.,
                200.,
                80.,
                div().flex_wrap().gap(4.),
                "flex-wrap:wrap;gap:4px;",
            )
            .kids(
                widths.iter().enumerate().map(
                    |(k, &w)| {
                        if k % 2 == 0 { chip(k, w) } else { bare(k, w) }
                    },
                ),
            ),
            // Space between the lines.
            frow(
                10.,
                165.,
                200.,
                80.,
                div()
                    .flex_wrap()
                    .gap_x(4.)
                    .align_content(zgx::layout::ContentAlign::SpaceBetween),
                "flex-wrap:wrap;column-gap:4px;align-content:space-between;",
            )
            .kids(widths.iter().enumerate().map(|(k, &w)| chip(k, w))),
            // Percentages of a flex item sized by growing; a percentage cap.
            frow(10., 255., 280., 20., div(), "").kids([
                fill(0, div().grow().flex_basis(0.), "flex:1 1 0px").kid(fill(
                    1,
                    div().w_percent(50.).h(10.),
                    "width:50%;height:10px",
                )),
                fill(
                    2,
                    div().grow().max_w_percent(30.),
                    "flex-grow:1;max-width:30%",
                ),
                fill(3, div().w(40.).shrink_0(), "width:40px;flex-shrink:0"),
            ]),
            // Percentage heights in a column of a set height.
            {
                let (v, s) = frame(div(), "", 60., 0.);
                col(v.h(100.), &format!("{s}height:100px;"))
                    .at(230., 120.)
                    .kids([
                        fill(
                            0,
                            div().h_percent(30.).shrink_0(),
                            "height:30%;flex-shrink:0",
                        ),
                        fill(
                            1,
                            div().h(4.).min_h_percent(20.),
                            "height:4px;min-height:20%",
                        ),
                        fill(
                            2,
                            div().grow().max_h_percent(25.),
                            "flex-grow:1;max-height:25%",
                        ),
                    ])
            },
            // Align-self against the line's alignment.
            frow(
                10.,
                285.,
                200.,
                40.,
                div().items_center(),
                "align-items:center;",
            )
            .kids([
                chip(0, 30.),
                fill(
                    1,
                    div().w(30.).h(14.).align_self(Align::End),
                    "width:30px;height:14px;align-self:flex-end",
                ),
                fill(
                    2,
                    div().w(30.).align_self(Align::Stretch),
                    "width:30px;align-self:stretch",
                ),
                fill(
                    3,
                    div().w(30.).h(9.5).align_self(Align::Start),
                    "width:30px;height:9.5px;align-self:flex-start",
                ),
            ]),
        ],
    )
}

fn grid_sizing() -> Scene {
    let tracks = |s: &str| s.parse::<zgx::grid_tracks::GridTracks>().expect("tracks");
    let grid = |list: &str, gap: f32, w: f32, extra: &str| {
        frame(
            div().grid().grid_template_columns(tracks(list)).gap(gap),
            &format!(
                "display:grid;grid-template-columns:{};gap:{gap}px;{extra}",
                list.replace(", ", ",")
                    .split(' ')
                    .map(|t| if t.parse::<f32>().is_ok() {
                        format!("{t}px")
                    } else {
                        t.to_string()
                    })
                    .collect::<Vec<_>>()
                    .join(" ")
            ),
            w,
            0.,
        )
    };
    let cell = |k: usize, h: f32| fill(k, div().h(h), &format!("height:{h}px"));
    let chip = |k: usize, w: f32, h: f32| {
        fill(
            k,
            div().w(w).h(h).shrink_0(),
            &format!("width:{w}px;height:{h}px;flex-shrink:0"),
        )
    };
    let (g1, s1) = grid("25% 1fr 30%", 5., 233., "");
    let (g2, s2) = grid("1fr 1fr 1fr", 4., 200., "");
    let (g3, s3) = grid("80 80", 6., 200., "");
    let (g4, s4) = grid("1fr 2fr", 3., 150., "");
    layout_scene(
        "geo_grid_sizing",
        (300., 250.),
        vec![
            // Percentage tracks beside a share, with gaps.
            col(g1, &s1).at(10., 10.).kids((0..3).map(|k| cell(k, 12.))),
            // A share floored by what its item holds (1fr is minmax(auto, 1fr)).
            col(g2, &s2).at(10., 32.).kids([
                fill(0, div().h(12.), "height:12px").kid(chip(1, 110., 12.)),
                cell(2, 12.),
                cell(3, 12.),
            ]),
            // Auto margins and alignment inside a cell's area; percent padding
            // of the area (zgx takes it of the grid's width: a known gap).
            col(g3, &s3).at(10., 56.).kids([
                fill(
                    0,
                    div().w(30.).h(12.).mx_auto(),
                    "width:30px;height:12px;margin:0 auto",
                ),
                fill(
                    1,
                    div().w(30.).h(12.).ml_auto(),
                    "width:30px;height:12px;margin-left:auto",
                ),
                fill(2, div().h(12.).px_percent(10.), "height:12px;padding:0 10%").kid(fill(
                    3,
                    div().h(12.),
                    "height:12px",
                )),
                fill(
                    4,
                    div().w(25.5).h(12.).align_self(Align::End).mt(3.),
                    "width:25.5px;height:12px;align-self:end;margin-top:3px",
                ),
            ]),
            // A grid in an item that grows: its shares are of the grown width.
            frow(10., 110., 280., 0., div(), "").kids([chip(0, 60., 20.), {
                let (v, st) = frame(
                    div()
                        .grid()
                        .grid_template_columns(tracks("1fr 2fr"))
                        .gap(3.),
                    "display:grid;grid-template-columns:1fr 2fr;gap:3px;",
                    0.,
                    0.,
                );
                col(
                    v.w_auto().grow().flex_basis(0.),
                    &format!("{};flex:1 1 0px", st.replace("width:0px;", "")),
                )
                .kids((0..4).map(|k| cell(k + 1, 10.)))
            }]),
            // Rows spanned by a tall item; the rows' heights from their cells.
            col(g4, &s4).at(10., 150.).kids([
                fill(0, div().h(60.).row_span(2), "height:60px;grid-row:span 2"),
                cell(1, 14.),
                cell(2, 20.),
                cell(3, 9.5),
            ]),
        ],
    )
}

pub(super) fn scenes() -> Vec<Scene> {
    vec![
        flex_grow(),
        flex_align(),
        flex_wrap(),
        grid_tracks(),
        percent_sizes(),
        box_model(),
        absolute_insets(),
        text_flex(),
        text_grid(),
        scrolled(),
        flex_more(),
        grid_more(),
        sized(),
        sizing_more(),
        margins_and_lines(),
        scrolled_more(),
        grid_sizing(),
    ]
}
