//! More layout geometry, past `layout`'s: grids that auto-fit, size tracks
//! from their text or hold padding beside their gaps; flex items held at
//! their automatic minimum, lines packed by `align-content`, gaps beside
//! auto margins; boxes sized min-, max- or fit-content; aspect ratios in
//! grids and absolute boxes; sticky headers; scroll views' padding at
//! their end; and percentages of sizes still unknown when they are read.
//! Each element is built as `layout`'s are, in both.
use super::*;
use zgx::layout::ContentAlign;

/// `layout_scene`, in this category.
fn scene2(name: &'static str, size: (f32, f32), items: Vec<El>) -> Scene {
    Scene {
        category: "layout2",
        ..layout_scene(name, size, items)
    }
}
fn tracks(s: &str) -> zgx::grid_tracks::GridTracks {
    s.parse().expect("tracks")
}
fn calc(s: &str) -> std::sync::Arc<zgx::size_calc::SizeCalc> {
    std::sync::Arc::new(s.parse().expect("calc"))
}
/// A grid frame `w` wide (`h`: 0, as tall as it holds), its tracks
/// `columns`: zgx's lengths are pixels, CSS's spelled with `px`.
fn grid(x: f32, y: f32, w: f32, h: f32, columns: &str, view: View, style: &str) -> El {
    let css_columns = css_tracks(columns);
    let (v, s) = frame(
        view.grid().grid_template_columns(tracks(columns)),
        &format!("display:grid;grid-template-columns:{css_columns};{style}"),
        w,
        h,
    );
    col(v, &s).at(x, y)
}
/// `tracks` as CSS writes them: each bare number given `px`, no spaces after commas.
fn css_tracks(tracks: &str) -> String {
    let mut out = String::new();
    let mut number = String::new();
    let mut prev = ' ';
    let flush = |number: &mut String, out: &mut String, next: char| {
        if !number.is_empty() {
            out.push_str(number);
            // A count (`repeat(3, …)`) or a factor (`2fr`) stays as it is.
            if next != 'f'
                && next != '%'
                && !(next == ',' && out.ends_with(&format!("repeat({number}")))
            {
                out.push_str("px");
            }
            number.clear();
        }
    };
    for c in tracks.chars() {
        if c.is_ascii_digit() || (c == '.' && !number.is_empty()) {
            if number.is_empty() && (prev.is_ascii_alphabetic() || prev == '-') {
                out.push(c);
            } else {
                number.push(c);
            }
        } else {
            flush(&mut number, &mut out, c);
            if !(c == ' ' && prev == ',') {
                out.push(c);
            }
        }
        prev = c;
    }
    flush(&mut number, &mut out, ' ');
    out
}
fn cells(n: usize, h: f32) -> impl Iterator<Item = El> {
    (0..n).map(move |k| fill(k, div().h(h), &format!("height:{h}px")))
}
/// A box styled `view` (and `style`) holding wrapping text: both compared,
/// the box's edges and the text's lines (a text with a background would be
/// a box round its text, the lines not its own).
fn wrapped(value: &'static str, view: View, style: &str) -> El {
    col(view, style).kid(label(value, 13., 18., true, div(), ""))
}

fn grid_fit() -> Scene {
    scene2(
        "geo2_grid_fit",
        (300., 250.),
        vec![
            // auto-fit drops the tracks no item takes; auto-fill keeps them.
            grid(
                10.,
                10.,
                280.,
                0.,
                "repeat(auto-fit, minmax(60, 1fr))",
                div().gap(4.),
                "gap:4px;",
            )
            .kids(cells(3, 14.)),
            grid(
                10.,
                34.,
                280.,
                0.,
                "repeat(auto-fill, minmax(60, 1fr))",
                div().gap(4.),
                "gap:4px;",
            )
            .kids(cells(3, 14.)),
            // Fixed tracks auto-fit, centred in what is left.
            grid(
                10.,
                58.,
                280.,
                0.,
                "repeat(auto-fit, 50)",
                div().gap(6.).justify_center(),
                "gap:6px;justify-content:center;",
            )
            .kids(cells(3, 14.)),
            // Padding beside gaps, fr and auto rows.
            grid(
                10.,
                82.,
                280.,
                0.,
                "1fr 2fr 1fr",
                div().p(7.5).gap_x(5.).gap_y(3.),
                "padding:7.5px;column-gap:5px;row-gap:3px;",
            )
            .kids(cells(5, 13.)),
            // Padding and a border round a grid of a set height: rows of fr.
            grid(
                10.,
                136.,
                280.,
                100.,
                "60 1fr",
                div()
                    .grid_template_rows(tracks("1fr 2fr"))
                    .p(6.)
                    .border_1()
                    .border_color(LINE)
                    .gap(4.),
                &format!(
                    "grid-template-rows:1fr 2fr;padding:6px;border:1px solid {};gap:4px;",
                    css(LINE)
                ),
            )
            .kids([
                fill(0, div(), ""),
                fill(1, div(), ""),
                fill(2, div().col_span(2), "grid-column:span 2"),
            ]),
        ],
    )
}

