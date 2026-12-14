//! What the other files leave out: text shadows on wrapped and heavy text,
//! rounded clips inside rounded clips, and boxes laid out right to left.
use super::{BLUE, INK, NIGHT, PAPER, Scene, css, placed, scene, words};
use zgx::compose::prelude::*;
use zgx::decoration::Corners;
use zgx::scene::{Color, Direction, TextShadow, Transform};
use zgx::text_layout::{TextAlign, TextOverflow};

const RED: Color = Color(220, 38, 38, 255);
const GREEN: Color = Color(22, 163, 74, 255);
const GOLD: Color = Color(234, 179, 8, 255);
const SLATE: Color = Color(100, 116, 139, 255);
const MIST: Color = Color(226, 232, 240, 255);

/// `words` with CSS's shadows `(x, y, blur, color)`, the first on top;
/// CSS's blur is a radius, twice zgx's sigma.
fn shadowed(item: (View, String), shadows: &[(f32, f32, f32, Color)]) -> (View, String) {
    let (v, html) = item;
    let list: Vec<TextShadow> = shadows
        .iter()
        .map(|&(x, y, blur, color)| TextShadow {
            offset: Transform { x, y },
            blur: blur / 2.,
            color,
        })
        .collect();
    let rule = shadows
        .iter()
        .map(|&(x, y, blur, color)| format!("{x}px {y}px {blur}px {}", css(color)))
        .collect::<Vec<_>>()
        .join(",");
    (
        v.text_shadows(list),
        html.replacen("\">", &format!(";text-shadow:{rule}\">"), 1),
    )
}

fn text_shadows() -> Scene {
    let dark = {
        let (v, s) = placed(200., 10., 150., 200.);
        (
            v.bg(NIGHT).rounded(8.),
            format!(
                "<div style=\"{s}background:{};border-radius:8px\"></div>",
                css(NIGHT)
            ),
        )
    };
    scene(
        "text_shadows_wrapped",
        "text",
        (360., 220.),
        PAPER,
        vec![
            // A wrapped paragraph's hard shadow, a pixel down and right.
            shadowed(
                words(10., 10., 180., super::PARAGRAPH, 15., 400, 21., INK),
                &[(1., 1., 0., Color(0, 0, 0, 90))],
            ),
            // A heavy heading's soft one.
            shadowed(
                words(10., 140., 180., "Quartz 42", 28., 700, 34., BLUE),
                &[(2., 3., 4., Color(37, 99, 235, 110))],
            ),
            // Two, the first over the second.
            shadowed(
                words(10., 182., 180., "Judge my vow", 18., 600, 24., INK),
                &[(-1., 0., 0., RED), (1., 0., 0., BLUE)],
            ),
            dark,
            // A glow behind light text, wrapped.
            shadowed(
                words(
                    214.,
                    22.,
                    124.,
                    "Idle windows do no work",
                    17.,
                    500,
                    24.,
                    PAPER,
                ),
                &[(0., 0., 8., Color(56, 189, 248, 230))],
            ),
            // A wide blur, faint, behind small text.
            shadowed(
                words(
                    214.,
                    110.,
                    124.,
                    "Sphinx of black quartz",
                    13.,
                    400,
                    18.,
                    MIST,
                ),
                &[(0., 2., 12., Color(0, 0, 0, 255))],
            ),
            shadowed(
                words(214., 160., 124., "4,096", 30., 800, 36., GOLD),
                &[(0., 0., 2., RED), (3., 3., 0., Color(255, 255, 255, 80))],
            ),
        ],
    )
}

/// A box `w` by `h` of four bands, red, green, blue and gold, across.
fn bands(w: f32, h: f32) -> (View, String) {
    let band = w / 4.;
    let mut view = div().flex_row().w(w).h(h).shrink_0();
    let mut html = format!(
        "<div style=\"display:flex;flex-direction:row;flex:none;width:{w}px;height:{h}px\">"
    );
    for c in [RED, GREEN, BLUE, GOLD] {
        view = view.child(div().w(band).h(h).bg(c));
        html.push_str(&format!(
            "<div style=\"width:{band}px;height:{h}px;flex:none;background:{}\"></div>",
            css(c)
        ));
    }
    html.push_str("</div>");
    (view, html)
}

fn clip_nested() -> Scene {
    // A card clipping its header band and a picture past its corners.
    let card = {
        let (v, s) = placed(10., 10., 100., 120.);
        let (b, bh) = bands(120., 50.);
        (
            v.flex_col()
                .bg(MIST)
                .rounded(16.)
                .overflow_hidden()
                .child(b.ml(-10.))
                .child(div().w(80.).h(30.).mt(10.).ml(10.).bg(SLATE).rounded(4.)),
            format!(
                "<div style=\"{s}display:flex;flex-direction:column;background:{};border-radius:16px;overflow:hidden\">\
                 {}<div style=\"width:80px;height:30px;margin:10px 0 0 10px;flex:none;background:{};border-radius:4px\"></div></div>",
                css(MIST),
                bh.replacen("style=\"", "style=\"margin-left:-10px;", 1),
                css(SLATE)
            ),
        )
    };
    // A thick border: content is clipped at the padding box's inner corners.
    let bordered = {
        let (v, s) = placed(125., 10., 100., 120.);
        let (b, bh) = bands(100., 120.);
        (
            v.border(8.)
                .border_color(INK)
                .rounded(24.)
                .overflow_hidden()
                .child(b),
            format!(
                "<div style=\"{s}border:8px solid {};border-radius:24px;overflow:hidden\">{bh}</div>",
                css(INK)
            ),
        )
    };
    // A rounded clip inside a rounded clip, the inner one past the outer's
    // corner.
    let nested = {
        let (v, s) = placed(240., 10., 110., 120.);
        let (b, bh) = bands(100., 100.);
        (
            v.bg(MIST).rounded(28.).overflow_hidden().child(
                div()
                    .absolute()
                    .left(40.)
                    .top(-20.)
                    .w(90.)
                    .h(90.)
                    .rounded(18.)
                    .overflow_hidden()
                    .child(b),
            ),
            format!(
                "<div style=\"{s}background:{};border-radius:28px;overflow:hidden\">\
                 <div style=\"position:absolute;left:40px;top:-20px;width:90px;height:90px;border-radius:18px;overflow:hidden\">{bh}</div></div>",
                css(MIST)
            ),
        )
    };
    // Uneven and elliptical-looking corners, a list scrolled inside.
    let list = {
        let (v, s) = placed(10., 145., 340., 60.);
        let mut inner = div().flex_col().mt(-14.);
        let mut ih =
            String::from("<div style=\"display:flex;flex-direction:column;margin-top:-14px\">");
        for (k, c) in [SLATE, GREEN, BLUE, GOLD].into_iter().enumerate() {
            let w = 300. - k as f32 * 40.;
            inner = inner.child(div().w(w).h(20.).bg(c).shrink_0());
            ih.push_str(&format!(
                "<div style=\"width:{w}px;height:20px;flex:none;background:{}\"></div>",
                css(c)
            ));
        }
        ih.push_str("</div>");
        (
            v.bg(PAPER)
                .border(2.)
                .border_color(SLATE)
                .rounded_corners(Corners {
                    top_left: 30.,
                    top_right: 6.,
                    bottom_right: 30.,
                    bottom_left: 0.,
                })
                .overflow_hidden()
                .child(inner),
            format!(
                "<div style=\"{s}background:#fff;border:2px solid {};border-radius:30px 6px 30px 0;overflow:hidden\">{ih}</div>",
                css(SLATE)
            ),
        )
    };
    scene(
        "clip_rounded_nested",
        "clips",
        (360., 215.),
        PAPER,
        vec![card, bordered, nested, list],
    )
}

/// A chip of Geist 13 text, padded 10 across and rounded.
fn chip(label: &str, fill: Color) -> (View, String) {
    (
        text(label)
            .font_family("Geist")
            .text_size(13.)
            .line_height(18.)
            .text_color(PAPER)
            .bg(fill)
            .px(10.)
            .py(3.)
            .rounded(12.)
            .shrink_0(),
        format!(
            "<div style=\"flex:none;font:400 13px/18px Geist;color:#fff;background:{};padding:3px 10px;border-radius:12px\">{label}</div>",
            css(fill)
        ),
    )
}