fn grid_intrinsic() -> Scene {
    scene2(
        "geo2_grid_intrinsic",
        (300., 300.),
        vec![
            // 1fr is minmax(auto, 1fr): a long word holds its track wider.
            grid(10., 10., 150., 0., "1fr 1fr", div().gap(4.), "gap:4px;").kids([
                wrapped(
                    "Unbreakable",
                    div().bg(SHADES[0]),
                    &format!("background:{}", css(SHADES[0])),
                ),
                fill(1, div().h(18.), "height:18px"),
            ]),
            // minmax(0, 1fr) lets it overflow instead.
            grid(
                10.,
                40.,
                150.,
                0.,
                "minmax(0, 1fr) 1fr",
                div().gap(4.),
                "gap:4px;",
            )
            .kids([
                wrapped(
                    "Unbreakable",
                    div().bg(SHADES[2]),
                    &format!("background:{}", css(SHADES[2])),
                ),
                fill(3, div().h(18.), "height:18px"),
            ]),
            // Tracks sized from their text.
            grid(
                10.,
                70.,
                280.,
                0.,
                "min-content max-content 1fr",
                div().gap(5.),
                "gap:5px;",
            )
            .kids([
                wrapped(
                    "two words",
                    div().bg(SHADES[1]),
                    &format!("background:{}", css(SHADES[1])),
                ),
                wrapped(
                    "two words",
                    div().bg(SHADES[3]),
                    &format!("background:{}", css(SHADES[3])),
                ),
                fill(4, div().h(18.), "height:18px"),
            ]),
            // An item across two auto tracks: its text shared out.
            grid(
                10.,
                125.,
                280.,
                0.,
                "auto auto 1fr",
                div().gap(3.),
                "gap:3px;",
            )
            .kids([
                fill(0, div().w(40.).h(12.), "width:40px;height:12px"),
                fill(1, div().w(25.).h(12.), "width:25px;height:12px"),
                fill(2, div().h(12.), "height:12px"),
                wrapped(
                    "Spans both auto columns",
                    div().col_span(2).bg(SHADES[5]),
                    &format!("grid-column:span 2;background:{}", css(SHADES[5])),
                ),
            ]),
            // fit-content() tracks, one capped, one not.
            grid(
                10.,
                185.,
                280.,
                0.,
                "fit-content(70) fit-content(200) 1fr",
                div().gap(4.),
                "gap:4px;",
            )
            .kids([
                wrapped(
                    "Capped at seventy",
                    div().bg(SHADES[4]),
                    &format!("background:{}", css(SHADES[4])),
                ),
                wrapped(
                    "Short",
                    div().bg(SHADES[0]),
                    &format!("background:{}", css(SHADES[0])),
                ),
                fill(1, div().h(18.), "height:18px"),
            ]),
            // auto rows from wrapped text, a row of fr below in a set height.
            grid(
                10.,
                230.,
                280.,
                60.,
                "1fr 1fr",
                div().grid_template_rows(tracks("auto 1fr")).gap(2.),
                "grid-template-rows:auto 1fr;gap:2px;",
            )
            .kids([
                wrapped(
                    "Wraps onto a second line here",
                    div().bg(SHADES[2]),
                    &format!("background:{}", css(SHADES[2])),
                ),
                fill(3, div(), ""),
                fill(4, div(), ""),
                fill(5, div(), ""),
            ]),
        ],
    )
}

fn flex_minimum() -> Scene {
    scene2(
        "geo2_flex_min_auto",
        (300., 260.),
        vec![
            // min-width:auto: a word holds an item at its width, overflowing.
            frow(10., 10., 120., 0., div(), "").kids([
                wrapped(
                    "Overflowing",
                    div().bg(SHADES[0]),
                    &format!("background:{}", css(SHADES[0])),
                ),
                fill(1, div().w(80.).h(18.), "width:80px;height:18px"),
            ]),
            // Hidden overflow drops it to zero, as min-width:0 does.
            frow(10., 36., 120., 0., div(), "").kids([
                wrapped(
                    "Overflowing",
                    div().overflow_hidden().bg(SHADES[2]),
                    &format!("overflow:hidden;background:{}", css(SHADES[2])),
                ),
                fill(3, div().w(80.).h(18.), "width:80px;height:18px"),
            ]),
            frow(10., 62., 120., 0., div(), "").kids([
                wrapped(
                    "Overflowing",
                    div().min_w(0.).bg(SHADES[4]),
                    &format!("min-width:0;background:{}", css(SHADES[4])),
                ),
                fill(5, div().w(80.).h(18.), "width:80px;height:18px"),
            ]),
            // A set width shrinks no further than its word.
            frow(10., 88., 150., 0., div(), "").kids([
                wrapped(
                    "Unshrinkable",
                    div().w(100.).bg(SHADES[1]),
                    &format!("width:100px;background:{}", css(SHADES[1])),
                ),
                fill(3, div().w(100.).h(18.), "width:100px;height:18px"),
            ]),
            // Down a column of a set height: empty boxes shrink, text holds.
            {
                let (v, s) = frame(div(), "", 80., 70.);
                col(v, &s).at(170., 10.).kids([
                    fill(0, div().h(50.), "height:50px"),
                    fill(1, div().h(50.), "height:50px"),
                ])
            },
            {
                let (v, s) = frame(div(), "", 80., 70.);
                col(v, &s).at(170., 90.).kids([
                    wrapped(
                        "Text holds its rows here",
                        div().h(30.).bg(SHADES[2]),
                        &format!("height:30px;background:{}", css(SHADES[2])),
                    ),
                    fill(3, div().h(50.), "height:50px"),
                ])
            },
            // A basis of 0 grown, beside a basis of auto grown.
            frow(10., 120., 150., 0., div(), "").kids([
                wrapped(
                    "Grown",
                    div().flex_grow(1.).flex_basis(0.).bg(SHADES[4]),
                    &format!("flex:1 1 0px;background:{}", css(SHADES[4])),
                ),
                wrapped(
                    "Grown from its text",
                    div().flex_grow(1.).bg(SHADES[5]),
                    &format!("flex-grow:1;background:{}", css(SHADES[5])),
                ),
            ]),
            // A percentage basis.
            frow(10., 175., 150., 0., div(), "").kids([
                fill(
                    0,
                    div().flex_basis(Length::Percent(0.3)).h(14.),
                    "flex-basis:30%;height:14px",
                ),
                fill(1, div().flex_grow(1.).h(14.), "flex-grow:1;height:14px"),
            ]),
        ],
    )
}

fn wrap_lines() -> Scene {
    let chip = |k: usize, w: f32| fill(k, div().w(w).h(12.), &format!("width:{w}px;height:12px"));
    let lines = |x: f32, y: f32, align: ContentAlign, css_align: &str| {
        frow(
            x,
            y,
            90.,
            70.,
            div().flex_wrap().gap(3.).align_content(align),
            &format!("flex-wrap:wrap;gap:3px;align-content:{css_align};"),
        )
        .kids((0..5).map(move |k| chip(k, 25. + (k % 2) as f32 * 9.)))
    };
    scene2(
        "geo2_flex_wrap_lines",
        (310., 250.),
        vec![
            lines(10., 10., ContentAlign::Start, "flex-start"),
            lines(110., 10., ContentAlign::Center, "center"),
            lines(210., 10., ContentAlign::End, "flex-end"),
            lines(10., 90., ContentAlign::SpaceBetween, "space-between"),
            lines(110., 90., ContentAlign::SpaceAround, "space-around"),
            lines(210., 90., ContentAlign::Stretch, "stretch"),
            // A gap beside an auto margin: the margin takes what is left.
            frow(10., 170., 290., 16., div().gap(6.), "gap:6px;").kids([
                chip(0, 30.),
                chip(1, 30.),
                fill(
                    2,
                    div().w(30.).h(12.).ml_auto(),
                    "width:30px;height:12px;margin-left:auto",
                ),
                chip(3, 30.),
            ]),
            frow(10., 192., 290., 16., div().gap(6.), "gap:6px;").kids([
                chip(4, 30.),
                fill(
                    5,
                    div().w(30.).h(12.).mx_auto(),
                    "width:30px;height:12px;margin:0 auto",
                ),
                chip(0, 30.),
            ]),
            // Auto margins down a row's cross axis, and both ways.
            frow(10., 214., 290., 30., div().gap(4.), "gap:4px;").kids([
                fill(
                    1,
                    div().w(30.).h(12.).mt_auto(),
                    "width:30px;height:12px;margin-top:auto",
                ),
                fill(
                    2,
                    div().w(30.).h(12.).my_auto(),
                    "width:30px;height:12px;margin:auto 0",
                ),
                fill(
                    3,
                    div().w(30.).h(12.).m_auto(),
                    "width:30px;height:12px;margin:auto",
                ),
            ]),
        ],
    )
}