fn layout_rtl() -> Scene {
    // A row from the right, padded at its start, gapped.
    let row = {
        let (v, s) = placed(10., 10., 340., 44.);
        let mut view = v
            .direction(Direction::Rtl)
            .flex_row()
            .items_center()
            .gap(8.)
            .ps(16.)
            .bg(MIST)
            .rounded(8.);
        let mut html = format!(
            "<div dir=\"rtl\" style=\"{s}display:flex;flex-direction:row;align-items:center;gap:8px;padding-inline-start:16px;background:{};border-radius:8px\">",
            css(MIST)
        );
        for (label, c) in [("Inbox", BLUE), ("Drafts 12", SLATE), ("Sent", GREEN)] {
            let (cv, ch) = chip(label, c);
            view = view.child(cv);
            html.push_str(&ch);
        }
        html.push_str("</div>");
        (view, html)
    };
    // Spread across: the first child at the right, the last at the left.
    let spread = {
        let (v, s) = placed(10., 64., 340., 40.);
        let mut view = v
            .direction(Direction::Rtl)
            .flex_row()
            .items_center()
            .justify_between()
            .px(12.)
            .border(1.)
            .border_color(SLATE)
            .rounded(6.);
        let mut html = format!(
            "<div dir=\"rtl\" style=\"{s}display:flex;flex-direction:row;align-items:center;justify-content:space-between;padding:0 12px;border:1px solid {};border-radius:6px\">",
            css(SLATE)
        );
        for (w, c) in [(60., RED), (24., GOLD), (90., BLUE)] {
            view = view.child(div().w(w).h(16.).bg(c).rounded(3.));
            html.push_str(&format!(
                "<div style=\"width:{w}px;height:16px;background:{};border-radius:3px\"></div>",
                css(c)
            ));
        }
        html.push_str("</div>");
        (view, html)
    };
    // A column: children start at its right, a margin at the start of
    // each line, text set from the right.
    let column = {
        let (v, s) = placed(10., 114., 200., 96.);
        let label = text("Quartz judge 42")
            .font_family("Geist")
            .text_size(14.)
            .line_height(20.)
            .text_color(INK);
        (
            v.direction(Direction::Rtl)
                .flex_col()
                .items_start()
                .gap(6.)
                .p(8.)
                .bg(MIST)
                .rounded(8.)
                .child(div().w(120.).h(14.).bg(BLUE).ms(20.))
                .child(div().w(80.).h(14.).bg(GREEN))
                .child(label)
                .child(div().w(60.).h(14.).bg(RED).me(30.)),
            format!(
                "<div dir=\"rtl\" style=\"{s}display:flex;flex-direction:column;align-items:flex-start;gap:6px;padding:8px;background:{};border-radius:8px\">\
                 <div style=\"width:120px;height:14px;flex:none;background:{};margin-inline-start:20px\"></div>\
                 <div style=\"width:80px;height:14px;flex:none;background:{}\"></div>\
                 <div style=\"flex:none;font:400 14px/20px Geist;color:{}\">Quartz judge 42</div>\
                 <div style=\"width:60px;height:14px;flex:none;background:{};margin-inline-end:30px\"></div></div>",
                css(MIST),
                css(BLUE),
                css(GREEN),
                css(INK),
                css(RED)
            ),
        )
    };
    // A left-to-right box inside a right-to-left one: its own row runs
    // from the left again.
    let mixed = {
        let (v, s) = placed(220., 114., 130., 96.);
        let mut inner = div()
            .direction(Direction::Ltr)
            .flex_row()
            .gap(4.)
            .p(6.)
            .bg(PAPER)
            .rounded(6.);
        let mut ih = String::from(
            "<div dir=\"ltr\" style=\"display:flex;flex-direction:row;gap:4px;padding:6px;background:#fff;border-radius:6px\">",
        );
        for c in [RED, GREEN, BLUE] {
            inner = inner.child(div().w(18.).h(18.).bg(c).rounded(9.));
            ih.push_str(&format!(
                "<div style=\"width:18px;height:18px;flex:none;background:{};border-radius:9px\"></div>",
                css(c)
            ));
        }
        ih.push_str("</div>");
        (
            v.direction(Direction::Rtl)
                .flex_col()
                .items_start()
                .gap(8.)
                .p(8.)
                .bg(SLATE)
                .rounded(8.)
                .child(div().w(50.).h(12.).bg(GOLD))
                .child(inner),
            format!(
                "<div dir=\"rtl\" style=\"{s}display:flex;flex-direction:column;align-items:flex-start;gap:8px;padding:8px;background:{};border-radius:8px\">\
                 <div style=\"width:50px;height:12px;flex:none;background:{}\"></div>{ih}</div>",
                css(SLATE),
                css(GOLD)
            ),
        )
    };
    scene(
        "layout_rtl",
        "layout",
        (360., 220.),
        PAPER,
        vec![row, spread, column, mixed],
    )
}

/// Geist 14 text `w` wide at (`x`, `y`), cut to `lines` with an ellipsis,
/// right to left if `rtl`, aligned `align`.
fn ellipsized(
    (x, y, w): (f32, f32, f32),
    value: &str,
    lines: u32,
    rtl: bool,
    align: Option<TextAlign>,
) -> (View, String) {
    let mut v = text(value)
        .absolute()
        .left(x)
        .top(y)
        .w(w)
        .font_family("Geist")
        .text_size(14.)
        .line_height(20.)
        .text_color(INK)
        .bg(MIST);
    let mut style = format!(
        "position:absolute;left:{x}px;top:{y}px;width:{w}px;font:400 14px/20px Geist;color:{};background:{};overflow:hidden;text-overflow:ellipsis;",
        css(INK),
        css(MIST)
    );
    if lines == 1 {
        v = v.truncate();
        style.push_str("white-space:nowrap;");
    } else {
        v = v
            .text_wrap(true)
            .line_clamp(lines)
            .text_overflow(TextOverflow::Ellipsis);
        style.push_str(&format!(
            "display:-webkit-box;-webkit-box-orient:vertical;-webkit-line-clamp:{lines};"
        ));
    }
    let mut attrs = String::new();
    if rtl {
        v = v.direction(Direction::Rtl);
        attrs.push_str(" dir=\"rtl\"");
    }
    if let Some(align) = align {
        v = v.text_align(align);
        style.push_str(&format!(
            "text-align:{};",
            format!("{align:?}").to_lowercase()
        ));
    }
    (v, format!("<div{attrs} style=\"{style}\">{value}</div>"))
}