fn intrinsic_sizes() -> Scene {
    let (v, s) = frame(div(), "", 280., 0.);
    scene2(
        "geo2_intrinsic",
        (300., 260.),
        vec![
            col(v, &s).at(10., 10.).kids([
                wrapped(
                    "min-content wraps every word",
                    div().w_calc(calc("min-content")).bg(SHADES[0]),
                    &format!("width:min-content;background:{}", css(SHADES[0])),
                ),
                wrapped(
                    "max-content keeps one line",
                    div().w_calc(calc("max-content")).bg(SHADES[1]),
                    &format!("width:max-content;background:{}", css(SHADES[1])),
                ),
                wrapped(
                    "fit-content is as wide as its line",
                    div().w_calc(calc("fit-content")).bg(SHADES[2]),
                    &format!("width:fit-content;background:{}", css(SHADES[2])),
                ),
                wrapped(
                    "fit-content wraps when there is no room left for it on one line",
                    div().w_calc(calc("fit-content")).bg(SHADES[3]),
                    &format!("width:fit-content;background:{}", css(SHADES[3])),
                ),
            ]),
            // As limits: a flex item shrunk to its words, grown to its line.
            frow(10., 150., 200., 0., div(), "").kids([
                wrapped(
                    "held at min content",
                    div().w(20.).min_w_calc(calc("min-content")).bg(SHADES[4]),
                    &format!(
                        "width:20px;min-width:min-content;background:{}",
                        css(SHADES[4])
                    ),
                ),
                wrapped(
                    "capped",
                    div()
                        .flex_grow(1.)
                        .max_w_calc(calc("max-content"))
                        .bg(SHADES[5]),
                    &format!(
                        "flex-grow:1;max-width:max-content;background:{}",
                        css(SHADES[5])
                    ),
                ),
            ]),
            // An absolute box as wide as its text, in the room its inset leaves.
            wrapped(
                "Absolute, its text's width",
                div().bg(SHADES[1]),
                &format!("background:{}", css(SHADES[1])),
            )
            .at(220., 150.),
        ],
    )
}

fn aspect() -> Scene {
    scene2(
        "geo2_aspect",
        (300., 260.),
        vec![
            // In grid cells: heights from the tracks' widths.
            grid(10., 10., 180., 0., "1fr 2fr", div().gap(4.), "gap:4px;").kids([
                fill(0, div().aspect_ratio(1.), "aspect-ratio:1"),
                fill(1, div().aspect_ratio(3.), "aspect-ratio:3"),
            ]),
            // Absolute: a width alone, a height alone, both insets across.
            fill(
                2,
                div().w(40.).aspect_ratio(2.),
                "width:40px;aspect-ratio:2",
            )
            .at(200., 10.),
            fill(
                3,
                div().h(30.).aspect_ratio(0.5),
                "height:30px;aspect-ratio:0.5",
            )
            .at(250., 10.),
            fill(
                4,
                div()
                    .absolute()
                    .left(200.)
                    .right(20.)
                    .top(60.)
                    .aspect_ratio(4.),
                "position:absolute;left:200px;right:20px;top:60px;aspect-ratio:4",
            ),
            // Down a column: its width stretched, its height from it.
            {
                let (v, s) = frame(div().p(5.).gap(4.), "padding:5px;gap:4px;", 120., 0.);
                col(v, &s).at(10., 130.).kids([
                    fill(5, div().aspect_ratio(4.), "aspect-ratio:4"),
                    fill(
                        0,
                        div().w(50.).aspect_ratio(1.5),
                        "width:50px;aspect-ratio:1.5",
                    ),
                    fill(
                        1,
                        div().aspect_ratio(3.).min_h(30.),
                        "aspect-ratio:3;min-height:30px",
                    ),
                ])
            },
            // Padding inside a border box of a ratio; text taller than it.
            fill(
                2,
                div().w(60.).p(8.).aspect_ratio(2.),
                "width:60px;padding:8px;aspect-ratio:2",
            )
            .at(150., 130.),
            wrapped(
                "Text taller than its ratio",
                div().w(50.).aspect_ratio(2.).bg(SHADES[3]),
                &format!("width:50px;aspect-ratio:2;background:{}", css(SHADES[3])),
            )
            .at(220., 130.),
        ],
    )
}

fn sticky() -> Scene {
    let scroller = |offset: f32, x: f32, view: Styler, style: &str| {
        let mut e = col(
            div(),
            &format!("overflow:auto;{style};background:{}", css(FRAME)),
        );
        e.scroll = Some((
            offset,
            Box::new(move |v: View| view(v).bg(FRAME).absolute().left(x).top(10.)),
        ));
        e.style = format!("{};position:absolute;left:{x}px;top:10px", e.style);
        e
    };
    let rows = |n: usize| {
        (0..n).map(|k| fill(k + 1, div().h(24.).shrink_0(), "height:24px;flex-shrink:0"))
    };
    let header = |top: f32| {
        fill(
            0,
            div().h(16.).shrink_0().sticky_top(top),
            &format!("height:16px;flex-shrink:0;position:sticky;top:{top}px"),
        )
    };
    scene2(
        "geo2_sticky",
        (320., 140.),
        vec![
            // Stuck at the top once scrolled past.
            scroller(
                40.,
                10.,
                Box::new(|v| v.w(90.).h(120.)),
                "width:90px;height:120px",
            )
            .kids(std::iter::once(header(0.)).chain(rows(8))),
            // Held below the padding, a few pixels down.
            scroller(
                55.5,
                115.,
                Box::new(|v| v.w(90.).h(120.).p(5.).gap(3.)),
                "width:90px;height:120px;padding:5px;gap:3px",
            )
            .kids(std::iter::once(header(4.)).chain(rows(8))),
            // Not yet reached: where it lies.
            scroller(
                10.,
                220.,
                Box::new(|v| v.w(90.).h(120.)),
                "width:90px;height:120px",
            )
            .kids(rows(2).chain(std::iter::once(header(0.))).chain(rows(6))),
        ],
    )
}

fn percent_unknown() -> Scene {
    scene2(
        "geo2_percent_unknown",
        (300., 260.),
        vec![
            // A percentage of a height not yet known is auto: as tall as it holds.
            {
                let (v, s) = frame(div(), "", 80., 0.);
                col(v, &s).at(10., 10.).kids([
                    fill(0, div().h_percent(50.).w(40.), "height:50%;width:40px"),
                    fill(1, div().h(20.), "height:20px"),
                ])
            },
            // Of a set height: half of it.
            frow(100., 10., 80., 60., div(), "").kids([
                fill(2, div().h_percent(50.).w(30.), "height:50%;width:30px"),
                fill(3, div().h_percent(100.).w(30.), "height:100%;width:30px"),
            ]),
            // In an auto grid row: of the row the other cell makes.
            grid(190., 10., 100., 0., "1fr 1fr", div().gap(4.), "gap:4px;").kids([
                fill(4, div().h(50.), "height:50px"),
                fill(5, div().h_percent(50.), "height:50%"),
            ]),
            // In an absolute box as wide as its content: of its final width.
            col(div().bg(FRAME), &format!("background:{}", css(FRAME)))
                .at(10., 80.)
                .kids([
                    fill(0, div().w(100.).h(12.), "width:100px;height:12px"),
                    fill(1, div().w_percent(50.).h(12.), "width:50%;height:12px"),
                ]),
            // Percentage padding and margin: of the width, down too.
            {
                let (v, s) = frame(div(), "", 200., 0.);
                col(v, &s).at(10., 120.).kids([
                    fill(2, div().h(10.).p_percent(5.), "height:10px;padding:5%"),
                    fill(
                        3,
                        div().h(10.).mt_percent(5.).ml_percent(10.),
                        "height:10px;margin-top:5%;margin-left:10%",
                    ),
                ])
            },
            // A minimum of a percentage of a height not known: none.
            {
                let (v, s) = frame(div(), "", 80., 0.);
                col(v, &s).at(220., 120.).kids([
                    fill(
                        4,
                        div().min_h_percent(50.).h(10.),
                        "min-height:50%;height:10px",
                    ),
                    fill(5, div().h(14.), "height:14px"),
                ])
            },
        ],
    )
}

pub(crate) fn scenes() -> Vec<Scene> {
    vec![
        grid_fit(),
        grid_intrinsic(),
        flex_minimum(),
        wrap_lines(),
        intrinsic_sizes(),
        aspect(),
        sticky(),
        percent_unknown(),
    ]
}