fn text_ellipsis() -> Scene {
    let long = "Retained views lay out once and repaint only what changed";
    scene(
        "text_ellipsis",
        "text",
        (360., 200.),
        PAPER,
        vec![
            ellipsized((10., 10., 160.), long, 1, false, None),
            ellipsized((190., 10., 160.), long, 1, true, None),
            ellipsized((10., 40., 160.), long, 1, false, Some(TextAlign::Center)),
            ellipsized(
                (190., 40., 160.),
                "Short and centred",
                1,
                false,
                Some(TextAlign::Center),
            ),
            ellipsized((10., 70., 160.), super::PARAGRAPH, 2, false, None),
            ellipsized((190., 70., 160.), super::PARAGRAPH, 3, true, None),
            ellipsized(
                (10., 140., 340.),
                super::PARAGRAPH,
                1,
                false,
                Some(TextAlign::Right),
            ),
            ellipsized(
                (10., 170., 90.),
                "Sphinx of black quartz",
                1,
                true,
                Some(TextAlign::Left),
            ),
        ],
    )
}

fn layout_wrap() -> Scene {
    // A row that wraps its chips, gapped unevenly across and down.
    let chips = {
        let (v, s) = placed(10., 10., 220., 110.);
        let mut view = v
            .flex_row()
            .flex_wrap()
            .gap_x(6.)
            .gap_y(8.)
            .p(6.)
            .bg(MIST)
            .rounded(8.);
        let mut html = format!(
            "<div style=\"{s}display:flex;flex-direction:row;flex-wrap:wrap;column-gap:6px;row-gap:8px;padding:6px;background:{};border-radius:8px\">",
            css(MIST)
        );
        for (k, label) in [
            "Design",
            "Rust",
            "Layout",
            "Text shaping",
            "GPU",
            "Accessibility",
            "Luau",
            "Docs",
        ]
        .into_iter()
        .enumerate()
        {
            let c = [BLUE, SLATE, GREEN, RED][k % 4];
            let (cv, ch) = chip(label, c);
            view = view.child(cv);
            html.push_str(&ch);
        }
        html.push_str("</div>");
        (view, html)
    };
    // Tiles that grow to fill each wrapped line, at least 60 wide.
    let tiles = {
        let (v, s) = placed(240., 10., 110., 110.);
        let mut view = v.flex_row().flex_wrap().gap(4.).items_start();
        let mut html = format!(
            "<div style=\"{s}display:flex;flex-direction:row;flex-wrap:wrap;gap:4px;align-items:flex-start\">"
        );
        for (k, c) in [RED, GREEN, BLUE, GOLD, SLATE].into_iter().enumerate() {
            let basis = 30. + k as f32 * 7.;
            view = view.child(div().w(basis).h(24.).grow().bg(c).rounded(4.));
            html.push_str(&format!(
                "<div style=\"width:{basis}px;height:24px;flex:1 1 auto;background:{};border-radius:4px\"></div>",
                css(c)
            ));
        }
        html.push_str("</div>");
        (view, html)
    };
    // Aspect ratios: a height from a width, and from a stretched row.
    let ratios = {
        let (v, s) = placed(10., 130., 340., 80.);
        let mut view = v.flex_row().items_start().gap(10.);
        let mut html = format!(
            "<div style=\"{s}display:flex;flex-direction:row;align-items:flex-start;gap:10px\">"
        );
        for (w, ratio, c) in [
            (80., 16. / 9., BLUE),
            (50., 1., GREEN),
            (37., 3. / 4., RED),
            (101., 2.39, SLATE),
        ] {
            view = view.child(div().w(w).aspect_ratio(ratio).bg(c).rounded(6.));
            html.push_str(&format!(
                "<div style=\"width:{w}px;aspect-ratio:{ratio};flex:none;background:{};border-radius:6px\"></div>",
                css(c)
            ));
        }
        html.push_str("</div>");
        (view, html)
    };
    scene(
        "layout_wrap",
        "layout",
        (360., 220.),
        PAPER,
        vec![chips, tiles, ratios],
    )
}

pub(super) fn scenes() -> Vec<Scene> {
    vec![
        text_shadows(),
        clip_nested(),
        layout_rtl(),
        text_ellipsis(),
        layout_wrap(),
    ]
}
